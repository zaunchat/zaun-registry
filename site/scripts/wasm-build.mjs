// Builds the browser verifier (crates/zaun-registry-wasm) into public/wasm/, for /verify/.
//
//   node scripts/wasm-build.mjs              build it, or fail
//   node scripts/wasm-build.mjs --optional   build it when the tools are here, else say so and
//                                            exit 0 (the page then says the checker is missing)
//   WASM_BUILD=skip                          do nothing and keep public/wasm/ as it is (for
//                                            copies of the site, such as perf-build.mjs makes)
//
// `npm run build` runs it with --optional first (prebuild). A failed or skipped build leaves
// public/wasm/ untouched; a deploy sets REQUIRE_VERIFIER=1 so a missing checker fails `npm test`.
//
// Steps: cargo build --release --locked --target wasm32-unknown-unknown (size-tuned through
// CARGO_PROFILE_* variables, so Cargo.toml is untouched), wasm-bindgen --target web (the exact version the
// workspace pins), wasm-opt -Oz when binaryen is on PATH or `nix shell nixpkgs#binaryen` works,
// then both files named by content hash. public/wasm/manifest.json names them; the page reads
// it at build time. Nothing here is fetched at run time from anywhere but the site itself.
//
// Tools: rustup target wasm32-unknown-unknown; wasm-bindgen from $WASM_BINDGEN, else
// <repo>/target/tools/bin/wasm-bindgen, else PATH; wasm-opt from $WASM_OPT, PATH or nix.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync, readdirSync, renameSync } from 'node:fs';
import { homedir } from 'node:os';
import { delimiter, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SITE = fileURLToPath(new URL('..', import.meta.url));
const ROOT = resolve(SITE, '..');
const OUT = join(SITE, 'public', 'wasm');
const STAGE = join(ROOT, 'target', 'wasm-pkg');
const CRATE = 'zaun-registry-wasm';
const STEM = 'zaun_registry_wasm';
const optional = process.argv.includes('--optional');
if (process.env.WASM_BUILD === 'skip') {
  console.log('wasm-build: skipped (WASM_BUILD=skip); public/wasm/ is kept as it is.');
  process.exit(0);
}
const PATH = [join(homedir(), '.cargo', 'bin'), process.env.PATH ?? ''].join(delimiter);
const env = {
  ...process.env,
  PATH,
  // Size over speed: the verifier runs once per file, and every byte crosses slow networks.
  CARGO_PROFILE_RELEASE_OPT_LEVEL: 'z',
  CARGO_PROFILE_RELEASE_LTO: 'true',
  CARGO_PROFILE_RELEASE_CODEGEN_UNITS: '1',
  CARGO_PROFILE_RELEASE_PANIC: 'abort',
};

function give_up(why) {
  if (optional) {
    console.log(`wasm-build: skipped (${why}). /verify/ will say the checker is not in this build.`);
    process.exit(0);
  }
  console.error(`wasm-build: ${why}`);
  process.exit(1);
}

function run(cmd, args, opts = {}) {
  const r = spawnSync(cmd, args, { cwd: ROOT, env, stdio: opts.quiet ? 'pipe' : 'inherit', encoding: 'utf8' });
  return r;
}

const found = (cmd, args = ['--version']) => {
  const r = run(cmd, args, { quiet: true });
  return !r.error && r.status === 0;
};

// The CLI must match the crate version in Cargo.lock exactly, or the glue is wrong.
const lockFile = join(ROOT, 'Cargo.lock');
if (!existsSync(lockFile)) give_up(`${lockFile} is missing (the site is not inside the zaun-registry repository)`);
const lock = readFileSync(lockFile, 'utf8');
const want = lock.match(/name = "wasm-bindgen"\nversion = "([^"]+)"/)?.[1];
if (!want) give_up('Cargo.lock does not pin wasm-bindgen');
const bindgen = [process.env.WASM_BINDGEN, join(ROOT, 'target', 'tools', 'bin', 'wasm-bindgen'), 'wasm-bindgen'].find(
  (c) => c && found(c),
);
if (!bindgen) give_up(`wasm-bindgen ${want} is not installed (expected target/tools/bin/wasm-bindgen)`);
const have = run(bindgen, ['--version'], { quiet: true }).stdout.trim().split(/\s+/).pop();
if (have !== want) give_up(`wasm-bindgen is ${have}; Cargo.lock pins ${want}`);

const targets = run('rustup', ['target', 'list', '--installed'], { quiet: true });
if (targets.error || !targets.stdout.includes('wasm32-unknown-unknown')) {
  give_up('the wasm32-unknown-unknown target is not installed (rustup target add wasm32-unknown-unknown)');
}

console.log('wasm-build: cargo build --release --locked --target wasm32-unknown-unknown');
// --locked: build exactly what Cargo.lock pins, never a newer resolution (a deploy fetches
// with CARGO_NET_OFFLINE=false; a stale lock then fails instead of being rewritten).
const cargoArgs = ['build', '--release', '--locked', '--target', 'wasm32-unknown-unknown', '-p', CRATE];
if (process.env.CARGO_NET_OFFLINE !== 'false') cargoArgs.push('--offline');
const built = run('cargo', cargoArgs);
if (built.error || built.status !== 0) give_up('cargo build failed');
const raw = join(ROOT, 'target', 'wasm32-unknown-unknown', 'release', `${STEM}.wasm`);
if (!existsSync(raw)) give_up(`${raw} was not produced`);

rmSync(STAGE, { recursive: true, force: true });
mkdirSync(STAGE, { recursive: true });
const bg = run(bindgen, ['--target', 'web', '--no-typescript', '--out-dir', STAGE, raw]);
if (bg.error || bg.status !== 0) give_up('wasm-bindgen failed');
const wasmIn = join(STAGE, `${STEM}_bg.wasm`);
const jsIn = join(STAGE, `${STEM}.js`);

// The features Rust enables by default for wasm32 (wasm-bindgen strips the features section).
const FEATURES = [
  '--enable-bulk-memory',
  '--enable-bulk-memory-opt',
  '--enable-nontrapping-float-to-int',
  '--enable-sign-ext',
  '--enable-mutable-globals',
  '--enable-reference-types',
  '--enable-multivalue',
];
const optArgs = ['-Oz', ...FEATURES, wasmIn, '-o', `${wasmIn}.opt`];
let optimizer = 'none';
const viaNix = () => found('nix', ['--version']) && run('nix', ['shell', 'nixpkgs#binaryen', '-c', 'wasm-opt', ...optArgs]);
let opt;
if (process.env.WASM_OPT && found(process.env.WASM_OPT)) opt = run(process.env.WASM_OPT, optArgs);
else if (found('wasm-opt')) opt = run('wasm-opt', optArgs);
else opt = viaNix();
if (opt && !opt.error && opt.status === 0 && existsSync(`${wasmIn}.opt`)) {
  renameSync(`${wasmIn}.opt`, wasmIn);
  optimizer = 'wasm-opt -Oz';
} else {
  console.log('wasm-build: wasm-opt is not available; shipping the unoptimised module.');
}

const hash = (buf) => createHash('sha256').update(buf).digest('hex').slice(0, 12);
const wasm = readFileSync(wasmIn);
const js = readFileSync(jsIn, 'utf8');
// The glue never fetches its default `<stem>_bg.wasm`: the page passes the hashed URL to init.
const wasmName = `${STEM}_bg.${hash(wasm)}.wasm`;
const jsName = `${STEM}.${hash(js)}.js`;

rmSync(OUT, { recursive: true, force: true });
mkdirSync(OUT, { recursive: true });
writeFileSync(join(OUT, wasmName), wasm);
writeFileSync(join(OUT, jsName), js);
const manifest = {
  js: jsName,
  wasm: wasmName,
  jsBytes: Buffer.byteLength(js),
  wasmBytes: wasm.length,
  wasmBindgen: want,
  optimizer,
};
writeFileSync(join(OUT, 'manifest.json'), `${JSON.stringify(manifest, null, 2)}\n`);
for (const f of readdirSync(OUT)) console.log(`wasm-build: public/wasm/${f}`);
console.log(`wasm-build: ${(wasm.length / 1024).toFixed(1)} KiB wasm (${optimizer}), ${(manifest.jsBytes / 1024).toFixed(1)} KiB glue.`);
