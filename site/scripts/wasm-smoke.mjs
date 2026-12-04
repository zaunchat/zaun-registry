// Drives /verify/ in headless Chromium against a built site: a listed package, a tampered
// one, junk, and a catalog checked with the right and the wrong key. Fails on any wrong
// verdict, console error or CSP violation. Needs the demo (scripts/demo-registry.sh), a build
// made with the demo data and the wasm (node scripts/wasm-build.mjs), and Chromium (see perf-cdp.mjs).
//   node scripts/wasm-smoke.mjs [dist]
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:https';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { launch } from './perf-cdp.mjs';
import { serve } from './perf-serve.mjs';

const SITE = fileURLToPath(new URL('..', import.meta.url));
const ROOT = resolve(SITE, '..');
const DIST = resolve(process.argv[2] ?? join(SITE, 'dist'));
const DEMO = join(ROOT, 'target', 'demo');
const WORK = join(ROOT, 'target', 'perf', 'smoke');
mkdirSync(WORK, { recursive: true });

const hosted = join(DEMO, 'work', 'hosted', 'community');
const listed = join(hosted, readdirSync(hosted).find((f) => f.startsWith('example.harborlabs.feedback-1.0.0')));
const tampered = join(WORK, 'tampered.zbot');
const bytes = readFileSync(listed);
bytes[bytes.length - 10] ^= 0xff;
writeFileSync(tampered, bytes);
const junk = join(WORK, 'junk.zbot');
writeFileSync(junk, 'not a package at all');
const catalog = join(DEMO, 'community-catalog', 'catalog.json');
const sig = join(WORK, 'catalog.json.sig');
copyFileSync(`${catalog}.sig`, sig);
const keyText = (name) => readFileSync(join(DEMO, 'keys', name), 'utf8');

const base = `${(process.env.REGISTRY_BASE ?? '/zaun-registry').replace(/\/$/, '')}/`;
const server = await serve(DIST, { base });
const browser = await launch({ width: 375, height: 800, insecure: true });

// A local https server with open CORS, standing in for a registry's catalog host.
const cert = join(WORK, 'cert.pem');
const certKey = join(WORK, 'key.pem');
if (!existsSync(cert)) {
  spawnSync('openssl', ['req', '-x509', '-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:P-256', '-nodes', '-days', '2',
    '-subj', '/CN=127.0.0.1', '-addext', 'subjectAltName=IP:127.0.0.1', '-keyout', certKey, '-out', cert], { stdio: 'ignore' });
}
const catalogHost = createServer({ cert: readFileSync(cert), key: readFileSync(certKey) }, (req, res) => {
  const file = req.url === '/catalog.json' ? catalog : req.url === '/catalog.json.sig' ? sig : null;
  if (!file) return res.writeHead(404).end();
  res.writeHead(200, { 'access-control-allow-origin': '*', 'content-type': 'application/octet-stream' });
  res.end(readFileSync(file));
});
await new Promise((ok) => catalogHost.listen(0, '127.0.0.1', ok));
const catalogUrl = `https://127.0.0.1:${catalogHost.address().port}/catalog.json`;
const page = await browser.newPage();
const problems = [];
await page.send('Runtime.enable');
await page.send('Log.enable');
await page.send('DOM.enable');
await page.send('Page.enable');
page.on('Runtime.exceptionThrown', (p) => problems.push(`exception: ${p.exceptionDetails.exception?.description ?? p.exceptionDetails.text}`));
page.on('Runtime.consoleAPICalled', (p) => p.type === 'error' && problems.push(`console.error: ${p.args.map((a) => a.value ?? a.description).join(' ')}`));
page.on('Log.entryAdded', (p) => p.entry.level === 'error' && !/favicon/.test(p.entry.url ?? '') && problems.push(`log: ${p.entry.text}`));

await page.send('Page.navigate', { url: `${server.url}verify/` });
await page.wait('Page.loadEventFired');

async function setFile(selector, path) {
  const { root } = await page.send('DOM.getDocument', { depth: -1 });
  const { nodeId } = await page.send('DOM.querySelector', { nodeId: root.nodeId, selector });
  await page.send('DOM.setFileInputFiles', { nodeId, files: [path] });
}

async function report(which, previous) {
  for (let i = 0; i < 200; i++) {
    const text = await page.eval(`(() => { const r = document.querySelector('[data-vf-report="${which}"]');
      return r && !r.hidden && !r.querySelector('[aria-busy="true"]') ? r.innerText : null })()`);
    if (text && text !== previous) return text;
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`no ${which} report`);
}

const expect = (name, text, ...needles) => {
  for (const n of needles) if (!text.includes(n)) problems.push(`${name}: expected “${n}” in:\n${text}`);
  console.log(`${name}: ${text.split('\n')[0]}`);
};

// Keyboard: Tab reaches the file input, and Space opens the picker.
async function key(k, code, keyCode, text) {
  await page.send('Input.dispatchKeyEvent', { type: 'keyDown', key: k, code, windowsVirtualKeyCode: keyCode, ...(text ? { text } : {}) });
  await page.send('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code, windowsVirtualKeyCode: keyCode });
}
await page.send('Page.setInterceptFileChooserDialog', { enabled: true });
let tabs = 0;
while (tabs < 30 && (await page.eval('document.activeElement?.id')) !== 'vf-pkg-file') {
  await key('Tab', 'Tab', 9);
  tabs += 1;
}
if ((await page.eval('document.activeElement?.id')) !== 'vf-pkg-file') problems.push('keyboard: Tab never reached the file input');
else {
  const ring = await page.eval(`getComputedStyle(document.querySelector('[data-vf-drop]')).outlineStyle`);
  if (ring === 'none') problems.push('keyboard: the drop area shows no focus ring when its input has focus');
  const chooser = page.wait('Page.fileChooserOpened', () => true, 5000).catch(() => null);
  await key(' ', 'Space', 32);
  if (!(await chooser)) problems.push('keyboard: Space on the file input did not open the picker');
  else console.log(`keyboard: file input reached with ${tabs} Tab presses; Space opens the picker`);
}
await page.send('Page.setInterceptFileChooserDialog', { enabled: false });

let t0 = performance.now();
await setFile('#vf-pkg-file', listed);
let text = await report('package');
console.log(`  (first check, including loading the module: ${Math.round(performance.now() - t0)} ms)`);
expect('listed package', text, 'Signed, and passes', 'Feedback Desk 1.0.0', 'Community', 'advisory');
const focused = await page.eval('document.activeElement?.id');
if (focused !== 'vf-pkg-report-title') problems.push(`focus after report is on ${focused}`);

await setFile('#vf-pkg-file', tampered);
text = await report('package', text);
expect('tampered package', text, 'claimed, not verified', 'What failed');
if (/Signed, and passes/.test(text)) problems.push('tampered package passed');

await setFile('#vf-pkg-file', junk);
text = await report('package', text);
expect('junk file', text, 'not a bot package', 'What failed');

async function catalogCheck(key) {
  await page.eval(`document.querySelector('#vf-cat-key').value = ${JSON.stringify(key)}`);
  await setFile('#vf-cat-file', catalog);
  await setFile('#vf-cat-sig', sig);
  const before = await page.eval(`document.querySelector('[data-vf-report="catalog"]').innerText`);
  await page.eval(`document.querySelector('[data-vf-form="catalog"]').requestSubmit()`);
  return report('catalog', before);
}
text = await catalogCheck(keyText('dev-community-registry.key.pub'));
expect('catalog, right key', text, 'The catalog checks out', 'Zaun Community Bots', 'a registry this site shows');
text = await catalogCheck(keyText('dev-official-registry.key.pub'));
expect('catalog, wrong key', text, 'does not check out', 'What failed');

// By address: fetched over https from another origin that allows it (CORS).
await page.eval(`document.querySelector('#vf-cat-file').value = ''`);
await page.eval(`document.querySelector('#vf-cat-sig').value = ''`);
await page.eval(`document.querySelector('#vf-cat-key').value = ${JSON.stringify(keyText('dev-community-registry.key.pub'))}`);
await page.eval(`document.querySelector('#vf-cat-url').value = ${JSON.stringify(catalogUrl)}`);
const before = await page.eval(`document.querySelector('[data-vf-report="catalog"]').innerText`);
await page.eval(`document.querySelector('#vf-cat-url').focus()`);
await key('Enter', 'Enter', 13, '\r');
text = await report('catalog', before).catch(async (e) => {
  problems.push(`catalog by address: ${e.message}; form says: ${await page.eval(`document.querySelector('[data-vf-form-error]').innerText`)}`);
  return '';
});
expect('catalog by https address (Enter submits)', text, 'The catalog checks out', catalogUrl);

await page.eval(`document.querySelector('#vf-cat-url').value = 'http://example.org/catalog.json'`);
await page.eval(`document.querySelector('[data-vf-form="catalog"]').requestSubmit()`);
await new Promise((r) => setTimeout(r, 300));
const err = await page.eval(`[document.querySelector('[data-vf-form-error]').innerText, document.activeElement.id, document.activeElement.getAttribute('aria-invalid')]`);
expect('http address refused', err.join(' | '), 'Only https', 'vf-cat-url', 'true');

// Forced colours: the emulation applies, and the drop area keeps a visible edge.
await page.send('Emulation.setEmulatedMedia', { features: [{ name: 'forced-colors', value: 'active' }] });
const forced = await page.eval(`[matchMedia('(forced-colors: active)').matches, getComputedStyle(document.querySelector('[data-vf-drop]')).borderTopStyle]`);
if (!forced[0]) problems.push('forced colours: emulation did not apply');
else if (forced[1] === 'none') problems.push('forced colours: the drop area has no border');
else console.log('forced colours: emulation applies; the drop area keeps its border');
await page.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] });
const motion = await page.eval(`getComputedStyle(document.querySelector('[data-vf-drop]')).transitionDuration`);
if (!/^0s$|^0\.0+\d*s$|e-/.test(motion)) problems.push(`reduced motion: the drop area still transitions (${motion})`);
else console.log(`reduced motion: no transition on the drop area (${motion})`);

await page.close();
catalogHost.close();
await browser.close();
await server.close();
if (problems.length) {
  console.error(`\n${problems.length} problem(s):`);
  for (const p of problems) console.error(`  ${p}`);
  process.exit(1);
}
console.log('\nverify smoke: all checks passed, no console errors or CSP violations.');
