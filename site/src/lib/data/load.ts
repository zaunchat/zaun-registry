// Reads the generated data directory at build time (Node only; never ship this to a browser).
// The directory is what `zreg aggregate` wrote after verifying every source; the site trusts
// nothing else. A missing directory is the empty state. A directory that exists but is not a
// complete, current dataset fails the build loudly, so a broken run never ships as "no bots".
// The site has no Node type definitions (see ./node-fs.d.ts), so `process` is reached through
// globalThis and paths are joined by hand: the build runs on POSIX paths and Windows alike.
import { existsSync, readFileSync } from 'node:fs';
import type { DataManifest } from '../types';

const proc = (globalThis as { process?: { env: Record<string, string | undefined>; cwd(): string } }).process;

const join = (...parts: string[]): string => parts.join('/').replace(/\/+/g, '/');
const absolute = (p: string): boolean => p.startsWith('/') || /^[A-Za-z]:[\\/]/.test(p);

/** The data format version this site reads (manifest.json `spec`). */
export const DATA_SPEC = 1;

/** The generated directory: $REGISTRY_DATA, else src/data/generated under the site root.
 * Astro runs from the site directory (npm scripts do), so the default is relative to it. */
export function dataDir(): string {
  const cwd = proc?.cwd() ?? '.';
  const env = proc?.env.REGISTRY_DATA;
  if (env && env.length > 0) return absolute(env) ? env : join(cwd, env);
  return join(cwd, 'src', 'data', 'generated');
}

const cache = new Map<string, unknown>();

function readJson<T>(rel: string): T {
  const file = join(dataDir(), rel);
  try {
    return JSON.parse(readFileSync(file, 'utf8')) as T;
  } catch (e) {
    throw new Error(`registry data: cannot read ${file}: ${(e as Error).message}. Run \`npm run data:demo\` or \`zreg aggregate\` again, or remove the directory for an empty site.`);
  }
}

let manifestMemo: DataManifest | null | undefined;

/** manifest.json, or null when there is no data directory. Throws when the directory exists
 * but was not written by a compatible `zreg aggregate`. */
export function loadManifest(): DataManifest | null {
  if (manifestMemo !== undefined) return manifestMemo;
  const dir = dataDir();
  if (!existsSync(dir) || !existsSync(join(dir, 'manifest.json'))) {
    if (existsSync(dir) && existsSync(join(dir, 'bots.json'))) {
      throw new Error(`registry data: ${dir} has no manifest.json; it is not a complete zreg aggregate output.`);
    }
    manifestMemo = null;
    return null;
  }
  const m = readJson<DataManifest>('manifest.json');
  if (m.spec !== DATA_SPEC || !m.generatedBy?.startsWith('zreg aggregate')) {
    throw new Error(`registry data: ${dir}/manifest.json is format ${String(m.spec)} from "${m.generatedBy}"; this site reads format ${DATA_SPEC}. Rebuild zreg and aggregate again.`);
  }
  manifestMemo = m;
  return m;
}

/** A top-level file of the dataset (memoized), or `empty` when there is no data. */
export function load<T>(rel: string, empty: T): T {
  if (loadManifest() === null) return empty;
  if (!cache.has(rel)) cache.set(rel, readJson<T>(rel));
  return cache.get(rel) as T;
}

/** bots/<appId>.json, or undefined when it does not exist. App ids are checked first, so a
 * route parameter can never name a file outside the directory. */
export function loadBot<T>(appId: string): T | undefined {
  if (loadManifest() === null) return undefined;
  if (!/^[a-z0-9-]+(\.[a-z0-9-]+)+$/.test(appId)) return undefined;
  const rel = `bots/${appId}.json`;
  if (!existsSync(join(dataDir(), rel))) return undefined;
  if (!cache.has(rel)) cache.set(rel, readJson<T>(rel));
  return cache.get(rel) as T;
}
