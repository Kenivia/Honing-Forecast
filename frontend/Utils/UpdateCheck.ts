// Reloads into a newer deploy: dist/version.json is compared with this page's build id (vite.config.ts) on
// focus and every 30 minutes, and a newer build is loaded at a safe moment. See AI notes "Frontend/Updates and changelogs".
import { shallowRef } from "vue";
import { jobs_left } from "@/WasmInterface/OptimizerJobs";
import { useRuntimeStore } from "@/Stores/RuntimeState";

const CHECK_MS = 30 * 60_000;
const FOCUS_MS = 5 * 60_000;
// sessionStorage: the banner to show after the reload, and the one reload a session may make for a newer save
const NOTICE_KEY = "hf_notice";
const SAVE_RELOAD_KEY = "hf_save_reload";
const CHUNK_RELOAD_KEY = "hf_chunk_reload";

// a line for TopBanners.vue after a reload, until dismissed
export const reload_notice = shallowRef(sessionStorage.getItem(NOTICE_KEY));
sessionStorage.removeItem(NOTICE_KEY);
export const dismiss_reload_notice = () => (reload_notice.value = null);

export function reload_with_notice(text: string) {
  sessionStorage.setItem(NOTICE_KEY, text);
  location.reload();
}

// an optimizer run or a scanner capture would be lost
export const safe_to_reload = () =>
  jobs_left.value === 0 && useRuntimeStore().frame_source.stream === null;

let newer = false;
let checked_at = 0;
async function check() {
  checked_at = Date.now();
  try {
    const r = await fetch("/version.json", { cache: "no-store" });
    newer = (await r.json()).build !== __BUILD_ID__;
  } catch {
    // offline, or a dev server without the file
  }
}

// a page that has been away gets the new build before it is used
async function on_visible() {
  if (document.visibilityState !== "visible") return;
  if (Date.now() - checked_at >= FOCUS_MS) await check();
  if (newer && safe_to_reload())
    reload_with_notice("Updated to the latest version");
}

// called once from main.ts, production builds only
export function start_update_check(router: {
  beforeEach: (guard: (to: { fullPath: string }) => boolean | void) => void;
}) {
  document.addEventListener("visibilitychange", on_visible);
  setInterval(check, CHECK_MS);
  check();
  // moving to another page loads the new build there, which looks like ordinary navigation
  router.beforeEach((to) => {
    if (!newer || !safe_to_reload()) return;
    sessionStorage.setItem(NOTICE_KEY, "Updated to the latest version");
    location.assign(to.fullPath);
    return false;
  });
  // a lazy chunk of the old build is gone after a deploy; not again within a minute, so a missing file can't loop
  window.addEventListener("vite:preloadError", (e) => {
    if (Date.now() - Number(sessionStorage.getItem(CHUNK_RELOAD_KEY)) < 60_000)
      return;
    sessionStorage.setItem(CHUNK_RELOAD_KEY, String(Date.now()));
    e.preventDefault();
    reload_with_notice("Updated to the latest version");
  });
}

// another device's save needs newer code: one reload a session, false when that was already tried
export function reload_for_newer_save(): boolean {
  if (sessionStorage.getItem(SAVE_RELOAD_KEY)) return false;
  sessionStorage.setItem(SAVE_RELOAD_KEY, "1");
  reload_with_notice("Updated to the latest version");
  return true;
}
