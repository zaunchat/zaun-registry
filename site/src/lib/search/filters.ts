// Filters: what each one means, how it reads as a chip, and how it travels in the URL.
// The same filters come from three places: the browse page's facets, the query string, and the
// intent parser (intent.ts), which turns phrases such as "without network access" into them.
// Every value from a URL is checked here before use.
import { NO_INTERNET, READS_ADDRESSED, READS_ALL } from '../reach.ts';
import type { CapabilityFlag, Category } from '../types';
import { categoryLabel } from '../data/categories.ts';
import { CAPABILITY_ORDER, CATEGORY_ORDER, FLAG, today, worldVersion, type Doc, type SourceOrigin } from './model.ts';

export type FilterKey =
  | 'source'
  | 'cat'
  | 'cap'
  | 'perm'
  | 'world'
  | 'pub'
  | 'lic'
  | 'size'
  | 'ns'
  | 'prov'
  | 'recent'
  | 'cmd'
  | 'net'
  | 'reads'
  | 'ui'
  | 'topic';

export interface Filter {
  key: FilterKey;
  value: string;
}

export type Sort = 'relevance' | 'name' | 'updated' | 'size';
export const SORTS: readonly Sort[] = ['relevance', 'name', 'updated', 'size'];

/** Filter keys in URL and chip order. */
export const FILTER_KEYS: readonly FilterKey[] = [
  'source',
  'cat',
  'cap',
  'net',
  'reads',
  'perm',
  'world',
  'pub',
  'lic',
  'size',
  'ns',
  'prov',
  'recent',
  'cmd',
  'ui',
  'topic',
];

/** Keys where several values mean "any of them"; for the others every value must hold. */
const ANY_OF: ReadonlySet<FilterKey> = new Set(['source', 'cat', 'pub', 'lic', 'topic']);

export const SIZES: Record<string, number> = { '256k': 262_144, '1m': 1_048_576, '5m': 5_242_880 };
export const SIZE_LABEL: Record<string, string> = { '256k': 'Under 256 KB', '1m': 'Under 1 MB', '5m': 'Under 5 MB' };
export const RECENT_DAYS = ['7', '30', '90'] as const;

export const SOURCE_LABEL: Record<SourceOrigin, string> = {
  official: 'Official',
  community: 'Community',
  third_party: 'Other registries',
};

/** Capabilities in plain words (what the bot does with them). */
export const CAP_LABEL: Record<CapabilityFlag, string> = {
  message_content: READS_ALL.short,
  members: 'Sees the member list',
  presence: 'Sees who is online',
  timers: 'Runs on a timer',
  attachments: 'Reads attachments',
  voice: 'Joins voice channels',
  dms: 'Sends direct messages',
};

/** These match the trust vocabulary's signal names (lib/trust.ts; a unit test checks). */
export const NAMESPACE_LABEL = 'Namespace verified';
export const PROVENANCE_LABEL = 'Build provenance';

/** "BAN_MEMBERS" → "Ban members". */
export const permLabel = (p: string): string => {
  const s = p.toLowerCase().replace(/_/g, ' ');
  return s.charAt(0).toUpperCase() + s.slice(1);
};

const VALID: Record<FilterKey, (v: string) => boolean> = {
  source: (v) => v === 'official' || v === 'community' || v === 'third_party',
  cat: (v) => (CATEGORY_ORDER as readonly string[]).includes(v),
  cap: (v) => (CAPABILITY_ORDER as readonly string[]).includes(v),
  perm: (v) => /^[A-Z][A-Z0-9_]{0,47}$/.test(v),
  world: (v) => /^\d{1,3}\.\d{1,3}$/.test(v),
  pub: (v) => /^[a-z0-9][a-z0-9-]{0,79}$/.test(v),
  lic: (v) => /^[A-Za-z0-9][A-Za-z0-9.+-]{0,63}$/.test(v),
  size: (v) => v in SIZES,
  ns: (v) => v === '1',
  prov: (v) => v === '1',
  recent: (v) => (RECENT_DAYS as readonly string[]).includes(v),
  cmd: (v) => /^[a-z0-9][a-z0-9_-]{0,31}$/.test(v),
  net: (v) => v === 'none',
  reads: (v) => v === 'none',
  ui: (v) => v === 'buttons' || v === 'form',
  topic: (v) => /^[\p{L}\p{N}]{2,24}$/u.test(v),
};

/** Whether a filter is well formed. */
export const validFilter = (f: Filter): boolean => FILTER_KEYS.includes(f.key) && VALID[f.key](f.value);

export const sameFilter = (a: Filter, b: Filter): boolean => a.key === b.key && a.value === b.value;

/** Filters without duplicates, in key order. */
export function normalizeFilters(filters: readonly Filter[]): Filter[] {
  const out: Filter[] = [];
  for (const key of FILTER_KEYS) {
    for (const f of filters) {
      if (f.key === key && validFilter(f) && !out.some((o) => sameFilter(o, f))) out.push(f);
    }
  }
  return out;
}

/** What a chip says: muted kind, then the label. */
export interface ChipText {
  /** What kind of filter, shown muted before the label; empty when the label says it all. */
  kind: string;
  label: string;
  mono?: boolean;
}

/** A chip for a filter. `publisherName` resolves a slug to the name the index knows. */
export function chipText(f: Filter, publisherName?: (slug: string) => string | undefined): ChipText {
  switch (f.key) {
    case 'source':
      return { kind: 'Source', label: SOURCE_LABEL[f.value as SourceOrigin] ?? f.value };
    case 'cat':
      return { kind: 'Category', label: categoryLabel(f.value as Category) };
    case 'cap':
      return { kind: 'Can', label: CAP_LABEL[f.value as CapabilityFlag] ?? f.value };
    case 'perm':
      return { kind: 'Asks for', label: permLabel(f.value) };
    case 'world':
      return { kind: 'Works with', label: `Bot world ${f.value} hosts` };
    case 'pub':
      return { kind: 'By', label: publisherName?.(f.value) ?? f.value };
    case 'lic':
      return { kind: 'Licence', label: f.value, mono: true };
    case 'size':
      return { kind: 'Size', label: SIZE_LABEL[f.value] ?? f.value };
    case 'ns':
      return { kind: 'Trust', label: NAMESPACE_LABEL };
    case 'prov':
      return { kind: 'Trust', label: PROVENANCE_LABEL };
    case 'recent':
      return { kind: 'Updated', label: `In the last ${f.value} days` };
    case 'cmd':
      return { kind: 'Command', label: `/${f.value}`, mono: true };
    case 'net':
      return { kind: '', label: NO_INTERNET };
    case 'reads':
      return { kind: '', label: READS_ADDRESSED.short };
    case 'ui':
      return { kind: 'Preview shows', label: f.value === 'buttons' ? 'Buttons' : 'A form' };
    case 'topic':
      return { kind: 'About', label: f.value };
  }
}


/** SPDX ids in a licence expression: "MIT OR Apache-2.0" → ["mit", "apache-2.0"]. */
export const licenceIds = (expr: string): string[] =>
  expr
    .toLowerCase()
    .split(/[\s()]+/)
    .filter((t) => t && t !== 'or' && t !== 'and' && t !== 'with');

/** A licence filter matches an id exactly, or a family: "apache" matches "Apache-2.0", "gpl"
 * matches "GPL-3.0-only" but not "AGPL-3.0-only". */
export function licenceMatches(expr: string, value: string): boolean {
  const v = value.toLowerCase();
  return licenceIds(expr).some((id) => id === v || id.startsWith(`${v}-`) || id.startsWith(`${v}.`));
}

/** What filters need besides the row: the rows a topic word reaches (from the term index). */
export interface MatchContext {
  /** Current time, ms (for "recently updated"). */
  now: number;
  topicRows(word: string): ReadonlySet<number>;
}

function one(d: Doc, f: Filter, ctx: MatchContext): boolean {
  switch (f.key) {
    case 'source':
      return d.origin === f.value;
    case 'cat':
      return d.categories.includes(f.value as Category);
    case 'cap':
      return d.capabilities.includes(f.value as CapabilityFlag);
    case 'perm':
      return d.permissions.includes(f.value);
    case 'world': {
      // A host lists the worlds it runs. Today's hosts run every world up to their own, so a
      // bot works when its world is not newer than the one asked for.
      const w = worldVersion(d.world);
      const [maj, min] = f.value.split('.').map(Number) as [number, number];
      return w !== null && (w[0] < maj || (w[0] === maj && w[1] <= min));
    }
    case 'pub':
      return d.publisher.slug === f.value;
    case 'lic':
      return licenceMatches(d.license, f.value);
    case 'size':
      return d.size <= (SIZES[f.value] ?? 0);
    case 'ns':
      return (d.flags & FLAG.namespace) !== 0;
    case 'prov':
      return (d.flags & FLAG.provenance) !== 0;
    case 'recent':
      return d.day >= today(ctx.now) - Number(f.value);
    case 'cmd':
      return d.commands.some((c) => c.toLowerCase() === f.value);
    case 'net':
      return d.network.length === 0;
    case 'reads':
      return (d.flags & FLAG.readsAll) === 0;
    case 'ui':
      return (d.flags & (f.value === 'buttons' ? FLAG.buttons : FLAG.form)) !== 0;
    case 'topic':
      return ctx.topicRows(f.value).has(d.i);
  }
}

/** Whether a bot passes every filter: values of one key in ANY_OF are alternatives, all other
 * filters must each hold. */
export function matches(d: Doc, filters: readonly Filter[], ctx: MatchContext): boolean {
  const groups = new Map<FilterKey, Filter[]>();
  for (const f of filters) {
    if (ANY_OF.has(f.key)) groups.set(f.key, [...(groups.get(f.key) ?? []), f]);
    else if (!one(d, f, ctx)) return false;
  }
  for (const group of groups.values()) if (!group.some((f) => one(d, f, ctx))) return false;
  return true;
}

// ---------------------------------------------------------------------------------------------
// URL state: /bots/?q=…&source=official&cat=music&sort=updated

export interface SearchState {
  q: string;
  filters: Filter[];
  sort: Sort;
}

export const MAX_QUERY = 200;

/** Read the state from a query string. Unknown or malformed parameters are dropped. */
export function readState(params: URLSearchParams): SearchState {
  const filters: Filter[] = [];
  for (const key of FILTER_KEYS) for (const value of params.getAll(key)) filters.push({ key, value });
  const sort = params.get('sort') as Sort | null;
  return {
    q: (params.get('q') ?? '').slice(0, MAX_QUERY),
    filters: normalizeFilters(filters).slice(0, 40),
    sort: sort && SORTS.includes(sort) ? sort : 'relevance',
  };
}

/** Write the state as a query string (without "?"); defaults are left out. */
export function writeState(s: SearchState): string {
  const p = new URLSearchParams();
  if (s.q.trim()) p.set('q', s.q.trim());
  for (const f of normalizeFilters(s.filters)) p.append(f.key, f.value);
  if (s.sort !== 'relevance') p.set('sort', s.sort);
  return p.toString();
}
