# Registry data

The site's data comes from one place: the directory `zreg aggregate` writes after it has
verified each registry catalog under its pinned key, every history file, and every listing
file. Pages read it at build time through `index.ts`. Nothing else is trusted, and nothing is
fetched at runtime.

## Where it is

- `src/data/generated/` by default, or the directory in `REGISTRY_DATA`. A relative
  `REGISTRY_DATA` is resolved against the site directory.
- No directory: the empty state. Every list is empty and `hasData()` is false, so pages
  explain how registries work. The real registry keys are placeholders today, so this is
  the normal build.
- A directory without a matching `manifest.json` fails the build, so a broken run never ships
  as "no bots".

## Commands

| Command | Does |
|---|---|
| `npm run data:demo` | builds zreg and aggregates the two demo catalogs (dev keys, made by `scripts/demo-registry.sh`) into the generated directory |
| `npm run data:media` | copies the verified pictures to `public/media/`; runs before `build` and `dev` |
| `npm run data:check` | checks the data is consistent; runs in `npm test` |
| `npm run data:clean` | removes the generated data and `public/media/` |

The demo catalogs expire 30 days after `scripts/demo-registry.sh` ran. After that, run it again.

## Accessors (`src/lib/data/index.ts`)

| Function | Returns |
|---|---|
| `hasData()` | whether a dataset exists |
| `manifest()`, `warnings()` | the generator, source serials and warnings |
| `registries()`, `registry(id)` | each registry with its origin, profile, serial and expiry |
| `bots()`, `bot(appId)`, `botIds()`, `botsByIds(ids)` | rows of `bots.json` (icons resolved) |
| `botDetail(appId)`, `fileUrl(detail, path)` | a bot's full detail (file URLs resolved) |
| `publishers()`, `publisher(slug)`, `botsByPublisher(slug)` | publishers, by site-wide slug |
| `categories()`, `botsInCategory(slug)`, `CATEGORIES`, `categoryLabel(slug)` | categories |
| `collections()`, `collection(slug)` | curated collections, by site-wide slug |
| `advisories()`, `advisoriesFor(appId)` | advisories; each applies to its own registry's bots only |
| `recentlyUpdated(n)`, `botsFrom(origin)` | handy lists |
| `mediaUrl(path)`, `dataDir()` | a media path as a URL; the data directory |

`newestBots` (discovery lists) orders by each row's `firstReleased`. Data from an older zreg
without it still works: the date is then read from each bot's detail file
(`first.ts`). `registries.json` rows carry the registry's public `key` the same way: the
registries page shows it when it is there.

The types are in `src/lib/types.ts`. `BotRow` (a row) satisfies `BotSummary`, which the
listing components take.

## Rules for pages

- Official and Community come only from `origin`, which zreg sets from the operator's label
  and the catalog's profile together. Never derive them from any other field.
- A third-party bot is shown as "From key ⟨first 8 of registry.id⟩ · “⟨registry.name⟩”", as the
  Zaun app shows it: the key first, the name in quotes.
- `trust` holds each signal on its own. Show a missing one as missing; never add them up.
- `readme`, descriptions, changelogs and advisory details are Markdown from publishers.
  Render them only through the site's sanitizer.
- Media URLs serve pictures only (`.png`, `.webp`). README and previews are in the detail JSON.
- There are no download counts or install numbers, and there never will be.
