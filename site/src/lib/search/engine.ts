// The scorer: ranks bots for a query over the prebuilt index, then applies filters and sort.
//
// For each query word it looks up matching vocabulary terms in three tiers:
//   exact term (1.0)  >  term starting with the word (0.6–0.85)  >  word inside a term or within
//   a typo or two of it, found through shared trigrams (0.3–0.55).
// A term's quality is multiplied by the weight of the best field it occurs in for that bot (name
// 10, command 8, tag 6, category and publisher 5, app id and host 4, summary 2), plus a little
// for each further field. A bot must match every word; when none does, bots matching some words
// are returned and the result says it is partial. The whole name starting with the query adds a
// bonus. Ties break by name, never by source: Official is not "better".
import {
  FIELD,
  FIELD_WEIGHT,
  decode,
  decodeVarints,
  type Doc,
  type IndexFile,
} from './model.ts';
import { matches, type Filter, type Sort } from './filters.ts';
import { editDistance, fold, tokenize, trigrams, typoBudget } from './text.ts';

export interface Hit {
  doc: Doc;
  score: number;
  /** A command the query matched, to show on the row. */
  command?: string;
}

export interface Results {
  hits: Hit[];
  /** True when no bot matched every word and these match only some. */
  partial: boolean;
}

export interface Query {
  text: string;
  filters: readonly Filter[];
  sort: Sort;
  /** Current time, ms. */
  now: number;
}

const MAX_WORDS = 8;

interface Posting {
  rows: Int32Array;
  bits: Uint8Array;
}

const collator = new Intl.Collator('en', { sensitivity: 'base', numeric: true });
const PREFIX_SCAN = 600;

function fieldScore(bits: number): number {
  let best = 0;
  let extra = 0;
  for (const [bit, w] of FIELD_WEIGHT) {
    if (!(bits & bit)) continue;
    if (w > best) {
      if (best) extra += 0.5;
      best = w;
    } else extra += 0.5;
  }
  return best + extra;
}

/** First index in `terms` not less than `t`. */
function lowerBound(terms: readonly string[], t: string): number {
  let lo = 0;
  let hi = terms.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if ((terms[mid] ?? '') < t) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

export class Engine {
  readonly ix: IndexFile;
  readonly docs: Doc[];
  private grams: Map<string, number[]> | undefined;
  private postings = new Map<number, Posting>();
  /** Each name's words, folded and joined, for the phrase bonus. */
  private nameKeys: string[] | undefined;
  /** Each row's place in name order (collator, then app id), computed once: sorting by name
   * then compares two numbers instead of calling the collator thousands of times. */
  private nameRank: Int32Array | undefined;
  private topics = new Map<string, Set<number>>();

  constructor(ix: IndexFile) {
    this.ix = ix;
    this.docs = ix.docs.map((row, i) => decode(ix, row, i));
  }

  /** Publisher name for a slug, if the index has it. */
  publisherName = (slug: string): string | undefined => this.ix.pub.find((p) => p[1] === slug)?.[0];

  /** Rows and field bits for one term, decoded on first use. */
  private rows(term: number): Posting {
    let p = this.postings.get(term);
    if (!p) {
      const flat = decodeVarints(this.ix.post[term] ?? '');
      const n = flat.length >> 1;
      p = { rows: new Int32Array(n), bits: new Uint8Array(n) };
      let row = 0;
      for (let k = 0; k < n; k++) {
        row += flat[2 * k] ?? 0;
        p.rows[k] = row;
        p.bits[k] = this.ix.fields[flat[2 * k + 1] ?? 0] ?? 0;
      }
      this.postings.set(term, p);
    }
    return p;
  }

  /** trigram → term ids, built on first use. */
  private gramIndex(): Map<string, number[]> {
    if (!this.grams) {
      this.grams = new Map();
      this.ix.terms.forEach((t, id) => {
        for (const g of new Set(trigrams(t))) {
          const list = this.grams?.get(g);
          if (list) list.push(id);
          else this.grams?.set(g, [id]);
        }
      });
    }
    return this.grams;
  }

  /** Terms matching one query word, with a quality in (0, 1]. */
  termsFor(word: string, last: boolean): Map<number, number> {
    const { terms } = this.ix;
    const out = new Map<number, number>();
    const start = lowerBound(terms, word);
    if (terms[start] === word) out.set(start, 1);
    // Prefix: always for the word being typed, and for any word of two letters or more.
    if (last || word.length >= 2) {
      for (let i = start, n = 0; i < terms.length && n < PREFIX_SCAN; i++, n++) {
        const t = terms[i] ?? '';
        if (!t.startsWith(word)) break;
        if (t !== word) out.set(i, 0.6 + 0.25 * (word.length / t.length));
      }
    }
    if (word.length < 3) return out;
    // Inside a term, or a typo away: candidates share trigrams with the word.
    const grams = [...new Set(trigrams(word))];
    const shared = new Map<number, number>();
    const gi = this.gramIndex();
    for (const g of grams) for (const id of gi.get(g) ?? []) shared.set(id, (shared.get(id) ?? 0) + 1);
    const budget = typoBudget(word.length);
    const need = Math.max(1, grams.length - 1 - 2 * budget);
    for (const [id, count] of shared) {
      if (out.has(id) || count < need) continue;
      const t = terms[id] ?? '';
      if (t.includes(word)) {
        out.set(id, 0.55);
        continue;
      }
      if (budget === 0) continue;
      const d = editDistance(word, t, budget);
      if (d <= budget) {
        out.set(id, 0.5 - 0.1 * d);
        continue;
      }
      // A typo in a word still being typed: compare with the term's start.
      if (last && t.length > word.length) {
        const dp = editDistance(word, t.slice(0, word.length), budget);
        if (dp <= budget) out.set(id, 0.4 - 0.1 * dp);
      }
    }
    return out;
  }

  /** Rows where a word names the topic: a term starting with it (or its singular) in the name,
   * a command, a tag or a category. */
  topicRows = (word: string): ReadonlySet<number> => {
    const w = fold(word);
    let set = this.topics.get(w);
    if (set) return set;
    set = new Set();
    const stem = w.length > 3 && w.endsWith('s') ? w.slice(0, -1) : w;
    const { terms } = this.ix;
    const fields = FIELD.name | FIELD.command | FIELD.tag | FIELD.category;
    for (let i = lowerBound(terms, stem); i < terms.length && (terms[i] ?? '').startsWith(stem); i++) {
      const p = this.rows(i);
      p.rows.forEach((row, k) => {
        if ((p.bits[k] ?? 0) & fields) set?.add(row);
      });
    }
    // Compound names: "quickpoll" is about polls.
    if (stem.length >= 4) {
      for (const [id] of this.termsFor(stem, false)) {
        if (!(terms[id] ?? '').includes(stem)) continue;
        const p = this.rows(id);
        p.rows.forEach((row, k) => {
          if ((p.bits[k] ?? 0) & fields) set?.add(row);
        });
      }
    }
    this.topics.set(w, set);
    return set;
  };

  /** Scores every row for the query words: `total` per row, how many words it matched, and how
   * many it needs (every word, or one when no row matches every word: `partial`). */
  private score(words: readonly string[]): { total: Float64Array; counts: Uint8Array; need: number; partial: boolean } {
    const n = this.docs.length;
    const total = new Float64Array(n);
    const counts = new Uint8Array(n);
    let partial = false;
    let need = 0;
    if (words.length > 0) {
      const best = new Float64Array(n);
      const touched: number[] = [];
      words.forEach((w, k) => {
        for (const [term, quality] of this.termsFor(w, k === words.length - 1)) {
          const p = this.rows(term);
          for (let j = 0; j < p.rows.length; j++) {
            const row = p.rows[j] ?? 0;
            const s = quality * fieldScore(p.bits[j] ?? 0);
            if (best[row] === 0) touched.push(row);
            if (s > (best[row] ?? 0)) best[row] = s;
          }
        }
        for (const row of touched) {
          total[row] = (total[row] ?? 0) + (best[row] ?? 0);
          counts[row] = (counts[row] ?? 0) + 1;
          best[row] = 0;
        }
        touched.length = 0;
      });
      need = words.length;
      if (words.length > 1 && !counts.some((c) => c === words.length)) {
        need = 1;
        partial = true;
        // Fewer words matched counts for less.
        for (let r = 0; r < n; r++) total[r] = (total[r] ?? 0) * ((counts[r] ?? 0) / words.length);
      }
    }
    return { total, counts, need, partial };
  }

  /** Facet counts in one pass over the rows the text matches: for each of `facets`, how many
   * bots match the text, every active filter of another kind, and that facet (a facet's own
   * kind is left out, so its counts say what choosing it would add). */
  facetCounts(text: string, filters: readonly Filter[], facets: readonly Filter[], now: number): number[] {
    const words = tokenize(text).slice(0, MAX_WORDS);
    const { counts, need } = this.score(words);
    const ctx = { now, topicRows: this.topicRows };
    const byKey = new Map<Filter['key'], Filter[]>();
    for (const f of filters) byKey.set(f.key, [...(byKey.get(f.key) ?? []), f]);
    const facetsByKey = new Map<Filter['key'], number[]>();
    facets.forEach((f, i) => facetsByKey.set(f.key, [...(facetsByKey.get(f.key) ?? []), i]));
    const out = new Array<number>(facets.length).fill(0);
    for (let r = 0; r < this.docs.length; r++) {
      if ((counts[r] ?? 0) < need) continue;
      const doc = this.docs[r];
      if (!doc) continue;
      // The one kind of filter it fails, if exactly one: it counts only for that kind's facets.
      let failed: Filter['key'] | undefined;
      let fails = 0;
      for (const [key, group] of byKey) {
        if (matches(doc, group, ctx)) continue;
        failed = key;
        if (++fails > 1) break;
      }
      if (fails > 1) continue;
      for (const [key, idx] of facetsByKey) {
        if (fails === 1 && key !== failed) continue;
        for (const i of idx) if (matches(doc, [facets[i] as Filter], ctx)) out[i] = (out[i] ?? 0) + 1;
      }
    }
    return out;
  }

  /** Search, filter and sort. Commands are found for the first `withCommands` hits only. */
  search(q: Query, withCommands = 60): Results {
    const words = tokenize(q.text).slice(0, MAX_WORDS);
    const ctx = { now: q.now, topicRows: this.topicRows };
    const n = this.docs.length;
    const scored = this.score(words);
    const { total, counts, need } = scored;
    let { partial } = scored;
    if (words.length > 0) {
      const phrase = words.join(' ');
      const keys = (this.nameKeys ??= this.docs.map((d) => tokenize(d.name).join(' ')));
      for (let r = 0; r < n; r++) {
        if ((counts[r] ?? 0) < need) continue;
        const name = keys[r] ?? '';
        if (name === phrase) total[r] = (total[r] ?? 0) + 15;
        else if (name.startsWith(`${phrase} `)) total[r] = (total[r] ?? 0) + 8;
        else if (name.startsWith(phrase)) total[r] = (total[r] ?? 0) + 2;
      }
    }

    let hits: Hit[] = [];
    for (let r = 0; r < n; r++) {
      if ((counts[r] ?? 0) < need) continue;
      const doc = this.docs[r];
      if (doc && matches(doc, q.filters, ctx)) hits.push({ doc, score: total[r] ?? 0 });
    }
    if (partial && hits.length === 0) partial = false;
    const rank = (this.nameRank ??= nameRanks(this.docs));
    const byName = (a: Hit, b: Hit): number => (rank[a.doc.i] ?? 0) - (rank[b.doc.i] ?? 0);
    const sort: Sort = q.sort === 'relevance' && words.length === 0 ? 'name' : q.sort;
    const cmp: Record<Sort, (a: Hit, b: Hit) => number> = {
      relevance: (a, b) => b.score - a.score || byName(a, b),
      name: byName,
      updated: (a, b) => b.doc.day - a.doc.day || byName(a, b),
      size: (a, b) => a.doc.size - b.doc.size || byName(a, b),
    };
    hits = hits.sort(cmp[sort]);
    for (const h of hits.slice(0, withCommands)) h.command = matchedCommand(h.doc, words, q.filters);
    return { hits, partial };
  }
}

/** Each doc's position when sorted by name (collator), ties by app id. */
function nameRanks(docs: readonly Doc[]): Int32Array {
  const order = docs.map((_, i) => i);
  order.sort((x, y) => {
    const a = docs[x] as Doc;
    const b = docs[y] as Doc;
    return collator.compare(a.name, b.name) || (a.appId < b.appId ? -1 : a.appId > b.appId ? 1 : 0);
  });
  const rank = new Int32Array(docs.length);
  order.forEach((row, at) => {
    rank[row] = at;
  });
  return rank;
}

/** The command to show on a result: one a command filter names, else one a word starts. */
function matchedCommand(doc: Doc, words: readonly string[], filters: readonly Filter[]): string | undefined {
  for (const f of filters) if (f.key === 'cmd' && doc.commands.includes(f.value)) return f.value;
  for (const w of words) {
    const c = doc.commands.find((c) => fold(c).startsWith(w));
    if (c) return c;
  }
  return undefined;
}

/** The part of a name to highlight for a query: the first query word found in it. */
export function nameMatch(name: string, text: string): [number, number] | null {
  const lower = name.toLowerCase();
  for (const w of tokenize(text)) {
    const i = lower.indexOf(w);
    if (i >= 0 && fold(name.slice(i, i + w.length)) === w) return [i, i + w.length];
  }
  return null;
}
