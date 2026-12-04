// Checks the trust vocabulary (src/lib/trust.ts) against spec/trust-signals.md's rules:
// every row signal has its own text for every state it can render in, absent and
// not-applicable text never repeats the present-state meaning, no row is Integrity (an install
// step) or Reproducible build (reserved), and no copy promises safety.
//   node scripts/check-trust.mjs
const { SIGNALS, SIGNAL_ORDER, STATES_FOR, meaningFor, INSTALL_CHECK } = await import('../src/lib/trust.ts');

const problems = [];
const anchors = new Set();
for (const [key, info] of Object.entries(SIGNALS)) {
  if (anchors.has(info.anchor)) problems.push(`${key}: duplicate anchor ${info.anchor}`);
  anchors.add(info.anchor);
}
for (const key of SIGNAL_ORDER) {
  if (key === 'integrity') problems.push('integrity must not be a trust row (spec: part of the install step)');
  if (/reproducible/i.test(key)) problems.push('Reproducible build is reserved and must not be shown');
  const states = STATES_FOR[key];
  if (!states) problems.push(`${key}: no STATES_FOR entry`);
  const present = SIGNALS[key].meaning;
  for (const state of states ?? []) {
    const text = meaningFor(key, state);
    if (!text?.trim()) problems.push(`${key}/${state}: no meaning`);
    if (state !== 'present' && text === present) problems.push(`${key}/${state}: reuses the present-state meaning`);
  }
  if (states?.includes('na') && SIGNALS[key].naMeaning === undefined) problems.push(`${key}: can be na but has no naMeaning`);
}
const all = [INSTALL_CHECK, ...Object.values(SIGNALS).flatMap((i) => [i.name, i.absent, i.meaning, i.absentMeaning, i.naMeaning ?? ''])];
for (const text of all) {
  // "safe" may appear only when saying what a signal does not mean.
  if (/\b(trusted|verified safe|guaranteed)\b/i.test(text)) problems.push(`promissory wording: "${text}"`);
  if (/\bsafe\b/i.test(text) && !/\b(not|nothing|no)\b/i.test(text)) problems.push(`"safe" without a negation: "${text}"`);
}

// The built pages and llms.txt: "no mark means a bot is safe" reads as a promise that an
// unmarked bot is safe. Say "none of these marks means a bot is safe" instead.
const { existsSync, readdirSync, readFileSync, statSync } = await import('node:fs');
const { join } = await import('node:path');
const DIST = new URL('../dist/', import.meta.url).pathname;
const walk = (dir) => readdirSync(dir).flatMap((f) => (statSync(join(dir, f)).isDirectory() ? walk(join(dir, f)) : [join(dir, f)]));
if (existsSync(DIST)) {
  for (const f of walk(DIST).filter((f) => /\.(html|txt)$/.test(f))) {
    const text = readFileSync(f, 'utf8');
    const m = /\bno (mark|badge|signal)s? means\b[^.<]*/i.exec(text);
    if (m) problems.push(`${f.slice(DIST.length)}: reads as a safety promise: "${m[0]}"`);
  }
}

if (problems.length) {
  console.error(`${problems.length} trust copy problem(s):`);
  for (const p of problems) console.error(`  ${p}`);
  process.exit(1);
}
console.log(`trust copy: ${SIGNAL_ORDER.length} row signals, every state has its own meaning.`);
