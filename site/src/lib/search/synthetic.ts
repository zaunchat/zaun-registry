// A synthetic registry for measuring the index (size and speed) at scale. Deterministic: the
// same seed always gives the same bots. Test and measurement only; never used by the site.
import type { BotRow, CapabilityFlag, Category } from '../types';
import type { BuildInput } from './build.ts';
import { CAPABILITY_ORDER, CATEGORY_ORDER } from './model.ts';

function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const WORDS =
  'ping poll vote survey welcome greet rules role reaction ticket support queue music radio playlist song lyric trivia quiz game dice card chess wordle level rank xp leaderboard reminder timer schedule event calendar standup meeting note todo task kanban issue release deploy build status uptime monitor alert feed news weather forecast translate dictionary define wiki search archive backup log audit moderation spam filter warn mute ban kick slowmode captcha verify invite counter birthday quote meme joke fact cat dog photo gallery giveaway raffle economy shop coin bank stock crypto price track github git commit review pull deploy webhook bridge relay forward digest summary stats analytics report export import sync calendar timezone clock countdown pomodoro focus study flash deck language practice'.split(
    ' ',
  );
const NAMES =
  'Ping Pollster Gatekeeper Herald Lantern Beacon Compass Ledger Harbor Anchor Sentinel Warden Courier Scribe Atlas Echo Relay Signal Tally Quill Ember Maple Juniper Orbit Pixel Nimbus Cobalt Granite Willow Falcon Otter Badger Heron Kestrel Puffin Lynx Marten Wren Finch Raven Sparrow Comet Nova Pulse Vector Spindle Loom Tinker Forge Anvil Bellows Hearth Kettle'.split(
    ' ',
  );
const SUFFIX = ['', ' Bot', ' Desk', ' Pro', ' Lite', ' Hub', ' Kit', ' Board', ' Box', ' Helper'];
const PERMS = [
  'VIEW_CHANNEL',
  'SEND_MESSAGES',
  'EMBED_LINKS',
  'ATTACH_FILES',
  'ADD_REACTIONS',
  'MANAGE_MESSAGES',
  'MANAGE_ROLES',
  'KICK_MEMBERS',
  'BAN_MEMBERS',
  'MODERATE_MEMBERS',
  'CONNECT',
  'SPEAK',
  'MANAGE_CHANNELS',
  'MENTION_EVERYONE',
  'READ_MESSAGE_HISTORY',
  'CREATE_INVITE',
];
const LICENCES = ['MIT', 'Apache-2.0', 'MIT OR Apache-2.0', 'GPL-3.0-only', 'AGPL-3.0-only', 'MPL-2.0', 'BSD-3-Clause', 'ISC', 'Unlicense'];
const WORLDS = ['zaun:bot/bot@0.1.0', 'zaun:bot/bot@0.2.0'];
const TLDS = ['org', 'net', 'io', 'dev', 'app', 'example'];

const pick = <T>(r: () => number, xs: readonly T[]): T => xs[Math.floor(r() * xs.length)] as T;
const some = <T>(r: () => number, xs: readonly T[], min: number, max: number): T[] => {
  const n = min + Math.floor(r() * (max - min + 1));
  const out = new Set<T>();
  while (out.size < Math.min(n, xs.length)) out.add(pick(r, xs));
  return [...out];
};
const cap = (s: string): string => s.charAt(0).toUpperCase() + s.slice(1);

/** `n` synthetic bots from `publishers` publishers. */
export function syntheticBots(n: number, seed = 1, publishers = Math.max(1, Math.round(n / 6))): BuildInput[] {
  const r = rng(seed);
  const pubs = Array.from({ length: publishers }, (_, i) => {
    const handle = `${pick(r, WORDS)}-${pick(r, WORDS)}-${i}`;
    return { handle, name: handle.split('-').slice(0, 2).map(cap).join(' '), slug: handle };
  });
  const regs = [
    { source: 'official', name: 'Zaun Official Bots', id: 'O'.repeat(43), origin: 'official' as const },
    { source: 'community', name: 'Zaun Community Bots', id: 'C'.repeat(43), origin: 'community' as const },
    { source: 'acme', name: 'Acme Internal', id: 'A'.repeat(43), origin: 'third_party' as const },
  ];
  const out: BuildInput[] = [];
  for (let i = 0; i < n; i++) {
    const pub = pick(r, pubs);
    const reg = r() < 0.1 ? regs[0] : r() < 0.95 ? regs[1] : regs[2];
    const name = `${pick(r, NAMES)}${pick(r, SUFFIX)}${r() < 0.3 ? ` ${cap(pick(r, WORDS))}` : ''}`;
    const words = some(r, WORDS, 8, 16);
    // Real summaries run 60 to 110 characters (the limit is 140).
    const summary = `${cap(words.slice(0, 4).join(' '))} for your community: ${words.slice(4).join(', ')}`.slice(0, 60 + Math.floor(r() * 50));
    const appId = `io.github.${pub.handle}.${name.toLowerCase().replace(/[^a-z0-9]+/g, '')}${i}`;
    const commands = some(r, WORDS, 1, 6);
    const hosts = r() < 0.4 ? some(r, WORDS, 1, 2).map((w) => `api.${w}.${pick(r, TLDS)}`) : [];
    const day = 20_300 + Math.floor(r() * 500);
    const date = new Date(day * 86_400_000).toISOString().slice(0, 10);
    const caps: CapabilityFlag[] = CAPABILITY_ORDER.filter(() => r() < 0.12);
    const row: BotRow = {
      appId,
      name,
      summary,
      publisher: pub,
      origin: reg?.origin ?? 'community',
      registry: reg ?? regs[1]!,
      version: `${Math.floor(r() * 3)}.${Math.floor(r() * 10)}.${Math.floor(r() * 10)}`,
      channel: r() < 0.05 ? 'prerelease' : 'stable',
      updated: date,
      icon: r() < 0.8 ? `/media/${(reg ?? regs[1]!).id}/${appId}/icon.webp` : undefined,
      commands,
      reach: { network: hosts, readsAll: caps.includes('message_content') },
      categories: some(r, CATEGORY_ORDER, 1, 3) as Category[],
      tags: some(r, WORDS, 2, 5),
      license: pick(r, LICENCES),
      permissions: some(r, PERMS, 2, 6),
      capabilities: caps,
      localNetwork: [],
      storageBytes: 0,
      events: [],
      memoryBytes: r() < 0.5 ? 16_777_216 : undefined,
      size: 150_000 + Math.floor(r() * 3_000_000),
      world: pick(r, WORLDS),
      latest: { stable: { version: '1.0.0', date } },
      trust: {
        origin: reg?.origin ?? 'community',
        registryId: reg?.id ?? '',
        signature: { publisher: pub.name, key: 'K'.repeat(43), keyChanged: false },
        github: [],
        namespace: r() < 0.5 ? { namespace: `io.github.${pub.handle}` } : null,
        provenance: r() < 0.3 ? { repo: 'x/y', workflow: 'release.yml', subjectSha256: '0'.repeat(64) } : null,
        source: { repo: 'https://github.com/x/y', rev: '0'.repeat(40) },
      },
      advisories: [],
      previews: 1,
      screenshots: 0,
    };
    out.push({ row, buttons: r() < 0.4, form: r() < 0.2 });
  }
  return out;
}
