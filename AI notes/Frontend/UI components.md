# UI components

Shared pieces in `frontend/Components/Common/`, and the layout rules that are easy to break.

## HoverTip and v-tip

Every hover tooltip on the site is one of these (except Chart.js's income graph). The site uses no browser `title`. Look: `.tooltip-card` in `shared.css`.

- **`v-tip="text"`** (`Utils/Tip.ts`, imported per component as `vTip`): plain text on any element, no wrapper, one shared card in `App.vue`. Side by argument (`v-tip:right`). Empty value shows nothing. `.truncated` shows only when cut off. Works on disabled buttons.
- **A `v-tip` element never contains another**: in tests the directive throws.
- **`HoverTip`**: wraps the trigger; for markup, links or buttons (`#tip` slot), an `anchor` point, or the `closed` event. In a `#tip` slot, a space next to an element must be `&nbsp;` inside it.
- **Rule: only a card with something to click is `sticky`.** Informational cards are not.
- Touch: a tap opens, a tap outside closes. One card is open at a time.
- The card's width is set to its widest line after each update (`Range.getClientRects`; stubbed in `tests/unit/setup.ts`). Block elements in the slot keep it at max width.
- The wrapper is an inline `span`: in a flex layout give it a class.
- Tests: the card renders on `<body>` (`[data-side]`) only while open; open with `mouseenter` on the wrapper `span` and fake timers past 50 ms.
- `QuestionMark`: `text` goes through `v-tip`, slot content makes a sticky `HoverTip`. `MaterialCell`'s `tip` (HTML) underlines a result and puts a card on it.

## MaterialGraph

The small distribution graphs (costs rows, free-tap, gold, Overview demo). All data-unit maths is in plain functions in `MaterialDist/GraphData.ts`, which are what the unit tests cover: jsdom has no canvas, so the chart is not created there.

- Steps: `stepped: "after"` for a histogram (bar over [previous x, x]), `"middle"` for a CDF with a repeated value.
- Baseline, annotations and hover are its own `overlay` plugin and `mousemove` (`events: []`), not Chart.js hover or the annotation plugin. The card is a `HoverTip` anchored on the dot.
- The grid point nearest the owned line is replaced by it (`snap_owned`), so slopes and the histogram's first bar take the gap from the span (`grid_gap`), not from points 0 and 1.

## Other pieces

- `Banner.vue`: every banner is in `TopBanners.vue`, rendered by `Sidebar.vue` in `.main-stage`. Keep them there: a banner's reactive source read in `Sidebar`'s own render re-renders the whole page. Centre with `mx-auto`, never `m-auto` (flex column).
- `Collapsible.vue`: ▸/▾ text toggle. In a `w-fit` card give it `w-0 min-w-full`.
- `IconButton.vue` / `.icon-button`: the one small square icon button. `icon_mask(path)` styles any icon drawn in the text colour. `CloseButton.vue` is the dismiss ✕. `download_json` (`Helpers.ts`) for downloads.
- `scroll-x` (`index.css`): scroll sideways, clip vertically. `shared.css` is not processed by Tailwind, so it writes such rules out.
- **Icon rarity backgrounds**: every material and chest icon sits on its game rarity art (`public/Icons/Backgrounds/`). A new material icon `<img>` needs `:style="get_icon_bg(label)"` and class `piece-icon`. Chest stack icons are `icon@rarity`.

## Header, sidebar and names

- **Names are at most 16 characters and capitalised**, so check new name displays with "Wwwwwwwwwwwwwwww".
- The header (`App.vue`) is sticky; its height is the CSS variable `--top-row-h`. While narrow, each sidebar's burger is teleported into `#header-burger` (tests mounting `Sidebar` alone stub `teleport`).
- The sidebar header is exactly `2.75rem`, matching the Characters tab row (`min-h-11`), so the borders line up: change both together. A long name ends in an ellipsis.
- Sidebar indents, from its left edge: header text and section titles 6 px, section rows 10 px further, tabs shaded from the edge with content at 10 px. Indent per component, not in `.control-panel-checkbox-row` (the calc page's character card uses it too).
- Tabs are 40 px. A tab icon, if added: `<img class="side-bar-icon">`, 38x38 so the 2 px selected border stays uncovered.
- Roster tabs and Characters tabs reorder by drag (`TAB_DRAG`, `Constants.ts`; 300 ms press on touch). The header cancels every other `dragstart`.

## Roster setup

`RosterView.vue`: roster cards holding a grid of character cards of one width.

- `COL_W` (362) = 200 left column + 8 gap + 140 (four icon buttons) + 14 padding and border. Change it together with the `@min-[348px]` breakpoint.
- The name input grows with its text past its column, above the faded class emblem; `min-w-full!` beats `.generic-input`'s unlayered `min-width: 0`.
- Synced and unsynced cards keep the same height (`min-h-17`).
- An unknown class is a button opening a picker; any fetch or sync overwrites the pick.
- Delete asks only when the character has edited materials or chests (`has_edited_mats`).
- Cards drag by their handle only (`vue-draggable-plus`, `reorder_roster`).

## Calculator

- The chest card and optimizer panel share a row while the chest card is thin. The optimizer panel is a fixed 665 px, just enough for the simple strategy grid.
- The instruction cards are 1032 px like the material dist card. Instruction rows are a `TransitionGroup` of subgrid boxes, so they slide when reordered.
- Juice and book columns have hover cards; `juice_info` maps arrive from Rust as `Map`. The upgrade name opens `UpgradeTip.vue` (chances, costs, events; the payload forces `express_event` off).
- Free-tap rows show the juice instructions behind a ">>>>>" block; "OK" hides it for good (`hide_free_tap_hint`).
- `PriceTip.vue` (question mark on the gold row) lists the prices used; in the preview also what each is made from, or on KR that they are actual prices.

## Info and Market pages

- Guide images come from `pnpm guide-shots` (`Browser harness/Overview.md`). Prose styles: `frontend/info.css`, scoped under `.info-html`.
- The Overview page has two demos. `Info/Demo/OptimizerDemo.vue` runs the real wasm on a made-up profile, with its own prices (`demo.ts`) and worker bundles; its `max_taps` is a copy of Rust's `probability_distribution` integers, keep them in step. `chartjs-chart-matrix` reverses the y axis by default. `LeftoverDemo.vue` is purely illustrative (no data, no wasm).
- `/market-mats` has `materials` and `gems` (dev only) child routes. Gems shows each level's price also as gold per Lv. N, since three fuse into the next.

## Don't try

- Don't go back to PrimeVue's `v-tooltip` (the package is gone): it cannot hold components or click handlers.
- Chart.js `stepped: "before"` puts a value over [x, next x]: the free-tap histogram came out one bar to the right. Use `"after"`.
- Don't drive the histogram hover through a hidden dataset of bar centres: `nearest` mode searches every dataset, so the line's points compete.
- Don't move `MaterialGraph`'s width read from `onMounted` into the `ResizeObserver` to avoid a forced layout: it adds a second render and native time rises.
