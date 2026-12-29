<script setup lang="ts">
import { vTip } from "@/Utils/Tip";
import {
  computed,
  onBeforeUnmount,
  reactive,
  ref,
  shallowRef,
  watch,
} from "vue";
import { storeToRefs } from "pinia";
import { REGION_SLUGS, useRosterStore } from "@/Stores/RosterConfig";
import { get_icon_bg, get_icon_path, rarity_bg } from "@/Utils/Helpers";
import type { InputColumn } from "@/Utils/InputColumn";
import { worth_color, worth_text, type Choice } from "@/Utils/Choices";
import {
  as_shop_choice,
  bag_with,
  best_pick,
  fetch_shop,
  gold_of,
  gold_with,
  honing,
  mari_deals,
  mari_offer,
  next_sale,
  on_sale_until,
  resolve,
  royal_of,
  SHOP_REGIONS,
  type MariDeal,
} from "@/Utils/Shop";
import { BUNDLES, bundle_price, CURRENCIES } from "@/Utils/ShopSettings";
import {
  jobs_left,
  percent_done,
  queue_jobs,
} from "@/WasmInterface/OptimizerJobs";
import Spinner from "@/Components/Common/Spinner.vue";
import EquivalentToggles from "@/Components/Common/EquivalentToggles.vue";
import { equivalent, use_equivalents } from "@/Utils/Equivalents";
import { option_job, type ChoiceJob } from "./ChoiceJobs";

// What each offer of the F4 shop is worth to this character after its price, best first: Mari's deals (Blue
// Crystals, bought with gold through the exchange) and, paying with cash, the Royal Crystal packages.
const props = defineProps<{
  base: ChoiceJob;
  no_upgrades: boolean;
  item_level: number;
  columns: InputColumn[];
  taken: string | null;
}>();
const emit = defineEmits<{
  take: [key: string, choice: Choice, option: Record<string, number>];
}>();

const store = useRosterStore();
const { roster_config, active_profile: profile } = storeToRefs(store);
const settings = computed(() => roster_config.value.shop_settings);

const region = computed(() => store.active_region);
const equivalents = use_equivalents(() => props.item_level);
const data = shallowRef<Awaited<ReturnType<typeof fetch_shop>> | null>(null);
const failed = ref(false);
watch(
  region,
  async (name) => {
    data.value = null;
    failed.value = false;
    if (!SHOP_REGIONS.includes(name)) return;
    try {
      const read = await fetch_shop(name);
      if (name === region.value) data.value = read;
    } catch {
      failed.value = true;
    }
  },
  { immediate: true },
);

const now = ref(Date.now());
const clock = setInterval(() => (now.value = Date.now()), 30_000);
onBeforeUnmount(() => clearInterval(clock));

const royal_per_100 = computed(
  () => data.value?.[0].royal_per_100_crystals ?? 238,
);
const live_rate = computed(() => data.value?.[0].gold_per_100_crystals ?? null);
const gold_per_100 = computed(
  () => settings.value.gold_per_100 ?? live_rate.value ?? 0,
);
const cash_price = computed(() => bundle_price(settings.value));
const symbol = computed(
  () => CURRENCIES[settings.value.currency]?.symbol ?? "",
);

// a number box: empty is null
const number_or_null = (event: Event) => {
  const value = (event.target as HTMLInputElement).value.trim();
  return value === "" || !(Number(value) >= 0) ? null : Number(value);
};
const set_currency = (event: Event) => {
  settings.value.currency = (event.target as HTMLSelectElement).value;
  settings.value.price = null;
};
const set_bundle = (event: Event) => {
  settings.value.bundle = Number((event.target as HTMLSelectElement).value);
  settings.value.price = null;
};

// every offer that gives a honing material; the Royal Crystal ones only when paying with cash
const offers = computed(() => {
  if (!data.value) return [];
  const [shop, mari] = data.value;
  const deals = mari_deals(mari).map((deal) => ({
    key: `mari/${deal.name}/${deal.crystals}`,
    title: deal.name,
    offer: mari_offer(deal),
    deal: deal as MariDeal | null,
  }));
  const products = shop.offers
    .filter((offer) => offer.source === "shop")
    .map((offer) => ({
      key: `shop/${offer.name}/${offer.price}`,
      title: offer.name,
      offer,
      deal: null,
    }));
  return [...deals, ...products]
    .map((x) => ({
      ...x,
      resolved: resolve(x.offer.contents, (name) =>
        equivalent(name, equivalents.value),
      ),
    }))
    .filter(
      (x) =>
        honing(x.resolved) &&
        (settings.value.cash || x.offer.currency === "blue"),
    );
});

// the picks of each selection chest, by offer; the one worth most at market prices until changed
const picked = reactive(new Map<string, number[]>());
const picks_of = (
  key: string,
  resolved: (typeof offers.value)[number]["resolved"],
) =>
  picked.get(key) ??
  resolved.selections.map((selection) =>
    best_pick(selection, store.active_effective_prices),
  );
const pick = (key: string, picks: number[], index: number, event: Event) => {
  const next = [...picks];
  next[index] = Number((event.target as HTMLSelectElement).value);
  picked.set(key, next);
};

const rows = computed(() =>
  offers.value.map((x) => {
    const picks = picks_of(x.key, x.resolved);
    const bag = bag_with(x.resolved, picks);
    const choice = as_shop_choice(x.key, x.title, bag);
    return {
      ...x,
      picks,
      bag,
      choice,
      // items counted as gold
      counted: gold_with(x.resolved, picks),
      gold: gold_of(x.offer, gold_per_100.value, royal_per_100.value),
      royal: royal_of(x.offer, royal_per_100.value),
      job: option_job(profile.value, props.base, choice, 0),
    };
  }),
);

// the materials' worth less the price, plus the items counted as gold
const worth = (row: (typeof rows.value)[number]) =>
  row.job.metric === undefined || props.base.metric === undefined
    ? undefined
    : row.job.metric - props.base.metric - row.gold + row.counted;
// last worth seen per offer, so a pending row (a pick changed) keeps its place
const last_worth = new Map<string, number>();
const sorted = computed(() =>
  rows.value
    .map((row) => {
      const w = worth(row);
      if (w !== undefined) last_worth.set(row.key, w);
      return { ...row, worth: w, rank: w ?? last_worth.get(row.key) };
    })
    .sort((a, b) => (b.rank ?? -Infinity) - (a.rank ?? -Infinity)),
);

// the run without first, then every offer
watch(
  () => [props.base, rows.value],
  () => {
    if (props.no_upgrades || !rows.value.length) return queue_jobs([]);
    if (props.base.metric === undefined) return queue_jobs([props.base]);
    queue_jobs(
      rows.value
        .map((row) => row.job)
        .filter((job) => job.metric === undefined),
    );
  },
  { immediate: true },
);

const whole = (n: number) => Math.round(n).toLocaleString("en-US");
const cash_text = (royal: number) =>
  cash_price.value === null
    ? ""
    : `${symbol.value}${((royal * cash_price.value) / settings.value.bundle).toFixed(2)}`;
const time_until = (at: number) => {
  const minutes = Math.max(0, Math.floor((at - now.value) / 60_000));
  const hours = Math.floor(minutes / 60);
  return hours < 24
    ? `${hours}h ${minutes % 60}m`
    : `${Math.floor(hours / 24)}d ${hours % 24}h`;
};
const next_sale_tip = (at: number) =>
  `${new Date(at).toLocaleString([], { weekday: "short", day: "numeric", month: "short", hour: "numeric", minute: "2-digit" })}. Expected: her stock has repeated every 14 days`;
</script>

<template>
  <div class="card-shell w-fit max-w-[min(100%,1032px)] text-sm">
    <div class="card-header gap-4">
      <span class="card-title">Shop</span>
      <span v-if="jobs_left" class="text-(--text-muted)">
        Optimizing {{ jobs_left }} run{{ jobs_left > 1 ? "s" : "" }}
      </span>
    </div>
    <div class="card-body flex flex-col gap-3">
      <span
        v-if="!SHOP_REGIONS.includes(region)"
        class="text-(--text-main)"
        role="alert"
      >
        F4 shop data not available for region
        {{ REGION_SLUGS[region] }}
      </span>
      <template v-else>
        <!-- w-0 min-w-full: the table sets the card's width, not this text -->

        <span
          v-if="no_upgrades"
          class="self-center text-center text-(--warning)"
          role="alert"
        >
          No upgrades are selected for this character, so nothing here is worth
          anything.
        </span>
        <div
          class="grid w-fit grid-cols-[auto_auto] items-center gap-x-3 gap-y-1"
        >
          <span class="text-(--text-muted)">Pay with</span>
          <div class="flex gap-1" role="group" aria-label="Pay with">
            <button
              v-for="(name, cash) in ['Gold', 'Cash']"
              :key="name"
              class="generic-button"
              :class="{ 'bg-(--gold-muted)!': settings.cash === !!cash }"
              :aria-pressed="settings.cash === !!cash"
              v-tip="
                cash
                  ? 'Royal Crystals, bought with real money; shows the Royal Crystal packages'
                  : 'Crystals bought with gold at the currency exchange'
              "
              @click="settings.cash = !!cash"
            >
              {{ name }}
            </button>
          </div>
          <span class="text-(--text-muted)">Gold per 100 Crystals</span>
          <input
            type="number"
            class="generic-input h-7! w-28 pl-1"
            aria-label="Gold per 100 Crystals"
            :value="settings.gold_per_100 ?? ''"
            :placeholder="live_rate === null ? '' : String(live_rate)"
            v-tip="'Empty: what the exchange buys 100 Crystals for now'"
            @change="settings.gold_per_100 = number_or_null($event)"
          />
          <template v-if="settings.cash">
            <span class="text-(--text-muted)">Royal Crystals</span>
            <div class="flex flex-wrap items-center gap-2">
              <select
                class="selector"
                aria-label="Currency"
                :value="settings.currency"
                @change="set_currency"
              >
                <option v-for="(_, name) in CURRENCIES" :key="name">
                  {{ name }}
                </option>
              </select>
              <select
                class="selector"
                aria-label="Bundle"
                :value="settings.bundle"
                @change="set_bundle"
              >
                <option v-for="size in BUNDLES" :key="size" :value="size">
                  {{ size.toLocaleString("en-US") }} Royal Crystals
                </option>
              </select>
              <span class="text-(--text-muted)">cost</span>
              <input
                type="number"
                class="generic-input h-7! w-24 pl-1"
                aria-label="Bundle price"
                :value="cash_price ?? ''"
                @change="settings.price = number_or_null($event)"
              />
            </div>
          </template>
        </div>
        <EquivalentToggles
          :keys="['gems', 'battle_items', 'hell_keys', 'brews']"
        />
        <span v-if="failed" class="text-(--warning)" role="alert">
          Could not load the shop. Reload the page to try again.
        </span>
        <span v-else-if="!data" class="flex items-center gap-2">
          <Spinner class="inline-block h-4 w-4" /> Loading the shop...
        </span>
        <!-- scrolls on its own on a narrow screen, so the page does not -->
        <div v-else class="overflow-x-auto">
          <div
            class="grid w-max min-w-full grid-cols-[minmax(10rem,16rem)_minmax(12rem,26rem)_auto_auto] items-center gap-x-4"
            role="table"
            aria-label="Shop offers"
          >
            <span class="text-(--text-muted)">Offer</span>
            <span class="text-(--text-muted)">Gives</span>
            <span class="text-right text-(--text-muted)">Price</span>
            <span class="text-(--text-muted)">Worth after price</span>
            <div class="col-span-full mb-1 border-b border-(--border-muted)" />
            <div
              v-for="row in sorted"
              :key="row.key"
              class="col-span-full grid grid-cols-subgrid items-center rounded py-1"
              :class="{
                'bg-(--bg-bright)':
                  row.deal && on_sale_until(row.deal, now) !== undefined,
              }"
              role="row"
            >
              <span class="flex items-center gap-2 pl-1">
                <img
                  v-if="row.resolved.art"
                  :src="`/Icons/Shop/${row.resolved.art.split('@')[0]}.webp`"
                  :style="rarity_bg(row.resolved.art.split('@')[1])"
                  class="piece-icon generic-icon h-8 w-8 shrink-0"
                  alt=""
                />
                <img
                  v-else-if="row.resolved.label_art"
                  :src="get_icon_path(row.resolved.label_art)"
                  :style="get_icon_bg(row.resolved.label_art)"
                  class="piece-icon generic-icon h-8 w-8 shrink-0"
                  alt=""
                />
                <span v-else class="h-8 w-8 shrink-0" />
                <span class="flex flex-col">
                  <span class="text-(--text-main)" aria-label="Offer">{{
                    row.title
                  }}</span>
                  <span
                    v-if="
                      row.deal && on_sale_until(row.deal, now) !== undefined
                    "
                    class="text-(--gold)"
                  >
                    Mari, on sale:
                    {{ time_until(on_sale_until(row.deal, now)) }}
                    left
                  </span>
                  <span
                    v-else-if="
                      row.deal && next_sale(row.deal, now) !== undefined
                    "
                    class="text-(--text-very-muted)"
                    v-tip="next_sale_tip(next_sale(row.deal, now))"
                  >
                    Mari, back in {{ time_until(next_sale(row.deal, now)) }}
                  </span>
                  <span v-else-if="row.deal" class="text-(--text-very-muted)">
                    Mari, not on sale now
                  </span>
                </span>
              </span>
              <span class="flex flex-wrap items-center gap-x-3 gap-y-1">
                <span
                  v-for="(amount, label) in row.bag"
                  :key="label"
                  class="flex items-center gap-1"
                >
                  <img
                    :src="get_icon_path(label as string)"
                    :style="get_icon_bg(label as string)"
                    class="piece-icon generic-icon h-5 w-5"
                    :alt="label as string"
                    v-tip="label as string"
                  />
                  {{ whole(amount) }}
                </span>
                <select
                  v-for="(selection, index) in row.resolved.selections"
                  :key="selection.name"
                  class="selector"
                  :aria-label="`${row.title} ${selection.name}`"
                  :value="row.picks[index]"
                  v-tip="`${selection.name} x${selection.count}: which to take`"
                  @change="pick(row.key, row.picks, index, $event)"
                >
                  <option
                    v-for="(choice, at) in selection.picks"
                    :key="at"
                    :value="at"
                  >
                    {{ selection.count }} × {{ choice.name }}
                  </option>
                </select>
                <span
                  v-for="(other, at) in row.resolved.others"
                  :key="`other${at}`"
                  class="flex items-center gap-1 text-(--text-muted)"
                >
                  <img
                    v-if="other.art"
                    :src="`/Icons/Shop/${other.art[0]}.webp`"
                    :style="rarity_bg(other.art[1])"
                    class="piece-icon h-5 w-5"
                    alt=""
                  />
                  {{ other.name }} x{{ other.count }}
                  <span v-if="other.note" class="text-(--text-very-muted)"
                    >({{ other.note }})</span
                  >
                </span>
              </span>
              <span class="flex flex-col text-right tabular-nums">
                <span class="text-(--text-main)">
                  {{ whole(row.offer.price) }}
                  {{
                    row.offer.currency === "royal"
                      ? "Royal Crystals"
                      : "Crystals"
                  }}
                </span>
                <span
                  v-if="settings.cash && cash_text(row.royal)"
                  class="text-(--text-main)"
                >
                  {{ cash_text(row.royal) }}
                </span>
                <span class="text-(--text-muted)"
                  >≈ {{ whole(row.gold) }} gold</span
                >
              </span>
              <div class="flex items-center justify-between gap-3 pr-1">
                <span
                  class="tabular-nums"
                  :aria-label="`${row.title} worth`"
                  :style="{ color: worth_color(no_upgrades, row.worth) }"
                >
                  <Spinner
                    v-if="!no_upgrades && row.worth === undefined"
                    class="inline-block h-4 w-4 align-middle"
                  />
                  <span
                    v-if="!no_upgrades && row.worth === undefined"
                    class="text-(--text-muted)"
                  >
                    {{ Math.round(percent_done(row.job.hash)) }}%
                  </span>
                  {{ worth_text(no_upgrades, row.worth) }}
                </span>
                <button
                  class="generic-button w-28"
                  v-tip="
                    'Add what it gives (its price is not taken from the budgets)'
                  "
                  @click="emit('take', row.key, row.choice, row.bag)"
                >
                  {{ taken === row.key ? "Added ✓" : "Add to budget" }}
                </button>
              </div>
            </div>
          </div>
        </div>
      </template>
    </div>
  </div>
</template>
