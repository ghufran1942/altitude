# Visual check

Screenshots of the built app in fixed views, taken in Docker with Playwright, and a pixel comparison.
The data, the clock (18 March 2026, 10:00 UTC) and `Math.random` are fixed, so two runs of the same code give the same pixels.

1. Take a baseline before a change: `npm run test:visual -- /path/to/baseline`
2. Make the change.
3. Compare: `npm run test:visual -- /path/to/now /path/to/baseline`

The run prints `same` or `DIFF` for each view. Images of the differences go to `<now>/diff/`.
Add a view in `shoot.mjs` (`scenarios`). Needs Docker; the first run downloads the Playwright image (about 3.5 GB).
