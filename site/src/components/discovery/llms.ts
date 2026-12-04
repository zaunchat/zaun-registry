// The plain-text indexes for language-model tools: /llms.txt (pages and every bot, one line
// each) and /llms-full.txt (every bot's facts in words). Built from the verified dataset only.
import { CATEGORIES, botDetail, bots, hasData, manifest, registries } from '../../lib/data';
import { shortKey } from '../../lib/trust';
import type { BotRow } from '../../lib/types';
import { href } from '../../lib/url';
import { formatUnix } from './lists';

const PAGES: [string, string, string][] = [
  ['/bots/', 'Browse bots', 'every listed bot, with search and filters'],
  ['/categories/', 'Categories', 'bots by category'],
  ['/collections/', 'Collections', 'sets chosen by registry maintainers'],
  ['/publishers/', 'Publishers', 'who publishes bots, with their keys and linked accounts'],
  ['/trust/', 'What the marks mean', 'each trust signal, what it means and what it does not'],
  ['/registries/', 'Registries', 'official, community and other registries, and how to run one'],
  ['/advisories/', 'Advisories', 'known problems in listed bots'],
  ['/publish/', 'Publish a bot', 'the steps, the commands and a listing.toml builder'],
  ['/verify/', 'Check a file', 'check a .zbot package in your browser'],
];

const INTRO =
  '> The marketplace for Zaun bots. Each listing shows what a bot can read and reach, where it came from, and what nobody has checked. None of these marks means a bot is safe. Every bot runs in a sandbox in its owner’s host, with only the permissions the owner approves.';

const origin = (b: BotRow): string =>
  b.origin === 'official' ? 'Official' : b.origin === 'community' ? 'Community reviewed' : `From key ${shortKey(b.registry.id)} · “${b.registry.name}”`;

const reach = (b: BotRow): string =>
  `${b.reach.readsAll ? 'reads every message in the channels it can see' : 'reads only messages that mention it and its commands'}; ${b.reach.network.length ? `reaches ${b.reach.network.join(', ')}` : 'no internet access'}`;

function header(abs: (p: string) => string): string[] {
  const m = manifest();
  const regs = registries();
  return [
    '# Zaun Bots',
    '',
    INTRO,
    '',
    m
      ? `Built on ${formatUnix(m.generatedAt)} from ${regs.map((r) => `${r.name} (${r.origin.replace('_', '-')}, registry id ${r.id})`).join(', ') || 'no registry'}. Every catalog was checked against its pinned key.`
      : 'This copy of the site was built without registry data, so it lists no bots.',
    '',
    '## Pages',
    '',
    ...PAGES.map(([p, t, d]) => `- [${t}](${abs(p)}): ${d}`),
    `- [llms-full.txt](${abs('/llms-full.txt')}): every bot’s permissions and trust signals in words`,
  ];
}

/** /llms.txt */
export function llmsIndex(site: URL | undefined): string {
  const abs = (p: string) => new URL(href(p), site ?? 'https://zaunchat.github.io').href;
  const rows = [...bots()].sort((a, b) => a.name.localeCompare(b.name));
  const lines = header(abs);
  lines.push('', '## Bots', '');
  if (rows.length === 0) lines.push(hasData() ? 'No bots are listed yet.' : 'None listed: this site was built without registry data.');
  for (const b of rows) lines.push(`- [${b.name}](${abs(`/bots/${b.appId}/`)}): ${b.summary} ${origin(b)}; ${reach(b)}.`);
  lines.push('', '## Categories', '', ...CATEGORIES.map((c) => `- [${c.label}](${abs(`/categories/${c.slug}/`)}): ${c.blurb}`), '');
  return lines.join('\n');
}

/** /llms-full.txt */
export function llmsFull(site: URL | undefined): string {
  const abs = (p: string) => new URL(href(p), site ?? 'https://zaunchat.github.io').href;
  const lines = header(abs);
  for (const b of [...bots()].sort((x, y) => x.name.localeCompare(y.name))) {
    const d = botDetail(b.appId);
    const t = b.trust;
    lines.push(
      '',
      `## ${b.name}`,
      '',
      `${b.summary}`,
      '',
      `- Page: ${abs(`/bots/${b.appId}/`)}`,
      `- App id: ${b.appId}; version ${b.version} (${b.channel}), released ${b.updated}; world ${b.world}`,
      `- Publisher: ${b.publisher.name} (${abs(`/publishers/${b.publisher.slug}/`)})`,
      `- Source of listing: ${origin(b)}`,
      `- Categories: ${b.categories.join(', ')}; licence ${b.license}`,
      `- Reach: ${reach(b)}${b.localNetwork.length ? `; local network ${b.localNetwork.join(', ')}` : ''}`,
      `- Permissions asked for: ${b.permissions.join(', ') || 'none'}`,
      `- Capabilities asked for: ${b.capabilities.join(', ') || 'none'}`,
      `- Commands (declared by the publisher, not checked): ${b.commands.map((c) => `/${c}`).join(', ') || 'none'}`,
      `- Publisher signature: signed by ${t.signature.publisher}, key ${shortKey(t.signature.key)}${t.signature.keyChanged ? ' (new key after an approved key change)' : ''}`,
      `- GitHub-linked publisher: ${t.github.length ? t.github.map((g) => `@${g.login}`).join(', ') : 'no linked GitHub accounts'}`,
      `- Namespace: ${t.namespace ? `verified (${t.namespace.domain ?? t.namespace.namespace})` : 'not verified'}`,
      `- Build provenance: ${t.provenance ? `built by ${t.provenance.repo} ${t.provenance.workflow}` : 'none'}`,
      `- Source: ${t.source.repo} at ${t.source.rev.slice(0, 7)}`,
      `- Advisories: ${b.advisories.length ? b.advisories.map((a) => `${a.id} (${a.severity}): ${a.summary}`).join('; ') : 'none for this version'}`,
    );
    if (d?.listing.why && Object.keys(d.listing.why).length) {
      lines.push(`- Publisher’s reasons: ${Object.entries(d.listing.why).map(([k, v]) => `${k}: “${v}”`).join('; ')}`);
    }
  }
  lines.push('');
  return lines.join('\n');
}
