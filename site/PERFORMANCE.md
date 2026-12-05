# Performance at scale

What the marketplace costs to build and to load, measured with 5,000 synthetic bots and with the
demo registry, and the budgets `npm test` holds it to. Re-measure after any change to a list
page, the search index or the verifier.

## How it is measured

```sh
npm run data:demo                                    # the five demo bots (needs scripts/demo-registry.sh)
node scripts/wasm-build.mjs                          # the /verify/ checker, into public/wasm/
node scripts/synthetic-catalog.mjs --bots 5000       # target/synthetic/data-5000/ (about 2 s)
node scripts/perf-build.mjs --label synthetic-5000 --data ../target/synthetic/data-5000
node scripts/perf-run.mjs --label synthetic-5000     # needs Chromium; set CHROMIUM=/path if not on PATH
node scripts/perf-build.mjs --label demo               # the same with the demo data
node scripts/wasm-smoke.mjs ../target/perf/demo/site/dist   # drives /verify/ in Chromium
```

- **Synthetic data** (`synthetic-catalog.mjs`): each bot is one of the five demo bots, with a new
  app id, name, summary, publisher (about five bots each), dates, digests and media. So every page
  renders real shapes: READMEs, previews, permission deltas, screenshots, and advisories (one bot
  in a hundred). Its `manifest.json` says "synthetic data … never deploy". It writes only under
  `target/`. Signed synthetic registries run through `zreg build` and `zreg aggregate` would need
  one signed package per release. The demo script takes about 30 s for five bots, so 5,000 would
  take hours. The site reads only the aggregate output, so it measures the same thing.
- **Isolated builds** (`perf-build.mjs`): the site is copied to `target/perf/<label>/site` and
  built there, then `npm test` and `npm run check` run on that copy. The working site's `dist/`,
  `public/media/` and `src/data/generated/` are never touched.
- **Browser** (`perf-run.mjs`): headless Chromium 158 over the DevTools protocol. Each run starts
  with a cold cache. The device is a phone: 375 × 812 at DPR 2, with 4× CPU slowdown. The network
  is Lighthouse's slow 4G: 562.5 ms request latency, 1,474.56 kbit/s down and 675 kbit/s up. The
  verifier's worker is throttled too. The site is served as GitHub Pages serves it: gzip, under
  `/zaun-registry/`. The median of three runs is reported.
  - TBT is the blocking time of long tasks from first contentful paint until 5 s of quiet.
  - "Search open" clicks the header search on the home page, types "poll", and waits for the
    first `role=option`.
  - "Verify check" picks a demo package on /verify/ and waits for the report. The time includes
    downloading the module for the first time.
  - A page that is not built is reported as "not built", never given a number.

## Home page under budget (5 December 2026, Brave 158 headless)

The same profile (slow 4G, 4× CPU, 375 px), 5,000 synthetic bots, median of 5, run twice and
interleaved with the build before the change on an otherwise idle machine. The browser was the
isolated QA one, attached with `CDP_HTTP=http://127.0.0.1:<port> node scripts/perf-run.mjs`.

| | Before | After |
|---|---|---|
| Home | 1,428 and 1,436 ms, 14 requests | 772 and 780 ms, 11 requests |
| Browse | 1,364 ms (both runs), TBT 99–111 ms | 1,388 ms (both runs), TBT 128–132 ms |

What changed:

- **The home page carries its stylesheets inline** (about 16 KB gzip), each allowed by its hash
  in `style-src`. They were a second round trip on slow 4G before anything could paint. Other
  pages still link them as cacheable files: inlined on every page of a large registry they would
  cost hundreds of megabytes. `check-dist.mjs` fails a build whose inline style is not hashed.
- **Home sections below the first screen use `content-visibility: auto`.** Containment would
  stop the rail's margin collapsing into the section's, so each deferred section gives that room
  back (`margin-block-start` minus three post widths) and the gap stays `--space-3xl`. That was
  the spacing decision left open below.
- **Browse's publisher `<select>` is a text field with suggestions** filled from the search
  index. At 5,000 bots the list was 62 KB of HTML; a typed handle or a unique name still filters.
  Browse's LCP did not move: its first paint waits on the stylesheets, as before.

Detail pages (about 1,490 ms) are still at the line, as below.

## Phase 5 review (4–5 December 2026, Chromium 157 headless)

The same profile, median of 5 runs, with the spread in brackets. Other builds kept the machine
busy (load average 3.5–5.3), so differences under about 30 ms are noise: the verify page,
which nothing here changed, moved by 20 ms between runs.

On every page the largest paint is the first paint: the lede or summary paragraph, drawn once
the render-blocking stylesheets arrive (two on browse and category pages, three on home, four
on detail pages; the last one ends at about 1,250–1,320 ms) and the page is laid out. Fonts
arrive later and do not count. So the time after the stylesheets is layout, and long pages pay
for content far below the first screen.

The fix: rows after the third in a bot list, and every detail section after the first, use
`content-visibility: auto` with a height estimate and a remembered size. Page heights after
scrolling, and screenshots, are unchanged (detail sections are grids, so no margins collapse
differently). Tabbing through all 50 rows of a category page and back reaches every row. The
estimates (10rem wide, 14rem below 50rem, 17.5rem below 30rem) are typical 5,000-bot rows;
jumping to the bottom and scrolling up still moves the scrollbar a little, with no layout shift.

| | Demo before | Demo after | 5,000 before | 5,000 after |
|---|---|---|---|---|
| Home | 1,448 (1,424–1,456) | 1,460 (1,428–1,536) | 1,492 (1,476–1,528) | 1,456 (1,448–1,484); 1,512 (1,484–1,560) on a busier run |
| Browse | 1,396 (1,384–1,440) | 1,428 (1,416–1,428) | 1,500 (1,492–1,516), TBT 202 | 1,380–1,396 in two runs, TBT 146–208 |
| Detail | 1,496 (1,492–1,516) | 1,488 (1,476–1,496) | 1,504 (1,492–1,524) | 1,452–1,492 in two runs |
| Largest category | 1,352 (1,332–1,360) | 1,380 (1,368–1,396) | 1,500 (1,496–1,572) | 1,380–1,392 in two runs |
| Verify | 1,380 (1,372–1,388) | 1,400 (1,396–1,784) | 1,380 | 1,380–1,408 |

The demo lists have five rows at most, so the rule changes little there. At 5,000 bots it
takes about 110 ms off browse and category pages.

Still at the line:

- **Home at 5,000 bots** (79 KB of HTML). Its sections were left alone: containment stops the
  margins inside `.disc-section` collapsing, which adds about 70 px between sections. Deferring
  them needs a spacing decision first.
- **Detail pages** stay near 1,490 ms with four stylesheets on the critical path.
- **Browse at 5,000 bots** is 222 KB of HTML, 62 KB of it the publisher `<select>` (1,000
  options). A text field with suggestions would cut it.

## After the Phase 3 review fixes (4 December 2026, Brave 157 headless)

The same profile (slow 4G, 4× CPU, 375 px). `perf-run.mjs` now loads one throwaway page first:
a fresh browser's first load was slower for reasons unrelated to the site, and sometimes
reported no LCP, which made the home page's median jump. Set `PERF_RUNS_LOG=1` to print every
run.

| | Demo (median of 7) | 5,000 bots (median of 3) |
|---|---|---|
| Home | LCP 1,412 ms · CLS 0.009 | LCP 1,452 ms · CLS 0.002 |
| Browse | LCP 1,376 ms · CLS 0.065 in `perf-run`, then 0.001 after the count and sort-label fix (measured with a layout-shift observer on the same profile) | LCP 1,456 ms · CLS 0.002 · TBT 125 ms |
| Detail | LCP 1,472 ms · CLS 0.015 | LCP 1,500 ms · CLS 0.001 (at the 1.5 s target, not under it) |
| Largest category | LCP 1,340 ms | LCP 1,440 ms (50 rows a page now) |
| Verify | LCP 1,368 ms | LCP 1,380 ms |
| Search open | first results 1,273 ms | first results 2,894 ms |

What changed:

- **No font preloads.** They competed with the stylesheet; the size-adjusted fallback faces keep
  CLS low while the fonts arrive.
- **Categories and `/publishers/` are paginated** (`/categories/<slug>/page/<n>/`, 50 rows;
  `/publishers/page/<n>/`, 100). At 5,000 bots the largest category page is 135 KB and
  `/publishers/` 110 KB, and `npm test` passes.
- **Browse typing:** facet counts are one pass over the text's matches
  (`Engine.facetCounts`, checked against the old per-facet filtering by a unit test), name
  order is computed once, and each keystroke draws 12 rows, then yields before the rest of the
  page and before the counts. Typing "moderation without network" at 4× CPU went from 23 long
  tasks of 80–150 ms (slowest input 168 ms) to 6 of 50–75 ms (slowest input 88 ms).
- **Browse CLS:** the count line and the sort label are the same before and after the index
  loads, so the bar no longer reflows (0.06 → 0.002).
- **JS per page** is counted with every statically imported chunk now: browse 33.6 KB, verify
  20.7 KB, publish 19.1 KB, every other page 7.6 KB including the inline scripts.

The verify check was not re-measured here: the isolated copies did not include the built checker.

## Results (4 December 2026, Chromium 158)

### Build

| | Empty (no data) | Demo (5 bots) | Synthetic (5,000 bots) |
|---|---|---|---|
| `npm run build` | 1.6 s, 376 MB peak memory | 1.5 s, 406 MB peak | 33.2 s, 763 MB peak |
| Pages | 21 | 35 | 11,019 |
| `dist/` | 2.3 MB | 2.9 MB | 437 MB (bot pages 344 MB, media 48 MB, publishers 35 MB, categories 16 MB) |
| `npm test` | passes | passes | **fails**: 9 category pages and `/publishers/` are over the HTML budget (see below) |
| `npm run check` | passes | passes | passes |

GitHub Pages allows 1 GB per site. The size grows by about 87 KB per bot, mostly the detail page
(46 KB of HTML, 12 KB gzip) and its versions page. So the limit is near **11,000 bots**.
Before that, move media to release assets or a mirror (`spec/hosting-and-costs.md`).

### Data files at 5,000 bots

| File | Raw | gzip -6 | Brotli 11 | Notes |
|---|---|---|---|---|
| `bots.json` (build input) | 7.8 MB | 714 KiB | 470 KiB | Read at build time only; it must never ship to browsers. |
| `search-index.json` | 1,397 KiB | **266 KiB** (53 bytes per bot) | 182 KiB | GitHub Pages serves gzip; a host that serves brotli saves about a third. |
| `verify/sha3/<xx>.json` | 256 shards, 2.2 MB in all, about 8 KB each, 10 KB at most | | | /verify/ fetches one shard after checking a file. |
| Verifier `.wasm` | 1,275 KiB | **492 KiB** | 374 KiB | Same at any catalog size. `wasm-opt -Oz` ran (binaryen 133 through nix). |

### JavaScript per page, as loaded (uncompressed)

Measured in the browser, so chunks that a page imports later are counted too.

| Page | On load | After opening search |
|---|---|---|
| Home, detail, category, publisher | 3.9 KiB | +22.5 KiB (the palette, imported on open) = 26.4 KiB |
| Browse | 27.3 KiB | (the palette shares the browse chunk) |
| Verify | 16.4 KiB on the page; 33.8 KiB with its worker and the wasm-bindgen glue | |

Every page is within 40 KB. (When this was measured, `check-dist` counted only script tags and
module preloads; it now follows static imports too, and still leaves out the lazily imported
palette.)

### Pages and interactions, slow 4G and 4× CPU (median of 3)

| | Demo: LCP · CLS · TBT · bytes | 5,000 bots: LCP · CLS · TBT · bytes |
|---|---|---|
| Home `/` | 1,544 ms · 0 · 0 ms · 182 KiB | 1,572 ms · 0 · 0 ms · 181 KiB |
| Browse `/bots/` | 1,600 ms · 0 · 20 ms · 192 KiB | 1,716 ms · **0.060** · **322 ms** · 492 KiB |
| Detail `/bots/<id>/` | 1,564 ms · 0 · 0 ms · 169 KiB | 1,560 ms · 0 · 0 ms · 165 KiB |
| Largest category | 1,500 ms · 0 · 0 ms · 166 KiB | **3,492 ms** · 0 · 0 ms · 267 KiB |
| Verify `/verify/` | 1,528 ms · 0 · 0 ms · 155 KiB | 1,516 ms · 0 · 0 ms · 156 KiB |
| Search open | ready 60 ms; first results 1,276 ms; 11 KiB fetched | ready 77 ms; first results **2,870 ms**; 110 ms blocking (longest task 142 ms); 318 KiB fetched |
| Verify check | report after 4.5 s; 0 ms blocking; 496 KiB fetched | the same |

"All long tasks" (blocking time from navigation start, before first paint included) is at most
97 ms on every page except browse (322 ms), so TBT is not hiding work done before first paint.

What the numbers say:

- **The plan's LCP target of 1.5 s is missed on every page under this profile, by 0–220 ms on
  light pages, at any catalog size.** First paint is the largest paint. On this network the
  floor is two round trips of 562.5 ms, for the HTML and then the stylesheet. The 127 KiB of
  preloaded fonts then share the 180 KB/s with the render-blocking CSS. Possible fixes, for the
  Design Director, who owns fonts and Base:
  - preload only the face that draws the first heading;
  - subset the display face;
  - inline the small critical CSS.
- **Long lists rendered whole do not scale.** At 5,000 bots each category page holds about 600
  rows: 1.7 MB of HTML, 72 KB gzip. Its LCP is 3.5 s, against 1.5 s at five bots, because the
  document itself takes that long to arrive and parse. `/publishers/` (1,000 publishers) is
  911 KB. These pages need pagination, or a capped list that links to the browse page. `npm test`
  fails until they have it.
- **Browse** loads the whole search index on page load: 267 KiB of the 492 KiB. That costs 322
  ms of TBT, and a CLS of 0.060 as the island replaces the server-rendered list. The CLS is
  within "good" (under 0.1). The TBT is above Lighthouse's 200 ms "good" line for mobile. Fixes
  for the search owner: parse the index in smaller tasks, and reserve the list's height.
- **Search** opens at once (77 ms), but its first results wait for the 266 KiB index: 2.9 s on
  slow 4G, against 1.3 s with a 3 KiB index. So each extra 100 KiB of gzip index costs about
  0.6 s. Fetching the index at idle on pages that show the search trigger would hide most of
  that.
- **The verifier** never blocks the main thread: checks run in a worker.
  - Its first check is dominated by downloading 492 KiB of WebAssembly. That takes about 4.5 s
    on slow 4G and 0.2 s on a fast link.
  - The page starts that download as soon as someone focuses, presses or drags onto the drop
    area, so it overlaps the time spent in the file picker.
  - The measured 4.5 s is the worst case, with no warm-up.

## Budgets (`scripts/perf-budget.mjs`, run by `npm test`)

| Budget | Limit | Why |
|---|---|---|
| JavaScript per page | 40 KB uncompressed (scripts, inline scripts, module preloads) | The plan's budget. Excludes the verifier's WebAssembly. Lazily imported chunks are measured by `perf-run.mjs`, not here. |
| /verify/ JavaScript | 40 KB, counting the page's scripts, the worker and the wasm-bindgen glue | The checker's JavaScript is part of the page even though a worker runs it. Now 33.8 KiB. |
| Verifier module | 600 KiB gzip | 492 KiB today. The allowance is about 20 % for growth. A larger jump is a dependency regression to look at, not to accept. |
| HTML per page | 256 KiB raw and 100 KiB gzip | Raw size is what a phone downloads, parses and lays out. At 1.7 MB a category page took LCP from 1.5 s to 3.5 s. 256 KiB is about 120 listing rows, which keeps such a page within about 0.3 s of the light pages. Gzip guards the transfer. |
| `search-index.json` | 16 KiB + 64 bytes per bot, gzip, at most 384 KiB | It is downloaded before the first result, and each 100 KiB costs about 0.6 s on slow 4G. So the budget is 328 KiB at 5,000 bots (about 3.3 s to first results) and 384 KiB at most (about 3.6 s). 64 bytes per bot leaves room over today's 53. Past about 5,900 bots the cap applies, and the index must then be sharded or slimmed. |
| CSP | Every page keeps `'self'` in `script-src`. Only /verify/ adds `'wasm-unsafe-eval'` and `connect-src 'self' https:`. Each page has exactly one `connect-src`. | In Astro, adding a script resource replaces the default `'self'`, which silently blocks the page's own scripts. |
| Verifier present | Missing checker: a warning, or an error with `REQUIRE_VERIFIER=1` | Local and data-only builds may skip the Rust step. A deploy must not. |

The budgets apply to whatever dataset the build used. Run them with the synthetic dataset before
changing a list page or the index format.

## The verifier's size

The module is 1,365 KB of code and 293 KB of data before `wasm-opt`, in decreasing order:

- `wasmparser`'s component validator, about 380 KB. It is needed, because the registry rejects
  packages whose component does not validate.
- `serde_json` deserializers for the catalog types, about 190 KB.
- B-tree code, about 100 KB.
- `url` and `idna` with their Unicode tables, most of the data section.

A package-only build that skipped the catalog types would save little. A smaller module would
come from a `zaun-registry` feature that leaves out `url`/`idna` in the browser (Lead Architect).
