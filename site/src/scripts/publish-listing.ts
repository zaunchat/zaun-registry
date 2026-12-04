// The starter listing.toml generator's rules and output, with no DOM: the /publish/ page's
// island (publish-form.ts) calls it, and Node can import it to test the output against
// `zreg validate`. The rules mirror the listing format (crates/zaun-registry/src/spec/listing.rs,
// text/rules.rs, link.rs, host.rs, names.rs and validate/bots.rs); the page checks LIMITS
// against schemas/listing.schema.json at build time. `zreg validate` stays the authority: it
// also checks licence identifiers against the SPDX list, the publisher file and the release.

export const CATEGORY_SLUGS = [
  'community',
  'developer',
  'fun',
  'games',
  'integrations',
  'moderation',
  'music',
  'productivity',
  'utility',
] as const;

/** Bounds of each field (limits.rs). Text lengths count Unicode scalar values. */
export const LIMITS = {
  handle: [1, 39],
  summary: [1, 140],
  categories: [1, 3],
  tagsMax: 8,
  tag: [2, 24],
  license: [1, 128],
  linkBytes: 2048,
  commandsMax: 100,
  commandName: [1, 32],
  commandDescription: [1, 100],
  whyMax: 64,
  whyText: [1, 300],
  appId: [3, 64],
} as const;

/** The capability names a `why` key may use (declared.rs). */
export const CAPABILITY_NAMES = [
  'message_content', 'members', 'presence', 'timers', 'attachments', 'voice', 'dms',
  'storage_bytes', 'network', 'local_network',
] as const;

/** Permission names, as the protocol's permission bits name them. */
export const PERMISSION_NAMES = [
  'VIEW_CHANNEL', 'MANAGE_CHANNELS', 'MANAGE_ROLES', 'MANAGE_COMMUNITY', 'VIEW_AUDIT_LOG',
  'CREATE_INVITE', 'MANAGE_INVITES', 'KICK_MEMBERS', 'BAN_MEMBERS', 'TIMEOUT_MEMBERS',
  'MANAGE_WEBHOOKS', 'MANAGE_EMOJIS', 'ADMINISTRATOR', 'CHANGE_NICKNAME', 'MANAGE_NICKNAMES',
  'APPROVE_MEMBERS', 'SEND_MESSAGES', 'READ_MESSAGE_HISTORY', 'MANAGE_MESSAGES', 'ATTACH_FILES',
  'EMBED_LINKS', 'ADD_REACTIONS', 'MENTION_EVERYONE', 'CREATE_THREADS', 'MANAGE_THREADS',
  'SEND_MESSAGES_IN_THREADS', 'BYPASS_SLOWMODE', 'USE_APPLICATION_COMMANDS', 'CONNECT', 'SPEAK',
  'STREAM', 'VIDEO', 'MUTE_MEMBERS', 'DEAFEN_MEMBERS', 'MOVE_MEMBERS', 'MANAGE_REPORTS',
  'MANAGE_SAFETY',
] as const;

export interface ListingInput {
  /** Only names the file's folder; never written into the listing. */
  appId: string;
  publisher: string;
  summary: string;
  categories: string[];
  /** Tags as typed: separated by commas or spaces. */
  tags: string;
  license: string;
  repo: string;
  homepage: string;
  docs: string;
  support: string;
  commands: { name: string; description: string }[];
  why: { key: string; text: string }[];
}

/** One problem: the form field it belongs to and what to do, in one sentence. */
export interface Problem {
  field: string;
  message: string;
}

// ---------- Text (text/rules.rs) ----------
const REFUSED: [RegExp, string][] = [
  [/\p{Bidi_Control}/u, 'a direction control character'],
  [/[\p{Cc}]/u, 'a control character or line break'],
  [/[\p{Zl}\p{Zp}]/u, 'a line separator'],
  [/[\p{Co}\p{Cs}]/u, 'a private-use character'],
];
const JOINERS = new Set(['‌', '‍', '︎', '️']);

/** Why one line of publisher text is refused, or undefined when it passes. */
export function textProblem(text: string, [min, max]: readonly [number, number]): string | undefined {
  const chars = [...text];
  if (chars.length < min || chars.length > max) {
    return chars.length === 0 ? 'Fill this in.' : `Use ${min}–${max} characters (this has ${chars.length}).`;
  }
  for (const [i, c] of chars.entries()) {
    const hit = REFUSED.find(([re]) => re.test(c));
    if (hit) return `Character ${i + 1} is ${hit[1]}. Remove it.`;
    if (/\p{Default_Ignorable_Code_Point}/u.test(c) && !JOINERS.has(c)) {
      return `Character ${i + 1} is an invisible character. Remove it.`;
    }
  }
  if (text.trim() !== text) return 'Remove the spaces at the start and end.';
  if (text.normalize('NFC') !== text) return 'Use composed (NFC) characters: retype the accented letters.';
  return undefined;
}

// ---------- Identifiers (names.rs) ----------
const SLUG = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const slugProblem = (t: string, [min, max]: readonly [number, number], what: string): string | undefined =>
  t.length >= min && t.length <= max && SLUG.test(t) ? undefined : `Use ${min}–${max} lowercase letters, digits and single hyphens for ${what}.`;

export const APP_ID = /^[a-z0-9-]+(\.[a-z0-9-]+)+$/;

// ---------- Links (link.rs, host.rs) ----------
function hostProblem(host: string): string | undefined {
  const labels = host.split('.');
  const label = (l: string) => /^[a-z0-9]([a-z0-9-]*[a-z0-9])?$/.test(l) && l.length <= 63;
  if (host.length > 253 || labels.length < 2 || !labels.every(label)) {
    return 'Use a lowercase host name with at least one dot, like example.org.';
  }
  if (!/^[a-z]/.test(labels[labels.length - 1] ?? '')) return 'Use a host name, never an IP address.';
  if (host === 'localhost' || host.endsWith('.localhost')) return 'localhost is not allowed.';
  return undefined;
}

/** Why a link is refused, or undefined. */
export function linkProblem(text: string): string | undefined {
  if (new TextEncoder().encode(text).length > LIMITS.linkBytes) return `Use at most ${LIMITS.linkBytes} bytes.`;
  if (!/^[\x21-\x7e]+$/.test(text)) return 'Use printable ASCII only, with no spaces; percent-encode anything else.';
  if (!text.startsWith('https://')) return 'Start the link with https://.';
  if (text.includes('\\')) return 'Remove the backslash.';
  const host = text.slice(8).split(/[/?#]/)[0] ?? '';
  if (host.includes('@')) return 'Remove the user name or password.';
  if (host.includes(':')) return 'Remove the port.';
  const bad = hostProblem(host);
  if (bad) return bad;
  try {
    const u = new URL(text);
    if (u.hostname !== host || u.port !== '' || u.username !== '') return 'The host name is ambiguous.';
  } catch {
    return 'This is not a valid link.';
  }
  return undefined;
}

/** Why a source repository link is refused (validate/bots.rs check_source). */
export function repoProblem(text: string): string | undefined {
  const bad = linkProblem(text);
  if (bad) return bad;
  if (text.endsWith('/') || text.endsWith('.git') || /[?#]/.test(text)) {
    return 'Use the repository’s own address, with no trailing / or .git.';
  }
  const path = text.slice('https://'.length).split('/');
  if (path[0] === 'github.com') {
    const name = (s: string | undefined) => !!s && /^[A-Za-z0-9._-]+$/.test(s);
    if (path.length !== 3 || !name(path[1]) || !name(path[2])) {
      return 'Use https://github.com/‹owner›/‹repository›.';
    }
  }
  return undefined;
}

/** Tags as typed, split on commas and white space. */
export const splitTags = (raw: string): string[] => raw.split(/[\s,]+/).filter(Boolean);

const filled = <T extends Record<string, string>>(row: T): boolean => Object.values(row).some((v) => v.trim() !== '');

/** Every problem with the input, in form order. */
export function validate(input: ListingInput): Problem[] {
  const out: Problem[] = [];
  const add = (field: string, message: string | undefined) => message && out.push({ field, message });

  if (input.appId !== '') {
    const n = input.appId.length;
    add('appId', n < LIMITS.appId[0] || n > LIMITS.appId[1] || !APP_ID.test(input.appId)
      ? 'Use the app id from zaun-bot.toml: lowercase reverse-DNS, like io.github.alice.weather.' : undefined);
  }
  add('publisher', input.publisher === '' ? 'Fill this in.' : slugProblem(input.publisher, LIMITS.handle, 'your publisher handle'));
  add('summary', textProblem(input.summary, LIMITS.summary));
  const cats = input.categories;
  if (cats.length < LIMITS.categories[0] || cats.length > LIMITS.categories[1]) add('categories', 'Choose one to three categories.');
  else if (!cats.every((c) => (CATEGORY_SLUGS as readonly string[]).includes(c))) add('categories', 'Choose from the listed categories.');

  const tags = splitTags(input.tags);
  if (tags.length > LIMITS.tagsMax) add('tags', `Use at most ${LIMITS.tagsMax} tags.`);
  else if (new Set(tags).size !== tags.length) add('tags', 'Remove the repeated tag.');
  else add('tags', tags.map((t) => slugProblem(t, LIMITS.tag, `“${t}”`)).find(Boolean));

  if (input.license === '') add('license', 'Fill this in, like MIT or Apache-2.0.');
  else if (input.license.length > LIMITS.license[1] || !/^[A-Za-z0-9 .+\-:()]+$/.test(input.license)) {
    add('license', 'Use an SPDX licence expression, like MIT or MIT OR Apache-2.0.');
  }
  add('repo', input.repo === '' ? 'Fill this in with your bot’s source repository.' : repoProblem(input.repo));
  for (const k of ['homepage', 'docs', 'support'] as const) add(k, input[k] === '' ? undefined : linkProblem(input[k]));

  const commands = input.commands.filter(filled);
  if (commands.length > LIMITS.commandsMax) add('commands', `Declare at most ${LIMITS.commandsMax} commands.`);
  const seen = new Set<string>();
  input.commands.forEach((c, i) => {
    if (!filled(c)) return;
    const [min, max] = LIMITS.commandName;
    const nameOk = c.name.length >= min && c.name.length <= max && /^[a-z0-9_-]+$/.test(c.name);
    add(`command-name-${i}`, nameOk ? (seen.has(c.name) ? 'This command is already listed.' : undefined) : `Use ${min}–${max} of a–z, 0–9, - and _, without the slash.`);
    seen.add(c.name);
    add(`command-description-${i}`, textProblem(c.description, LIMITS.commandDescription));
  });

  const why = input.why.filter(filled);
  if (why.length > LIMITS.whyMax) add('why', `Explain at most ${LIMITS.whyMax} permissions.`);
  const keys = new Set<string>();
  input.why.forEach((w, i) => {
    if (!filled(w)) return;
    const known = (CAPABILITY_NAMES as readonly string[]).includes(w.key) || (PERMISSION_NAMES as readonly string[]).includes(w.key);
    add(`why-key-${i}`, !known ? 'Choose a capability or permission name from the list.' : keys.has(w.key) ? 'This one is already explained.' : undefined);
    keys.add(w.key);
    add(`why-text-${i}`, textProblem(w.text, LIMITS.whyText));
  });
  return out;
}

// ---------- Output ----------

/** A TOML basic string. JSON's escapes are all valid TOML escapes, and text that passed the
 * rules above holds no character TOML refuses. */
const str = (s: string): string => JSON.stringify(s);
const list = (xs: readonly string[]): string => `[${xs.map(str).join(', ')}]`;

/** The listing.toml text. Call it only when validate() found nothing. */
export function toToml(input: ListingInput): string {
  const folder = input.appId === '' ? '<app_id>' : input.appId;
  const lines: string[] = [
    `# bots/${folder}/listing.toml: how the bot is presented. You may change it in any pull request.`,
    '# Format: https://github.com/zaunchat/zaun-registry/blob/main/schemas/listing.schema.json',
    '# Check it with `zbot submit` or `zreg validate` before you open the pull request.',
    '',
    `publisher = ${str(input.publisher)}`,
    `summary = ${str(input.summary)}`,
    `categories = ${list(CATEGORY_SLUGS.filter((c) => input.categories.includes(c)))}`,
  ];
  const tags = splitTags(input.tags);
  if (tags.length > 0) lines.push(`tags = ${list(tags)}`);
  lines.push(
    `license = ${str(input.license)}`,
    '# Optional pictures and previews, as files next to this one:',
    '# icon = "icon.webp"',
    '# previews = ["previews/demo.json"]',
    '',
    '[source]',
    `repo = ${str(input.repo)}`,
  );
  const links = (['homepage', 'docs', 'support'] as const).filter((k) => input[k] !== '');
  if (links.length > 0) {
    lines.push('', '[links]', ...links.map((k) => `${k} = ${str(input[k])}`));
  }
  for (const c of input.commands.filter(filled)) {
    lines.push('', '[[commands]]', `name = ${str(c.name)}`, `description = ${str(c.description)}`);
  }
  const why = input.why.filter(filled);
  if (why.length > 0) {
    lines.push('', '[why]', ...why.map((w) => `${w.key} = ${str(w.text)}`));
  }
  lines.push(
    '',
    '# Screenshots: a WebP or PNG file in screenshots/, and what it shows.',
    '# [[screenshots]]',
    '# path = "screenshots/reply.webp"',
    '# alt = "The bot answering a command"',
    '',
  );
  return lines.join('\n');
}
