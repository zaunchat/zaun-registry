// Checks the generated data against what pages rely on: every bots.json row has its
// bots/<app id>.json, every list names only shown bots, every icon was copied to public/media/
// (and so ships), and no badge-like field is missing. Passes with no data (the empty state).
//   node scripts/data-check.mjs
import { existsSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SITE = fileURLToPath(new URL('..', import.meta.url));
const env = process.env.REGISTRY_DATA;
const DATA = resolve(env && env.length > 0 ? env : join(SITE, 'src', 'data', 'generated'));

if (!existsSync(join(DATA, 'manifest.json'))) {
  console.log('registry data: none (the site builds its empty state).');
  process.exit(0);
}
const read = (rel) => JSON.parse(readFileSync(join(DATA, rel), 'utf8'));
const problems = [];
const manifest = read('manifest.json');
if (manifest.spec !== 1) problems.push(`manifest.json: format ${manifest.spec}, expected 1`);

const bots = read('bots.json');
const ids = new Set(bots.map((b) => b.appId));
const origins = new Set(['official', 'community', 'third_party']);
for (const b of bots) {
  if (!existsSync(join(DATA, 'bots', `${b.appId}.json`))) problems.push(`${b.appId}: no bots/${b.appId}.json`);
  if (!origins.has(b.origin) || b.trust?.origin !== b.origin) problems.push(`${b.appId}: origin ${b.origin}`);
  if (!b.registry?.id || !b.publisher?.slug) problems.push(`${b.appId}: no registry id or publisher slug`);
  if (b.icon && !existsSync(join(SITE, 'public', b.icon))) problems.push(`${b.appId}: icon not in public/ (run npm run data:media)`);
}
const lists = [
  ['publishers.json', (r) => r.bots],
  ['categories.json', (r) => r.bots],
  ['collections.json', (r) => r.bots],
  ['advisories.json', (r) => r.bots],
];
for (const [file, botsOf] of lists) {
  for (const row of read(file)) {
    for (const id of botsOf(row)) if (!ids.has(id)) problems.push(`${file}: ${id} is not a shown bot`);
  }
}
const registryIds = new Set(read('registries.json').map((r) => r.id));
for (const b of bots) if (!registryIds.has(b.registry.id)) problems.push(`${b.appId}: unknown registry ${b.registry.id}`);

if (problems.length) {
  console.error(`${problems.length} registry data problem(s) in ${DATA}:`);
  for (const p of problems) console.error(`  ${p}`);
  process.exit(1);
}
console.log(`registry data: ${bots.length} bots from ${registryIds.size} registries, ${manifest.warnings.length} warnings.`);
