// How to install a bot from this site, built at build time. Every value is a hint: the Zaun app
// and the host look the bot up again in the catalog they verify themselves, and take the file,
// its digest and its permissions from there, never from the link.
import type { BotRow } from '../../lib/types';

const proc = (globalThis as { process?: { env: Record<string, string | undefined> } }).process;

/** The Zaun app origin from ZAUN_APP_URL, when it is an https origin; else null. */
export function appOrigin(): string | null {
  const raw = proc?.env.ZAUN_APP_URL?.trim();
  if (!raw) return null;
  try {
    const u = new URL(raw);
    if (u.protocol !== 'https:' || u.username || u.password) return null;
    return `${u.origin}${u.pathname.replace(/\/+$/, '')}`;
  } catch {
    return null;
  }
}

/** The app route with its parameters (the registry specification's install link). */
export function installPath(bot: BotRow): string {
  const q = new URLSearchParams({ registry: bot.registry.id, app_id: bot.appId, version: bot.version });
  return `/install-bot?${q.toString()}`;
}

/** The name the host command uses for the bot's registry, or null for the official one. */
export function hostRegistryName(bot: BotRow): string | null {
  if (bot.origin === 'official') return null;
  if (bot.origin === 'community') return 'community';
  return bot.registry.source.replace(/[^a-z0-9-]+/gi, '-').toLowerCase() || 'registry';
}

/** `zaun-host bot install …` for this bot. COMMUNITY_ID is for the reader to fill in. */
export function hostCommand(bot: BotRow): string {
  const reg = hostRegistryName(bot);
  const pin = bot.channel === 'prerelease' ? `@${bot.version}` : '';
  return ['zaun-host bot install --community COMMUNITY_ID', reg ? `--registry ${reg}` : '', `${bot.appId}${pin}`]
    .filter(Boolean)
    .join(' ');
}
