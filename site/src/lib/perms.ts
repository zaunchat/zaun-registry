// What a bot asks for, in plain words a community member can judge. Ported from `zbot
// inspect` (zaun-bot) and the app's grant review (zaun-web), so the marketplace, the CLI and
// the app say the same thing. Everything here is what the manifest asks for: the community
// owner approves these or fewer, and the host enforces what they approved.
import { READS_ADDRESSED, READS_ALL } from './reach.ts';
import type { IconName } from './icons';
import type { CapabilityFlag, CatalogRelease, Manifest, PermissionDelta } from './types';

type Level = 'sensitive' | 'ordinary';

/** Permission bits, as the Zaun protocol names them: (bit, NAME, sentence, icon, level). */
const BITS: [number, string, string, IconName, Level][] = [
  [0, 'VIEW_CHANNEL', 'Sees the channels it is allowed into', 'channel', 'ordinary'],
  [1, 'MANAGE_CHANNELS', 'Can create, edit and delete channels', 'channel', 'ordinary'],
  [2, 'MANAGE_ROLES', 'Can create, edit and assign roles below its own', 'moderate', 'sensitive'],
  [3, 'MANAGE_COMMUNITY', 'Can edit the community’s settings', 'admin', 'ordinary'],
  [4, 'VIEW_AUDIT_LOG', 'Can read the audit log', 'review', 'ordinary'],
  [5, 'CREATE_INVITE', 'Can create invitations', 'members', 'ordinary'],
  [6, 'MANAGE_INVITES', 'Can list and revoke every invitation', 'members', 'ordinary'],
  [7, 'KICK_MEMBERS', 'Can remove members', 'moderate', 'sensitive'],
  [8, 'BAN_MEMBERS', 'Can ban and unban members', 'moderate', 'sensitive'],
  [9, 'TIMEOUT_MEMBERS', 'Can time members out', 'moderate', 'ordinary'],
  [10, 'MANAGE_WEBHOOKS', 'Can manage webhooks', 'code', 'ordinary'],
  [11, 'MANAGE_EMOJIS', 'Can manage the community’s emoji', 'admin', 'ordinary'],
  [12, 'ADMINISTRATOR', 'Administrator: can do anything in the community, including change its own permissions', 'admin', 'sensitive'],
  [13, 'CHANGE_NICKNAME', 'Can change its own nickname', 'person', 'ordinary'],
  [14, 'MANAGE_NICKNAMES', 'Can change other members’ nicknames', 'members', 'ordinary'],
  [15, 'APPROVE_MEMBERS', 'Can approve or reject membership requests', 'members', 'ordinary'],
  [16, 'SEND_MESSAGES', 'Sends messages', 'message', 'ordinary'],
  [17, 'READ_MESSAGE_HISTORY', 'Can read earlier messages in the channels it sees', 'message', 'ordinary'],
  [18, 'MANAGE_MESSAGES', 'Can delete other members’ messages', 'moderate', 'ordinary'],
  [19, 'ATTACH_FILES', 'Can attach files to its messages', 'upload', 'ordinary'],
  [20, 'EMBED_LINKS', 'Can post cards and link previews', 'message', 'ordinary'],
  [21, 'ADD_REACTIONS', 'Can add reactions', 'message', 'ordinary'],
  [22, 'MENTION_EVERYONE', 'Can notify @everyone and roles', 'mention', 'ordinary'],
  [23, 'CREATE_THREADS', 'Can start threads', 'message', 'ordinary'],
  [24, 'MANAGE_THREADS', 'Can manage threads', 'message', 'ordinary'],
  [25, 'SEND_MESSAGES_IN_THREADS', 'Sends messages in threads', 'message', 'ordinary'],
  [26, 'BYPASS_SLOWMODE', 'Can ignore slow mode', 'clock', 'ordinary'],
  [27, 'USE_APPLICATION_COMMANDS', 'Can use other bots’ commands', 'slash', 'ordinary'],
  [32, 'CONNECT', 'Can join voice channels', 'mic', 'ordinary'],
  [33, 'SPEAK', 'Can speak (play audio) in voice channels', 'mic', 'ordinary'],
  [34, 'STREAM', 'Can share a screen', 'mic', 'ordinary'],
  [35, 'VIDEO', 'Can send video', 'mic', 'ordinary'],
  [36, 'MUTE_MEMBERS', 'Can mute others in voice channels', 'mic', 'ordinary'],
  [37, 'DEAFEN_MEMBERS', 'Can deafen others in voice channels', 'mic', 'ordinary'],
  [38, 'MOVE_MEMBERS', 'Can move others between voice channels', 'mic', 'ordinary'],
  [48, 'MANAGE_REPORTS', 'Can read and resolve reports', 'review', 'ordinary'],
  [49, 'MANAGE_SAFETY', 'Can change how people join and lock the community down', 'admin', 'ordinary'],
];

/** One thing a bot can do, ready for PermissionItem. */
export interface PermLine {
  /** The manifest key it comes from: a capability name or a permission NAME. */
  key: string;
  icon: IconName;
  level: Level;
  /** The sentence. When `tokens` is set, they follow it, then `tail`. */
  text: string;
  /** Hosts or addresses, shown in mono. */
  tokens?: string[];
  tail?: string;
  /** The publisher's reason, from the listing's `why`. */
  why?: string;
  /** The version that added it, when the shown release added it. */
  newIn?: string;
}

const bigOf = (bits: string | undefined): bigint => {
  try {
    return BigInt(bits ?? '0');
  } catch {
    return 0n;
  }
};

/** The permission NAMEs set in a decimal bit string; unknown bits as "BIT_<n>". */
export function permissionNames(bits: string | undefined): string[] {
  const v = bigOf(bits);
  const out: string[] = [];
  for (let i = 0n; i < 64n; i++) {
    if (!(v & (1n << i))) continue;
    out.push(BITS.find(([b]) => BigInt(b) === i)?.[1] ?? `BIT_${i}`);
  }
  return out;
}

/** A permission NAME in plain words, lower-case first letter for use inside a sentence. */
export function permissionWords(name: string): string {
  const row = BITS.find(([, n]) => n === name);
  if (!row) return `an unknown permission (${name})`;
  return row[2].replace(/^Can /, '').replace(/^[A-Z]/, (c) => c.toLowerCase());
}

/** A byte count in plain units (1024-based, as the app shows them). */
export function bytesText(n: number): string {
  if (n >= 1024 * 1024 * 1024) return `${+(n / 1024 ** 3).toFixed(1)} GB`;
  if (n >= 1024 * 1024) return `${+(n / 1024 ** 2).toFixed(1)} MB`;
  if (n >= 1024) return `${Math.round(n / 1024)} KB`;
  return `${n} bytes`;
}

const LOOPBACK = /^(localhost|127\.|\[::1\]|::1)/;

/** What a release's manifest asks for, privacy-relevant lines first, then permissions
 * (sensitive first, then in bit order). `why` is the listing's table of reasons; `delta` marks
 * what the shown release added ("New in <version>"). */
export function whatItCanDo(release: CatalogRelease, why: Record<string, string> = {}): PermLine[] {
  const m: Manifest = release.manifest;
  const c = m.capabilities ?? {};
  const d = release.delta;
  const v = release.version;
  const added = new Set<string>([
    ...(d?.capabilities_added ?? []),
    ...permissionNames(d?.permissions_added),
    ...(d?.network_added?.length ? ['network'] : []),
    ...(d?.local_network_added?.length ? ['local_network'] : []),
    ...(d?.events_added?.length ? ['events'] : []),
    ...(d?.storage_bytes && d.storage_bytes.to > d.storage_bytes.from ? ['storage_bytes'] : []),
  ]);
  const line = (l: Omit<PermLine, 'why' | 'newIn'>): PermLine => ({
    ...l,
    why: why[l.key],
    newIn: d && added.has(l.key) ? v : undefined,
  });
  const out: PermLine[] = [];

  out.push(
    c.message_content
      ? line({ key: 'message_content', icon: 'eye', level: 'sensitive', text: READS_ALL.long })
      : line({ key: 'message_content', icon: 'mention', level: 'ordinary', text: READS_ADDRESSED.long }),
  );
  const hosts = c.network ?? [];
  out.push(
    hosts.length
      ? line({
          key: 'network',
          icon: 'globe',
          level: 'sensitive',
          text: 'Reaches the internet: ',
          tokens: hosts,
          tail: hosts.length === 1 ? '. That host learns your host’s network address.' : '. These hosts learn your host’s network address.',
        })
      : line({ key: 'network', icon: 'globe', level: 'ordinary', text: 'No internet access' }),
  );
  for (const addr of c.local_network ?? []) {
    const place = LOOPBACK.test(addr) ? 'a server on your host’s own machine' : 'a server on your host’s local network';
    out.push(
      line({
        key: 'local_network',
        icon: 'lan',
        level: 'sensitive',
        text: `Can reach ${place}: `,
        tokens: [addr],
        tail: '. Plain http is allowed, and only if your host’s operator allows that address.',
      }),
    );
  }
  if (c.dms) out.push(line({ key: 'dms', icon: 'mail', level: 'sensitive', text: 'Sends direct messages to members who allow them, and reads their replies' }));
  if (c.members) out.push(line({ key: 'members', icon: 'members', level: 'ordinary', text: 'Can list every member' }));
  if (c.presence) out.push(line({ key: 'presence', icon: 'presence', level: 'ordinary', text: 'Sees who is online' }));
  if (c.voice) out.push(line({ key: 'voice', icon: 'mic', level: 'ordinary', text: 'Joins voice channels and plays audio, end-to-end encrypted like a member' }));
  if (c.attachments) out.push(line({ key: 'attachments', icon: 'upload', level: 'ordinary', text: 'Can upload files' }));
  if (c.timers) out.push(line({ key: 'timers', icon: 'clock', level: 'ordinary', text: 'Runs on a schedule' }));
  if (c.storage_bytes) {
    out.push(line({ key: 'storage_bytes', icon: 'storage', level: 'ordinary', text: `Keeps up to ${bytesText(c.storage_bytes)} of its own data` }));
  }
  if (m.events?.length) {
    out.push(line({ key: 'events', icon: 'presence', level: 'ordinary', text: 'Is told about these events: ', tokens: m.events }));
  }

  const perms = permissionNames(m.permissions)
    .map((name) => {
      const row = BITS.find(([, n]) => n === name);
      return line({
        key: name,
        icon: row?.[3] ?? 'info',
        level: row?.[4] ?? 'ordinary',
        text: row?.[2] ?? `Asks for a permission this site does not know (${name})`,
      });
    })
    .sort((a, b) => (a.level === b.level ? 0 : a.level === 'sensitive' ? -1 : 1));
  return [...out, ...perms];
}

/** The settings the owner fills in for this bot (manifest `config`), in words. */
export function settingsOf(m: Manifest): { key: string; description: string; secret: boolean; default?: string }[] {
  return Object.entries(m.config ?? {}).map(([key, s]) => ({
    key,
    description: s.description,
    secret: s.secret === true,
    default: s.default,
  }));
}

const CAP_WORDS: Record<CapabilityFlag, string> = {
  message_content: 'read every message in the channels it can see',
  members: 'list every member',
  presence: 'see who is online',
  timers: 'run on a schedule',
  attachments: 'upload files',
  voice: 'join voice channels and play audio',
  dms: 'send direct messages and read the replies',
};

/** One entry of a delta: the words, and hosts or names to show in mono. */
export interface DeltaItem {
  text: string;
  tokens?: string[];
}

/** What a release changed since `delta.from`, in words: what it added and what it dropped. */
export function deltaItems(d: PermissionDelta): { added: DeltaItem[]; removed: DeltaItem[]; changed: DeltaItem[] } {
  const added: DeltaItem[] = [];
  const removed: DeltaItem[] = [];
  const changed: DeltaItem[] = [];
  for (const n of permissionNames(d.permissions_added)) added.push({ text: permissionWords(n) });
  for (const f of d.capabilities_added ?? []) added.push({ text: CAP_WORDS[f] ?? f });
  if (d.network_added?.length) added.push({ text: 'reach ', tokens: d.network_added });
  if (d.local_network_added?.length) added.push({ text: 'reach on your network ', tokens: d.local_network_added });
  if (d.events_added?.length) added.push({ text: 'be told about ', tokens: d.events_added });
  for (const k of d.config_added ?? []) added.push({ text: k.secret ? 'a secret setting ' : 'a setting ', tokens: [k.key] });

  for (const n of permissionNames(d.permissions_removed)) removed.push({ text: permissionWords(n) });
  for (const f of d.capabilities_removed ?? []) removed.push({ text: CAP_WORDS[f] ?? f });
  if (d.network_removed?.length) removed.push({ text: 'reach ', tokens: d.network_removed });
  if (d.local_network_removed?.length) removed.push({ text: 'reach on your network ', tokens: d.local_network_removed });
  if (d.events_removed?.length) removed.push({ text: 'be told about ', tokens: d.events_removed });
  for (const k of d.config_removed ?? []) removed.push({ text: 'the setting ', tokens: [k] });

  const num = (n: number | null, unit: (x: number) => string) => (n === null ? 'the host default' : unit(n));
  if (d.storage_bytes) {
    changed.push({ text: `Storage: ${bytesText(d.storage_bytes.from)} → ${bytesText(d.storage_bytes.to)}` });
  }
  if (d.memory_bytes) {
    changed.push({ text: `Memory: ${num(d.memory_bytes.from, bytesText)} → ${num(d.memory_bytes.to, bytesText)}` });
  }
  if (d.cpu_ms) {
    const ms = (x: number) => `${x} ms`;
    changed.push({ text: `CPU time per event: ${num(d.cpu_ms.from, ms)} → ${num(d.cpu_ms.to, ms)}` });
  }
  if (d.update_url) {
    changed.push({ text: d.update_url.to ? 'Update address: ' : 'No update address any more', tokens: d.update_url.to ? [d.update_url.to] : undefined });
  }
  return { added, removed, changed };
}
