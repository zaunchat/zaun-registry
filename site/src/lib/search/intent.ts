// The intent parser: turns phrases in a query into filters, shown as chips people can see and
// remove. "polls without network access by mira" becomes the chips About: polls, Reach: No
// internet access and By: Mira Okafor, and nothing is left to match as text.
//
// Each rule is a regular expression over the raw query. Rules run in order and a later rule
// never claims text an earlier one took, so longer phrases come first. Every chip remembers the
// span it came from: removing the chip removes that text from the query.
import type { Category } from '../types';
import { validFilter, type Filter } from './filters.ts';
import { fold } from './text.ts';

export interface IntentChip {
  filter: Filter;
  /** The span of the query this came from. */
  start: number;
  end: number;
}

export interface Intent {
  /** What is left to match as text, filler words removed. */
  text: string;
  chips: IntentChip[];
}

export interface IntentContext {
  /** Publishers the index knows: name, slug, handle. */
  publishers: readonly (readonly [string, string, string])[];
}

type Rule = [RegExp, (m: RegExpExecArray) => Filter | null];

const NOT = String.raw`(?<!\b(?:no|not|without|non)[\s-])`;
const re = (src: string): RegExp => new RegExp(src, 'giu');
const f = (key: Filter['key'], value: string) => (): Filter => ({ key, value });

const LICENCE: Record<string, string> = {
  mit: 'MIT',
  apache: 'Apache',
  agpl: 'AGPL',
  lgpl: 'LGPL',
  gpl: 'GPL',
  mpl: 'MPL',
  bsd: 'BSD',
  '0bsd': '0BSD',
  isc: 'ISC',
  unlicense: 'Unlicense',
  cc0: 'CC0',
};

const CATEGORY_WORDS: [string, Category][] = [
  [String.raw`moderation|moderat(?:e|es|or|ors|ing)|mod\s+tools?|anti[\s-]?spam`, 'moderation'],
  [String.raw`music|songs?|radio|playlists?`, 'music'],
  [String.raw`games?|gaming|trivia`, 'games'],
  [String.raw`productivity`, 'productivity'],
  [String.raw`developer\s+tools?|dev\s+tools?|developers?`, 'developer'],
  [String.raw`integrations?`, 'integrations'],
  [String.raw`utilit(?:y|ies)`, 'utility'],
  [String.raw`for\s+fun|fun\s+bots?`, 'fun'],
];

const RULES: Rule[] = [
  // Reach and reading.
  [
    re(
      String.raw`\b(?:with(?:out)?\s+no|without(?:\s+any)?|no|zero)\s+(?:network|internet|net|web)(?:\s+access)?\b|\b(?:works?\s+)?offline\b|\bno[\s-]?internet\b|\b(?:does\s*n[o']?t|never)\s+(?:reach|use|touch|need)\s+the\s+(?:internet|network|web)\b|\blocal[\s-]only\b`,
    ),
    f('net', 'none'),
  ],
  [
    re(
      String.raw`\b(?:does\s*n[o']?t|never)\s+reads?\s+(?:every|all|my)?\s*messages\b|\bwithout\s+reading\s+(?:every|all)?\s*messages\b|\bno\s+message\s+(?:content|reading)\b`,
    ),
    f('reads', 'none'),
  ],
  // Compatibility: the bot world a host runs.
  [
    re(
      String.raw`\b(?:works?|compatible|runs?)\s+(?:with|on)\s+(?:my\s+|a\s+|the\s+)?host\s*(?:v(?:ersion)?\s*)?(\d{1,3}\.\d{1,3})(?:\.\d+)?\b|\b(?:bot\s+)?world\s*v?(\d{1,3}\.\d{1,3})(?:\.\d+)?\b|\bhost\s+v?(?:ersion\s*)?(\d{1,3}\.\d{1,3})(?:\.\d+)?\b`,
    ),
    (m) => ({ key: 'world', value: m[1] ?? m[2] ?? m[3] ?? '' }),
  ],
  // Trust signals, in the trust vocabulary's words.
  [re(String.raw`\b(?:with\s+(?:a\s+)?)?verified\s+namespaces?\b|\bnamespace\s+verified\b`), f('ns', '1')],
  [re(String.raw`\b(?:with\s+)?(?:build\s+)?provenance\b|\battested\s+builds?\b`), f('prov', '1')],
  // Sources.
  [re(String.raw`\bofficial(?:\s+bots?)?\b`), f('source', 'official')],
  [re(String.raw`\bcommunity\s+(?:reviewed|registry|bots?)\b|\bcommunity\b(?!\s+(?:category|life))`), f('source', 'community')],
  [re(String.raw`\bthird[\s-]?party\b|\bother\s+registr(?:y|ies)\b`), f('source', 'third_party')],
  // Freshness.
  [re(String.raw`\bupdated\s+this\s+week\b`), f('recent', '7')],
  [re(String.raw`\b(?:recently\s+(?:updated|released)|updated\s+recently|new(?:ly)?\s+(?:updated|released)|recent(?:ly)?)\b`), f('recent', '30')],
  // Size.
  [re(String.raw`\b(?:light[\s-]?weight|small|tiny|minimal|lean)\b`), f('size', '1m')],
  // What its preview shows.
  [re(String.raw`\b(?:with\s+)?(?:interactive\s+)?buttons?\b`), f('ui', 'buttons')],
  [re(String.raw`\b(?:with\s+(?:a\s+)?)?(?:forms?|modals?)\b`), f('ui', 'form')],
  // Capabilities.
  [re(String.raw`${NOT}\b(?:dms?|direct\s+messages?|private\s+messages?)\b`), f('cap', 'dms')],
  [re(String.raw`${NOT}\bvoice(?:\s+(?:channels?|chat))?\b`), f('cap', 'voice')],
  // Topics: words that name what a bot is about.
  [re(String.raw`\b(?:polls?|polling)\b`), f('topic', 'poll')],
  [re(String.raw`\b(?:votes?|voting)\b`), f('topic', 'vote')],
  [re(String.raw`\bsurveys?\b`), f('topic', 'survey')],
  // Categories.
  ...CATEGORY_WORDS.map(([src, cat]): Rule => [re(String.raw`\b(?:${src})\b`), f('cat', cat)]),
  // Licences.
  [
    re(
      String.raw`\b(mit|apache|agpl|lgpl|gpl|mpl|0bsd|bsd|isc|unlicense|cc0)(?:[\s-]?v?\d(?:\.\d)?(?:[\s-](?:only|or[\s-]later))?)?(?:\s+licen[cs]ed?)?\b`,
    ),
    (m) => ({ key: 'lic', value: LICENCE[fold(m[1] ?? '')] ?? '' }),
  ],
  // A command: "/ban".
  [/(?<![\p{L}\p{N}/])\/([a-z0-9][a-z0-9_-]{0,31})\b/giu, (m) => ({ key: 'cmd', value: (m[1] ?? '').toLowerCase() })],
];

/** Filler words left out of the text match. */
const STOP = new Set(
  'a an the and or for with that which who to of in on at my our me i we need want find show me some any can does do is are it its please bot bots app apps something'.split(
    ' ',
  ),
);

/** "by <publisher>": the longest run of up to four words naming a publisher the index knows. */
function publisherRule(text: string, ctx: IntentContext, taken: (s: number, e: number) => boolean): IntentChip[] {
  const out: IntentChip[] = [];
  const by = /\bby\s+@?([\p{L}\p{N}][\p{L}\p{N}._-]*(?:\s+[\p{L}\p{N}][\p{L}\p{N}._-]*){0,3})/giu;
  for (let m = by.exec(text); m; m = by.exec(text)) {
    const words = (m[1] ?? '').split(/\s+/);
    for (let n = words.length; n > 0; n--) {
      const said = words.slice(0, n).join(' ');
      const want = fold(said).replace(/[\s._-]+/g, ' ');
      if (want.length < 2) continue;
      const hit = ctx.publishers.find(([name, slug, handle]) => {
        const names = [name, slug, handle].map((s) => fold(s).replace(/[\s._-]+/g, ' '));
        return names.some((s) => s === want) || (want.length >= 3 && names.some((s) => s.startsWith(want)));
      });
      if (!hit) continue;
      const start = m.index;
      const end = m.index + m[0].indexOf(words[0] ?? '') + said.length;
      if (!taken(start, end)) out.push({ filter: { key: 'pub', value: hit[1] }, start, end });
      break;
    }
  }
  return out;
}

/** Parse a query into chips and the text left to match. */
export function parseIntent(query: string, ctx: IntentContext): Intent {
  const chips: IntentChip[] = [];
  const taken = (s: number, e: number): boolean => chips.some((c) => s < c.end && e > c.start);
  for (const c of publisherRule(query, ctx, taken)) chips.push(c);
  for (const [rx, make] of RULES) {
    rx.lastIndex = 0;
    for (let m = rx.exec(query); m; m = rx.exec(query)) {
      const start = m.index;
      const end = start + m[0].length;
      if (m[0].length === 0) {
        rx.lastIndex++;
        continue;
      }
      if (taken(start, end)) continue;
      const filter = make(m);
      if (!filter || !validFilter(filter)) continue;
      chips.push({ filter, start, end });
    }
  }
  chips.sort((a, b) => a.start - b.start);
  // Two phrases for the same filter make one chip (the first).
  const unique = chips.filter(
    (c, i) => chips.findIndex((o) => o.filter.key === c.filter.key && o.filter.value === c.filter.value) === i,
  );
  let rest = '';
  let at = 0;
  for (const c of chips) {
    rest += `${query.slice(at, c.start)} `;
    at = c.end;
  }
  rest += query.slice(at);
  const words = rest.split(/\s+/).filter((w) => w && !STOP.has(fold(w)));
  return { text: words.join(' '), chips: unique };
}

/** The query with one chip's phrase taken out (removing a chip). */
export function removeSpan(query: string, chip: Pick<IntentChip, 'start' | 'end'>): string {
  return `${query.slice(0, chip.start)} ${query.slice(chip.end)}`.replace(/\s{2,}/g, ' ').trim();
}

/** Removing a chip must also remove every other phrase that made the same filter. */
export function removeFilterText(query: string, filter: Filter, ctx: IntentContext): string {
  let q = query;
  for (let guard = 0; guard < 10; guard++) {
    const chip = parseIntent(q, ctx).chips.find((c) => c.filter.key === filter.key && c.filter.value === filter.value);
    if (!chip) break;
    // parseIntent dedupes, so look for any phrase giving this filter.
    q = removeSpan(q, chip);
  }
  return q;
}
