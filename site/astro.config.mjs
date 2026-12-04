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
          const html = await readFile(file, 'utf8');
          const csp = html.match(/<meta http-equiv="content-security-policy"[^>]*>/i)?.[0];
          const charset = html.match(/<meta charset="utf-8">/i)?.[0];
          if (!csp || !charset) continue;
          let policy = csp;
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
          if (moved !== html) await writeFile(file, moved);
        }
      },
    },
  };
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
    // One cacheable stylesheet; nothing inlined that the CSP would have to hash per page.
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
