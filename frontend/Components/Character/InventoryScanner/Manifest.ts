import { computed, ref } from "vue";
import {
  ALL_MATERIAL_LABELS,
  NUM_BANDS,
  SPECIAL_LEAP_LABELS,
} from "@/Utils/Constants";
import { column_labels, set_cell } from "@/Utils/InputColumn";
import { is_coins } from "@/Utils/Chest";
import {
  all_irrelevant,
  BAND_OF,
  CHEST_ICONS,
  content_of,
  item_name,
  settle,
} from "@/Utils/ChestContents";
import {
  add_material,
  empty_content,
  other_pages,
  own_pages,
  page_key,
  ROSTER_WINDOWS,
  save_currencies,
  save_pages,
  SavedSlot,
  ScanPage,
  sum_pages,
  take_snapshot,
} from "@/Utils/Scans";
import { useRosterStore } from "@/Stores/RosterConfig";
import { merge_lower_tier } from "@/WasmInterface/PayloadBuilder";
import { Currency, SlotAddress } from "./LoadStorage";
import {
  chests_for,
  edits,
  has_progress,
  seen_pages,
  set_edit,
  shown_currency,
  slot_place,
  slots,
  WINDOW_NAMES,
} from "./ScanStore";

// The manifest: what the scan amounts to, as materials per ownership band plus the chests still
// to be opened, merged with the pages saved slot by slot by earlier exports. It sits between the
// scanner and the rest of the site.

export const BAND_NAMES = ["Char bound", "Roster bound", "Tradable"];
// as the game's bar at the top of the screen has them
export const CURRENCY_ORDER: Currency[] = ["Silver", "Gold", "Shards"];
export const CURRENCY_LABELS = {
  Silver: "Silver",
  Gold: "Gold",
  Shards: "Shards",
};

// a slot the manifest is short of, and why; a currency has no address
export interface MissingSlot {
  place: string;
  item: string;
  why: string;
  address: SlotAddress | null;
}

// where a page is, in words
export const page_place = (window: string, page: number) =>
  `${WINDOW_NAMES[window]} page ${page + 1}`;

const digits = (text: string | null) =>
  text ? Number(text.replace(/\D/g, "")) : null;

// the chest read off a tooltip for a slot, else none
function chest_read(address: SlotAddress, item: string, amount: number) {
  const read = chests_for(address, item);
  return read.find((chest) => digits(chest.amount) === amount) ?? read[0];
}

// Straight off the slot grid, per page, as an export saves it. Slots that are good or were set by
// hand are kept, and irrelevant ones so that a later scan knows them; the rest are `missing`. A
// page is `seen` once it was open in game or anything on it counts. The currencies are apart.
export const live = computed(() => {
  const pages: Record<string, SavedSlot[]> = {};
  const missing: MissingSlot[] = [];
  const seen = new Set(Object.keys(seen_pages.value));
  // slots in order thanks to the last export
  let assumed = 0;

  const keys = new Set([...slots.value.keys(), ...Object.keys(edits.value)]);
  for (const key of keys) {
    const edit = edits.value[key];
    const slot = slots.value.get(key);
    if (!edit && !slot.icon_name_score) continue;
    const address = edit?.address ?? slot.address;
    const page = page_key(address.inventory_type, address.page_num);
    const keep = (saved: Omit<SavedSlot, "pos" | "icon">) =>
      (pages[page] ??= []).push({
        pos: [address.pos_in_inv[0], address.pos_in_inv[1]],
        icon: edit ? (edit.icon ?? null) : slot.icon_name_score[0],
        ...saved,
      });
    const nothing = { label: null, tradability: null, amount: 0 };
    if (!edit && slot.assumed) assumed++;
    const item = edit ? edit.item : slot.item;
    if (!edit && slot.status === "Irrelevant") {
      const read = item ? chest_read(address, item, slot.value) : undefined;
      keep({ item, ...nothing, variants: read?.variants ?? slot.variants });
      continue;
    }
    if (!item) {
      if (edit) keep({ item, ...nothing, variants: [] });
      continue;
    }
    seen.add(page);
    // a slot set by hand is as good as a read one: no amount is a single item
    const amount = edit
      ? (edit.amount ?? 1)
      : slot.status === "Good"
        ? slot.value
        : null;
    const miss = () =>
      missing.push({
        place: slot_place(address),
        item: item_name(item),
        why: slot.reason || "Its number is still being recognized by OCR.",
        address,
      });
    const tradability = edit ? edit.tradability : slot.tradability;
    if (amount == null || BAND_OF[tradability ?? ""] === undefined) {
      // an edit never holds the manifest back; without a band it is only left out
      if (!edit) miss();
      continue;
    }
    const label = edit ? null : slot.label;
    if (!CHEST_ICONS[item]) {
      keep({ item, label, tradability, amount, variants: [] });
      continue;
    }
    // the chest read off a tooltip, else whatever its icon can only be
    const read = chest_read(address, item, amount);
    const variants = read?.variants ?? edit?.variants ?? slot?.variants ?? [];
    if (!edit && !read && !all_irrelevant(variants) && !settle(variants)) {
      miss();
      continue;
    }
    keep({ item, label, tradability, amount, variants });
  }

  // currencies sit in no slot, come with their bands, and are always read again
  const currencies = empty_content();
  const values: Record<string, number[]> = {};
  for (const name of CURRENCY_ORDER) {
    const currency = shown_currency(name);
    if (!currency) continue;
    const label = CURRENCY_LABELS[currency.currency];
    if (currency.status !== "Good" || !currency.bands) {
      missing.push({
        place: "Currencies",
        item: label,
        why: currency.reason,
        address: null,
      });
      continue;
    }
    values[name] = [...currency.bands];
    currency.bands.forEach((amount, band) =>
      add_material(currencies, label, band, amount),
    );
  }
  return { pages, seen: [...seen], missing, currencies, values, assumed };
});

const split_key = (key: string) => {
  const at = key.lastIndexOf(" ");
  return { window: key.slice(0, at), page: Number(key.slice(at + 1)) };
};

// What an export writes: the pages seen now, this character's and roster's saved pages that were
// not (taken as unchanged), the currencies, and what the roster's other characters hold that is
// not bound to them. Nothing is converted; chests are passed on whole, with both tiers in them.
export const manifest = computed(() => {
  const { roster_config, active_profile } = useRosterStore();
  const { roster_id, id } = active_profile;
  const { pages, seen, missing, currencies, assumed } = live.value;
  const read = seen.map((key) => {
    const slots = pages[key] ?? [];
    return { ...split_key(key), slots, content: content_of(slots) };
  });
  const saved = own_pages(roster_config, roster_id, id)
    .filter((page) => !seen.includes(page_key(page.window, page.page)))
    .map(({ window, page, at, by, slots }) => ({
      window,
      page,
      at,
      by,
      content: content_of(slots),
    }));
  const others = other_pages(roster_config, roster_id, id).map((page) =>
    content_of(page.slots),
  );
  const own = sum_pages([
    ...read.map((page) => page.content),
    ...saved.map((page) => page.content),
    currencies,
  ]);
  // what is bound to another character is its own
  const shared = others.map((content) => ({
    ...empty_content(),
    materials: Object.fromEntries(
      Object.entries(content.materials).map(([label, bands]) => [
        label,
        bands.map((amount, band) => (band ? amount : 0)),
      ]),
    ),
    chests: content.chests.filter((chest) => chest.band),
  }));
  const all = sum_pages([own, ...shared]);

  const bands = [...Array(NUM_BANDS).keys()];
  const materials: Record<string, number[]> = {};
  for (const label of ALL_MATERIAL_LABELS) {
    materials[label] = bands.map((band) => all.materials[label]?.[band] ?? 0);
  }
  // what the calculator adds from T4 for a Serca character, shown beside the amount
  const per_band = bands.map((band) =>
    Object.fromEntries(
      ALL_MATERIAL_LABELS.map((label) => [label, materials[label][band]]),
    ),
  );
  const merged = merge_lower_tier(
    active_profile.tier,
    per_band[0],
    per_band[1],
    per_band[2],
    active_profile.bound_budgets.enabled,
  );
  const incoming: Record<string, number[]> = {};
  for (const label of ALL_MATERIAL_LABELS) {
    incoming[label] = [merged.bound, merged.roster, merged.tradable].map(
      (owned, band) => owned[label] - per_band[band][label],
    );
  }
  return {
    materials,
    incoming,
    chests: all.chests,
    random: own.random,
    unknown: own.unknown,
    missing,
    read,
    saved,
    assumed,
  };
});

// What the last export saved of this character's and its roster's slots, for the scanner to take
// on trust. Plain objects: they are posted to the worker.
export function scan_priors() {
  const { roster_config, active_profile } = useRosterStore();
  const { roster_id, id } = active_profile;
  return own_pages(roster_config, roster_id, id).flatMap((page) =>
    page.slots
      .filter((slot) => slot.icon)
      .map((slot) => ({
        address: {
          inventory_type: page.window,
          page_num: page.page,
          pos_in_inv: [slot.pos[0], slot.pos[1]],
        },
        icon: slot.icon,
        item: slot.item,
        label: slot.label,
        tradability: slot.tradability,
        variants: [...slot.variants],
      })),
  );
}

const copy = <T>(value: T): T => JSON.parse(JSON.stringify(value));

// Overwrites the budgets and chests of this character and its roster with the manifest, and
// saves the pages seen now slot by slot. Slots still unresolved are set irrelevant, but not
// saved. The roster's budgets are snapshotted before and after.
export function export_manifest() {
  const { materials, chests, read } = manifest.value;
  const { values } = live.value;
  for (const slot of live.value.missing) {
    if (slot.address)
      set_edit({
        address: slot.address,
        item: null,
        amount: null,
        tradability: null,
      });
  }
  const store = useRosterStore();
  const config = store.roster_config;
  const profile = store.active_profile;
  take_snapshot(config, profile.roster_id, "Before export", profile.id);

  [
    profile.bound_budgets,
    store.active_roster_mats_owned,
    store.active_tradable_mats_owned,
  ].forEach((column, band) => {
    for (const label of column_labels(column)) {
      if (materials[label])
        set_cell(column, label, String(materials[label][band]));
    }
  });
  // free taps are one number, whatever the band
  for (const label of SPECIAL_LEAP_LABELS) {
    const total = materials[label].reduce((sum, amount) => sum + amount, 0);
    set_cell(profile.special_budget, label, String(total));
  }
  // what any character of the roster can open belongs to the roster; coins typed in stay
  profile.chests = [
    ...profile.chests.filter(is_coins),
    ...copy(chests.filter((chest) => !chest.band)),
  ];
  config.roster_chests[profile.roster_id] = [
    ...(config.roster_chests[profile.roster_id] ?? []).filter(is_coins),
    ...copy(chests.filter((chest) => chest.band)),
  ];

  const at = Date.now();
  save_pages(
    config,
    read.map(({ window, page, slots }): ScanPage => ({
      roster_id: profile.roster_id,
      char_id: ROSTER_WINDOWS.includes(window) ? null : profile.id,
      window,
      page,
      at,
      by: profile.id,
      slots: copy(slots),
    })),
  );
  save_currencies(config, {
    roster_id: profile.roster_id,
    char_id: profile.id,
    at,
    values: copy(values),
  });
  take_snapshot(config, profile.roster_id, "After export", profile.id);
  exported_read.value = JSON.stringify(manifest.value.read);
}

// the pages read as of the last export
const exported_read = ref<string | null>(null);
// whether the scan has anything an export would change
export const scan_unexported = computed(
  () =>
    has_progress.value &&
    JSON.stringify(manifest.value.read) !== exported_read.value,
);
