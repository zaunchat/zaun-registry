// A minimal Chrome DevTools Protocol client over Node's built-in WebSocket: launch headless
// Chromium, open a target, send commands, wait for events. No dependencies.
//
// Chromium is found from $CHROMIUM, then PATH (chromium, chromium-browser, google-chrome), then
// `nix build nixpkgs#chromium`. Its profile lives under target/perf/profile and is removed on
// close, so nothing is left in /tmp.
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(fileURLToPath(new URL('../..', import.meta.url)));

function findChromium() {
  const candidates = [process.env.CHROMIUM, 'chromium', 'chromium-browser', 'google-chrome'].filter(Boolean);
  for (const c of candidates) {
    const r = spawnSync(c, ['--version'], { encoding: 'utf8' });
    if (!r.error && r.status === 0) return c;
  }
  const nix = spawnSync('nix', ['build', '--no-link', '--print-out-paths', 'nixpkgs#chromium'], { encoding: 'utf8' });
  if (!nix.error && nix.status === 0) return join(nix.stdout.trim().split('\n').pop(), 'bin', 'chromium');
  throw new Error('No Chromium found. Set CHROMIUM=/path/to/chromium.');
}

/** Launches headless Chromium; resolves to a Browser with newPage() and close(). */
/** `insecure` accepts self-signed certificates (only for the smoke test's local https server). */
export async function launch({ width = 1440, height = 900, insecure = false } = {}) {
  // CDP_HTTP=http://127.0.0.1:PORT: use a browser that is already running (for example one
  // started by a machine's own isolated QA script) instead of launching one. It is left running.
  if (process.env.CDP_HTTP) return attach(process.env.CDP_HTTP.replace(/\/$/, ''), insecure);
  const bin = findChromium();
  const profile = join(ROOT, 'target', 'perf', 'profile', String(process.pid));
  mkdirSync(profile, { recursive: true });
  const proc = spawn(bin, [
    '--headless=new',
    '--remote-debugging-port=0',
    `--user-data-dir=${profile}`,
    `--window-size=${width},${height}`,
    '--no-first-run',
    '--no-default-browser-check',
    '--disable-extensions',
    '--disable-background-networking',
    '--disable-component-update',
    '--disable-sync',
    '--mute-audio',
    ...(insecure ? ['--ignore-certificate-errors'] : []),
    'about:blank',
  ], { stdio: ['ignore', 'ignore', 'pipe'], env: { ...process.env, TMPDIR: join(ROOT, 'target', 'tmp') } });
  const wsUrl = await new Promise((ok, fail) => {
    let buf = '';
    const t = setTimeout(() => fail(new Error('Chromium did not start')), 30000);
    proc.stderr.on('data', (d) => {
      buf += d;
      const m = buf.match(/DevTools listening on (ws:\/\/\S+)/);
      if (m) {
        clearTimeout(t);
        ok(m[1]);
      }
    });
    proc.on('exit', (code) => fail(new Error(`Chromium exited (${code}): ${buf.slice(-400)}`)));
  });
  const http = wsUrl.replace(/^ws/, 'http').replace(/\/devtools\/browser\/.*$/, '');
  return {
    version: spawnSync(bin, ['--version'], { encoding: 'utf8' }).stdout.trim(),
    async newPage() {
      const res = await fetch(`${http}/json/new?about:blank`, { method: 'PUT' });
      const { webSocketDebuggerUrl, id } = await res.json();
      const page = await connect(webSocketDebuggerUrl);
      page.close = async () => {
        page.ws.close();
        await fetch(`${http}/json/close/${id}`).catch(() => {});
      };
      return page;
    },
    async close() {
      proc.kill('SIGTERM');
      await new Promise((r) => (proc.exitCode !== null ? r() : proc.on('exit', r)));
      rmSync(profile, { recursive: true, force: true });
    },
  };
}

/** A browser someone else started: new pages are opened and closed in it, the browser stays.
 *  `insecure` accepts the local test server's certificate on each page instead of by flag. */
async function attach(http, insecure) {
  const info = await (await fetch(`${http}/json/version`)).json();
  return {
    version: info.Browser ?? 'attached',
    async newPage() {
      const res = await fetch(`${http}/json/new?about:blank`, { method: 'PUT' });
      const { webSocketDebuggerUrl, id } = await res.json();
      const page = await connect(webSocketDebuggerUrl);
      if (insecure) await page.send('Security.setIgnoreCertificateErrors', { ignore: true });
      page.close = async () => {
        page.ws.close();
        await fetch(`${http}/json/close/${id}`).catch(() => {});
      };
      return page;
    },
    async close() {},
  };
}

/** Connects to one target. `send(method, params)`, `on(event, fn)`, `wait(event, pred, ms)`. */
export async function connect(url) {
  const ws = new WebSocket(url);
  await new Promise((ok, fail) => {
    ws.addEventListener('open', ok, { once: true });
    ws.addEventListener('error', fail, { once: true });
  });
  let next = 0;
  const calls = new Map();
  const listeners = new Map();
  ws.addEventListener('message', (e) => {
    const msg = JSON.parse(String(e.data));
    if (msg.id !== undefined) {
      const c = calls.get(msg.id);
      calls.delete(msg.id);
      if (msg.error) c?.fail(new Error(`${c.method}: ${msg.error.message}`));
      else c?.ok(msg.result);
    } else for (const fn of listeners.get(msg.method) ?? []) fn(msg.params, msg.sessionId);
  });
  const on = (event, fn) => {
    if (!listeners.has(event)) listeners.set(event, new Set());
    listeners.get(event).add(fn);
    return () => listeners.get(event).delete(fn);
  };
  return {
    ws,
    on,
    /** A command; `sessionId` addresses a child target (a worker) attached with flatten. */
    send(method, params = {}, sessionId = undefined) {
      const id = ++next;
      ws.send(JSON.stringify(sessionId ? { id, method, params, sessionId } : { id, method, params }));
      return new Promise((ok, fail) => calls.set(id, { ok, fail, method }));
    },
    wait(event, pred = () => true, ms = 60000) {
      return new Promise((ok, fail) => {
        const t = setTimeout(() => {
          off();
          fail(new Error(`timed out waiting for ${event}`));
        }, ms);
        const off = on(event, (p) => {
          if (pred(p)) {
            clearTimeout(t);
            off();
            ok(p);
          }
        });
      });
    },
    async eval(expression) {
      const r = await this.send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
      if (r.exceptionDetails) throw new Error(`${expression.slice(0, 60)}: ${r.exceptionDetails.exception?.description ?? r.exceptionDetails.text}`);
      return r.result.value;
    },
  };
}
