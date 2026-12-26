// Cloud saves for lostark.bible users on honing-forecast.com: each device uploads its whole save to its own slot
// (cloudflare/users.js) and loads another device's when that one is ahead. See AI notes "Services/Cloud saves".
import { computed, reactive, shallowRef, toRaw } from "vue";
import { bible_auth, sign_out, signed_in } from "./BibleAuth";
import { auto_refresh, sync_rosters } from "./BibleSync";
import { WORKER_URL } from "./Constants";
import { FETCHABLE_REGIONS } from "./MarketDataFetcher";
import {
  reload_for_newer_save,
  reload_with_notice,
  safe_to_reload,
} from "./UpdateCheck";
import { hash } from "@/WasmInterface/OptimizerJobs";
import {
  export_config,
  import_config,
  STORAGE_VERSION,
  write_state,
} from "@/Stores/ConfigStorage";
import {
  fresh_profile_id,
  RosterConfig,
  useRosterStore,
} from "@/Stores/RosterConfig";
import { to_saved } from "@/Stores/SavedConfig";

export interface Summary {
  rosters: number;
  chars: number;
}
export interface CloudSave {
  device: string;
  n: number;
  version: number;
  // uploads per device that went into this save
  counters: Record<string, number>;
  summary: Summary;
  saved_at: number;
}
// a save a conflict discarded (from's, for by's), or a restore replaced (by: whose overwritten save was restored)
export interface Overwritten {
  id: number;
  at: number;
  from_device: string;
  from_n: number | null;
  by_device: string;
  by_n: number | null;
  restore: boolean;
  version: number;
  summary: Summary;
}

// only the real site, and staging builds, whose Worker has its own database: pages.dev and dev builds (which use the
// production API) never sync, so an unreleased save format can't reach production; a dev build against a local Worker does, and one whose page sets
// hf_cloud_test (tests/e2e/cloud.spec.ts, which stubs the routes)
export const cloud_allowed =
  location.hostname === "honing-forecast.com" ||
  import.meta.env.MODE === "staging" ||
  (import.meta.env.DEV &&
    (/^http:\/\/(localhost|127\.0\.0\.1)[:/]/.test(WORKER_URL + "/") ||
      !!(window as any).hf_cloud_test));

// this browser's own, never in the save: its device id, whether it syncs, the counters of the save it holds and the
// fingerprint of the save last uploaded or loaded
const STATE_KEY = "hf_cloud";
interface CloudState {
  device: string;
  enabled: boolean;
  counters: Record<string, number>;
  synced: string;
}
export const cloud_state = reactive<CloudState>({
  device: crypto.randomUUID(),
  enabled: true,
  counters: {},
  synced: "",
  ...JSON.parse(localStorage.getItem(STATE_KEY) ?? "{}"),
});
// written at once: a load reloads the page straight after
const save_state = () =>
  localStorage.setItem(STATE_KEY, JSON.stringify(cloud_state));
save_state();

export const cloud = reactive({
  // the account's switch, kept by the Worker: off stops every device
  on: true,
  saves: null as CloudSave[] | null,
  overwritten: null as Overwritten[] | null,
  busy: false,
  error: "",
  synced_at: 0,
});
// another device's save, when both have changes the other lacks (CloudConflictPopup.vue)
export const cloud_conflict = shallowRef<CloudSave | null>(null);
export const syncing_on = computed(
  () => cloud_allowed && signed_in.value && cloud_state.enabled,
);

// a includes every upload b does
export const covers = (a: Record<string, number>, b: Record<string, number>) =>
  Object.entries(b).every(([d, n]) => (a[d] ?? 0) >= n);
export function merged(a: Record<string, number>, b: Record<string, number>) {
  const out = { ...a };
  for (const [d, n] of Object.entries(b)) out[d] = Math.max(out[d] ?? 0, n);
  return out;
}

export type Decision =
  { kind: "none" } | { kind: "load" | "conflict"; save: CloudSave };
// edited: changes since the last upload or load; fresh: an untouched save that never synced
export function decide(
  saves: CloudSave[],
  device: string,
  counters: Record<string, number>,
  edited: boolean,
  fresh: boolean,
): Decision {
  const ahead = saves
    .filter((s) => s.device !== device && !covers(counters, s.counters))
    .sort((a, b) => b.saved_at - a.saved_at);
  if (!ahead.length) return { kind: "none" };
  const save = ahead[0];
  if (fresh || (!edited && covers(save.counters, counters)))
    return { kind: "load", save };
  return { kind: "conflict", save };
}

// What counts as a change: not the market data a fetch refreshes, the open character, Choices tabs and market
// roster, the change log seen, or whether snapshots were shared, which every device changes by itself.
export function fingerprint(config: RosterConfig): string {
  const {
    active_profile_index: _,
    market_roster: ____,
    last_seen_version: __,
    latest_market_data: ___,
    mats_prices,
    selected_bundles,
    snapshots,
    ...rest
  } = to_saved(toRaw(config));
  rest.profiles = rest.profiles.map(({ choice_tab: _, ...p }: any) => p);
  const prices = { ...mats_prices };
  const bundles = { ...selected_bundles };
  // typed prices last, so they count (their stamps are in rest)
  for (const region of FETCHABLE_REGIONS) {
    const typed = Object.keys(config.manual_prices[region] ?? {});
    prices[region] = typed.length
      ? {
          values: Object.fromEntries(
            typed.map((k) => [k, prices[region]!.values[k]]),
          ),
        }
      : undefined;
    delete bundles[region];
  }
  const kept = snapshots.map(({ sent: _, ...s }: any) => s);
  return hash(JSON.stringify([rest, prices, bundles, kept]));
}

// a token the Worker refuses signs out, so the header offers the sign-in
async function api(path: string, init: RequestInit = {}) {
  const token = bible_auth.value?.token;
  const response = await fetch(`${WORKER_URL}/user${path}`, {
    ...init,
    headers: {
      ...init.headers,
      Authorization: `Bearer ${token}`,
    },
  });
  if (response.status === 401) {
    // unless a new sign-in landed meanwhile
    if (bible_auth.value?.token === token) sign_out();
    throw new Error("Sign in with lostark.bible again to keep syncing");
  }
  if (!response.ok)
    throw new Error((await response.text()) || `error ${response.status}`);
  return response;
}

const through = (body: BodyInit, stream: TransformStream) =>
  new Response(new Response(body).body.pipeThrough(stream));
const gzip = (text: string) =>
  through(text, new CompressionStream("gzip")).arrayBuffer();
const gunzip = (data: ArrayBuffer) =>
  through(data, new DecompressionStream("gzip")).text();

const summary = (): Summary => {
  const store = useRosterStore();
  return {
    rosters: store.roster_ids.length,
    chars: store.roster_config.profiles.length,
  };
};
const this_save = () => gzip(export_config(useRosterStore().roster_config));

async function upload(fp: string) {
  const counters = {
    ...cloud_state.counters,
    [cloud_state.device]: (cloud_state.counters[cloud_state.device] ?? 0) + 1,
  };
  const meta = { version: STORAGE_VERSION, counters, summary: summary() };
  await api(`/saves/${cloud_state.device}`, {
    method: "PUT",
    body: await this_save(),
    headers: { "X-Save-Meta": JSON.stringify(meta) },
  });
  cloud_state.counters = counters;
  cloud_state.synced = fp;
  save_state();
}

// keeps a save a conflict or restore discards: this device's (body sent), or with copy `from`'s cloud save
async function keep_overwritten(
  from: string,
  by: string,
  restore: boolean,
  copy: boolean,
) {
  const meta = {
    from,
    by,
    restore,
    copy,
    version: STORAGE_VERSION,
    summary: summary(),
  };
  await api("/overwritten", {
    method: "POST",
    body: copy ? undefined : await this_save(),
    headers: { "X-Save-Meta": JSON.stringify(meta) },
  });
}

const never = () => new Promise<never>(() => {});

const unzipped = async (path: string) =>
  gunzip(await (await api(path)).arrayBuffer());

// replaces this device's save with `text` and reloads; publish: upload it straight away, so the other devices see it
async function load(
  text: string,
  counters: Record<string, number>,
  notice: string,
  publish: boolean,
) {
  const store = useRosterStore();
  store.replace_config(import_config(text));
  cloud_state.counters = merged(cloud_state.counters, counters);
  save_state();
  write_state(store.$state);
  if (publish && syncing_on.value && cloud.on)
    await upload(fingerprint(store.roster_config));
  else {
    // one to publish counts as an edit until syncing is back on
    cloud_state.synced = publish ? "" : fingerprint(store.roster_config);
    save_state();
  }
  reload_with_notice(notice);
  return never();
}

// a save of a newer format: one reload a session, then an error
function check_version(version: number, n: number | null) {
  if (version <= STORAGE_VERSION) return;
  if (reload_for_newer_save()) return never();
  throw new Error(
    `Device ${n ?? "?"}'s save is from a newer version of the site, reload to load it`,
  );
}
const load_device = async (
  save: CloudSave,
  notice: string,
  publish: boolean,
) => {
  await check_version(save.version, save.n);
  return load(
    await unzipped(`/saves/${save.device}`),
    save.counters,
    notice,
    publish,
  );
};

// errors end up on the Cloud saves tab
async function guarded(work: () => Promise<void>) {
  cloud.busy = true;
  cloud.error = "";
  try {
    await work();
  } catch (e) {
    cloud.error = e instanceof Error ? e.message : String(e);
  } finally {
    cloud.busy = false;
  }
}

async function refresh_list() {
  const { on, saves } = await (await api("/saves")).json();
  cloud.on = on;
  cloud.saves = saves;
  if (!on) cloud_conflict.value = null;
}
async function refresh_overwritten() {
  cloud.overwritten = await (await api("/overwritten")).json();
}

async function run() {
  await refresh_list();
  if (!cloud.on) return;
  const store = useRosterStore();
  const config = store.roster_config;
  const fp = fingerprint(config);
  const fresh =
    !!fresh_profile_id(config) &&
    !config.snapshots.length &&
    !cloud_state.counters[cloud_state.device];
  const edited = fp !== cloud_state.synced && !fresh;
  const d = decide(
    cloud.saves,
    cloud_state.device,
    cloud_state.counters,
    edited,
    fresh,
  );
  if (d.kind !== "none") await check_version(d.save.version, d.save.n);
  // a reload would end an optimizer run or a scanner capture: tried again on the next check
  if (d.kind === "load" && safe_to_reload())
    return load_device(d.save, `Loaded Device ${d.save.n}'s save`, false);
  if (d.kind === "conflict") cloud_conflict.value = d.save;
  if (edited) {
    await upload(fp);
    await refresh_list();
  }
  cloud.synced_at = Date.now();
}

let running: Promise<void> | null = null;
let again = false;
// one at a time; a call during a run runs once more after it
export function cloud_sync(): Promise<void> {
  if (!syncing_on.value) return Promise.resolve();
  if (running) {
    again = true;
    return running;
  }
  running = guarded(run).finally(() => {
    running = null;
    if (again) {
      again = false;
      cloud_sync();
    }
  });
  return running;
}

// edits upload 10 s after the last one, at most a minute after the first
let timer: ReturnType<typeof setTimeout> | undefined;
let first_edit = 0;
export function cloud_edited() {
  if (!syncing_on.value || !cloud.on) return;
  const now = Date.now();
  if (timer === undefined) first_edit = now;
  clearTimeout(timer);
  timer = setTimeout(
    () => {
      timer = undefined;
      cloud_sync();
    },
    Math.max(0, Math.min(10_000, first_edit + 60_000 - now)),
  );
}

let checked_at = 0;
function on_visible() {
  if (
    document.visibilityState !== "visible" ||
    Date.now() - checked_at < 60_000
  )
    return;
  checked_at = Date.now();
  cloud_sync();
}

const ROSTER_SYNC_KEY = "hf_roster_sync";
// at launch and after signing in: the cloud first, so the roster sync and auto-refresh edit the save that is kept
// (a load reloads, and the roster sync waits in sessionStorage for the next page)
export async function after_launch(signing_in = false) {
  if (signing_in) sessionStorage.setItem(ROSTER_SYNC_KEY, "1");
  else document.addEventListener("visibilitychange", on_visible);
  checked_at = Date.now();
  await cloud_sync();
  if (sessionStorage.getItem(ROSTER_SYNC_KEY)) {
    sessionStorage.removeItem(ROSTER_SYNC_KEY);
    // refreshes every linked character it matches or adds
    await sync_rosters();
  } else auto_refresh();
}

export function set_enabled(on: boolean) {
  cloud_state.enabled = on;
  save_state();
  if (on) cloud_sync();
}

// for every device; the others see it on their next sync
export async function set_account(on: boolean) {
  await guarded(async () => {
    await api("/account", { method: "PUT", body: on ? "on" : "off" });
    await refresh_list();
  });
  if (on && !cloud.error) cloud_sync();
}

// the Cloud Sync tab; the saves for the account's switch, which a device that does not sync has not read
export const open_tab = () =>
  guarded(async () => {
    await refresh_list();
    await refresh_overwritten();
  });

export const download_overwritten = (o: Overwritten) =>
  unzipped(`/overwritten/${o.id}`);

export const delete_overwritten = (o: Overwritten) =>
  guarded(async () => {
    await api(`/overwritten/${o.id}`, { method: "DELETE" });
    await refresh_overwritten();
  });

// the Worker also turns the account off; turning it back on uploads this device's save at once
export const delete_all = () =>
  guarded(async () => {
    await api("/saves", { method: "DELETE" });
    cloud_state.synced = "";
    save_state();
    await refresh_list();
    await refresh_overwritten();
  });

// this device's save goes into the list first, so a restore can be undone too
export const restore = (o: Overwritten) =>
  guarded(async () => {
    await check_version(o.version, o.from_n);
    if (!safe_to_reload())
      throw new Error("Finish the optimizer run or scan first");
    const text = await unzipped(`/overwritten/${o.id}`);
    await keep_overwritten(cloud_state.device, o.from_device, true, false);
    await load(text, {}, `Restored Device ${o.from_n ?? "?"}'s save`, true);
  });

export const resolve_conflict = (load_theirs: boolean) =>
  guarded(async () => {
    const save = cloud_conflict.value;
    cloud_conflict.value = null;
    if (!save) return;
    const me = cloud_state.device;
    if (load_theirs) {
      if (!safe_to_reload())
        throw new Error(
          "Finish the optimizer run or scan first, then sync again",
        );
      await keep_overwritten(me, save.device, false, false);
      return load_device(save, `Loaded Device ${save.n}'s save`, true);
    }
    // the other device's save is discarded once it loads this one, which is ahead of both
    await keep_overwritten(save.device, me, false, true);
    cloud_state.counters = merged(cloud_state.counters, save.counters);
    await upload(fingerprint(useRosterStore().roster_config));
    await refresh_list();
  });

// signing out makes the Worker forget the token, which it otherwise trusts for a day (cloudflare/users.js)
export function cloud_sign_out() {
  const token = bible_auth.value?.token;
  if (cloud_allowed && token)
    fetch(`${WORKER_URL}/user/session`, {
      method: "DELETE",
      headers: { Authorization: `Bearer ${token}` },
    }).catch(() => {});
  sign_out();
}
