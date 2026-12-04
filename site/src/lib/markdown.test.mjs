// Unit tests for the publisher Markdown renderer: node --test (run by `npm run test:unit`).
// Hostile input must render (never throw, never take minutes) and never produce a link the
// registry's link rule would refuse.
import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

import { README_HTML_MAX, httpsHost, renderReadme, renderRestricted } from './markdown.ts';

const none = () => undefined;
const timed = (fn) => {
  const t = performance.now();
  const out = fn();
  return { out, ms: performance.now() - t };
};

describe('links', () => {
  it('accepts a lowercase DNS host', () => {
    assert.equal(httpsHost('https://docs.example.org/a?b#c'), 'docs.example.org');
  });
  for (const url of [
    'http://example.org/',
    'https://127.0.0.1/admin',
    'https://192.168.1.1/reboot',
    'https://0x7f000001/',
    'https://%31%32%37.0.0.1/',
    'https://[::1]/',
    'https://user@example.org/',
    'https://example.org:8443/',
    'https://Example.org/',
    'https://localhost/',
    'https://example.123/',
    'javascript:alert(1)',
  ]) {
    it(`refuses ${url}`, () => assert.equal(httpsHost(url), null));
  }
  it('renders a refused link as its text only', () => {
    const html = renderReadme('[admin](https://127.0.0.1/admin)', { picture: none });
    assert.doesNotMatch(html, /href/);
    assert.match(html, /admin/);
  });
});

describe('bidirectional controls', () => {
  it('are removed, and the host is isolated', () => {
    const html = renderReadme('[Official docs ‮](https://evil-phish.example/)', { picture: none });
    assert.doesNotMatch(html, /[‪-‮⁦-⁩]/);
    assert.match(html, /<bdi class="md-host">\(evil-phish\.example\)<\/bdi>/);
  });
});

describe('hostile nesting and size', () => {
  const cases = {
    quotes: `# Pingback\n\n${'>'.repeat(3000)} deep`,
    quotesSpaced: '> '.repeat(5000) + 'deep',
    bullets: '- '.repeat(2000) + 'deep',
    indentedList: Array.from({ length: 3000 }, (_, i) => `${' '.repeat(i * 2)}- a`).join('\n'),
    emphasis: `${'*'.repeat(8192)}x${'*'.repeat(8192)}`,
    links: '[a]('.repeat(65000),
    angles: '<'.repeat(262124),
  };
  for (const [name, md] of Object.entries(cases)) {
    it(`renders ${name} quickly and within the cap`, () => {
      const { out, ms } = timed(() => renderReadme(md, { picture: none }));
      assert.ok(ms < 10_000, `${ms} ms`);
      assert.ok(out.length < README_HTML_MAX + 1024, `${out.length} bytes`);
    });
  }
  for (const n of [20, 25, 31, 32, 33]) {
    it(`renders ${n} nested markers on 200 lines quickly`, () => {
      const line = '> '.repeat(n) + 'x';
      const { ms } = timed(() => {
        renderRestricted(line);
        renderReadme(Array(200).fill(line).join('\n'), { picture: none });
        renderReadme(Array(200).fill('- '.repeat(n) + 'x').join('\n'), { picture: none });
      });
      assert.ok(ms < 3000, `${ms} ms`);
    });
  }
  it('caps a long README in bytes, not characters', () => {
    const md = Array.from({ length: 3000 }, () => '漢字のテキスト'.repeat(10)).join('\n\n');
    const html = renderReadme(md, { picture: none });
    assert.ok(Buffer.byteLength(html) < README_HTML_MAX + 1024, `${Buffer.byteLength(html)} bytes`);
    assert.match(html, /continues/);
  });
  it('restricted Markdown survives deep quotes too', () => {
    const html = renderRestricted('>'.repeat(2600));
    assert.equal(typeof html, 'string');
  });
  it('says where a long README stops', () => {
    const md = Array.from({ length: 4000 }, (_, i) => `Paragraph ${i} ${'words '.repeat(10)}`).join('\n\n');
    const html = renderReadme(md, { picture: none });
    assert.match(html, /The README continues in the bot’s source\./);
    assert.ok(html.length < README_HTML_MAX + 1024);
  });
  it('leaves an ordinary README alone', () => {
    const md = '# Title\n\n> quote\n\n- a\n  - b\n\n**bold** and [link](https://example.org/x)';
    const html = renderReadme(md, { picture: none });
    assert.match(html, /<h3>Title<\/h3>/);
    assert.match(html, /<blockquote>/);
    assert.match(html, /<a href="https:\/\/example\.org\/x" rel="noopener nofollow ugc" class="link-external">link<\/a> <bdi class="md-host">\(example\.org\)<\/bdi>/);
    assert.doesNotMatch(html, /continues/);
  });
});
