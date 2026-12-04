# Zaun Bots: design system

The marketplace's visual identity, its tokens and its components. The living version is
`/brand/` (`src/pages/brand.astro`): every token and component there is the real one. Change the
system here and on that page together. The Design Director owns `src/styles/tokens.css`, this
file and the brand page.

## Concept: painted posts

*Zaun* is German for fence. A fence is not a wall: it marks a boundary you own, you can see
through it, and it has a gate you open on purpose. That is the marketplace's job. Communities
belong to the people who run them; a bot runs in a sandbox with only the grants its owner
approves. The site's role is to show, before anyone opens the gate, **what a bot can read and
reach, where it came from, and what nobody has checked**.

So the identity is built from the fence itself:

- **Posts**: the three pointed posts of the Zaun mark. They return as the condensed display
  type, the Official mark (one post), the Community mark (three posts on a rail), the
  third-party mark (a gate between two posts), the "post cap" squares that hold trust and
  permission icons, the slim picket that divides a listing's description from what it reads
  and reaches (`.post-divider`), and the post that rises beside a listing row on hover.
- **Rails**: the mark's two rails. The *rail* is a 2px Iron top rail and a 1px lower rail 4px
  beneath it; with a pointed post at each end (`.rail--posts`) it opens a major section, plain
  it closes a region (the footer). A single hairline separates items. **One rail per group of
  sections**: sections shown side by side (or one after another on one topic) share the rail
  that opens their group; a section inside a group never gets a second rail.
- **Publisher words**: text a publisher wrote (a README, a description) sits in a bounded
  region: on `--color-sunk`, behind a `.post-divider`, at `--measure`, closed by a muted end
  line. What the site checked is never drawn inside it.
- **Same thing, same words**: what a bot reads and reaches comes from `lib/reach.ts`, short
  form in rows, the fence, filters and chips, long form on a bot's page and in a spotlight.
  Hosts are always `.token` mono. A registry is defined by `REGISTRY_DEFINITION`
  (`components/discovery/lists.ts`). Empty states use `EmptyNote`, with links, not buttons.
- **The fence itself**: on a landing page (the brand page now, the home page later) the hero
  draws a real fence, posts and rails, with actual facts from listings visible between the
  posts ("Reaches api.open-meteo.com", "No build provenance"). It is the concept drawn once,
  and the page's one orchestrated motion.
- **Paint**: one colour, Sulphur, like a freshly painted board. It marks where to act, where you
  are, and what is new. Everything else is ink on a pale ground.

Three principles decide arguments:

1. **Show the gate, not a seal.** None of the marks means "safe". Each trust fact stands alone, in words,
   and links to what it does not mean.
2. **Plain words first.** "Reads every message in the channels it can see" comes before any
   icon or colour. Sensitive is weight and a label, never alarm red.
3. **Paint where people act.** If Sulphur is everywhere, it means nothing.

## Colour

All colours are OKLCH `light-dark()` pairs in `src/styles/tokens.css`. No other stylesheet,
component or script contains a raw colour (`npm test` checks). The two exceptions, which cannot
read CSS variables, mirror the tokens by hand: `public/favicon.svg` (Sulphur and Iron as hex) and
`src/lib/theme-color.ts` (the `theme-color` metas, `--color-bg` in each theme as hex;
`npm run contrast` fails if they drift from the token). Names come from a painted fence:

| Name | Token | Role |
|---|---|---|
| Limewash | `--color-bg` | the ground: cool off-white in light (#f4f7f9); in dark a deep blue-graphite, `oklch(23.5% 0.03 262)` (#161e2c), lifted off near-black so body text sits near 13:1 rather than a harsh 16:1 |
| Surface, Surface 2, Sunk | `--color-surface`, `--color-surface-2`, `--color-sunk` | raised panels and fields; code wells and tracks |
| Line, Line strong | `--color-line`, `--color-line-strong` | hairlines and rails; control edges (meet 3:1) |
| Iron | `--color-text`, `--color-iron` | ink: text, outlines, the posts of the mark |
| Slate | `--color-text-muted`, `--color-text-faint` | supporting text, metadata (both at least 4.5:1) |
| Sulphur | `--color-sulphur`, `--color-sulphur-strong`, `--color-sulphur-wash` | the one brand colour |
| Paint edge | `--color-paint-edge` | a deeper Sulphur: the paint's thickness along the bottom of a painted plank (primary button, logo tile). Decorative |
| Indicator edge | `--color-indicator-edge` | the 2px Iron line a painted indicator stands on (selected tab, current nav item) |
| Link | `--color-link`, `--color-link-hover` | steel blue in both themes (hue 245–258), always underlined. Never Sulphur |
| Garnet | `--color-danger` and friends | danger buttons, advisories. Never for trust or permissions |
| Amber | `--color-warning`, `--color-warning-wash` | yanked releases, warnings |
| Scrim | `--color-scrim` | the veil behind a modal layer (the palette's `::backdrop`): Iron at 45% in light, the ink on Iron at 70% in dark |
| Tints 0–5 | `--tint-N-bg`, `--tint-N-fg` | monogram backgrounds: six hues at one lightness, so no bot looks louder |

**The Sulphur rule.** Sulphur is too pale to carry meaning on the light ground (about 1.3:1). It
therefore always sits *behind Iron text* (primary button, "New in 1.3", search match) or *next to
an Iron edge* (primary button outline, the tab and nav indicator's edge, the logo tile). Text on
Sulphur is `--color-on-sulphur` (Iron) in both themes.

**Paint discipline, in both themes.** Sulphur is for the primary action, the current place
(selected tab, current nav item) and what is new ("New in 1.3", the search match, active filter
chips). It is never a link colour, never a quiet button, never focus. Links are steel blue and
underlined; quiet buttons are Iron text with a quiet underline; focus rings are Iron in both
themes (dark ink on light, light ink on dark: `--color-focus`). In dark the yellow therefore
appears only where it means something, as in light.

**Contrast is measured, not eyeballed.** `npm run contrast` checks every text, control-edge,
focus and monogram pair in both themes and fails below the WCAG minimum (body text above 13:1,
the faintest text above 4.5:1, control edges above 3:1). It also fails if a link colour comes
within ΔE 0.15 (OKLab) of Sulphur, and prints link-against-text for information (links rely on
their underline, not on colour).

**Theme switching.** The page follows the system. The header toggle writes `light` or `dark`
into `<meta name="color-scheme">` and `localStorage["zaun-color-scheme"]`; `base.css` maps the
meta back onto `color-scheme`, and every `light-dark()` token follows. The two `theme-color`
metas follow the override too: the chosen scheme's meta gets `media="all"`, the other
`media="not all"`, and forgetting the override restores their `prefers-color-scheme` media. A
tiny inline script in `<head>` applies a stored choice before first paint; its SHA-256 is added
to the CSP at build time (Astro does not hash `is:inline` scripts). Choosing the scheme the
system already shows forgets the override instead of pinning it. Without JS the page follows the
system and the toggle is hidden (`html:not(.js) .theme-toggle`). Pin a subtree with
`.scheme-light` or `.scheme-dark`.

## Type

| Role | Family | Settings |
|---|---|---|
| Display, headings, names, wordmark | **Bricolage Grotesque** (variable, OFL) | width 75–86%, weight 700–800 |
| Everything people read | **Atkinson Hyperlegible Next** (variable, OFL) | weight 400 / 650 |
| Commands, hosts, app ids, digests | **Atkinson Hyperlegible Mono** (variable, OFL) | weight 400–600 |

Why this pair: the condensed grotesque, with its ink traps, puts the tall narrow posts of the
mark into letters and gives names character. Atkinson was drawn for low-vision readers, so
`Il1`, `O0` and `rn` stay distinct: right for a site that asks people to read permission lines
and key ids carefully. The mono is its sibling, so code sits evenly in running text.

Scale (classical, in rem so it follows the reader's settings): 12, 14, 16, 18, 21, 24, 36, 48,
72 (`--step--2` … `--step-6`; the top three are fluid). Body is 16px at 1.55 line height, with a
66ch measure. Headings use `text-wrap: balance`; paragraphs `pretty`.

Fonts are self-hosted from `@fontsource-variable/*`, **latin and latin-ext only**
(`src/styles/fonts.css`). The display face (`wdth`+`wght` file, 76 KB) and the text face (33 KB)
are preloaded; mono (17 KB) and italics load only when used. No font is requested from another
origin.

**Fonts and layout shift.** Every face uses `font-display: swap`, and each stack's second
family is a metric-matched local fallback (`Zaun Display Fallback`, `Zaun Text Fallback`):
Arial, Liberation Sans, Arimo or Helvetica (one set of metrics) with `size-adjust` so a line
keeps the web font's width. Measured in Chromium against the loaded faces: display bold 80%
(tuned for the hero, Bricolage at width 75% weight 800; headings at 84–86% come out slightly
narrower, which only ever removes a wrap), display regular 85%, text regular 98%, text bold 97%.
With the woff2 files blocked, the hero box is identical to the loaded one at 1440 and 375px
(964×234 and 340×86) and the lede keeps its line count; only content far below the first screen
moves (page height differs by under 200px). The hero's measure is in `em`, never `ch`, so it
does not change on swap. To re-measure, render a long sample in each family at 100px and set
`size-adjust` to the width ratio.

Rules: no all-caps labels, no tracked-out eyebrows, mono never for labels, one weight change at
a time.

## Space, shape, elevation

- Space: 4px base, `--space-3xs` (2px) to `--space-4xl` (96px). Page gutter `--gutter` is 16px at
  phone width and grows to 40px.
- Radius follows hierarchy, not one value everywhere: rows 0, chips and badges 2px, buttons and
  fields 4px, panels 8px, the preview frame 14px. **Bots are rounded squares
  (`--radius-icon`), people are circles.**
- Elevation exists only for floating layers (`--shadow-pop`: popovers, the palette). Nothing in
  the page flow has a drop shadow, and nothing has a hard offset "brutalist" edge. The primary
  button and the logo tile carry `--shadow-paint`: an *inset* band of deeper Sulphur along their
  bottom, the thickness of the paint on the board. It belongs to painted things only.

## Motion

Motion answers people. Durations: `--dur-1` 110ms (hover, press), `--dur-2` 200ms (toggles,
tips), `--dur-3` 340ms (disclosure height), `--dur-4` 620ms (the fence). Easing: `--ease-out` for
arrivals, `--ease-in-out` for size changes.

- The **one orchestrated moment** is the hero fence on a landing page: its posts rise in turn,
  the rails draw across, and the facts between them fade in, once. A page with a hero fence does
  not also animate the mark; a page without one may animate the mark once
  (`<ZaunMark animate />`). Never both.
- Pressing the primary button squeezes its paint (the inset band thins from 3px to 1px). Nothing
  jumps.
- Hovering a listing row raises a post beside it (a slim Iron picket in the gutter, scaling up
  from its foot).
- Disclosures animate height; the chevron rotates; toggletips fade in from 4px.
- No entrance animations on sections or rows, no parallax, no scroll-driven effects, no
  looping decoration (the skeleton's slow breathing is the only loop, and it stops under
  reduced motion).
- `prefers-reduced-motion: reduce` sets every duration to near zero.

## Iconography

Drawn for this site (`src/lib/icons.ts`): 24px grid, 1.75px stroke, **square caps and mitred
joins**: posts and rails, not pebbles. Icons are always next to words and always
`aria-hidden`. Use `<Icon name="…" />` in Astro or `iconSvg(name)` from vanilla TS. Do not add
an icon library. Do not use any company's logo as an icon (GitHub-linked publisher uses
`person`).

The registry marks (`MARKS`, 16px grid, filled) are separate from icons; only `SourceBadge` and
`TrustRow` use them.

## Voice and tone

Plain, short, specific, sentence case. Say what something does and what it does not.

- Name things by what people understand: "Reads every message in the channels it can see",
  not the capability's field name.
- Never promise safety. Describe what was checked: "Community reviewed", not "Trusted", "Safe"
  or "Verified".
- A missing signal is named calmly: "No build provenance", not "Unverified build!".
- Buttons say what happens: "Install Ping", "Copy host command". The same action keeps the same
  name through a flow.
- Errors say what happened and what to do, without apology: "Copy failed. Select the text and
  copy it."
- Empty states invite the next step: "No bots match “polls” with no internet access. Remove a
  filter to see more."
- The publisher's own words are always attributed ("Publisher's reason: “…”").
- Never name or compare with other chat platforms. Never cite private specification section
  numbers.

## Components

Every component is a thin `.astro` wrapper over **global classes** in
`src/styles/components.css`, so vanilla TS islands (search, preview player, verifier) can render
identical markup. Behaviour lives in one delegated script, `src/scripts/ui.ts` (about 3 KB),
loaded once by the layout; it works for markup inserted later.

Helpers: `href(path)` from `src/lib/url.ts` for **every internal URL** (the base path is
`/zaun-registry/` on GitHub Pages and `/` on a custom domain; set `REGISTRY_BASE` and
`REGISTRY_SITE`). `initials()` and `tintOf()` in `src/lib/monogram.ts`. Trust vocabulary in
`src/lib/trust.ts`. The listing shape in `src/lib/types.ts`.

| Component | File | Class contract | Rules |
|---|---|---|---|
| Layout | `layouts/Base.astro` | `.site-header`, `.site-nav__link[aria-current]`, `.site-footer`, `.page`, `.wrap` | Props `title`, `description`, `section` (marks the nav), `canonical` (false for the 404 page: no canonical link, and `noindex`). Slots `search`, `head` (the CSP still comes first: see Constraints). Below 46rem the nav takes a second header row; `--header-offset` (5.875rem there) keeps scroll padding and sticky offsets clear of it. |
| Logo, mark | `Logo.astro`, `ZaunMark.astro` | `.logo`, `.logo__tile`, `.zaun-mark[--animate]` | Same geometry as the app's mark: solid posts, rails in the same ink at 55% (`--mark-rail-opacity`) so the posts read in front. On the Sulphur tile both are Iron. Animate once per page at most, and not on a page with a hero fence. |
| Rail | base.css | `hr.rail[.rail--posts]`, `.post-divider` | `.rail--posts` opens a major section; plain `.rail` closes a region. `.post-divider` (a positioned element) draws the picket on its inline-start edge. |
| Hero fence | `ui/HeroFence.astro` | `figure.hero-fence > ul.hero-fence__bays > li.hero-fence__bay[data-level]` + `figcaption` | For landing pages (home, brand). Props `facts` (`FenceFact[]`: `bot`, `icon`, `fact`, `level`, `host`), `id`, `caption`. Four bays at 60rem and up, the first three below, the first two below 36rem: put facts that read well narrow first. Real facts only, from real listings. Posts never overlap text. It is the page's one orchestrated motion. |
| Icon | `Icon.astro` | `.icon` | Decorative only. |
| Button | `ui/Button.astro` | `.btn.btn--{primary\|secondary\|quiet\|danger}.btn--{s\|m\|l}` | One primary per view. `href` renders a link. Danger only for removal. |
| Icon button | `ui/IconButton.astro` | `.icon-btn[.icon-btn--outlined]` | `label` is required (accessible name). 40px target (32px small). |
| Links | typography.css | `a`, `.link-quiet`, `.link-external` | Underlined by default, steel blue. `.link-quiet` underlines only on hover, so it is **for navigation lists and row names only, never for a link inside a sentence** (it would be told apart by nothing but hover). External gets the box arrow. |
| Kbd | `ui/Kbd.astro` | `.kbd-combo > .kbd` | Pass `label` when keys are symbols. |
| Chip | `ui/Chip.astro` | `.chip[.chip--filter][.chip--mono] > .chip__kind? .chip__label .chip__remove?` | Filter chips are Sulphur wash with an Iron edge; the remove button says which filter. |
| Command | — | `code.cmd`, `.cmd--match` | Declared commands and matches. |
| New marker | — | `.paint` | "New in ⟨version⟩" only. Iron text on Sulphur. |
| Segmented control | `ui/Segmented.astro` | `fieldset.segmented > .segmented__option > input[type=radio] + span` | Choosing one filter or view. Not for panels. No JS. |
| Tabs | `ui/Tabs.astro` | `[data-tabs] > [role=tablist] > [role=tab] > .tabs__label[data-label]`, `[role=tabpanel][data-inactive]` | Arrow keys, Home, End. The selected tab is heavier (750) and stands on a Sulphur bar with a 2px Iron edge; `.tabs__label` reserves the heavier width so nothing shifts. Without JS every panel shows with its own title. Slots `panel-0`… |
| Disclosure | `ui/Disclosure.astro` | `details.disclosure[--boxed] > summary.disclosure__summary + .disclosure__body` | Marker before the label. Contents stay findable with find-in-page. No headings inside `summary`. |
| Copy field | `ui/CopyField.astro` | `.copyfield > .copyfield__row > code#id + .copy > button.copy__btn[data-copy=id] + .copy__tip[role=status]` | The bubble is the live region (hidden with opacity). Failure is shown and announced. |
| Field | components.css | `.form-field > label + .input + .form-field__hint? + .form-field__error[hidden]?`; `.input[.input--mono][.input--s]` | One look for every text field, textarea and select: label above, 4px radius, a 3:1 edge that turns Iron on hover, Iron focus. Inside `.form-field` a control needs no class. A problem is `aria-invalid="true"` plus words and an icon in `.form-field__error`, tied with `aria-describedby`; the edge turns Garnet and doubles with an inset ring, so nothing moves. `.input--mono` for keys and digests, `.input--s` for dense filter columns. |
| List | typography.css | `ul.list`, `ol.list`, lists inside `.prose` | One rhythm for every bulleted or numbered list: faint disc markers, a 1.25em indent, items half a line apart. Lists of rows or links use `role="list"` and their own component instead. |
| Toggletip | `ui/Toggletip.astro` | `.toggletip > button[popovertarget] + .toggletip__pop[popover=auto]` | Click to open. Only for information people can do without. No `role="tooltip"` (it is not hover-triggered); it is read in DOM order after its button, whose `aria-expanded` tracks it. Anchored where CSS anchor positioning exists; a bottom bar elsewhere (verified by removing the `@supports` rule). No polyfills. |
| Bot icon | `ui/BotIcon.astro` | `.boticon.boticon--{xs…xl}[data-tint] > .boticon__mono + img.boticon__img?` | The monogram sits under the image, so a broken icon falls back with or without JS. |
| Avatar | `ui/Avatar.astro` | `.avatar…` | People and publishers. Circles. |
| Skeleton | `ui/Skeleton.astro` | `.skeleton.skeleton--{line\|block\|icon\|circle}` | Put `aria-busy="true"` on the loading region. |
| Source badge | `ui/SourceBadge.astro` | `a.source-badge.source-badge--{official\|community\|third-party}` | See Trust below. |
| Trust row | `ui/TrustRow.astro` | `ul.trust-list > li.trust-row[data-state=present\|absent\|na]` | See Trust below. |
| Permission | `ui/PermissionItem.astro` | `ul.perm-list > li.perm[data-level=sensitive\|ordinary][data-new]` | See Permissions below. |
| Reach summary | `ui/ReachSummary.astro` | `ul.reach > li.reach__item[data-level]` | What it reads and what it reaches, in words. In every listing. |
| Bot row | `ui/BotRow.astro` | `ol.bot-list > li.bot-row` | The default listing. Rows align with the content column (no bleed), so their hairlines meet the column edges. The name's link covers the row, but badges, the summary, commands and metadata sit above it so people can select and copy them. A picket divides the reads/reaches column. Dates are formatted in UTC. A sample or a `<template>` row, whose bot has no page, passes `link` (a real route such as `/bots/`): `npm test` fails on any link to a page that does not exist. |
| Compact row | `ui/BotRowCompact.astro` | `ul.bot-compact-list > li.bot-compact[data-selected \| aria-selected]` | Search results and the palette (`role=option` there). The match is a `<mark>`. The third-party badge is `short` here (“From “⟨name⟩””); the bot's page always shows the key. `link` replaces the bot's page for samples and templates (see Bot row). |
| Spotlight | `ui/BotSpotlight.astro` | `article.spotlight` | One per page at most. Slots `permissions`, `preview`. `link` as for rows; the publisher is a link only when the bot has a publisher page (`publisher.slug`). |
| Preview frame | `ui/ChatPreviewFrame.astro` | `figure.chat-frame > .chat-frame__sign + .chat-frame__window + figcaption` | The "Preview" sign and the caption "scripted by the publisher, not the running bot" are never removed. Slot `controls` only for working player controls, never disabled placeholders. The bot's message buttons are drawn as `.chat-btn` text (no hover, no link colour, no focus) after a visually hidden "Buttons:", so screen readers learn the bot offers them. |
| Callout | — | `.callout.callout--{danger\|warning}` | Advisories (Garnet) and yanked releases (Amber). Not for trust signals. |
| Theme toggle, search trigger | `ui/ThemeToggle.astro`, `ui/SearchTrigger.astro` | `[data-theme-toggle]`, `a.search-trigger[data-search-open]` | The trigger is a link to `/bots/` until the search island upgrades it. The island then sets `html[data-search]` (which reveals the "/" hint), opens the palette on click, and adds `aria-keyshortcuts` for what it handles. For WCAG 2.1.4 it ignores "/" while focus is in an input, textarea, select or contenteditable element, and offers a setting to turn single-key shortcuts off. The theme toggle is hidden without JS. |

### Trust (follows `spec/trust-signals.md`)

- **Official and Community have equal visual weight**: the same plate, ink, weight and size.
  Only the mark differs: one pointed post (Official) versus three round-topped posts on a rail
  (Community). Neither uses green, a tick, a shield or Sulphur.
- **Third-party** shows "From key ⟨first 8 characters of the registry id⟩ · “⟨registry name⟩”",
  the same label the Zaun app shows: the key first and the name in quotes, because the name is
  the operator's choice and a name such as "zaun-official" must never read as a mark. Its own mark (a gate between two posts: no slash or brace, which read as
  "blocked"), its own plate (a solid double rule, like two rails: nothing about it is missing),
  regular weight with the quoted name in bold. **Dashed is reserved for "absent" in trust
  rows**, so a registry someone chose to add never looks like a missing signal. Dense result
  rows pass `short` to drop the key ("From “⟨name⟩”"; the quotes stay, so the name never reads
  as a mark); the bot's page always shows it. It can never show Official or Community.
- A bot from a file or bare URL (`origin: 'direct'`) has **no badge**: `SourceBadge` renders
  nothing.
- **Every badge links to `/trust/`** (with an anchor per origin).
- Origin comes only from which pinned key signed the catalog. Never pass a manifest or listing
  field into `origin`.
- **One TrustRow per signal**, in `SIGNAL_ORDER`. Never merge signals, never score them, never
  hide a missing one: an absent signal shows its "absent" title ("No build provenance"). The
  mark's outline carries the state (solid present, dashed absent, dotted does-not-apply) along
  with the state words. Absent rows are muted, never red.
- **Each state has its own sentence.** `SignalInfo` holds `meaning` (present), `absentMeaning`
  and, for signals that can be not-applicable, `naMeaning`; `meaningFor(signal, state)` picks
  one. A row never explains the present state under an absent title ("No build provenance:
  Nobody attested which workflow built this file, so the listed source is the publisher's
  claim."). `npm test` (`scripts/check-trust.mjs`) fails if any state a signal can render in
  lacks its own text, reuses the present text, or uses promissory wording.
- **Every row's mark links to its signal's entry** on `/trust/#…`, with the accessible name
  "⟨signal⟩: what this means" (matching the badges). An evidence link ("View commit") is a
  separate link in the title.
- Pass the spec's "present as" text as `title` (`signedBy(publisher, keyId)`,
  "Maintained by @alice", "Namespace verified: example.org", "Built by owner/repo workflow",
  "Source: owner/repo at abc1234"). A `key_changed` release passes `note`.
- **Integrity is not a trust row.** The spec presents it as part of the install step ("File
  checked"), and the site never downloads the package, so it cannot derive it. Show
  `INSTALL_CHECK` in the install panel as `.install-check` ("File checked at install. Your host
  checks the file against the signed catalog before installing, and refuses one that differs.").
  `TrustRow` does not accept `integrity`.
- **Official / Community** rows: the one that does not apply to this release uses `state="na"`.
- The two marks' filled areas are measured and kept within 5% of each other; re-measure if you
  change either path.
- **Reproducible build is reserved**: there is no entry for it and it is never shown.

### Permissions

- One `PermissionItem` per capability or permission, as a sentence a member can judge.
- `level="sensitive"` for: reads every message, reaches an internet host (name the host in a
  `.token`, and say the host learns the network address), local network, administrator,
  ban/kick/manage roles. Sensitive gets weight, an Iron post cap around the icon and the word
  "Sensitive". Never Garnet.
- The publisher's explanation goes in `why`, attributed.
- `newIn="1.3"` marks what a version adds.
- Always follow the list with the requested-versus-granted note: the community owner approves
  these, or fewer, and the host enforces that.

## Do and don't

| Do | Don't |
|---|---|
| Lead with what a bot reads and reaches | Lead with stars, counts or popularity (there are no download counters) |
| Show each trust signal separately, in words | Merge signals into a "verified" or "trusted" mark, or a score |
| Pair Sulphur with Iron text or an Iron edge | Use Sulphur alone for state, text, borders or focus in light mode |
| Use rows on hairlines for listings | Build a grid of identical rounded cards |
| One spotlight, one primary button per view | Several painted things competing |
| Square rows, slightly eased controls, rounder frames | One radius on everything |
| Keep Garnet for danger and advisories | Use red for missing trust signals or sensitive permissions |
| Use `href()` for every internal URL | Hard-code `/zaun-registry/` or root-relative paths |
| Style with the global classes and tokens | Add raw colours, `style=""` attributes or inline event handlers |
| Animate only in answer to people (and the hero fence, or the mark, once) | Fade and slide sections in on scroll |
| Paint only the primary action, the current place and what is new | Yellow links, yellow quiet buttons, yellow focus rings |
| Use dashed outlines only for absent trust signals | Dash a third-party badge or anything someone chose |
| Draw the fence into structure: section rails with posts, pickets between columns | Hard offset drop edges and thick borders for "character" |
| Keep surfaces flat: no gradients or blur as decoration (a `linear-gradient` of one flat colour is only a way to draw a 1px rail line) | Glassmorphism, gradient washes, glows |
| Write "Community reviewed", "No build provenance" | Write "Safe", "Trusted", "Verified", "Unverified!" |

## Constraints and checks

- Static Astro 7 site, no UI framework, vanilla TS only. Exact-pinned dependencies (`.npmrc`
  `save-exact`), Node 24.
- Strict CSP `<meta>` from Astro's `security.csp`. A build integration (`zaun:csp-first` in
  `astro.config.mjs`) moves it straight after `<meta charset>`, so it governs everything in the
  head, including anything added through the layout's `head` slot, and adds the SHA-256 of any
  inline script Astro did not hash (the `is:inline` theme script). `npm test` fails if any
  script, link or style precedes the policy or an inline script is missing from it. No inline
  styles or handlers anywhere; Prism, not Shiki, for highlighting (Shiki writes inline styles).
  `img-src` is `'self' data:`; widen it deliberately if listing media is hosted elsewhere.
- No analytics, no cookies, no third-party requests. `<meta name="referrer" content="no-referrer">`.
- JS budget: 40 KB per content page (excluding the verifier's wasm). The brand page ships about
  3 KB.
- WCAG 2.2 AA: 24px minimum targets, visible focus, text first, colour never the only cue,
  forced-colours fallbacks (checked with Chromium's forced-colors emulation: the mark, badges,
  dashed/dotted trust outlines, posts and rails, selected rows and tab indicators all stay
  visible), reduced motion respected.

The brand page's `h1` is the statement "A fence you can see through.", prefixed with a visually
hidden "Zaun Bots design system:"; the lockup above it is decorative (`aria-hidden`). The three
principles are a labelled list, not headings.

```sh
npm run dev        # local development
npm run build      # static build to dist/
npm run preview    # serve dist/ (check base paths here, not in dev)
npm run check      # astro check (types)
npm test           # dist rules (CSP first and complete, no inline/remote, JS budget, no raw
                   # colours) + internal links and anchors + contrast and paint discipline +
                   # trust copy per state + data consistency + unit tests
npm run links      # every internal link, src and #anchor in dist/ resolves (templates too)
npm run contrast   # token contrast in both themes
```
