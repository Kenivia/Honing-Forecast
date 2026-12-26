<script setup lang="ts">
// Roster setup's Cloud Sync tab: syncing, and the saves conflicts overwrote (Utils/CloudSync.ts).
import { onMounted, ref } from "vue";
import { formatTimeAgo, useNow } from "@vueuse/core";
import { vTip } from "@/Utils/Tip";
import Popup from "./Common/Popup.vue";
import IconButton from "./Common/IconButton.vue";
import Spinner from "./Common/Spinner.vue";
import { sign_in, signed_in } from "@/Utils/BibleAuth";
import { download_json } from "@/Utils/Helpers";
import {
  Overwritten,
  SIGN_IN_AGAIN,
  cloud,
  cloud_allowed,
  cloud_state,
  cloud_sync,
  delete_all,
  delete_overwritten,
  download_overwritten,
  open_tab,
  restore,
  set_account,
  set_enabled,
} from "@/Utils/CloudSync";

const now = useNow({ interval: 30_000 });
const ago = (t: number) => formatTimeAgo(new Date(t), {}, now.value);
const count = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;
const device = (id: string, n: number | null) =>
  `Device ${n ?? "?"}${id === cloud_state.device ? " (this device)" : ""}`;
const LOAD_TIP =
  "Replaces this device's save, which will be kept in this list.";

onMounted(() => {
  if (cloud_allowed && signed_in.value) open_tab();
});

async function download(o: Overwritten) {
  const day = new Date(o.at).toISOString().slice(0, 10);
  download_json(
    `honing-forecast-device-${o.from_n ?? "unknown"}-overwritten-${day}.json`,
    await download_overwritten(o),
  );
}

const to_load = ref<Overwritten | null>(null);
const to_delete = ref<Overwritten | "all" | null>(null);
// shown until syncing is turned back on
const deleted_all = ref(false);
async function confirm_delete() {
  const target = to_delete.value;
  to_delete.value = null;
  if (target !== "all") return delete_overwritten(target);
  await delete_all();
  deleted_all.value = !cloud.error;
}
async function change_account(event: Event) {
  const box = event.target as HTMLInputElement;
  deleted_all.value = false;
  await set_account(box.checked);
  // unchanged when it failed
  box.checked = cloud.on;
}
function confirm_load() {
  const target = to_load.value;
  to_load.value = null;
  restore(target);
}
</script>

<template>
  <div class="flex w-[700px] max-w-full flex-col gap-3 self-center">
    <span v-if="!cloud_allowed"
      >Cloud saves only work on
      <a class="underline" href="https://honing-forecast.com/roster-setup/saves"
        >honing-forecast.com</a
      >.</span
    >
    <span v-else-if="!signed_in">
      <button class="cursor-pointer text-(--uwuowo) underline" @click="sign_in">
        Sign in with lostark.bible
      </button>
      to sync your save across devices.
    </span>
    <template v-else>
      <div class="flex flex-row flex-wrap items-center gap-4">
        <div class="flex flex-col">
          <label
            class="flex items-center gap-1"
            v-tip="'Turns syncing on or off for all your devices'"
          >
            <input
              type="checkbox"
              :checked="cloud.on"
              :disabled="cloud.saves === null"
              @change="change_account"
            />
            Sync this account
          </label>
          <label
            class="flex items-center gap-1"
            :class="{ 'opacity-50': !cloud.on }"
          >
            <input
              type="checkbox"
              :checked="cloud_state.enabled"
              :disabled="!cloud.on"
              @change="set_enabled(($event.target as HTMLInputElement).checked)"
            />
            Sync this device
          </label>
        </div>
        <IconButton
          icon="rotate-right-solid-full.svg"
          aria-label="Sync now"
          v-tip="'Sync now'"
          :disabled="cloud.busy || !cloud_state.enabled || !cloud.on"
          @click="cloud_sync()"
        >
          <Spinner v-if="cloud.busy" class="m-px h-full w-full" />
        </IconButton>
        <button
          v-if="cloud.error === SIGN_IN_AGAIN"
          class="cursor-pointer text-sm text-(--uwuowo) underline"
          @click="sign_in"
        >
          {{ SIGN_IN_AGAIN }}
        </button>
        <span v-else-if="cloud.error" class="text-sm text-(--warning)">{{
          cloud.error
        }}</span>
        <span v-else-if="deleted_all" class="annotation"
          >All cloud saves deleted. Tick Sync this account to start again.</span
        >
        <span v-else-if="cloud.on && cloud.synced_at" class="annotation"
          >Last synced {{ ago(cloud.synced_at) }}</span
        >
      </div>

      <div class="card-shell flex w-full! flex-col">
        <div class="card-header">Saves overwritten by conflict</div>
        <div
          v-if="!cloud.overwritten?.length"
          class="px-3 py-2 text-sm text-(--text-muted)"
        >
          {{
            cloud.overwritten === null
              ? "Loading..."
              : "No conflicts have occurred."
          }}
        </div>
        <!-- details then buttons, side by side from sm up -->
        <div
          v-for="o in cloud.overwritten"
          :key="o.id"
          class="flex flex-col gap-2 border-b border-(--border-very-muted) px-3 py-2 last:border-b-0 sm:flex-row sm:items-center"
          role="group"
          :aria-label="`Overwritten save from Device ${o.from_n ?? '?'}`"
        >
          <div class="flex min-w-0 flex-1 flex-col gap-0.5">
            <span
              ><span class="text-(--text-muted)">From </span
              ><span class="font-bold">{{
                device(o.from_device, o.from_n)
              }}</span
              ><span class="text-sm text-(--text-muted)">
                · {{ ago(o.at) }}</span
              ></span
            >
            <span class="text-sm text-(--text-muted)"
              >{{ count(o.summary.rosters, "roster") }},
              {{ count(o.summary.chars, "character") }}</span
            >
          </div>
          <div class="flex shrink-0 flex-row gap-2">
            <button
              class="generic-button"
              :disabled="cloud.busy"
              v-tip="LOAD_TIP"
              @click="to_load = o"
            >
              Load
            </button>
            <button class="generic-button" @click="download(o)">Export</button>
            <button
              class="generic-button"
              :disabled="cloud.busy"
              @click="to_delete = o"
            >
              Delete
            </button>
          </div>
        </div>
      </div>
      <button
        class="generic-button self-center bg-(--warning-dark)! text-(--text-bright)! hover:bg-(--warning)!"
        :disabled="cloud.busy"
        @click="to_delete = 'all'"
      >
        Delete all cloud saves
      </button>
    </template>

    <Popup
      :show_popup="to_load !== null"
      label="Confirm load"
      @close_popup="to_load = null"
    >
      <span class="pb-4" v-if="to_load"
        >Load the overwritten save from
        <span class="font-bold">{{
          device(to_load.from_device, to_load.from_n)
        }}</span>?<br />This device's current save will be kept.</span
      >
      <div class="flex flex-row gap-2">
        <button class="generic-button flex-1" @click="confirm_load">
          Load
        </button>
        <button class="generic-button flex-1" @click="to_load = null">
          Cancel
        </button>
      </div>
    </Popup>
    <Popup
      :show_popup="to_delete !== null"
      label="Confirm delete"
      @close_popup="to_delete = null"
    >
      <span class="pb-4">
        <template v-if="to_delete === 'all'"
          >Delete all cloud saves and stop syncing this account?<br />Local
          saves will stay.</template
        >
        <template v-else-if="to_delete"
          >Delete the overwritten save from
          <span class="font-bold">{{
            device(to_delete.from_device, to_delete.from_n)
          }}</span>?<br />This can't be undone.</template
        >
      </span>
      <div class="flex flex-row gap-2">
        <button
          class="generic-button btn-cancel flex-1"
          @click="confirm_delete"
        >
          Delete
        </button>
        <button class="generic-button flex-1" @click="to_delete = null">
          Cancel
        </button>
      </div>
    </Popup>
  </div>
</template>

<style scoped>
/* as RosterView's character delete */
.btn-cancel {
  background: var(--warning-dark);
  color: var(--text-bright);
}
</style>
