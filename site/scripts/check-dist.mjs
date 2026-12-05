// Checks the built site (dist/) against the marketplace's rules. Run after `npm run build`.
//
// - no inline event handlers (on*=) and no style="" attributes (strict CSP);
// - no resources loaded from another origin (scripts, styles, images, fonts, frames);
// - every page carries a Content-Security-Policy <meta>, before any script, link or style;
// - JavaScript per page within the budget (40 KB, uncompressed, excluding wasm);
// - no raw hex colours in src/styles outside tokens.css;
// - the performance and CSP budgets in perf-budget.mjs (HTML size, search index, verifier).
import { readFileSync, readdirSync, statSync, existsSync } from 'node:fs';
import { basename, join, relative } from 'node:path';
import { createHash } from 'node:crypto';
import { checkBudgets } from './perf-budget.mjs';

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

// Every self-hosted font ships with its licence (SIL OFL 1.1), served at /fonts/<family>.txt.
for (const font of files.filter((f) => f.endsWith('.woff2'))) {
  const family = basename(font).replace(/-(latin|latin-ext)-.*$/, '');
  const licence = join(DIST, 'fonts', `${family}.txt`);
  if (!existsSync(licence) || !readFileSync(licence, 'utf8').includes('SIL Open Font License')) {
    problems.push(`${relative(DIST, font)}: no licence at fonts/${family}.txt`);
  }
}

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

// `import … from "./x.js"` and `import "./x.js"` (not `import(`), in minified module output.
const STATIC_IMPORT = /\bimport\s*(?:[\w$*{}\s,]+?\s*from\s*)?["'`]([^"'`]+\.js)["'`]/g;
const importsOf = new Map();

/** Adds `file` and everything it imports statically, transitively, to `seen`. */
function staticImports(file, seen) {
  if (!file || seen.has(file)) return;
  seen.add(file);
  if (!importsOf.has(file)) {
    const text = readFileSync(file, 'utf8');
    importsOf.set(
      file,
      [...text.matchAll(STATIC_IMPORT)].map((m) => (m[1].startsWith('.') ? join(file, '..', m[1]) : localFile(m[1]))).filter((f) => f && existsSync(f)),
    );
  }
  for (const dep of importsOf.get(file)) staticImports(dep, seen);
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
    const policyText = html.slice(cspAt, html.indexOf('>', cspAt));
    if (!policyText.includes("base-uri 'none'")) problems.push(`${rel}: CSP lacks base-uri 'none'`);
    if (!/^verify[\\/]index\.html$/.test(rel) && !policyText.includes("require-trusted-types-for 'script'")) problems.push(`${rel}: CSP lacks Trusted Types`);
    const first = html.search(/<(script|link|style)\b/i);
    if (first >= 0 && first < cspAt) problems.push(`${rel}: ${html.slice(first, first + 40)}… comes before the CSP meta`);
    // Every inline script must be allowed by hash, or the browser blocks it.
    const scriptSrc = html.slice(cspAt).match(/script-src([^;"]*)/)?.[1] ?? '';
    for (const [, body] of html.matchAll(/<script\b(?![^>]*\ssrc=)[^>]*>([\s\S]*?)<\/script>/gi)) {
      const hash = createHash('sha256').update(body).digest('base64');
      if (!scriptSrc.includes(hash)) problems.push(`${rel}: inline script not in the CSP (${body.trim().slice(0, 40)}…)`);
    }
    // The same for inline styles (the home page's stylesheets): a blocked one leaves the page
    // unstyled, which would also look like a faster first paint.
    const styleSrc = html.slice(cspAt).match(/style-src([^;"]*)/)?.[1] ?? '';
    for (const [, body] of html.matchAll(/<style\b[^>]*>([\s\S]*?)<\/style>/gi)) {
      const hash = createHash('sha256').update(body).digest('base64');
      if (!styleSrc.includes(hash)) problems.push(`${rel}: inline style not in the CSP (${body.trim().slice(0, 40)}…)`);
    }
  }

  // Every script the page loads at start: its own scripts, modulepreloads, and every module
  // they import statically (Astro splits shared chunks). Dynamic import() is lazy: not counted.
  const loaded = new Set();
  for (const m of html.matchAll(/<script\b[^>]*\ssrc="([^"]+)"[^>]*>/gi)) staticImports(localFile(m[1]), loaded);
  for (const m of html.matchAll(/<link\b[^>]*rel="modulepreload"[^>]*href="([^"]+)"/gi)) staticImports(localFile(m[1]), loaded);
  let inline = 0;
  for (const m of html.matchAll(/<script\b(?![^>]*\ssrc=)[^>]*>([\s\S]*?)<\/script>/gi)) {
    inline += Buffer.byteLength(m[1]);
    for (const i of m[1].matchAll(STATIC_IMPORT)) staticImports(localFile(i[1]), loaded);
  }
  const js = inline + [...loaded].reduce((n, f) => n + statSync(f).size, 0);
  report.push([rel, js]);
  if (js > BUDGET) problems.push(`${rel}: ${js} bytes of JS (budget ${BUDGET})`);
}

// Performance and CSP budgets (perf-budget.mjs, PERFORMANCE.md).
const budgets = checkBudgets({ root: ROOT, dist: DIST, pages, files, localFile });
problems.push(...budgets.problems);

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
for (const [p, n] of report.sort((a, b) => b[1] - a[1]).slice(0, 25)) console.log(`  ${String(n).padStart(7)}  ${p}`);
if (report.length > 25) console.log(`  … and ${report.length - 25} more pages`);
for (const [what, value] of budgets.report) console.log(`${what}: ${value}`);
for (const w of budgets.warnings) console.warn(`warning: ${w}`);

if (problems.length) {
  console.error(`\n${problems.length} problem(s):`);
  for (const p of problems) console.error(`  ${p}`);
  process.exit(1);
}
console.log(`\n${pages.length} page(s) checked: no inline handlers or styles, no remote resources, CSP present, JS within budget.`);
