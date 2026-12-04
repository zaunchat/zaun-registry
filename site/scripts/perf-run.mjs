// Measures a built site in headless Chromium over CDP, the way a phone on a slow network sees
// it: LCP, CLS and TBT per page, plus opening search, with Lighthouse's "slow 4G" network
// (562.5 ms request latency, 1,474.56 kbit/s down, 675 kbit/s up) and 4x CPU slowdown, cold
// cache, 375x812 at DPR 2. The site is served as GitHub Pages serves it (gzip, base path).
//
//   node scripts/perf-run.mjs --label synthetic-5000 [--runs 3] [--no-throttle] [--only home,browse]
//     reads target/perf/<label>/site/dist (perf-build.mjs), writes target/perf/<label>/perf.json
//
// A page that does not exist is reported as "not built", never given a number. TBT here is the
// blocking time of long tasks from first contentful paint until 5 s of quiet (Lighthouse
// stops at time-to-interactive, which is about the same on a static page).
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { launch } from './perf-cdp.mjs';
import { serve } from './perf-serve.mjs';

const SITE = fileURLToPath(new URL('..', import.meta.url));
const ROOT = resolve(SITE, '..');
const arg = (name, dflt) => {
  const i = process.argv.indexOf(`--${name}`);
  return i > 0 ? process.argv[i + 1] : dflt;
};
const label = arg('label', 'demo');
const RUNS = Number(arg('runs', '3'));
const throttle = !process.argv.includes('--no-throttle');
// --only home,browse: measure just these pages, and skip search and the verify check.
const only = arg('only', '') ? new Set(arg('only', '').split(',')) : null;
const WORK = join(ROOT, 'target', 'perf', label);
const DIST = resolve(arg('dist', join(WORK, 'site', 'dist')));
const DATA = (() => {
  try {
    return JSON.parse(readFileSync(join(WORK, 'build.json'), 'utf8')).data;
  } catch {
    return null;
  }
})();

// The first bot (by app id) for the detail page.
let firstBot = null;
try {
  const dataDir = DATA && DATA !== 'src/data/generated' ? DATA : join(WORK, 'site', 'src', 'data', 'generated');
  firstBot = JSON.parse(readFileSync(join(dataDir, 'bots.json'), 'utf8'))[0]?.appId ?? null;
} catch {
  firstBot = null;
}
const firstCategory = (() => {
  try {
    const dataDir = DATA && DATA !== 'src/data/generated' ? DATA : join(WORK, 'site', 'src', 'data', 'generated');
    return JSON.parse(readFileSync(join(dataDir, 'categories.json'), 'utf8'))
      .sort((a, b) => b.bots.length - a.bots.length)[0]?.slug ?? null;
  } catch {
    return null;
  }
})();

const ROUTES = [
  ['home', ''],
  ['browse', 'bots/'],
  ['detail', firstBot ? `bots/${firstBot}/` : null],
  ['largest category', firstCategory ? `categories/${firstCategory}/` : null],
  ['verify', 'verify/'],
].filter(([name]) => !only || only.has(name));

const OBSERVE = `(() => {
  const p = (window.__perf = { lcp: 0, cls: 0, fcp: 0, long: [] });
  new PerformanceObserver((l) => { for (const e of l.getEntries()) p.lcp = e.startTime; }).observe({ type: 'largest-contentful-paint', buffered: true });
  new PerformanceObserver((l) => { for (const e of l.getEntries()) if (!e.hadRecentInput) p.cls += e.value; }).observe({ type: 'layout-shift', buffered: true });
  new PerformanceObserver((l) => { for (const e of l.getEntries()) if (e.name === 'first-contentful-paint') p.fcp = e.startTime; }).observe({ type: 'paint', buffered: true });
  new PerformanceObserver((l) => { for (const e of l.getEntries()) p.long.push([e.startTime, e.duration]); }).observe({ type: 'longtask', buffered: true });
})()`;

const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  return s.length ? s[Math.floor((s.length - 1) / 2)] : null;
};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function openPage(browser) {
  const page = await browser.newPage();
  await page.send('Page.enable');
  await page.send('Network.enable');
  await page.send('Runtime.enable');
  await page.send('Network.setCacheDisabled', { cacheDisabled: true });
  await page.send('Emulation.setDeviceMetricsOverride', { width: 375, height: 812, deviceScaleFactor: 2, mobile: true });
  if (throttle) {
    await page.send('Network.emulateNetworkConditions', { offline: false, latency: 562.5, downloadThroughput: (1474.56 * 1024) / 8, uploadThroughput: (675 * 1024) / 8 });
    await page.send('Emulation.setCPUThrottlingRate', { rate: 4 });
  }
  await page.send('Page.addScriptToEvaluateOnNewDocument', { source: OBSERVE });
  const net = { bytes: 0, requests: 0, byType: {}, since: 0, after: 0, decoded: {}, script: 0, scriptAfter: 0 };
  page.on('Network.dataReceived', (p) => {
    net.decoded[p.requestId] = (net.decoded[p.requestId] ?? 0) + p.dataLength;
  });
  // Workers (the verifier's) fetch on their own target: throttle and count them too.
  page.on('Target.attachedToTarget', async (p) => {
    const sid = p.sessionId;
    await page.send('Network.enable', {}, sid).catch(() => {});
    await page.send('Network.setCacheDisabled', { cacheDisabled: true }, sid).catch(() => {});
    if (throttle) {
      await page.send('Network.emulateNetworkConditions', { offline: false, latency: 562.5, downloadThroughput: (1474.56 * 1024) / 8, uploadThroughput: (675 * 1024) / 8 }, sid).catch(() => {});
    }
    await page.send('Runtime.runIfWaitingForDebugger', {}, sid).catch(() => {});
  });
  await page.send('Target.setAutoAttach', { autoAttach: true, waitForDebuggerOnStart: true, flatten: true });
  page.on('Network.responseReceived', (p) => {
    net.types ??= {};
    net.types[p.requestId] = p.type;
    if (p.type === 'Document' && net.status === undefined) net.status = p.response.status;
  });
  page.on('Network.loadingFinished', (p) => {
    net.bytes += p.encodedDataLength;
    net.requests += 1;
    const t = net.types?.[p.requestId] ?? 'Other';
    net.byType[t] = (net.byType[t] ?? 0) + p.encodedDataLength;
    if (net.since) net.after += p.encodedDataLength;
    // Uncompressed JavaScript, as check-dist counts it, including chunks imported later.
    if (t === 'Script') {
      net.script += net.decoded[p.requestId] ?? 0;
      if (net.since) net.scriptAfter += net.decoded[p.requestId] ?? 0;
    }
  });
  return { page, net };
}

async function quiet(page, ms = 5000, cap = 30000) {
  const t0 = Date.now();
  let lastCount = -1;
  let stableSince = Date.now();
  while (Date.now() - t0 < cap) {
    const n = await page.eval('window.__perf ? window.__perf.long.length : 0');
    if (n !== lastCount) {
      lastCount = n;
      stableSince = Date.now();
    }
    if (Date.now() - stableSince >= ms) return;
    await sleep(250);
  }
}

async function measure(browser, base, path) {
  const { page, net } = await openPage(browser);
  const loaded = page.wait('Page.loadEventFired', () => true, 120000).catch(() => {});
  const nav = await page.send('Page.navigate', { url: base + path });
  await loaded;
  if (nav.errorText || net.status !== 200) {
    await page.close();
    return { missing: true };
  }
  await quiet(page);
  const p = await page.eval('window.__perf');
  const tbt = p.long.filter(([s]) => s >= p.fcp).reduce((n, [, d]) => n + Math.max(0, d - 50), 0);
  const blockingAll = p.long.reduce((n, [, d]) => n + Math.max(0, d - 50), 0);
  const html = await page.eval('document.documentElement.outerHTML.length');
  await page.close();
  return { lcp: p.lcp, fcp: p.fcp, cls: p.cls, tbt, blockingAll, script: net.script, bytes: net.bytes, requests: net.requests, byType: net.byType, domChars: html };
}

async function searchOpen(browser, base) {
  const { page, net } = await openPage(browser);
  const loaded = page.wait('Page.loadEventFired', () => true, 120000).catch(() => {});
  await page.send('Page.navigate', { url: base });
  await loaded;
  await quiet(page, 3000);
  const has = await page.eval(`!!document.querySelector('[data-search-open]') && document.documentElement.hasAttribute('data-search')`);
  if (!has) {
    await page.close();
    return { missing: true };
  }
  const longBefore = await page.eval('window.__perf.long.length');
  net.since = 1;
  const t0 = await page.eval('performance.now()');
  await page.eval(`document.querySelector('[data-search-open]').click()`);
  // Ready: a focused text field inside an open dialog or popover.
  let ready = null;
  for (let i = 0; i < 400 && ready === null; i++) {
    ready = await page.eval(`(() => { const a = document.activeElement; return a && a.matches('input, [role=combobox]') ? performance.now() : null })()`);
    if (ready === null) await sleep(50);
  }
  let results = null;
  if (ready !== null) {
    await page.send('Input.insertText', { text: 'poll' });
    const t1 = await page.eval('performance.now()');
    for (let i = 0; i < 400 && results === null; i++) {
      results = await page.eval(`document.querySelectorAll('[role=option]').length > 0 ? performance.now() : null`);
      if (results === null) await sleep(50);
    }
    results = results === null ? null : results - t1;
  }
  await quiet(page, 2000);
  const p = await page.eval('window.__perf');
  const long = p.long.slice(longBefore);
  await page.close();
  return {
    ready: ready === null ? null : ready - t0,
    results,
    longTasks: long.length,
    blocking: long.reduce((n, [, d]) => n + Math.max(0, d - 50), 0),
    longest: long.reduce((n, [, d]) => Math.max(n, d), 0),
    bytes: net.after,
    script: net.scriptAfter,
  };
}

if (!existsSync(DIST)) {
  console.error(`perf-run: ${DIST} is missing. Run perf-build.mjs --label ${label} first.`);
  process.exit(1);
}
const server = await serve(DIST);
const browser = await launch({ width: 375, height: 812 });
const out = { label, chromium: browser.version, throttle, runs: RUNS, date: new Date().toISOString(), routes: {} };
// One throwaway load first: the first page a fresh browser loads is slower for reasons that
// have nothing to do with the site (and sometimes reports no LCP at all).
await measure(browser, server.url, '');

for (const [name, path] of ROUTES) {
  if (path === null) {
    out.routes[name] = { missing: true, why: 'no data for it' };
    continue;
  }
  const runs = [];
  for (let i = 0; i < RUNS; i++) {
    const r = await measure(browser, server.url, path);
    if (r.missing) break;
    runs.push(r);
  }
  if (runs.length === 0) {
    out.routes[name] = { path, missing: true, why: 'not built' };
    console.log(`${name.padEnd(17)} not built, not measured (/${path})`);
    continue;
  }
  if (process.env.PERF_RUNS_LOG) console.log(`  ${name}: LCP per run ${runs.map((r) => Math.round(r.lcp)).join(', ')} ms`);
  const m = (k) => median(runs.map((r) => r[k]));
  out.routes[name] = { path, lcp: m('lcp'), fcp: m('fcp'), cls: m('cls'), tbt: m('tbt'), blockingAll: m('blockingAll'), script: m('script'), bytes: m('bytes'), requests: m('requests'), byType: runs[0].byType, domChars: runs[0].domChars };
  const r = out.routes[name];
  console.log(`${name.padEnd(17)} LCP ${Math.round(r.lcp)} ms  CLS ${r.cls.toFixed(3)}  TBT ${Math.round(r.tbt)} ms (all long tasks ${Math.round(r.blockingAll)} ms)  JS ${(r.script / 1024).toFixed(1)} KiB  ${(r.bytes / 1024).toFixed(0)} KiB over ${r.requests} requests`);
}
const searches = [];
for (let i = 0; i < (only ? 0 : RUNS); i++) {
  const s = await searchOpen(browser, server.url);
  if (s.missing) break;
  searches.push(s);
}
if (only) {
  // Not measured: --only.
} else if (searches.length === 0) {
  out.search = { missing: true, why: 'no search island on the home page' };
  console.log('search open       not built, not measured');
} else {
  const m = (k) => median(searches.map((r) => r[k]).filter((v) => v !== null));
  out.search = { ready: m('ready'), results: m('results'), longTasks: m('longTasks'), blocking: m('blocking'), longest: m('longest'), bytes: m('bytes'), script: m('script') };
  const s = out.search;
  console.log(`search open       ready ${Math.round(s.ready ?? -1)} ms, first results ${Math.round(s.results ?? -1)} ms, ${s.longTasks} long tasks (${Math.round(s.blocking)} ms blocking, longest ${Math.round(s.longest)} ms), ${(s.bytes / 1024).toFixed(0)} KiB fetched (${(s.script / 1024).toFixed(1)} KiB more JS)`);
}
// Checking a file on /verify/: from choosing it to the report, including the first load of
// the WebAssembly module (cold cache, throttled). Uses a demo package when there is one.
const sample = (() => {
  const dir = join(ROOT, 'target', 'demo', 'work', 'hosted', 'official');
  try {
    const f = readdirSync(dir).find((n) => n.endsWith('.zbot'));
    return f ? join(dir, f) : null;
  } catch {
    return null;
  }
})();
const checks = [];
for (let i = 0; i < RUNS && sample && !only; i++) {
  const { page, net } = await openPage(browser);
  const loaded = page.wait('Page.loadEventFired', () => true, 120000).catch(() => {});
  await page.send('Page.navigate', { url: `${server.url}verify/` });
  await loaded;
  if (net.status !== 200 || !(await page.eval(`!!document.querySelector('[data-verify][data-wasm]')`))) {
    await page.close();
    break;
  }
  await quiet(page, 2000);
  await page.send('DOM.enable');
  const { root } = await page.send('DOM.getDocument', { depth: -1 });
  const { nodeId } = await page.send('DOM.querySelector', { nodeId: root.nodeId, selector: '#vf-pkg-file' });
  const longBefore = await page.eval('window.__perf.long.length');
  net.since = 1;
  const t0 = await page.eval('performance.now()');
  await page.send('DOM.setFileInputFiles', { nodeId, files: [sample] });
  let done = null;
  for (let k = 0; k < 1200 && done === null; k++) {
    done = await page.eval(`(() => { const r = document.querySelector('[data-vf-report="package"]'); return r && !r.hidden ? performance.now() : null })()`);
    if (done === null) await sleep(50);
  }
  const p = await page.eval('window.__perf');
  checks.push({ ms: done === null ? null : done - t0, blocking: p.long.slice(longBefore).reduce((n, [, d]) => n + Math.max(0, d - 50), 0), bytes: net.after });
  await page.close();
}
if (only) {
  // Not measured: --only.
} else if (checks.length === 0) {
  out.verifyCheck = { missing: true, why: sample ? 'no checker in this build' : 'no demo package to check' };
  console.log('verify check      not measured');
} else {
  const m = (k) => median(checks.map((r) => r[k]).filter((v) => v !== null));
  out.verifyCheck = { ms: m('ms'), blocking: m('blocking'), bytes: m('bytes') };
  console.log(`verify check      report after ${Math.round(out.verifyCheck.ms)} ms (module load included), ${Math.round(out.verifyCheck.blocking)} ms main-thread blocking, ${(out.verifyCheck.bytes / 1024).toFixed(0)} KiB fetched`);
}

await browser.close();
await server.close();
writeFileSync(join(WORK, 'perf.json'), `${JSON.stringify(out, null, 2)}\n`);
console.log(`\nwrote ${join(WORK, 'perf.json')}`);
