// Checks every internal link and anchor in the built site (dist/). Run after `npm run build`.
//
// - every href, src and form action that points into the site resolves to a file in dist/
//   ("/x/" is "/x/index.html"), under the base path;
// - every #fragment on a page link names an id (or <a name>) on the target page, so the badges'
//   /trust/#… anchors and in-page links cannot rot;
// - markup inside <template> is checked too: it is cloned into pages at run time;
// - javascript: URLs are refused outright.
// Links to other origins are not fetched (the build runs offline). Absolute links to the site's
// own address (REGISTRY_SITE + base, as in astro.config.mjs) count as internal.
//   node scripts/check-links.mjs [dist]
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const ENTITIES = { amp: '&', quot: '"', apos: "'", lt: '<', gt: '>', '#39': "'", '#x27': "'" };
const unescape = (s) => s.replace(/&(amp|quot|apos|lt|gt|#39|#x27);/g, (_m, e) => ENTITIES[e]);

/** The base path and site origin, the same way astro.config.mjs reads them. */
export function siteConfig(env = process.env) {
  const base = `${(env.REGISTRY_BASE ?? '/zaun-registry').replace(/\/$/, '')}/`.replace(/^\/?/, '/');
  const origin = new URL(env.REGISTRY_SITE ?? 'https://zaunchat.github.io').origin;
  return { base, origin };
}

const walk = (dir) =>
  readdirSync(dir).flatMap((f) => {
    const p = join(dir, f);
    return statSync(p).isDirectory() ? walk(p) : [p];
  });

// Attribute values in tags: href on anything (a, area, link), src, and form action.
const LINK_ATTR = /<(a|area|link|img|script|source|iframe|form|use)\b[^>]*?\s(href|src|action|xlink:href)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/gi;
const ID_ATTR = /\sid\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>"']+))/gi;
const A_NAME = /<a\b[^>]*?\sname\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>"']+))/gi;

/** Ids (and a[name]s) of one HTML document, template content included. */
export function idsOf(html) {
  const ids = new Set();
  for (const re of [ID_ATTR, A_NAME]) for (const m of html.matchAll(re)) ids.add(unescape(m[1] ?? m[2] ?? m[3] ?? ''));
  return ids;
}

/** Every link-like attribute of one HTML document: [{ tag, attr, value }]. */
export function linksOf(html) {
  return [...html.matchAll(LINK_ATTR)].map((m) => ({ tag: m[1].toLowerCase(), attr: m[2].toLowerCase(), value: unescape(m[3] ?? m[4] ?? m[5] ?? '') }));
}

/** Checks a built site; returns { pages, links, anchors, problems }. */
export function checkLinks(dist, { base, origin } = siteConfig()) {
  const files = walk(dist);
  const pages = files.filter((f) => f.endsWith('.html'));
  // Pages are read one at a time (a 5,000-bot site is hundreds of MB of HTML); only the ids of
  // pages that links point into, and the files each path resolves to, are kept.
  const idCache = new Map();
  const ids = (file) => {
    if (!idCache.has(file)) idCache.set(file, idsOf(readFileSync(file, 'utf8')));
    return idCache.get(file);
  };
  const site = `${origin}${base}`;
  const problems = [];
  let links = 0;
  let anchors = 0;

  // The served file for a path under the base: the file itself, or its directory's index.html.
  const targets = new Map();
  const target = (path) => {
    if (!targets.has(path)) targets.set(path, resolveTarget(path));
    return targets.get(path);
  };
  const resolveTarget = (path) => {
    const rel = path.slice(base.length);
    const file = join(dist, ...rel.split('/').filter(Boolean));
    if (rel === '' || rel.endsWith('/')) return existsSync(join(file, 'index.html')) ? join(file, 'index.html') : null;
    if (existsSync(file) && statSync(file).isFile()) return file;
    return null;
  };

  for (const page of pages) {
    const at = relative(dist, page).split(sep).join('/');
    const pageUrl = new URL(at.replace(/(^|\/)index\.html$/, '$1'), site);
    const html = readFileSync(page, 'utf8');
    if (html.includes('#') && !idCache.has(page)) idCache.set(page, idsOf(html));
    for (const { tag, attr, value } of linksOf(html)) {
      const raw = value.trim();
      if (raw === '') {
        if (!(tag === 'form' && attr === 'action')) problems.push(`${at}: empty ${tag} ${attr}`);
        continue;
      }
      if (/^javascript:/i.test(raw)) {
        problems.push(`${at}: ${tag} ${attr} is a javascript: URL`);
        continue;
      }
      let url;
      try {
        url = new URL(raw, pageUrl);
      } catch {
        problems.push(`${at}: ${tag} ${attr}="${raw}" is not a URL`);
        continue;
      }
      if (!/^https?:$/.test(url.protocol) || url.origin !== origin) continue;
      links += 1;
      let path;
      try {
        path = decodeURIComponent(url.pathname);
      } catch {
        problems.push(`${at}: ${raw} has a malformed escape`);
        continue;
      }
      if (!path.startsWith(base)) {
        problems.push(`${at}: ${raw} is outside the base path ${base}`);
        continue;
      }
      const file = target(path);
      if (!file) {
        problems.push(`${at}: ${raw} has no file in dist/`);
        continue;
      }
      if (url.hash.length > 1 && file.endsWith('.html')) {
        anchors += 1;
        let frag;
        try {
          frag = decodeURIComponent(url.hash.slice(1));
        } catch {
          problems.push(`${at}: ${raw} has a malformed fragment`);
          continue;
        }
        if (frag !== 'top' && !ids(file).has(frag)) problems.push(`${at}: ${raw}: no id "${frag}" on ${relative(dist, file)}`);
      }
    }
  }
  return { pages: pages.length, links, anchors, problems };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const dist = process.argv[2] ?? fileURLToPath(new URL('../dist/', import.meta.url));
  if (!existsSync(dist)) {
    console.error('dist/ is missing: run `npm run build` first.');
    process.exit(1);
  }
  const r = checkLinks(dist);
  if (r.links === 0) r.problems.push('no internal links were found: is the base path right (REGISTRY_BASE)?');
  if (r.problems.length) {
    console.error(`${r.problems.length} broken link(s):`);
    for (const p of r.problems.slice(0, 100)) console.error(`  ${p}`);
    if (r.problems.length > 100) console.error(`  … and ${r.problems.length - 100} more`);
    process.exit(1);
  }
  console.log(`links: ${r.links} internal links and ${r.anchors} anchors on ${r.pages} pages resolve.`);
}
