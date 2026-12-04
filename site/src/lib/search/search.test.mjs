// Unit tests for the search core: node --test (run by `npm run test:unit`).
// The modules are TypeScript with erasable syntax only, so Node runs them directly.
import assert from 'node:assert/strict';
import { gzipSync } from 'node:zlib';
import { describe, it } from 'node:test';

import { buildIndex, previewFeatures } from './build.ts';
import { Engine, nameMatch } from './engine.ts';
import { chipText, licenceMatches, matches, readState, writeState, validFilter } from './filters.ts';
import { parseIntent, removeFilterText } from './intent.ts';
import { syntheticBots } from './synthetic.ts';
import { decodeVarints, encodeVarints } from './model.ts';
import { editDistance, fold, tokenize, trigrams } from './text.ts';
import { NAMESPACE_LABEL, PROVENANCE_LABEL } from './filters.ts';
import { SIGNALS } from '../trust.ts';

const NOW = Date.parse('2026-12-04T12:00:00Z');

/** A bot row with defaults; override what a test needs. */
function bot(o) {
  const appId = o.appId;
  const origin = o.origin ?? 'community';
  return {
    row: {
      appId,
      name: o.name,
      summary: o.summary ?? '',
      publisher: o.publisher ?? { handle: 'mira-okafor', name: 'Mira Okafor', slug: 'mira-okafor' },
      origin,
      registry: { source: origin, name: `${origin} registry`, id: origin.padEnd(43, 'x'), origin },
      version: '1.0.0',
      channel: 'stable',
      updated: o.updated ?? '2026-11-30',
      commands: o.commands ?? [],
      reach: { network: o.network ?? [], readsAll: o.readsAll ?? false },
      categories: o.categories ?? ['utility'],
      tags: o.tags ?? [],
      license: o.license ?? 'MIT',
      permissions: o.permissions ?? ['VIEW_CHANNEL', 'SEND_MESSAGES'],
      capabilities: o.capabilities ?? [],
      localNetwork: [],
      storageBytes: 0,
      events: [],
      size: o.size ?? 300_000,
      world: o.world ?? 'zaun:bot/bot@0.1.0',
      latest: {},
      trust: {
        origin,
        registryId: '',
        signature: { publisher: 'x', key: 'k', keyChanged: false },
        github: [],
        namespace: o.namespace ? { namespace: appId } : null,
        provenance: o.provenance ? { repo: 'a/b', workflow: 'w', subjectSha256: '0' } : null,
        source: { repo: 'a/b', rev: '0' },
      },
      advisories: [],
      previews: 0,
      screenshots: 0,
    },
    buttons: o.buttons,
    form: o.form,
  };
}

const FIXTURE = [
  bot({ appId: 'io.github.mira-okafor.quickpoll', name: 'Quick Poll', summary: 'Run a vote with buttons.', commands: ['poll'], tags: ['poll', 'vote'], categories: ['productivity', 'community'], buttons: true, namespace: true }),
  bot({ appId: 'io.github.mira-okafor.pingback', name: 'Pingback', summary: 'Answers /ping with latency.', commands: ['ping'], tags: ['uptime'], categories: ['utility', 'developer'], license: 'MIT OR Apache-2.0', namespace: true }),
  bot({ appId: 'org.zaun.examples.music', name: 'Music', summary: 'Plays songs in voice channels.', commands: ['play', 'skip', 'queue'], tags: ['radio'], categories: ['music'], capabilities: ['voice'], network: ['music.example.org'], origin: 'official', publisher: { handle: 'zaun', name: 'Zaun', slug: 'zaun' }, world: 'zaun:bot/bot@0.2.0', size: 2_000_000, provenance: true, updated: '2026-06-01' }),
  bot({ appId: 'example.harborlabs.gatekeeper', name: 'Gatekeeper', summary: 'Moderation: ban, kick and warn with reasons.', commands: ['ban', 'kick', 'warn'], tags: ['moderation'], categories: ['moderation'], permissions: ['BAN_MEMBERS', 'KICK_MEMBERS'], publisher: { handle: 'harbor-labs', name: 'Harbor Labs', slug: 'harbor-labs' }, form: true, license: 'AGPL-3.0-only' }),
  bot({ appId: 'example.harborlabs.welcome', name: 'Welcome Mat', summary: 'Greets new members by DM.', commands: ['dm-me'], tags: ['welcome', 'onboarding'], categories: ['community'], capabilities: ['members', 'dms'], publisher: { handle: 'harbor-labs', name: 'Harbor Labs', slug: 'harbor-labs' }, license: 'GPL-3.0-or-later' }),
  bot({ appId: 'net.example.pollster', name: 'Pollster', summary: 'Surveys that post results.', commands: ['survey'], tags: ['survey'], categories: ['productivity'], origin: 'third_party', network: ['api.pollster.net'], readsAll: true }),
];

const ix = buildIndex(FIXTURE, 1);
const engine = new Engine(ix);
const ctx = { publishers: ix.pub };
const names = (text, filters = [], sort = 'relevance') =>
  engine.search({ text, filters, sort, now: NOW }).hits.map((h) => h.doc.name);
const chips = (q) => parseIntent(q, ctx).chips.map((c) => `${c.filter.key}:${c.filter.value}`);

describe('text', () => {
  it('folds accents and case', () => assert.equal(fold('Café ÉCLAIR'), 'cafe eclair'));
  it('splits app ids and hosts into words', () =>
    assert.deepEqual(tokenize('io.github.mira-okafor.quickpoll'), ['io', 'github', 'mira', 'okafor', 'quickpoll']));
  it('marks the start in trigrams', () => assert.deepEqual(trigrams('poll'), ['^po', 'pol', 'oll']));
  it('counts transpositions as one edit', () => {
    assert.equal(editDistance('plol', 'poll', 2), 1);
    assert.equal(editDistance('moderaton', 'moderation', 2), 1);
    assert.equal(editDistance('abc', 'xyz', 1), 2);
  });
});

describe('scorer', () => {
  it('ranks a name prefix above a summary mention', () => assert.equal(names('poll')[0], 'Quick Poll'));
  it('prefers an exact word over a prefix over a fragment', () => {
    // "poll": exact in Quick Poll (name), inside "pollster" as a prefix.
    const r = names('poll');
    assert.ok(r.indexOf('Quick Poll') < r.indexOf('Pollster'));
  });
  it('matches the word being typed as a prefix', () => assert.deepEqual(names('gatek'), ['Gatekeeper']));
  it('tolerates a typo', () => assert.equal(names('gatekeper')[0], 'Gatekeeper'));
  it('tolerates a transposition', () => assert.equal(names('pnigback')[0], 'Pingback'));
  it('does not fuzz short words', () => assert.deepEqual(names('pnig'), []));
  it('finds a word inside a compound name', () => assert.ok(names('pollster').includes('Pollster')));
  it('weighs commands above summaries', () => {
    // "ban" is a Gatekeeper command; no other bot mentions it.
    assert.equal(names('ban')[0], 'Gatekeeper');
    const hit = engine.search({ text: 'ban', filters: [], sort: 'relevance', now: NOW }).hits[0];
    assert.equal(hit.command, 'ban');
  });
  it('finds by publisher and host', () => {
    assert.deepEqual(names('harbor labs').sort(), ['Gatekeeper', 'Welcome Mat']);
    assert.deepEqual(names('music.example.org'), ['Music']);
  });
  it('requires every word, then falls back to partial matches', () => {
    const r = engine.search({ text: 'poll zebra', filters: [], sort: 'relevance', now: NOW });
    assert.equal(r.partial, true);
    assert.equal(r.hits[0].doc.name, 'Quick Poll');
    assert.equal(engine.search({ text: 'quick poll', filters: [], sort: 'relevance', now: NOW }).partial, false);
  });
  it('sorts by name with no text, never by source', () => {
    assert.deepEqual(names(''), ['Gatekeeper', 'Music', 'Pingback', 'Pollster', 'Quick Poll', 'Welcome Mat']);
  });
  it('sorts by update and size', () => {
    assert.equal(names('', [], 'updated').at(-1), 'Music');
    assert.equal(names('', [], 'size').at(-1), 'Music');
  });
  it('highlights the matched part of a name', () => {
    assert.deepEqual(nameMatch('Quick Poll', 'po'), [6, 8]);
    assert.equal(nameMatch('Quick Poll', 'zz'), null);
  });
});

describe('filters', () => {
  it('filters by reach, source, capability and permission', () => {
    assert.ok(!names('', [{ key: 'net', value: 'none' }]).includes('Music'));
    assert.deepEqual(names('', [{ key: 'source', value: 'official' }]), ['Music']);
    assert.deepEqual(names('', [{ key: 'cap', value: 'voice' }]), ['Music']);
    assert.deepEqual(names('', [{ key: 'perm', value: 'BAN_MEMBERS' }]), ['Gatekeeper']);
    assert.ok(!names('', [{ key: 'reads', value: 'none' }]).includes('Pollster'));
  });
  it('treats values of one key as alternatives, keys as all required', () => {
    assert.deepEqual(names('', [{ key: 'source', value: 'official' }, { key: 'source', value: 'third_party' }]), ['Music', 'Pollster']);
    assert.deepEqual(names('', [{ key: 'source', value: 'official' }, { key: 'net', value: 'none' }]), []);
  });
  it('compares worlds as "not newer than"', () => {
    assert.ok(!names('', [{ key: 'world', value: '0.1' }]).includes('Music'));
    assert.ok(names('', [{ key: 'world', value: '0.3' }]).includes('Music'));
  });
  it('matches licence families', () => {
    assert.ok(licenceMatches('MIT OR Apache-2.0', 'apache'));
    assert.ok(licenceMatches('GPL-3.0-or-later', 'GPL'));
    assert.ok(!licenceMatches('AGPL-3.0-only', 'gpl'));
    assert.ok(licenceMatches('AGPL-3.0-only', 'AGPL-3.0-only'));
  });
  it('filters by trust signals, size, freshness, command and preview', () => {
    assert.deepEqual(names('', [{ key: 'prov', value: '1' }]), ['Music']);
    assert.deepEqual(names('', [{ key: 'ns', value: '1' }]), ['Pingback', 'Quick Poll']);
    assert.ok(!names('', [{ key: 'size', value: '1m' }]).includes('Music'));
    assert.ok(!names('', [{ key: 'recent', value: '30' }]).includes('Music'));
    assert.deepEqual(names('', [{ key: 'cmd', value: 'kick' }]), ['Gatekeeper']);
    assert.deepEqual(names('', [{ key: 'ui', value: 'buttons' }]), ['Quick Poll']);
    assert.deepEqual(names('', [{ key: 'ui', value: 'form' }]), ['Gatekeeper']);
  });
  it('finds a topic in names, commands and tags', () => {
    assert.deepEqual(names('', [{ key: 'topic', value: 'poll' }]).sort(), ['Pollster', 'Quick Poll']);
  });
  it('rejects malformed values from a URL', () => {
    assert.equal(validFilter({ key: 'cmd', value: 'ban;drop' }), false);
    assert.equal(validFilter({ key: 'source', value: 'trusted' }), false);
    assert.equal(validFilter({ key: 'world', value: '0.3' }), true);
  });
  it('round-trips URL state, dropping junk', () => {
    const s = readState(new URLSearchParams('q=poll&source=official&cat=music&cat=nope&sort=updated&evil=1'));
    assert.deepEqual(s, { q: 'poll', filters: [{ key: 'source', value: 'official' }, { key: 'cat', value: 'music' }], sort: 'updated' });
    assert.equal(writeState(s), 'q=poll&source=official&cat=music&sort=updated');
    assert.equal(readState(new URLSearchParams('sort=loud')).sort, 'relevance');
  });
  it('labels chips in plain words, with the trust vocabulary', () => {
    assert.deepEqual(chipText({ key: 'net', value: 'none' }), { kind: '', label: 'No internet access' });
    assert.equal(chipText({ key: 'pub', value: 'zaun' }, engine.publisherName).label, 'Zaun');
    assert.equal(NAMESPACE_LABEL, SIGNALS.namespace.name);
    assert.equal(PROVENANCE_LABEL, SIGNALS.provenance.name);
  });
});

describe('intent parser', () => {
  const cases = [
    ['without network access', ['net:none']],
    ['works offline', ['net:none']],
    ['no internet', ['net:none']],
    ['lightweight', ['size:1m']],
    ['something small', ['size:1m']],
    ['with buttons', ['ui:buttons']],
    ['polls', ['topic:poll']],
    ['moderation', ['cat:moderation']],
    ['works with my host 0.3', ['world:0.3']],
    ['bot world 0.2.0', ['world:0.2']],
    ['/ban', ['cmd:ban']],
    ['official', ['source:official']],
    ['community', ['source:community']],
    ['verified namespace', ['ns:1']],
    ['with provenance', ['prov:1']],
    ['recently updated', ['recent:30']],
    ['by harbor labs', ['pub:harbor-labs']],
    ['by @mira-okafor', ['pub:mira-okafor']],
    ['MIT licensed', ['lic:MIT']],
    ['apache 2.0', ['lic:Apache']],
    ['agpl', ['lic:AGPL']],
    ['dms', ['cap:dms']],
    ['sends direct messages', ['cap:dms']],
    ['voice', ['cap:voice']],
  ];
  for (const [q, want] of cases) it(`"${q}"`, () => assert.deepEqual(chips(q), want));

  it('combines phrases and leaves the rest as text', () => {
    const r = parseIntent('polls without network access by mira', ctx);
    assert.deepEqual(r.chips.map((c) => c.filter.key).sort(), ['net', 'pub', 'topic']);
    assert.equal(r.text, '');
    const t = parseIntent('trivia game for my community', ctx);
    assert.deepEqual(t.chips.map((c) => `${c.filter.key}:${c.filter.value}`), ['cat:games', 'source:community']);
  });
  it('keeps unknown publishers and plain words as text', () => {
    const r = parseIntent('reminders by nobody-known', ctx);
    assert.deepEqual(r.chips, []);
    assert.equal(r.text, 'reminders by nobody-known');
  });
  it('drops filler words from the text', () => assert.equal(parseIntent('find me a bot for ping', ctx).text, 'ping'));
  it('does not read a negated capability as asking for it', () => {
    assert.deepEqual(chips('no voice'), []);
    assert.deepEqual(chips('without dms'), []);
  });
  it('does not take words inside other words', () => {
    assert.deepEqual(chips('submit'), []);
    assert.deepEqual(chips('smallville'), []);
    assert.deepEqual(chips('a/ban'), []);
  });
  it('removing a chip removes its phrase', () => {
    assert.equal(removeFilterText('polls without network access', { key: 'net', value: 'none' }, ctx), 'polls');
    assert.equal(removeFilterText('offline poll no internet', { key: 'net', value: 'none' }, ctx), 'poll');
  });
  it('turns /commands into command filters that rank the bot', () => {
    const r = parseIntent('/ban', ctx);
    const res = engine.search({ text: r.text, filters: r.chips.map((c) => c.filter), sort: 'relevance', now: NOW });
    assert.deepEqual(res.hits.map((h) => [h.doc.name, h.command]), [['Gatekeeper', 'ban']]);
  });
});

describe('index', () => {
  it('round-trips varints', () => {
    const xs = [0, 1, 31, 32, 1023, 1024, 5000, 2 ** 31, 2 ** 40];
    assert.deepEqual(decodeVarints(encodeVarints(xs)), xs);
  });
  it('stores icons relative to the bot media folder', () => {
    const b = bot({ appId: 'a.b.c', name: 'C' });
    b.row.icon = `/base/media/${b.row.registry.id}/a.b.c/icon.png`;
    const one = buildIndex([b], 0, '/base/media/');
    assert.equal(one.docs[0][7], 'icon.png');
    assert.equal(new Engine(one).docs[0].icon, b.row.icon);
    b.row.icon = 'https://elsewhere.example/icon.png';
    assert.equal(new Engine(buildIndex([b], 0, '/base/media/')).docs[0].icon, undefined);
  });
  it('reads preview features', () => {
    const steps = [
      { kind: 'bot_message', message: { components: [{ type: 1, components: [{ type: 2, label: 'Yes' }] }] } },
      { kind: 'modal', modal: { custom_id: 'm', title: 't', components: [] } },
    ];
    assert.deepEqual(previewFeatures([{ preview: { steps } }]), { buttons: true, form: true });
    assert.deepEqual(previewFeatures([{ preview: null }, { preview: { steps: 'x' } }]), { buttons: false, form: false });
  });
  it('builds an empty index', () => {
    const e = buildIndex([]);
    assert.equal(e.docs.length, 0);
    assert.deepEqual(new Engine(e).search({ text: 'x', filters: [], sort: 'relevance', now: NOW }).hits, []);
  });
  it('stays compact and fast at 5,000 bots', () => {
    const big = buildIndex(syntheticBots(5000, 7));
    const json = JSON.stringify(big);
    const raw = Buffer.byteLength(json);
    const gz = gzipSync(json, { level: 9 }).length;
    const t0 = performance.now();
    const e = new Engine(JSON.parse(json));
    const t1 = performance.now();
    for (const q of ['poll', 'gatekeper', 'music radio', 'm', 'weather forecast offline']) {
      e.search({ text: q, filters: [], sort: 'relevance', now: NOW });
    }
    const t2 = performance.now();
    const parts = Object.fromEntries(
      ['docs', 'terms', 'post', 'pub', 'host'].map((k) => [k, Buffer.byteLength(JSON.stringify(big[k]))]),
    );
    console.log(
      `# 5,000 bots: ${raw} bytes raw, ${gz} gzip; terms ${big.terms.length}; parts ${JSON.stringify(parts)}; load ${(t1 - t0).toFixed(1)} ms, 5 queries ${(t2 - t1).toFixed(1)} ms`,
    );
    assert.ok(gz < 600_000, `gzip ${gz}`);
    assert.ok(raw < 2_000_000, `raw ${raw}`);
    assert.ok(t2 - t1 < 1500);
  });
  it('counts facets in one pass, exactly as filtering each one would', () => {
    const e = new Engine(buildIndex(syntheticBots(1500, 3)));
    const facets = [
      ...['official', 'community', 'third_party'].map((value) => ({ key: 'source', value })),
      ...['music', 'games', 'moderation', 'utility'].map((value) => ({ key: 'cat', value })),
      ...['voice', 'dms', 'message_content'].map((value) => ({ key: 'cap', value })),
      { key: 'net', value: 'none' },
      { key: 'reads', value: 'none' },
      { key: 'size', value: '1m' },
      { key: 'recent', value: '30' },
    ];
    const ctx = { now: NOW, topicRows: e.topicRows };
    // What browse did before: a text-only search, then per kind the other filters, then the facet.
    const slow = (text, filters) => {
      const textHits = e.search({ text, filters: [], sort: 'name', now: NOW }, 0).hits;
      return facets.map((f) => {
        const others = filters.filter((x) => x.key !== f.key);
        return textHits.filter((h) => matches(h.doc, others, ctx) && matches(h.doc, [f], ctx)).length;
      });
    };
    const cases = [
      ['', []],
      ['music', []],
      ['poll vote', [{ key: 'source', value: 'community' }]],
      ['', [{ key: 'cat', value: 'music' }, { key: 'cat', value: 'games' }, { key: 'net', value: 'none' }]],
      ['bot', [{ key: 'cap', value: 'voice' }, { key: 'reads', value: 'none' }, { key: 'source', value: 'official' }]],
      ['zzzz qqqq', []],
    ];
    for (const [text, filters] of cases) assert.deepEqual(e.facetCounts(text, filters, facets, NOW), slow(text, filters), `${text} ${JSON.stringify(filters)}`);
  });
});
