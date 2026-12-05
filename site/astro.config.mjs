// The Zaun bot marketplace: a static Astro site. No UI framework; small vanilla TS islands.
import { createHash } from 'node:crypto';
import { readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'astro/config';

// Astro writes the CSP <meta> after the head's preloads and inline scripts. A policy applies
// only to what comes after it, so move it to straight after <meta charset> on every page. Once
// it comes first, it also governs the is:inline theme script, which Astro does not hash: add
// the SHA-256 of every inline script that is not already allowed.
// scripts/check-dist.mjs fails if any script, link or style precedes the policy, or if an
// inline script's hash is missing from it.
function cspFirst() {
  return {
    name: 'zaun:csp-first',
    hooks: {
      'astro:build:done': async ({ dir }) => {
        const root = fileURLToPath(dir);
        const pages = (await readdir(root, { recursive: true })).filter((f) => f.endsWith('.html'));
        for (const file of pages.map((f) => join(root, f))) {
          const original = await readFile(file, 'utf8');
          const html = file === join(root, 'index.html') ? await inlineStylesheets(original, root) : original;
          const csp = html.match(/<meta http-equiv="content-security-policy"[^>]*>/i)?.[0];
          const charset = html.match(/<meta charset="utf-8">/i)?.[0];
          if (!csp || !charset) continue;
          let policy = csp;
          for (const [, body] of html.matchAll(/<style>([\s\S]*?)<\/style>/gi)) {
            const hash = `'sha256-${createHash('sha256').update(body).digest('base64')}'`;
            if (!policy.includes(hash)) policy = policy.replace(/style-src([^;"]*)/, (d) => `${d.trimEnd()} ${hash} `);
          }
          for (const [, body] of html.matchAll(/<script\b(?![^>]*\ssrc=)[^>]*>([\s\S]*?)<\/script>/gi)) {
            const hash = `'sha256-${createHash('sha256').update(body).digest('base64')}'`;
            if (!policy.includes(hash)) policy = policy.replace(/script-src([^;"]*)/, (d) => `${d} ${hash}`);
          }
          // Trusted Types everywhere but /verify/, whose worker needs a script URL: no page
          // writes HTML from a string, so no policy is allowed at all.
          if (!/(^|[\\/])verify[\\/]index\.html$/.test(file)) {
            policy = policy.replace(/content="([^"]*)"/, (_m, c) => `content="${c.replace(/;\s*$/, '')}; require-trusted-types-for 'script'; trusted-types 'none'"`);
          }
          const moved = html.replace(csp, '').replace(charset, charset + policy);
          if (moved !== original) await writeFile(file, moved);
        }
      },
    },
  };
}

// Most visits start on the home page. On a slow phone network its linked stylesheets were a
// second round trip (562 ms on Lighthouse's slow 4G) before anything could paint. So the home
// page alone carries them inline, about 16 KB gzip, each allowed by its hash in style-src.
// Every other page links them as cacheable files: inlined on all 11,000 pages of a large
// registry they would add about 800 MB. Their font URLs are absolute, so they resolve the same
// from the page. scripts/check-dist.mjs fails if an inline style's hash is missing.
async function inlineStylesheets(html, root) {
  const prefix = base === '/' ? '' : base;
  const links = [...html.matchAll(/<link rel="stylesheet" href="([^"]+\.css)"\s*\/?>/gi)];
  let out = html;
  for (const [tag, url] of links) {
    if (!url.startsWith(`${prefix}/_astro/`)) continue;
    const css = await readFile(join(root, url.slice(prefix.length)), 'utf8');
    if (/<\/style/i.test(css)) continue;
    out = out.replace(tag, () => `<style>${css}</style>`);
  }
  return out;
}

// Served at https://zaunchat.github.io/zaun-registry/ by default. Set REGISTRY_SITE and
// REGISTRY_BASE for a custom domain (for example REGISTRY_SITE=https://bots.example.org
// REGISTRY_BASE=/).
const site = process.env.REGISTRY_SITE ?? 'https://zaunchat.github.io';
const base = (process.env.REGISTRY_BASE ?? '/zaun-registry').replace(/\/$/, '') || '/';

export default defineConfig({
  site,
  base,
  trailingSlash: 'always',
  output: 'static',
  compressHTML: true,
  devToolbar: { enabled: false },
  integrations: [cspFirst()],
  // Shiki writes inline styles, which the CSP forbids; Prism uses classes.
  markdown: { syntaxHighlight: 'prism' },
  build: {
    format: 'directory',
    // Cacheable stylesheets on every page; the home page inlines its own after the build
    // (inlineStylesheets above), which Astro cannot do for one page.
    inlineStylesheets: 'never',
  },
  // A strict Content-Security-Policy <meta> on every page. Astro hashes its own scripts and
  // styles; everything else is same-origin only.
  security: {
    csp: {
      algorithm: 'SHA-256',
      directives: [
        "default-src 'self'",
        "img-src 'self' data:",
        "font-src 'self'",
        "connect-src 'self'",
        "object-src 'none'",
        "base-uri 'none'",
        "form-action 'self'",
        "worker-src 'self'",
        "manifest-src 'self'",
      ],
    },
  },
});
