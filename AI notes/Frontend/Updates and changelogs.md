# Updates and changelogs

## Reloading into a new build

`vite.config.ts` stamps each build with `__BUILD_ID__` (the build time) and writes it to `dist/version.json`. In production builds `Utils/UpdateCheck.ts` fetches that file (`no-store`) every 30 minutes and on focus (at most every 5); when it differs, the page reloads into the new build when it next becomes visible, or turns the next in-app navigation into a full page load, never during an optimizer run or scanner capture. A failed lazy-chunk load (`vite:preloadError`) also reloads, at most once a minute. After such a reload `TopBanners.vue` shows "Updated to the latest version" (sessionStorage `hf_notice`) until dismissed.

## Changelogs

Markdown files in `public/change-logs`, one per version. Version names are discovered at build time; contents are fetched and rendered at runtime. `public/WIP.md` is rendered the same way as the unreleased entry and doubles as the author's roadmap. Visiting the change-log page sets the stored last-seen version to the latest, which drives a "new" marker in the footer, shown for any other version, patch bumps included (`version_equal` is plain equality). `load_change_log` (`Utils/Changelog.ts`) caches each rendered version for the session and returns null on a failed fetch, which the page shows as an error; `computedAsync` drops a fetch that lands after the version changed.
