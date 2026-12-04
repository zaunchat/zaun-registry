// Text normalisation shared by the index builder (build time) and the scorer (browser).
// Pure functions with no DOM and no build-time imports, so `node --test` runs them directly.

/** Lower case, with accents removed: "Café" → "cafe". */
export function fold(s: string): string {
  return s.normalize('NFKD').replace(/\p{M}+/gu, '').toLowerCase();
}

/** Words of a text: folded, split on anything that is not a letter or digit. */
export function tokenize(s: string): string[] {
  return fold(s)
    .split(/[^\p{L}\p{N}]+/u)
    .filter((t) => t.length > 0);
}

/** Trigrams of a token, with a start marker so prefixes weigh a little more: "poll" →
 * ["^po", "pol", "oll"]. Tokens shorter than two letters have none. */
export function trigrams(token: string): string[] {
  if (token.length < 2) return [];
  const t = `^${token}`;
  const out: string[] = [];
  for (let i = 0; i + 3 <= t.length; i++) out.push(t.slice(i, i + 3));
  return out;
}

/** Edit distance with adjacent transpositions (optimal string alignment), giving up early
 * once it exceeds `max`. Returns max + 1 when it does. */
export function editDistance(a: string, b: string, max: number): number {
  if (Math.abs(a.length - b.length) > max) return max + 1;
  const n = b.length;
  let prev2: number[] = [];
  let prev: number[] = Array.from({ length: n + 1 }, (_, j) => j);
  for (let i = 1; i <= a.length; i++) {
    const cur: number[] = [i];
    let rowMin = i;
    for (let j = 1; j <= n; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      let v = Math.min((prev[j] ?? 0) + 1, (cur[j - 1] ?? 0) + 1, (prev[j - 1] ?? 0) + cost);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) v = Math.min(v, (prev2[j - 2] ?? 0) + 1);
      cur.push(v);
      if (v < rowMin) rowMin = v;
    }
    if (rowMin > max) return max + 1;
    prev2 = prev;
    prev = cur;
  }
  const d = prev[n] ?? max + 1;
  return d > max ? max + 1 : d;
}

/** How many typos a query word of this length may contain. */
export function typoBudget(length: number): number {
  if (length < 4) return 0;
  if (length < 8) return 1;
  return 2;
}
