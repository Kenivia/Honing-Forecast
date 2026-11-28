# UI components: tried

- Don't go back to PrimeVue's `v-tooltip` (removed along with the `primevue` package). Its content is a string or raw HTML only, so it cannot hold Vue components or click handlers.
- Chart.js `stepped: "before"` puts a point's value over [x, next x], not [previous x, x]: the free-tap histogram came out one bar to the right. Use `"after"` (see `_steppedLineTo`).
- Don't drive `MaterialGraph`'s histogram hover through a hidden dataset of bar centres: Chart.js's `nearest` mode searches every visible dataset, so the line's own points compete. Its own `mousemove` to data x is simpler.
