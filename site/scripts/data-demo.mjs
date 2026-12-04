// Builds zreg and aggregates the two demo catalogs (made by scripts/demo-registry.sh, signed
// with throwaway dev keys) into the site's generated data directory, then copies their
// pictures into public/media/. Nothing is rebuilt: if the demo is missing or its catalogs have
// expired, run scripts/demo-registry.sh again (about 30 seconds).
//   npm run data:demo
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { delimiter, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SITE = fileURLToPath(new URL('..', import.meta.url));
const ROOT = resolve(SITE, '..');
const DEMO = join(ROOT, 'target', 'demo');
const env = process.env.REGISTRY_DATA;
const OUT = resolve(env && env.length > 0 ? env : join(SITE, 'src', 'data', 'generated'));
const PATH = [join(homedir(), '.cargo', 'bin'), process.env.PATH ?? ''].join(delimiter);

function run(cmd, args, cwd) {
  const r = spawnSync(cmd, args, { cwd, stdio: 'inherit', env: { ...process.env, PATH } });
  if (r.error) throw r.error;
  if (r.status !== 0) process.exit(r.status ?? 1);
}

const sources = [
  ['official', 'official-catalog', 'dev-official-registry.key.pub'],
  ['community', 'community-catalog', 'dev-community-registry.key.pub'],
];
for (const [, dir, key] of sources) {
  for (const f of [join(DEMO, dir, 'catalog.json'), join(DEMO, 'keys', key)]) {
    if (!existsSync(f)) {
      console.error(`data:demo: ${f} is missing. Run scripts/demo-registry.sh first.`);
      process.exit(1);
    }
  }
}

run('cargo', ['build', '--offline', '--quiet', '-p', 'zreg'], ROOT);
const args = ['aggregate', '--out', OUT];
for (const [name, dir, key] of sources) {
  // An args array, not a shell string: the "#" before the key stays literal.
  args.push('--source', `${name}=${join(DEMO, dir, 'catalog.json')}#${join(DEMO, 'keys', key)}`);
  args.push('--kind', `${name}=${name}`);
}
run(join(ROOT, 'target', 'debug', 'zreg'), args, ROOT);
run(process.execPath, [join(SITE, 'scripts', 'data-media.mjs')], SITE);
