// Checks the built site (dist/) against the marketplace's rules. Run after `npm run build`.
//
// - no inline event handlers (on*=) and no style="" attributes (strict CSP);
// - no resources loaded from another origin (scripts, styles, images, fonts, frames);
// - every page carries a Content-Security-Policy <meta>, before any script, link or style;
// - JavaScript per page within the budget (40 KB, uncompressed, excluding wasm);
// - no raw hex colours in src/styles outside tokens.css.
import { readFileSync, readdirSync, statSync, existsSync } from 'node:fs';
import { join, relative } from 'node:path';
import { createHash } from 'node:crypto';

const ROOT = new URL('..', import.meta.url).pathname;
const DIST = join(ROOT, 'dist');
const BUDGET = 40 * 1024;

if (!existsSync(DIST)) {
  console.error('dist/ is missing: run `npm run build` first.');
  process.exit(1);
}

const walk = (dir) =>
  readdirSync(dir).flatMap((f) => {
    const p = join(dir, f);
    return statSync(p).isDirectory() ? walk(p) : [p];
  });

const files = walk(DIST);
const pages = files.filter((f) => f.endsWith('.html'));
const problems = [];
const report = [];

// The base path the site was built with: the prefix of the first script or stylesheet URL.
function localFile(url) {
  const clean = url.split(/[?#]/)[0];
  // Strip any base prefix by finding the file by its tail under dist/.
  const tail = clean.replace(/^\/+/, '');
  const parts = tail.split('/');
  for (let i = 0; i < parts.length; i++) {
    const candidate = join(DIST, ...parts.slice(i));
    if (existsSync(candidate) && statSync(candidate).isFile()) return candidate;
  }
  return null;
}

for (const page of pages) {
  const html = readFileSync(page, 'utf8');
  const rel = relative(DIST, page);

  for (const m of html.matchAll(/<[a-z][^>]*\s(on[a-z]+)\s*=/gi)) problems.push(`${rel}: inline handler ${m[1]}`);
  for (const m of html.matchAll(/<[a-z][^>]*\sstyle\s*=/gi)) problems.push(`${rel}: style attribute (${m[0].slice(0, 60)}…)`);

  for (const m of html.matchAll(/<(script|link|img|source|iframe|video|audio)\b[^>]*\s(?:src|href|srcset)\s*=\s*"([^"]+)"/gi)) {
    const [, tag, url] = m;
    const isAnchorLike = tag === 'link' && /rel="(canonical|alternate)"/.test(m[0]);
    if (!isAnchorLike && /^(https?:)?\/\//.test(url)) problems.push(`${rel}: remote ${tag} ${url}`);
  }

  const cspAt = html.search(/<meta http-equiv="content-security-policy"/i);
  if (cspAt < 0) problems.push(`${rel}: no CSP meta`);
  else {
    // The policy covers only what comes after it: nothing loadable may precede it.
    const first = html.search(/<(script|link|style)\b/i);
    if (first >= 0 && first < cspAt) problems.push(`${rel}: ${html.slice(first, first + 40)}… comes before the CSP meta`);
    // Every inline script must be allowed by hash, or the browser blocks it.
    const scriptSrc = html.slice(cspAt).match(/script-src([^;"]*)/)?.[1] ?? '';
    for (const [, body] of html.matchAll(/<script\b(?![^>]*\ssrc=)[^>]*>([\s\S]*?)<\/script>/gi)) {
      const hash = createHash('sha256').update(body).digest('base64');
      if (!scriptSrc.includes(hash)) problems.push(`${rel}: inline script not in the CSP (${body.trim().slice(0, 40)}…)`);
    }
  }

  let js = 0;
  for (const m of html.matchAll(/<script\b[^>]*\ssrc="([^"]+)"[^>]*>/gi)) {
    const f = localFile(m[1]);
    if (f) js += statSync(f).size;
  }
  for (const m of html.matchAll(/<script\b(?![^>]*\ssrc=)[^>]*>([\s\S]*?)<\/script>/gi)) js += Buffer.byteLength(m[1]);
  // Modules a script imports (Astro may split shared chunks).
  for (const m of html.matchAll(/<link\b[^>]*rel="modulepreload"[^>]*href="([^"]+)"/gi)) {
    const f = localFile(m[1]);
    if (f) js += statSync(f).size;
  }
  report.push([rel, js]);
  if (js > BUDGET) problems.push(`${rel}: ${js} bytes of JS (budget ${BUDGET})`);
}

// No raw hex colours outside tokens.css.
const styles = join(ROOT, 'src');
for (const f of walk(styles)) {
  if (!/\.(css|astro|ts)$/.test(f) || f.endsWith('tokens.css') || f.endsWith('theme-color.ts')) continue;
  const text = readFileSync(f, 'utf8');
  for (const m of text.matchAll(/(?<![\w&-])#[0-9a-fA-F]{3,8}\b(?![\w-])/g)) {
    const line = text.slice(0, m.index).split('\n').length;
    const lineText = text.split('\n')[line - 1];
    // Ignore fragment links like href="#main" and ids in selectors.
    if (/href=|`#|'#|"#|#\$\{/.test(lineText)) continue;
    problems.push(`${relative(ROOT, f)}:${line}: raw colour ${m[0]}`);
  }
}

console.log('JS per page (bytes, uncompressed):');
for (const [p, n] of report.sort((a, b) => b[1] - a[1])) console.log(`  ${String(n).padStart(7)}  ${p}`);

if (problems.length) {
  console.error(`\n${problems.length} problem(s):`);
  for (const p of problems) console.error(`  ${p}`);
  process.exit(1);
}
console.log(`\n${pages.length} page(s) checked: no inline handlers or styles, no remote resources, CSP present, JS within budget.`);
