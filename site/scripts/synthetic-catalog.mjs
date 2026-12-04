// Generates a large SYNTHETIC dataset in the `zreg aggregate` output format, to measure the
// site at scale. It is never real data and never goes near src/data/generated: it writes to
// target/synthetic/data-<N>/ (or --out) and its manifest says "synthetic" in `generatedBy`.
//
//   node scripts/synthetic-catalog.mjs [--bots 5000] [--seed 1] [--out DIR]
//
// Each bot is one of the five demo bots (scripts/demo-registry.sh, aggregated into
// src/data/generated or $REGISTRY_DATA) with a new app id, name, summary, publisher, dates,
// digests and media paths, so every page renders real shapes: READMEs, previews, permission
// deltas, advisories, screenshots. Deterministic for a given seed.
//
// Why not signed synthetic registries through `zreg build` and `zreg aggregate`? That path
// needs one signed .zbot per release; the demo script takes ~30 s for five bots, so 5,000
// would take hours. The site reads only the aggregate output, so generating it directly
// measures the same thing. The verification itself is covered by crates/zreg/tests.
import { createHash } from 'node:crypto';
import { existsSync, linkSync, mkdirSync, readFileSync, rmSync, writeFileSync, copyFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SITE = fileURLToPath(new URL('..', import.meta.url));
const ROOT = resolve(SITE, '..');
const arg = (name, dflt) => {
  const i = process.argv.indexOf(`--${name}`);
  return i > 0 ? process.argv[i + 1] : dflt;
};
const N = Number(arg('bots', '5000'));
const SEED = Number(arg('seed', '1'));
const OUT = resolve(arg('out', join(ROOT, 'target', 'synthetic', `data-${N}`)));
const env = process.env.REGISTRY_DATA;
const DEMO = resolve(arg('from', env && env.length > 0 ? env : join(SITE, 'src', 'data', 'generated')));

if (!existsSync(join(DEMO, 'bots.json'))) {
  console.error(`synthetic: no demo data in ${DEMO}. Run scripts/demo-registry.sh and npm run data:demo first.`);
  process.exit(1);
}
if (OUT.startsWith(join(SITE, 'src'))) {
  console.error('synthetic: refusing to write inside src/; pass an --out under target/.');
  process.exit(1);
}

// ---------- Deterministic randomness ----------
let state = SEED >>> 0 || 1;
const rand = () => {
  state = (state + 0x6d2b79f5) >>> 0;
  let t = state;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const pick = (a) => a[Math.floor(rand() * a.length)];
const hex = (label) => createHash('sha3-256').update(`${SEED}:${label}`).digest('hex');
const b64id = (label) => createHash('sha256').update(`${SEED}:${label}`).digest('base64url').slice(0, 43);

const read = (rel) => JSON.parse(readFileSync(join(DEMO, rel), 'utf8'));
const templates = read('bots.json').map((b) => read(`bots/${b.appId}.json`));
const demoRegistries = read('registries.json');
const demoAdvisories = read('advisories.json');

// ---------- Vocabulary for names and summaries ----------
const ADJ = ['Quick', 'Tidy', 'Calm', 'Bright', 'Small', 'Steady', 'Friendly', 'Simple', 'Swift', 'Quiet', 'Clever', 'Open', 'Little', 'Busy', 'Gentle', 'Sharp', 'Kind', 'Neat', 'Lucky', 'Clear'];
const NOUN = ['Poll', 'Welcome', 'Ping', 'Radio', 'Ticket', 'Notes', 'Roles', 'Timer', 'Dice', 'Quiz', 'Feeds', 'Digest', 'Board', 'Guard', 'Counter', 'Reminder', 'Weather', 'Tracker', 'Archive', 'Helper', 'Greeter', 'Logbook', 'Cards', 'Trivia', 'Standup'];
const WHAT = ['runs quick polls', 'welcomes new members', 'checks that the host is up', 'plays music in voice channels', 'collects feedback privately', 'posts reminders on a schedule', 'keeps a log of moderator actions', 'rolls dice for tabletop games', 'hosts trivia rounds', 'tracks daily standups', 'posts weather for your city', 'counts reactions on a message', 'lets members pick their own roles', 'summarises long threads', 'shares release notes from your project'];
const HOW = ['with buttons', 'in one command', 'without reading every message', 'with a short form', 'on a timer', 'with no internet access', 'in any channel it can see'];
const CATS = ['community', 'developer', 'fun', 'games', 'integrations', 'moderation', 'music', 'productivity', 'utility'];
const LICENSES = ['MIT', 'Apache-2.0', 'AGPL-3.0-only', 'MPL-2.0', 'BSD-3-Clause', 'GPL-3.0-or-later'];
const TAGS = ['polls', 'buttons', 'forms', 'voice', 'games', 'reminders', 'logs', 'roles', 'feeds', 'weather', 'trivia', 'dice', 'notes', 'standup', 'welcome'];
const HOSTS = ['api.open-meteo.com', 'relay.example.org', 'hooks.example.net', 'feeds.example.com', 'status.example.io'];

// ---------- Registries: official, community and one third-party registry ----------
const official = demoRegistries.find((r) => r.origin === 'official') ?? demoRegistries[0];
const community = demoRegistries.find((r) => r.origin === 'community') ?? demoRegistries[0];
const third = {
  ...community,
  source: 'harbor',
  name: 'Harbor Picks (synthetic)',
  id: b64id('registry:third'),
  origin: 'third_party',
  label: 'third_party',
  profile: 'community',
  catalogUrl: 'https://picks.example.org/catalog.json',
  homepage: 'https://picks.example.org',
  revokedKeys: [],
};
const regs = [official, community, third].map((r) => ({ ...r, bots: 0, expired: false }));
const ref = (r) => ({ source: r.source, name: r.name, id: r.id, origin: r.origin });
const chooseRegistry = () => {
  const x = rand();
  return x < 0.02 ? regs[0] : x < 0.9 ? regs[1] : regs[2];
};

// ---------- Publishers: about five bots each ----------
const publisherCount = Math.max(1, Math.round(N / 5));
const publishers = Array.from({ length: publisherCount }, (_, i) => {
  const handle = `synth-${i.toString(36)}`;
  const name = `${pick(ADJ)} ${pick(NOUN)} Studio ${i}`;
  return { handle, name, slug: handle, key: b64id(`key:${handle}`), github: { login: `${handle}-dev`, githubId: 9_000_000 + i } };
});

// ---------- Bots ----------
const today = Date.UTC(2026, 11, 4);
const day = 86_400_000;
const dateOf = (ms) => new Date(ms).toISOString().slice(0, 10);

mkdirSync(join(ROOT, 'target', 'tmp'), { recursive: true });
rmSync(OUT, { recursive: true, force: true });
mkdirSync(join(OUT, 'bots'), { recursive: true });

const rows = [];
const pubBots = new Map();
const catBots = new Map(CATS.map((c) => [c, []]));
const advisoryRows = [];
let media = 0;

for (let i = 0; i < N; i++) {
  const t = templates[i % templates.length];
  const reg = chooseRegistry();
  reg.bots += 1;
  const pub = publishers[Math.floor(rand() * publishers.length)];
  const appId = `io.github.${pub.handle}.bot${i}`;
  const name = `${pick(ADJ)} ${pick(NOUN)} ${i}`;
  const summary = `${name.split(' ').slice(0, 2).join(' ')} ${pick(WHAT)} ${pick(HOW)}.`;
  const updated = today - Math.floor(rand() * 720) * day;
  const categories = [...new Set([pick(CATS), ...(rand() < 0.4 ? [pick(CATS)] : [])])];
  const tags = [...new Set([pick(TAGS), pick(TAGS), pick(TAGS)])];
  const network = rand() < 0.3 ? [pick(HOSTS)] : [];
  const base = `media/${reg.id}/${appId}`;
  const keepShots = rand() < 0.3;

  // Files: copy the template's verified files to this bot's media path (hard links).
  const files = [];
  for (const f of t.files) {
    if (f.path.startsWith('screenshots/') && !keepShots) continue;
    const from = join(DEMO, f.media);
    const to = join(OUT, base, f.path);
    mkdirSync(dirname(to), { recursive: true });
    try {
      linkSync(from, to);
    } catch {
      copyFileSync(from, to);
    }
    media += 1;
    files.push({ ...f, media: `${base}/${f.path}` });
  }
  const hasIcon = files.some((f) => f.path === t.listing.icon);
  const screenshots = (t.listing.screenshots ?? []).filter(() => keepShots);

  const releases = t.releases.map((r, k) => {
    const date = dateOf(updated - k * 30 * day);
    const sha3 = hex(`${appId}:${k}`);
    return {
      ...r,
      advisories: [],
      release: {
        ...r.release,
        date,
        sha3,
        header_hash: hex(`${appId}:${k}:h`),
        manifest_sha3: hex(`${appId}:${k}:m`),
        key: pub.key,
        url: `https://example.org/releases/${appId}-${r.release.version}.zbot`,
        manifest: { ...r.release.manifest, app_id: appId, name },
        source: { ...r.release.source, repo: `https://github.com/${pub.handle}/bot${i}` },
      },
    };
  });

  // About one bot in a hundred has an advisory against its oldest release.
  const advisories = [];
  if (rand() < 0.01 && demoAdvisories[0]) {
    const a = {
      ...demoAdvisories[0].advisory,
      id: `ZBA-2026-${String(advisoryRows.length + 2).padStart(4, '0')}`,
      summary: `${name} before ${releases[0].release.version} shows more than it should on each card.`,
      affected: [{ app_id: appId, fixed: releases[0].release.version }],
    };
    advisories.push(a);
    releases[releases.length - 1].advisories = [a.id];
    advisoryRows.push({ registry: ref(reg), advisory: a, bots: [appId] });
  }

  const row = {
    ...t.summary,
    appId,
    name,
    summary,
    description: summary,
    publisher: { handle: pub.handle, name: pub.name, slug: pub.slug },
    origin: reg.origin,
    registry: ref(reg),
    version: releases[0].release.version,
    updated: dateOf(updated),
    commands: t.summary.commands,
    reach: { network, readsAll: rand() < 0.15 },
    categories,
    tags,
    license: pick(LICENSES),
    latest: { stable: { version: releases[0].release.version, date: dateOf(updated) } },
    trust: {
      ...t.summary.trust,
      origin: reg.origin,
      registryId: reg.id,
      signature: { publisher: pub.name, key: pub.key, keyChanged: false },
      github: [{ login: pub.github.login, githubId: pub.github.githubId }],
      provenance: rand() < 0.25 ? { repo: `${pub.handle}/bot${i}`, workflow: '.github/workflows/release.yml', subjectSha256: hex(`${appId}:prov`).slice(0, 64) } : null,
      source: { repo: `https://github.com/${pub.handle}/bot${i}`, rev: hex(`${appId}:rev`).slice(0, 40), commitUrl: `https://github.com/${pub.handle}/bot${i}/commit/${hex(`${appId}:rev`).slice(0, 40)}` },
    },
    advisories: advisories.map((a) => ({ id: a.id, severity: a.severity, summary: a.summary })),
    previews: (t.listing.previews ?? []).length,
    screenshots: screenshots.length,
  };
  if (hasIcon) row.icon = `${base}/${t.listing.icon}`;
  else delete row.icon;

  const detail = {
    ...t,
    summary: row,
    listing: { ...t.listing, publisher: pub.handle, summary, categories, tags, license: row.license, screenshots, source: { repo: row.trust.source.repo } },
    publisher: { ...t.publisher, handle: pub.handle, publisher: { ...t.publisher.publisher, name: pub.name, keys: [{ id: pub.key, added: '2026-01-01', status: 'active' }] } },
    files,
    releases,
    advisories,
  };
  writeFileSync(join(OUT, 'bots', `${appId}.json`), JSON.stringify(detail));
  rows.push(row);
  if (!pubBots.has(pub.handle)) pubBots.set(pub.handle, { pub, reg, bots: [] });
  pubBots.get(pub.handle).bots.push(appId);
  for (const c of categories) catBots.get(c).push(appId);
}

rows.sort((a, b) => a.appId.localeCompare(b.appId));
const write = (rel, v) => writeFileSync(join(OUT, rel), JSON.stringify(v));
write('bots.json', rows);
write('registries.json', regs);
write(
  'publishers.json',
  [...pubBots.values()]
    .map(({ pub, reg, bots }) => ({
      handle: pub.handle,
      name: pub.name,
      slug: pub.slug,
      registry: ref(reg),
      publisher: { handle: pub.handle, publisher: { ...templates[0].publisher.publisher, name: pub.name }, verified_namespaces: [] },
      bots: bots.sort(),
    }))
    .sort((a, b) => a.slug.localeCompare(b.slug)),
);
write('categories.json', CATS.filter((c) => catBots.get(c).length > 0).map((slug) => ({ slug, bots: catBots.get(slug).sort() })));
const collections = Array.from({ length: 6 }, (_, k) => ({
  slug: `synthetic-${k}`,
  registry: ref(regs[1]),
  title: `${pick(ADJ)} picks ${k}`,
  description: 'A synthetic collection for measuring the site.',
  bots: Array.from({ length: 12 }, () => rows[Math.floor(rand() * rows.length)].appId).filter((v, x, a) => a.indexOf(v) === x),
}));
write('collections.json', collections);
write('advisories.json', [...demoAdvisories.filter((a) => a.bots.every((b) => rows.some((r) => r.appId === b))), ...advisoryRows]);
write('manifest.json', {
  spec: 1,
  generatedBy: 'zreg aggregate (synthetic data from site/scripts/synthetic-catalog.mjs: not verified, never deploy)',
  generatedAt: Math.floor(today / 1000),
  sources: regs.map((r) => ({ source: r.source, registryId: r.id, serial: r.serial, sha3: hex(`catalog:${r.id}`) })),
  warnings: [],
});
console.log(`synthetic: ${N} bots, ${publishers.length} publishers, ${advisoryRows.length} advisories, ${media} media files in ${OUT}`);
