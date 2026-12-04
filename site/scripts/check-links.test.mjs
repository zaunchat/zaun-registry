// Unit tests for the dist link checker: node --test (run by `npm run test:unit`). It must find
// a broken page link, a missing anchor and a broken link inside a <template>, and pass a clean
// site, so a green `npm test` means something.
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, describe, it } from 'node:test';
import { fileURLToPath } from 'node:url';

import { checkLinks } from './check-links.mjs';

const TMP = fileURLToPath(new URL('../../target/tmp/', import.meta.url));
mkdirSync(TMP, { recursive: true });
const dirs = [];
after(() => dirs.forEach((d) => rmSync(d, { recursive: true, force: true })));

function site(pages) {
  const dist = mkdtempSync(join(TMP, 'links-'));
  dirs.push(dist);
  for (const [path, html] of Object.entries(pages)) {
    mkdirSync(join(dist, path, '..'), { recursive: true });
    writeFileSync(join(dist, path), html);
  }
  return dist;
}

const cfg = { base: '/b/', origin: 'https://example.org' };
const TRUST = '<h2 id="third-party">Third party</h2>';

describe('link checker', () => {
  it('passes a clean site and counts what it checked', () => {
    const r = checkLinks(
      site({
        'index.html': `<a href="#main">skip</a><main id="main"><a href="/b/trust/#third-party">t</a><a href="trust/">t</a><a href="https://elsewhere.example/x">x</a><link rel="canonical" href="https://example.org/b/"><img src="/b/a.png"><form action="/b/"></form></main>`,
        'trust/index.html': TRUST,
        'a.png': 'png',
      }),
      cfg,
    );
    assert.deepEqual(r.problems, []);
    assert.equal(r.links, 6);
    assert.equal(r.anchors, 2);
  });
  it('finds a page that does not exist, a missing anchor, and a link outside the base', () => {
    const r = checkLinks(
      site({
        'index.html': '<a href="/b/bots/missing/">m</a><a href="/b/trust/#nope">n</a><a href="/other/">o</a><a href="javascript:alert(1)">j</a>',
        'trust/index.html': TRUST,
      }),
      cfg,
    );
    assert.equal(r.problems.length, 4);
    assert.match(r.problems.join('\n'), /bots\/missing\/ has no file/);
    assert.match(r.problems.join('\n'), /no id "nope"/);
    assert.match(r.problems.join('\n'), /outside the base path/);
    assert.match(r.problems.join('\n'), /javascript:/);
  });
  it('checks links inside a template', () => {
    const r = checkLinks(site({ 'bots/index.html': '<template id="t"><li><a href="/b/bots/sample.bot.template/">x</a></li></template>' }), cfg);
    assert.equal(r.problems.length, 1);
  });
  it('decodes fragments and entities', () => {
    const r = checkLinks(
      site({ 'index.html': '<a href="/b/v/#v1.0.0%2Bbuild">v</a><a href="/b/v/?a=1&amp;b=2#x">q</a>', 'v/index.html': '<li id="v1.0.0+build"></li><p id="x"></p>' }),
      cfg,
    );
    assert.deepEqual(r.problems, []);
  });
});
