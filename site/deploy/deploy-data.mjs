// The marketplace deploy's data steps, shared by .github/workflows/deploy-site.yml and
// deploy/dry-run.sh, so the local run tests exactly what the workflow runs.
//
//   node deploy/deploy-data.mjs check     --config FILE --state URL_OR_DIR --commit SHA
//   node deploy/deploy-data.mjs aggregate --config FILE --state URL_OR_DIR --out DIR --work DIR
//                                         [--zreg PATH] [--first-deploy]
//   node deploy/deploy-data.mjs state     --work DIR --dist DIR --commit SHA
//   node deploy/deploy-data.mjs watch     --state URL_OR_DIR --alert-days N [--now UNIX]
//
// The config (deploy/registries.json) pins each registry to its key. Every key and id that
// still starts with REPLACE-WITH- is refused. A config with "production": true must also
// fetch every catalog over https and give each key inline, with its id.
//
// The state is what the last deploy published under <site>/deploy-state/: seen.json (the
// zreg serial file, verbatim) and state.json (the commit, and each source's serial, hash
// and expiry). It is read back from the live site, not from a cache: what the site shows is
// the only state there is, a failed run never changes it, and nothing else can write it.
// zreg aggregate --seen then refuses any catalog older than the one the site already shows.
// A missing state is refused unless --first-deploy is given and no state is live at all.
//
// Exit status: 0 done, 1 refused or failed (nothing to deploy), 2 (watch only) an alert.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(fileURLToPath(new URL('../..', import.meta.url)));
const STATE_DIR = 'deploy-state';
const STATE_BYTES_MAX = 1 << 20;
const CATALOG_BYTES_MAX = 16 << 20;
const PLACEHOLDER = /REPLACE-WITH-|PLACEHOLDER/i;
const B64URL = /^[A-Za-z0-9_-]+$/;
const NAME = /^[a-z0-9][a-z0-9-]{0,31}$/;
const KINDS = new Set(['official', 'community', 'third_party']);

const [command, ...rest] = process.argv.slice(2);
const opts = {};
for (let i = 0; i < rest.length; i++) {
  const flag = rest[i];
  if (!flag.startsWith('--')) fail(`unexpected argument ${flag}`);
  if (flag === '--first-deploy') opts.firstDeploy = true;
  else opts[flag.slice(2)] = rest[++i];
}

function fail(message, hint) {
  console.error(`deploy-data: ${message}`);
  if (hint) console.error(`  hint: ${hint}`);
  process.exit(1);
}

function need(name) {
  const v = opts[name];
  if (typeof v !== 'string' || v.length === 0) fail(`${command} needs --${name}`);
  return v;
}

const isUrl = (s) => /^https?:\/\//.test(s);

/** Reads and checks the config. Every refusal names the field to fix. */
function readConfig(file) {
  let c;
  try {
    c = JSON.parse(readFileSync(file, 'utf8'));
  } catch (e) {
    fail(`cannot read ${file}: ${e.message}`);
  }
  if (c.spec !== 1) fail(`${file}: spec must be 1`);
  if (!Array.isArray(c.sources) || c.sources.length === 0 || c.sources.length > 8) fail(`${file}: list 1 to 8 sources`);
  const prod = c.production === true;
  if (prod && !/^https:\/\/[^/]+\/(.*\/)?$/.test(c.site ?? '')) fail(`${file}: site must be the https address of the marketplace, ending in /`);
  for (const s of c.sources) {
    const at = `${file}: source ${JSON.stringify(s.name)}`;
    if (!NAME.test(s.name ?? '')) fail(`${at}: name must be 1-32 of a-z, 0-9 and -`);
    if (!KINDS.has(s.kind)) fail(`${at}: kind must be official, community or third_party`);
    for (const field of ['key', 'id']) {
      if (typeof s[field] === 'string' && PLACEHOLDER.test(s[field])) {
        fail(
          `${at}: ${field} is still a placeholder (${s[field]}), so nothing is built or deployed`,
          `Put the registry's real public key and id in ${file}; they come from its .pub file, made by zreg keygen.`,
        );
      }
    }
    if (typeof s.key !== 'string' || s.key.length === 0) fail(`${at}: key is missing`);
    if (typeof s.catalog !== 'string' || s.catalog.length === 0) fail(`${at}: catalog is missing`);
    if (prod) {
      if (!s.catalog.startsWith('https://')) fail(`${at}: a production catalog must be an https URL`);
      if (!B64URL.test(s.key) || s.key.length < 100) fail(`${at}: a production key must be the inline base64url key text`);
      if (!B64URL.test(s.id ?? '') || s.id.length !== 43) fail(`${at}: a production source needs its registry id (43 base64url characters)`);
    }
  }
  const names = c.sources.map((s) => s.name);
  if (new Set(names).size !== names.length) fail(`${file}: two sources share a name`);
  for (const kind of ['official', 'community']) {
    const n = c.sources.filter((s) => s.kind === kind).length;
    if (n > 1 || (prod && n !== 1)) fail(`${file}: ${prod ? 'production needs exactly one' : 'at most one'} ${kind} source`);
  }
  return c;
}

/** Bytes of a state or catalog file at a URL or path; null when it does not exist. */
async function fetchBytes(where, name, max) {
  if (!isUrl(where)) {
    const p = join(where, name);
    if (!existsSync(p)) return null;
    const b = readFileSync(p);
    if (b.length > max) fail(`${p} is larger than ${max} bytes`);
    return b;
  }
  if (!where.startsWith('https://')) fail(`${where}: only https is fetched`);
  // A unique query keeps a CDN from answering with a copy older than the live file.
  const url = `${where.replace(/\/?$/, '/')}${name}?run=${Date.now()}`;
  let res;
  for (let attempt = 1; ; attempt++) {
    try {
      res = await fetch(url, { cache: 'no-store', redirect: 'follow', signal: AbortSignal.timeout(30_000) });
      if (res.status < 500 || attempt === 3) break;
    } catch (e) {
      if (attempt === 3) fail(`cannot fetch ${url}: ${e.message}`, 'Nothing was deployed. The next run tries again.');
    }
    await new Promise((r) => setTimeout(r, 5_000 * attempt));
  }
  if (!res.url.startsWith('https://')) fail(`${url} redirected away from https`);
  if (res.status === 404) return null;
  if (!res.ok) fail(`${url}: HTTP ${res.status}`, 'Nothing was deployed. The next run tries again.');
  const b = Buffer.from(await res.arrayBuffer());
  if (b.length > max) fail(`${url} is larger than ${max} bytes`);
  return b;
}

const parseJson = (bytes, what) => {
  try {
    return JSON.parse(bytes.toString('utf8'));
  } catch (e) {
    return fail(`${what} is not JSON: ${e.message}`, 'The live deploy state is damaged; restore it, never delete it to get past this.');
  }
};

const sha3 = (b) => createHash('sha3-256').update(b).digest('hex');
const out = (k, v) => console.log(`${k}=${v}`);

// check: is there anything new to build? Prints key=value lines for $GITHUB_OUTPUT.
async function check() {
  const config = readConfig(need('config'));
  const commit = need('commit');
  const live = await fetchBytes(need('state'), 'state.json', STATE_BYTES_MAX);
  if (!live) return out('changed', 'true'), out('reason', 'no-live-state');
  const state = parseJson(live, 'state.json');
  if (state.commit !== commit) return out('changed', 'true'), out('reason', 'new-commit');
  for (const s of config.sources) {
    const known = (state.sources ?? []).find((x) => x.source === s.name);
    const bytes = await fetchBytes(s.catalog.replace(/[^/]*$/, ''), s.catalog.replace(/^.*\//, ''), CATALOG_BYTES_MAX);
    if (!known || !bytes || sha3(bytes) !== known.sha3 || (s.id && s.id !== known.registryId)) {
      return out('changed', 'true'), out('reason', `catalog-${s.name}`);
    }
  }
  out('changed', 'false');
  out('reason', 'unchanged');
}

// aggregate: verifies every source with zreg, against the live serials.
async function aggregate() {
  const config = readConfig(need('config'));
  const state = need('state');
  const work = resolve(need('work'));
  const data = resolve(need('out'));
  const zreg = resolve(opts.zreg ?? join(ROOT, 'target', 'release', 'zreg'));
  if (!existsSync(zreg)) fail(`${zreg} is missing`, 'Build it: cargo build --release --locked -p zreg');
  mkdirSync(work, { recursive: true });
  const seenFile = join(work, 'seen.json');
  const seen = await fetchBytes(state, 'seen.json', STATE_BYTES_MAX);
  if (seen) {
    parseJson(seen, 'seen.json');
    writeFileSync(seenFile, seen);
    console.log(`deploy-data: read the serials the live site shows from ${state}.`);
  } else {
    // Start from nothing: a serial file left in the work directory is not the live state.
    rmSync(seenFile, { force: true });
    const anyState = await fetchBytes(state, 'state.json', STATE_BYTES_MAX);
    if (!opts.firstDeploy || anyState) {
      fail(
        `${state} has no seen.json, so this run cannot tell whether a catalog went back in time`,
        anyState
          ? 'The live state is incomplete; restore it from the last good deploy.'
          : 'Only the very first deploy, before any state is live, may pass --first-deploy (the workflow input first-deploy).',
      );
    }
    console.log('deploy-data: first deploy: no serials are live yet; every catalog is accepted once.');
  }
  const args = ['aggregate', '--out', data, '--seen', seenFile];
  for (const s of config.sources) {
    args.push('--source', `${s.name}=${s.catalog}#${s.key}`, '--kind', `${s.name}=${s.kind}`);
  }
  // No --allow-expired, ever: an expired catalog stops the deploy and the live site stays.
  const r = spawnSync(zreg, args, { stdio: 'inherit' });
  if (r.error || r.status !== 0) fail(`zreg aggregate refused the sources (exit ${r.status ?? r.error?.message}); nothing is deployed`);
  const rows = JSON.parse(readFileSync(join(data, 'registries.json'), 'utf8'));
  const manifest = JSON.parse(readFileSync(join(data, 'manifest.json'), 'utf8'));
  const sources = config.sources.map((s) => {
    const row = rows.find((x) => x.source === s.name);
    const m = manifest.sources.find((x) => x.source === s.name);
    if (!row || !m) fail(`zreg aggregate wrote nothing for source ${s.name}`);
    if (s.id && s.id !== row.id) fail(`source ${s.name}: the key gives registry id ${row.id}, but the config says ${s.id}`, 'Copy key and id from the same .pub file.');
    return { source: s.name, registryId: row.id, serial: m.serial, sha3: m.sha3, expires: row.expires };
  });
  const record = { spec: 1, generatedAt: manifest.generatedAt, generatedBy: manifest.generatedBy, sources };
  writeFileSync(join(work, 'state.json'), `${JSON.stringify(record, null, 2)}\n`);
  for (const s of sources) console.log(`deploy-data: ${s.source} serial ${s.serial}, expires ${new Date(s.expires * 1000).toISOString()}`);
}

// state: adds the state the next run reads to the built site.
function state() {
  const work = resolve(need('work'));
  const dir = join(resolve(need('dist')), STATE_DIR);
  if (existsSync(dir)) fail(`${dir} already exists; a page may not use that path`);
  const s = JSON.parse(readFileSync(join(work, 'state.json'), 'utf8'));
  s.commit = need('commit');
  mkdirSync(dir, { recursive: true });
  copyFileSync(join(work, 'seen.json'), join(dir, 'seen.json'));
  // zreg writes the seen file 0600; Pages must serve this copy to the next run.
  chmodSync(join(dir, 'seen.json'), 0o644);
  writeFileSync(join(dir, 'state.json'), `${JSON.stringify(s, null, 2)}\n`);
  console.log(`deploy-data: wrote ${STATE_DIR}/seen.json and ${STATE_DIR}/state.json`);
}

// watch: alerts when a catalog expires within --alert-days. Exit 2 on an alert.
async function watch() {
  const days = Number(need('alert-days'));
  const now = Number(opts.now ?? Math.floor(Date.now() / 1000));
  const bytes = await fetchBytes(need('state'), 'state.json', STATE_BYTES_MAX);
  if (!bytes) fail(`no state.json at ${opts.state}`);
  const s = parseJson(bytes, 'state.json');
  let alert = false;
  for (const src of s.sources ?? []) {
    const left = (src.expires - now) / 86_400;
    const line = `${src.source}: catalog serial ${src.serial} expires in ${left.toFixed(1)} days (${new Date(src.expires * 1000).toISOString()})`;
    if (left < days) {
      alert = true;
      console.log(`::error title=Catalog expires soon::${line}. Its weekly re-sign has not run; run the registry's Publish workflow by hand.`);
    } else console.log(line);
  }
  process.exit(alert ? 2 : 0);
}

const commands = { check, aggregate, state, watch };
if (!commands[command]) fail(`unknown command ${command ?? '(none)'}; use check, aggregate, state or watch`);
await commands[command]();
