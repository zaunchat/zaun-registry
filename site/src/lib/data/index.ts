// The marketplace's data, for pages and components at build time. Everything here comes from
// the directory `zreg aggregate` wrote after verifying each registry catalog under its pinned
// key (see ./README.md). With no data directory every list is empty and `hasData()` is false,
// so pages show how registries work instead.
//
// Media paths in the files are relative to the site root ("media/<registry id>/<app id>/…");
// the accessors return them resolved against the base path, ready for src and href.
import type {
  AdvisoryRow,
  BotDetail,
  BotRow,
  Category,
  CategoryRow,
  CollectionRow,
  DataManifest,
  Diagnostic,
  PublisherRow,
  RegistryRow,
} from '../types';
import { href } from '../url';
import { load, loadBot, loadManifest } from './load';

export { dataDir } from './load';
export { CATEGORIES, categoryLabel } from './categories';

/** A media path from the data ("media/…") as a URL under the site's base path. */
export function mediaUrl(path: string): string {
  return href(`/${path}`);
}

/** Whether a dataset exists. False means the empty state. */
export function hasData(): boolean {
  return loadManifest() !== null;
}

/** manifest.json: generator, source serials and warnings. Null with no data. */
export function manifest(): DataManifest | null {
  return loadManifest();
}

/** Warnings `zreg aggregate` reported (dropped duplicates, profile mismatches, …). */
export function warnings(): Diagnostic[] {
  return loadManifest()?.warnings ?? [];
}

/** Every registry, in the operator's --source order. */
export function registries(): RegistryRow[] {
  return load<RegistryRow[]>('registries.json', []);
}

/** The registry with this id. */
export function registry(id: string): RegistryRow | undefined {
  return registries().find((r) => r.id === id);
}

const resolveRow = (b: BotRow): BotRow => (b.icon ? { ...b, icon: mediaUrl(b.icon) } : b);

let botsMemo: BotRow[] | undefined;
let byId: Map<string, BotRow> | undefined;

/** Every shown bot, ordered by app id, icons resolved. */
export function bots(): BotRow[] {
  if (!botsMemo) {
    botsMemo = load<BotRow[]>('bots.json', []).map(resolveRow);
    byId = new Map(botsMemo.map((b) => [b.appId, b]));
  }
  return botsMemo;
}

/** App ids of every shown bot (for getStaticPaths). */
export function botIds(): string[] {
  return bots().map((b) => b.appId);
}

/** One bot's row. */
export function bot(appId: string): BotRow | undefined {
  bots();
  return byId?.get(appId);
}

/** The rows for `appIds`, in that order, skipping any that are not shown. */
export function botsByIds(appIds: readonly string[]): BotRow[] {
  return appIds.map(bot).filter((b): b is BotRow => b !== undefined);
}

/** A bot's full detail (listing, releases, files, README, previews), media resolved. */
export function botDetail(appId: string): BotDetail | undefined {
  const d = loadBot<BotDetail>(appId);
  if (!d) return undefined;
  return {
    ...d,
    summary: resolveRow(d.summary),
    files: d.files.map((f) => ({ ...f, media: mediaUrl(f.media) })),
  };
}

/** The media URL of one of a bot's files (`icon.webp`, `screenshots/a.png`), if it verified. */
export function fileUrl(detail: BotDetail, path: string): string | undefined {
  return detail.files.find((f) => f.path === path)?.media;
}

/** Every publisher with a shown bot, ordered by slug. */
export function publishers(): PublisherRow[] {
  return load<PublisherRow[]>('publishers.json', []);
}

/** The publisher at /publishers/<slug>/. */
export function publisher(slug: string): PublisherRow | undefined {
  return publishers().find((p) => p.slug === slug);
}

/** A publisher's shown bots. */
export function botsByPublisher(slug: string): BotRow[] {
  return botsByIds(publisher(slug)?.bots ?? []);
}

/** Categories with at least one bot, in the specification's order. */
export function categories(): CategoryRow[] {
  return load<CategoryRow[]>('categories.json', []);
}

/** The bots in a category. */
export function botsInCategory(slug: Category): BotRow[] {
  return botsByIds(categories().find((c) => c.slug === slug)?.bots ?? []);
}

/** Curated collections, official registry first. */
export function collections(): CollectionRow[] {
  return load<CollectionRow[]>('collections.json', []);
}

/** The collection at /collections/<slug>/. */
export function collection(slug: string): CollectionRow | undefined {
  return collections().find((c) => c.slug === slug);
}

/** Every advisory of every registry, official registry first. */
export function advisories(): AdvisoryRow[] {
  return load<AdvisoryRow[]>('advisories.json', []);
}

/** Advisories that list a shown bot (only its own registry's advisories apply to it). */
export function advisoriesFor(appId: string): AdvisoryRow[] {
  return advisories().filter((a) => a.bots.includes(appId));
}

/** The most recently released bots: by release date, newest first, then by name. */
export function recentlyUpdated(limit: number): BotRow[] {
  return [...bots()]
    .sort((a, b) => b.updated.localeCompare(a.updated) || a.name.localeCompare(b.name))
    .slice(0, limit);
}

/** Bots of one origin, ordered by name. */
export function botsFrom(origin: BotRow['origin']): BotRow[] {
  return bots()
    .filter((b) => b.origin === origin)
    .sort((a, b) => a.name.localeCompare(b.name));
}
