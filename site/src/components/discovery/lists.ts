// Lists and small formatters the discovery pages share. Build time only: everything here reads
// the verified dataset through the data layer (src/lib/data), and invents nothing.
import { botDetail, bots } from '../../lib/data';
import { httpsHost } from '../../lib/markdown';
import { READS_ADDRESSED, READS_ALL } from '../../lib/reach';
import type { IconName } from '../../lib/icons';
import type { AdvisoryRow, BotRow } from '../../lib/types';

/** A calendar date (YYYY-MM-DD) as "4 Dec 2026", in UTC like the listing rows. */
export function formatDate(day: string): string {
  return new Date(`${day}T00:00:00Z`).toLocaleDateString('en-GB', {
    day: 'numeric',
    month: 'short',
    year: 'numeric',
    timeZone: 'UTC',
  });
}

/** Unix seconds as a calendar date in UTC. */
export const formatUnix = (secs: number): string => formatDate(new Date(secs * 1000).toISOString().slice(0, 10));

/** Unix seconds as YYYY-MM-DD, for <time datetime>. */
export const isoDay = (secs: number): string => new Date(secs * 1000).toISOString().slice(0, 10);

/** Bot rows per static page of a category (the HTML budget allows about 80). */
export const PAGE_SIZE = 50;

/** Publishers per static page of /publishers/. */
export const PUBLISHERS_PAGE_SIZE = 100;

/** How many static pages a list of `n` needs (at least one, which shows the empty state). */
export const pageCount = (n: number, size = PAGE_SIZE): number => Math.max(1, Math.ceil(n / size));

/** What a registry is, in one sentence used everywhere the site defines it. */
export const REGISTRY_DEFINITION =
  'A registry is a GitHub repository of bot listings, plus a catalog it signs with its own key.';

/** "1 bot", "3 bots". */
export const plural = (n: number, one: string, many = `${one}s`): string => `${n} ${n === 1 ? one : many}`;

/** The date of a bot's first release the registry lists (yanked ones count: it was listed). */
export function firstReleased(appId: string): string | undefined {
  const dates = botDetail(appId)?.releases.map((r) => r.release.date) ?? [];
  return dates.sort()[0];
}

/** Newest bots: by first release, newest first, then by name. */
export function newestBots(limit: number): BotRow[] {
  return bots()
    .map((b) => ({ b, first: firstReleased(b.appId) ?? b.updated }))
    .sort((x, y) => y.first.localeCompare(x.first) || x.b.name.localeCompare(y.b.name))
    .slice(0, limit)
    .map((x) => x.b);
}

/** Bots with a release after their first one, newest update first, leaving out `skip`. */
export function updatedBots(limit: number, skip: readonly BotRow[] = []): BotRow[] {
  const skipped = new Set(skip.map((b) => b.appId));
  return bots()
    .filter((b) => !skipped.has(b.appId) && (botDetail(b.appId)?.releases.length ?? 0) > 1)
    .sort((x, y) => y.updated.localeCompare(x.updated) || x.name.localeCompare(y.name))
    .slice(0, limit);
}

/** One fact between the fence's posts (the shape HeroFence takes). */
export interface FenceFact {
  bot: string;
  icon: IconName;
  fact: string;
  level?: 'sensitive' | 'ordinary' | 'absent';
  host?: string;
}

/** Up to four facts for the home page's fence, each from a real listing: one that reads every
 * message, one that reaches a host, one that reads only what is addressed to it, and one
 * missing trust signal. Empty without data. */
export function fenceFacts(rows: readonly BotRow[] = bots()): FenceFact[] {
  const facts: FenceFact[] = [];
  const used = new Set<string>();
  const take = (pick: (b: BotRow) => FenceFact | undefined): void => {
    for (const b of rows) {
      if (used.has(b.appId)) continue;
      const fact = pick(b);
      if (fact) {
        facts.push(fact);
        used.add(b.appId);
        return;
      }
    }
  };
  // Pick the rarer facts first so each gets a bot, then show them in the order that reads
  // best narrow (the fence drops bays from the end on small screens).
  take((b) => (b.reach.network[0] ? { bot: b.name, icon: 'globe', fact: 'Reaches', level: 'sensitive', host: b.reach.network[0] } : undefined));
  take((b) => (b.reach.readsAll ? { bot: b.name, icon: 'eye', fact: READS_ALL.short, level: 'sensitive' } : undefined));
  take((b) => (b.reach.readsAll || b.reach.network.length ? undefined : { bot: b.name, icon: 'mention', fact: READS_ADDRESSED.short }));
  take((b) => (b.trust.provenance ? undefined : { bot: b.name, icon: 'build', fact: 'No build provenance', level: 'absent' }));
  take((b) => (b.trust.namespace ? undefined : { bot: b.name, icon: 'namespace', fact: 'Namespace not verified', level: 'absent' }));
  take((b) => (b.trust.namespace ? { bot: b.name, icon: 'namespace', fact: 'Namespace verified', level: 'ordinary' } : undefined));
  const rank = (f: FenceFact) => ['mention', 'globe', 'eye', 'build', 'namespace'].indexOf(f.icon);
  return facts.sort((x, y) => rank(x) - rank(y)).slice(0, 4);
}

/** The anchor of an advisory on /advisories/. Advisory ids are unique only within a registry,
 * so the anchor joins the registry's source name and the id: "community-zba-2026-0001". */
export const advisoryAnchor = (row: Pick<AdvisoryRow, 'registry' | 'advisory'>): string =>
  `${row.registry.source}-${row.advisory.id}`.toLowerCase().replace(/[^a-z0-9-]/g, '-');

/** "low" → "Low severity". */
export const severityLabel = (s: string): string => `${s.charAt(0).toUpperCase()}${s.slice(1)} severity`;

/** The host of a link that passes the registry's link rule (https, a DNS name, no IP
 * address, user or port), shown next to it as the spec asks. */
export function hostOf(url: string): string {
  return httpsHost(url) ?? url;
}

/** Only links that pass the registry's link rule are rendered as links. */
export const isHttps = (url: string | undefined): url is string => typeof url === 'string' && httpsHost(url) !== null;

/** rel for every link to a publisher's or registry's own address. */
export const UGC_REL = 'noopener nofollow ugc';
