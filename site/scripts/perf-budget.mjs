// Performance and CSP budgets for the built site, run by check-dist.mjs (npm test). The numbers
// and why they are what they are: PERFORMANCE.md.
//
// - Content-Security-Policy: every page keeps 'self' in script-src; only /verify/ may add
//   'wasm-unsafe-eval' and fetch other https origins (connect-src 'self' https:).
// - /verify/: the WebAssembly checker named by the page exists; the page's own JavaScript plus
//   its worker and the wasm-bindgen glue stay within the 40 KB budget; the module stays within
//   its own budget. A page built without the checker is a warning, or an error with
//   REQUIRE_VERIFIER=1 (set it for deploys).
// - search-index.json: compressed size within a per-bot allowance and an absolute cap.
// - HTML: each page's compressed size within budget, so no list renders thousands of rows.
import { existsSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { gzipSync } from 'node:zlib';

export const JS_BUDGET = 40 * 1024;
/** The checker module, gzip: 1.27 MB raw, 490 KB gzip at the time of writing (wasm-opt -Oz). */
export const WASM_GZIP_BUDGET = 600 * 1024;
/** search-index.json, gzip: a fixed part plus an allowance per bot, and a hard cap. First
 * results waited 2.9 s for 266 KiB on slow 4G; 384 KiB is about 3.5 s. */
export const INDEX_FIXED = 16 * 1024;
export const INDEX_PER_BOT = 64;
export const INDEX_CAP = 384 * 1024;
/** One HTML page, gzip (what crosses the network) and raw (what the phone parses and lays
 * out: at 5,000 bots a 1.7 MB category page took LCP to 3.7 s on slow 4G, see PERFORMANCE.md). */
export const HTML_GZIP_BUDGET = 100 * 1024;
export const HTML_RAW_BUDGET = 256 * 1024;

const gz = (buf) => gzipSync(buf, { level: 6 }).length;
const kib = (n) => `${(n / 1024).toFixed(1)} KiB`;

/** How many bots the build was made with (0 with no data). */
function botCount(root) {
  const env = process.env.REGISTRY_DATA;
  const dir = env && env.length > 0 ? join(env.startsWith('/') ? '' : root, env) : join(root, 'src', 'data', 'generated');
  try {
    return JSON.parse(readFileSync(join(dir, 'bots.json'), 'utf8')).length;
  } catch {
    return 0;
  }
}

/**
 * Checks the budgets. `pages` and `files` are absolute paths under `dist`; `localFile` maps a
 * URL from the HTML to a file. Returns { problems, warnings, report }.
 */
export function checkBudgets({ root, dist, pages, files, localFile }) {
  const problems = [];
  const warnings = [];
  const report = [];

  for (const page of pages) {
    const rel = relative(dist, page);
    const html = readFileSync(page, 'utf8');
    const csp = html.match(/<meta http-equiv="content-security-policy" content="([^"]*)"/i)?.[1] ?? '';
    const directive = (name) => csp.split(';').map((d) => d.trim()).filter((d) => d.startsWith(`${name} `) || d === name);
    const isVerify = rel === join('verify', 'index.html');
    const scriptSrc = directive('script-src');
    if (/<script\b[^>]*\ssrc=/i.test(html) && !scriptSrc.some((d) => d.includes("'self'"))) {
      problems.push(`${rel}: script-src lost 'self', so the page's own scripts are blocked`);
    }
    if (!isVerify && csp.includes('wasm-unsafe-eval')) problems.push(`${rel}: only /verify/ may allow 'wasm-unsafe-eval'`);
    const connect = directive('connect-src');
    if (connect.length !== 1) problems.push(`${rel}: ${connect.length} connect-src directives (expected one)`);
    else if (!isVerify && connect[0] !== "connect-src 'self'") problems.push(`${rel}: connect-src is "${connect[0]}"; only /verify/ may widen it`);
    else if (isVerify && connect[0] !== "connect-src 'self' https:") problems.push(`${rel}: connect-src is "${connect[0]}"`);

    const raw = Buffer.byteLength(html);
    const size = raw > HTML_GZIP_BUDGET ? gz(Buffer.from(html)) : raw;
    if (raw > HTML_RAW_BUDGET) problems.push(`${rel}: ${kib(raw)} of HTML (budget ${kib(HTML_RAW_BUDGET)}); paginate long lists`);
    else if (size > HTML_GZIP_BUDGET) problems.push(`${rel}: ${kib(size)} of HTML gzip (budget ${kib(HTML_GZIP_BUDGET)})`);
  }

  // The verifier.
  const verify = join(dist, 'verify', 'index.html');
  if (existsSync(verify)) {
    const html = readFileSync(verify, 'utf8');
    const wasmUrl = html.match(/\sdata-wasm="([^"]+)"/)?.[1];
    const glueUrl = html.match(/\sdata-wasm-js="([^"]+)"/)?.[1];
    if (!wasmUrl || !glueUrl) {
      const msg = 'verify/index.html: built without the WebAssembly checker (run node scripts/wasm-build.mjs)';
      if (process.env.REQUIRE_VERIFIER === '1') problems.push(msg);
      else warnings.push(msg);
    } else {
      const wasm = localFile(wasmUrl);
      const glue = localFile(glueUrl);
      if (!wasm || !glue) problems.push(`verify/index.html: names ${wasmUrl} and ${glueUrl}, which are not in dist/`);
      else {
        const wasmGz = gz(readFileSync(wasm));
        report.push(['verifier wasm', `${kib(statSync(wasm).size)} (${kib(wasmGz)} gzip)`]);
        if (wasmGz > WASM_GZIP_BUDGET) problems.push(`verifier wasm: ${kib(wasmGz)} gzip (budget ${kib(WASM_GZIP_BUDGET)})`);
        // Page scripts, plus every worker chunk the build emitted, plus the glue.
        let js = statSync(glue).size;
        for (const m of html.matchAll(/<script\b[^>]*\ssrc="([^"]+)"[^>]*>/gi)) {
          const f = localFile(m[1]);
          if (f) js += statSync(f).size;
        }
        for (const m of html.matchAll(/<script\b(?![^>]*\ssrc=)[^>]*>([\s\S]*?)<\/script>/gi)) js += Buffer.byteLength(m[1]);
        for (const f of files.filter((f) => /verify-worker[^/]*\.js$/.test(f))) js += statSync(f).size;
        report.push(['verifier JS (page, worker, glue)', kib(js)]);
        if (js > JS_BUDGET) problems.push(`verify: ${kib(js)} of JS with its worker and glue (budget ${kib(JS_BUDGET)})`);
      }
    }
  }

  // The search index.
  const bots = botCount(root);
  for (const index of files.filter((f) => f.endsWith('search-index.json'))) {
    const raw = statSync(index).size;
    const size = gz(readFileSync(index));
    const budget = Math.min(INDEX_CAP, INDEX_FIXED + INDEX_PER_BOT * bots);
    report.push([relative(dist, index), `${kib(raw)} raw, ${kib(size)} gzip for ${bots} bots (budget ${kib(budget)})`]);
    if (size > budget) problems.push(`${relative(dist, index)}: ${kib(size)} gzip for ${bots} bots (budget ${kib(budget)}: ${kib(INDEX_FIXED)} + ${INDEX_PER_BOT} bytes per bot, at most ${kib(INDEX_CAP)})`);
  }
  return { problems, warnings, report };
}
