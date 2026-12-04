// How to install a bot from this site, built at build time. Every value is a hint: the Zaun app
// and the host look the bot up again in the catalog they verify themselves, and take the file,
// its digest and its permissions from there, never from the link.
import process from 'node:process';
import type { BotRow } from '../../lib/types';


/** The Zaun app origin from ZAUN_APP_URL, when it is an https origin; else null. */
export function appOrigin(): string | null {
  const raw = process.env.ZAUN_APP_URL?.trim();
  if (!raw) return null;
  try {
    const u = new URL(raw);
    if (u.protocol !== 'https:' || u.username || u.password) return null;
    return `${u.origin}${u.pathname.replace(/\/+$/, '')}`;
  } catch {
    return null;
  }
}

/** What install.ts needs of a bot: a row, or a sample on the brand page. */
export type Installable = Pick<BotRow, 'appId' | 'version' | 'origin' | 'channel'> & {
  registry: Pick<BotRow['registry'], 'id' | 'source'>;
};

/** The version to name, if any. A stable release is not pinned: the app and the host then take
 * the latest stable release from the catalog they verify, so a link or command copied today
 * still installs the newest release later. A prerelease is always named (without a version
 * both take the stable channel), and so is a version the reader picked. */
export function pinnedVersion(bot: Installable, picked?: string): string | undefined {
  if (picked) return picked;
  return bot.channel === 'prerelease' ? bot.version : undefined;
}

/** The app route with its parameters (the registry specification's install link). */
export function installPath(bot: Installable, picked?: string): string {
  const q = new URLSearchParams({ registry: bot.registry.id, app_id: bot.appId });
  const version = pinnedVersion(bot, picked);
  if (version) q.set('version', version);
  return `/install-bot?${q.toString()}`;
}

/** The name the host command uses for the bot's registry: the host's built-in `official` and
 * `community`, or the operator's source name for another registry. Always given, so the host
 * never has to choose between registries that list the same app id. */
export function hostRegistryName(bot: Installable): string {
  if (bot.origin === 'official') return 'official';
  if (bot.origin === 'community') return 'community';
  const name = bot.registry.source.replace(/[^a-z0-9-]+/gi, '-').toLowerCase() || 'registry';
  // The host reserves the built-in names; another registry can never be configured under them.
  return name === 'official' || name === 'community' ? `${name}-registry` : name;
}

/** `zaun-host bot install …` for this bot. COMMUNITY_ID is for the reader to fill in. */
export function hostCommand(bot: Installable, picked?: string): string {
  const version = pinnedVersion(bot, picked);
  return `zaun-host bot install --community COMMUNITY_ID --registry ${hostRegistryName(bot)} ${bot.appId}${version ? `@${version}` : ''}`;
}
