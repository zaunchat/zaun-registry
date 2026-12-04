// The search index format (search-index.json) and its decoded form. The index is built at
// build time from bots.json, which `zreg aggregate` wrote after verifying every catalog, so it
// holds nothing the site did not verify. It is compact by design: repeated strings sit in
// tables, rows are arrays, and the inverted index maps each vocabulary term to the bots that
// use it (with a bit per field). Trigrams are derived from the vocabulary when the index loads
// (see engine.ts), which costs a few milliseconds and keeps them out of the download.
import type { CapabilityFlag, Category } from '../types';

/** Format version. Bump it when the shape changes. */
export const INDEX_VERSION = 1;

export type SourceOrigin = 'official' | 'community' | 'third_party';

/** Category order (bit i of a row's category mask), as the registry specification lists them. */
export const CATEGORY_ORDER: readonly Category[] = [
  'community',
  'developer',
  'fun',
  'games',
  'integrations',
  'moderation',
  'music',
  'productivity',
  'utility',
];

/** Capability order (bit i of a row's capability mask). */
export const CAPABILITY_ORDER: readonly CapabilityFlag[] = [
  'message_content',
  'members',
  'presence',
  'timers',
  'attachments',
  'voice',
  'dms',
];

/** Fields a term can occur in: one bit each in a posting. */
export const FIELD = {
  name: 1,
  command: 2,
  tag: 4,
  category: 8,
  publisher: 16,
  appId: 32,
  host: 64,
  summary: 128,
} as const;

/** How much a match in each field counts. Name first, then what people type to find a bot. */
export const FIELD_WEIGHT: readonly [number, number][] = [
  [FIELD.name, 10],
  [FIELD.command, 8],
  [FIELD.tag, 6],
  [FIELD.category, 5],
  [FIELD.publisher, 5],
  [FIELD.appId, 4],
  [FIELD.host, 4],
  [FIELD.summary, 2],
];

/** Row flags. */
export const FLAG = {
  readsAll: 1,
  namespace: 2,
  provenance: 4,
  buttons: 8,
  form: 16,
  prerelease: 32,
  advisory: 64,
  localNetwork: 128,
} as const;

/** One bot in the index:
 * [appId, name, summary, publisher, registry, version, updated (days since 1970-01-01), icon path
 *  under the bot's media folder or "", commands, internet hosts (indexes into `host`), flags, category mask, capability mask,
 *  permissions (indexes into `perm`), licence, world, package size (bytes), memory (bytes, 0 when
 *  not declared)] */
export type DocRow = [
  string,
  string,
  string,
  number,
  number,
  string,
  number,
  string,
  string[],
  number[],
  number,
  number,
  number,
  number[],
  number,
  number,
  number,
  number,
];

export interface IndexFile {
  v: typeof INDEX_VERSION;
  /** When the data was generated (Unix seconds); 0 with no data. */
  at: number;
  /** Registries: name (a claim), id, origin. */
  reg: [string, string, SourceOrigin][];
  /** Publishers: name, site-wide slug, handle. */
  pub: [string, string, string][];
  lic: string[];
  world: string[];
  perm: string[];
  host: string[];
  docs: DocRow[];
  /** The vocabulary, sorted. */
  terms: string[];
  /** Media URL prefix: an icon is `${media}${registry id}/${app id}/${icon}`. */
  media: string;
  /** Field-bit combinations, most common first (postings name them by position). */
  fields: number[];
  /** For each term, its postings as a string of varints (see encodePostings): row delta, then
   * the position of its field bits in `fields`, for each bot that uses the term, rows ascending. */
  post: string[];
}

const B64 = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz-_';
const B64_AT = new Map([...B64].map((c, i) => [c, i]));

/** Unsigned integers as varints of five bits per character; a character worth 32 or more says
 * another follows. JSON-safe, and about a third of the size of a number array. */
export function encodeVarints(values: readonly number[]): string {
  let s = '';
  for (let n of values) {
    do {
      const d = n & 31;
      n = Math.floor(n / 32);
      s += B64[n ? d + 32 : d];
    } while (n);
  }
  return s;
}

/** The inverse of encodeVarints. */
export function decodeVarints(s: string): number[] {
  const out: number[] = [];
  let n = 0;
  let scale = 1;
  for (const c of s) {
    const d = B64_AT.get(c) ?? 0;
    n += (d & 31) * scale;
    if (d >= 32) scale *= 32;
    else {
      out.push(n);
      n = 0;
      scale = 1;
    }
  }
  return out;
}

/** A decoded row: what the scorer, the filters and the result renderers read. */
export interface Doc {
  /** Position in the index. */
  i: number;
  appId: string;
  name: string;
  summary: string;
  publisher: { name: string; slug: string; handle: string };
  registry: { name: string; id: string; origin: SourceOrigin };
  origin: SourceOrigin;
  version: string;
  /** Release date, YYYY-MM-DD. */
  updated: string;
  /** Days since 1970-01-01. */
  day: number;
  icon?: string;
  commands: string[];
  network: string[];
  flags: number;
  categories: Category[];
  capabilities: CapabilityFlag[];
  capMask: number;
  permissions: string[];
  license: string;
  world: string;
  size: number;
  memory: number;
}

const DAY = 86_400_000;

/** "2026-12-04" → days since the epoch (UTC). */
export const dayOf = (date: string): number => Math.floor(Date.parse(`${date}T00:00:00Z`) / DAY);

/** Days since the epoch → "2026-12-04". */
export const dateOf = (day: number): string => new Date(day * DAY).toISOString().slice(0, 10);

/** Today, in days since the epoch (UTC). */
export const today = (nowMs: number): number => Math.floor(nowMs / DAY);

/** The bot world version: "zaun:bot/bot@0.2.0" → [0, 2]; null for anything else. */
export function worldVersion(world: string): [number, number] | null {
  const m = /^zaun:bot\/bot@(\d+)\.(\d+)\.\d+$/.exec(world);
  return m ? [Number(m[1]), Number(m[2])] : null;
}

/** Decode one row. */
export function decode(ix: IndexFile, row: DocRow, i: number): Doc {
  const [appId, name, summary, p, r, version, day, icon, commands, hosts, flags, cat, cap, perms, lic, world, size, memory] = row;
  const pub = ix.pub[p] ?? ['', '', ''];
  const reg = ix.reg[r] ?? ['', '', 'third_party'];
  return {
    i,
    appId,
    name,
    summary,
    publisher: { name: pub[0], slug: pub[1], handle: pub[2] },
    registry: { name: reg[0], id: reg[1], origin: reg[2] },
    origin: reg[2],
    version,
    updated: dateOf(day),
    day,
    icon: icon ? `${ix.media}${reg[1]}/${appId}/${icon}` : undefined,
    commands,
    network: hosts.map((h) => ix.host[h] ?? ''),
    flags,
    categories: CATEGORY_ORDER.filter((_, b) => cat & (1 << b)),
    capabilities: CAPABILITY_ORDER.filter((_, b) => cap & (1 << b)),
    capMask: cap,
    permissions: perms.map((x) => ix.perm[x] ?? ''),
    license: ix.lic[lic] ?? '',
    world: ix.world[world] ?? '',
    size,
    memory,
  };
}

/** An index with no bots (the site with no data). */
export function emptyIndex(): IndexFile {
  return { v: INDEX_VERSION, at: 0, reg: [], pub: [], lic: [], world: [], perm: [], host: [], docs: [], terms: [], media: '', fields: [], post: [] };
}
