// Builds the site in an isolated copy under target/perf/<label>/site, so a large or synthetic
// dataset never touches the working site's dist/, public/media/ or src/data/generated/ (other
// people may be building there). Then runs the gate in the copy: npm run build (timed), npm
// test, npm run check. Writes target/perf/<label>/build.json for perf-run.mjs.
//
//   node scripts/perf-build.mjs --label synthetic-5000 --data ../target/synthetic/data-5000
//   node scripts/perf-build.mjs --label demo                 (the site's own src/data/generated)
//   node scripts/perf-build.mjs --label empty --data none    (no data: the empty state)
//   add --no-check to skip `astro check`, --no-test to skip `npm test`
import { spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, symlinkSync, writeFileSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SITE = fileURLToPath(new URL('..', import.meta.url));
const ROOT = resolve(SITE, '..');
const arg = (name, dflt) => {
  const i = process.argv.indexOf(`--${name}`);
  return i > 0 ? process.argv[i + 1] : dflt;
};
const label = arg('label', 'demo');
if (!/^[a-z0-9-]+$/.test(label)) throw new Error('--label: lowercase letters, digits and dashes');
const dataArg = arg('data', '');
const WORK = join(ROOT, 'target', 'perf', label);
const COPY = join(WORK, 'site');
const TMP = join(ROOT, 'target', 'tmp');
mkdirSync(TMP, { recursive: true });

// Fresh copy of the site's sources (not node_modules, dist, caches or generated media).
rmSync(COPY, { recursive: true, force: true });
mkdirSync(COPY, { recursive: true });
const SKIP = new Set(['node_modules', 'dist', '.astro', 'media']);
cpSync(SITE, COPY, {
  recursive: true,
  filter: (src) => {
    const rel = relative(SITE, src);
    if (rel === '') return true;
    const top = rel.split('/')[0];
    if (top === 'node_modules' || top === 'dist' || top === '.astro') return false;
    if (rel === join('public', 'media')) return false;
    if (rel.startsWith(join('src', 'data', 'generated'))) return dataArg === '';
    return !SKIP.has(rel);
  },
});
symlinkSync(join(SITE, 'node_modules'), join(COPY, 'node_modules'));
// Pages may import from the repository (../../schemas/…): make the copy's parent look like it.
for (const name of readdirSync(ROOT)) {
  if (name === 'site' || name === 'target' || name.startsWith('.')) continue;
  const link = join(WORK, name);
  rmSync(link, { recursive: false, force: true });
  symlinkSync(join(ROOT, name), link);
}

// The copy carries public/wasm/ from the site: do not rebuild the verifier (a cold cargo build
// in the copy) inside the timed build step.
const env = { ...process.env, TMPDIR: TMP, WASM_BUILD: 'skip' };
if (dataArg === 'none') delete env.REGISTRY_DATA;
else if (dataArg !== '') env.REGISTRY_DATA = resolve(SITE, dataArg);

function step(name, cmd, args) {
  const t0 = performance.now();
  // GNU time, when present, reports the peak memory of the whole step.
  const gnuTime = ['/usr/bin/time', '/run/current-system/sw/bin/time'].find((p) => existsSync(p));
  const timed = gnuTime ? [gnuTime, ['-f', 'PEAK_RSS_KB=%M', cmd, ...args]] : [cmd, args];
  const r = spawnSync(timed[0], timed[1], { cwd: COPY, env, stdio: ['ignore', 'pipe', 'pipe'], encoding: 'utf8', maxBuffer: 1 << 28 });
  const ms = Math.round(performance.now() - t0);
  const out = `${r.stdout ?? ''}${r.stderr ?? ''}`;
  const rss = Number(out.match(/PEAK_RSS_KB=(\d+)/)?.[1] ?? 0);
  writeFileSync(join(WORK, `${name}.log`), out);
  const ok = !r.error && r.status === 0;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name} (${(ms / 1000).toFixed(1)} s)${ok ? '' : `: see ${relative(ROOT, join(WORK, `${name}.log`))}`}`);
  if (!ok) console.log(out.split('\n').slice(-25).join('\n'));
  return { ok, ms, rssMB: Math.round(rss / 1024) };
}

const build = step('build', 'npm', ['run', 'build']);
const result = { label, data: env.REGISTRY_DATA ?? (dataArg === 'none' ? null : 'src/data/generated'), buildMs: build.ms, buildPeakMB: build.rssMB, ok: build.ok };
if (build.ok && !process.argv.includes('--no-test')) result.test = step('test', 'npm', ['test']).ok;
if (build.ok && !process.argv.includes('--no-check')) result.check = step('check', 'npm', ['run', 'check']).ok;

// Totals for the report.
const walk = (dir) => readdirSync(dir).flatMap((f) => (statSync(join(dir, f)).isDirectory() ? walk(join(dir, f)) : [join(dir, f)]));
if (build.ok) {
  const files = walk(join(COPY, 'dist'));
  result.distFiles = files.length;
  result.distBytes = files.reduce((n, f) => n + statSync(f).size, 0);
  result.pages = files.filter((f) => f.endsWith('.html')).length;
  result.mediaBytes = files.filter((f) => f.includes(`${'/'}media${'/'}`)).reduce((n, f) => n + statSync(f).size, 0);
  const dataDir = env.REGISTRY_DATA ?? join(COPY, 'src', 'data', 'generated');
  if (existsSync(join(dataDir, 'bots.json'))) result.bots = JSON.parse(readFileSync(join(dataDir, 'bots.json'), 'utf8')).length;
}
writeFileSync(join(WORK, 'build.json'), `${JSON.stringify(result, null, 2)}\n`);
console.log(JSON.stringify(result));
process.exit(build.ok && result.test !== false && result.check !== false ? 0 : 1);
