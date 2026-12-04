// The trust vocabulary, in one place, as spec/trust-signals.md defines it. Pages and islands
// take names and one-line meanings from here so every surface says the same thing.
//
// Rules this encodes (see the spec):
// - each signal on its own, never merged into one "verified" mark and never scored;
// - a missing signal is shown as missing ("No build provenance"), not hidden;
// - no mark means "safe", and every mark links to /trust/;
// - Reproducible build is reserved: there is deliberately no entry for it.

/** Where the release would be installed from; decided by the key that signed its catalog. */
export type Origin = 'official' | 'community' | 'third_party' | 'direct';

export type SignalKey =
  | 'integrity'
  | 'signature'
  | 'github'
  | 'namespace'
  | 'provenance'
  | 'source'
  | 'community'
  | 'official';

/** The signals a trust panel lists as rows. Integrity is not one of them: the spec presents it
 * as part of the install step ("File checked"), and only the host can check it. */
export type RowSignalKey = Exclude<SignalKey, 'integrity'>;

/** present: the client derived it. absent: it did not. na: it cannot apply to this release. */
export type SignalState = 'present' | 'absent' | 'na';

export interface SignalInfo {
  /** The signal's name, used as the row title when there is no "present as" text. */
  name: string;
  /** Title when absent (the spec's "shown as missing" wording). */
  absent: string;
  /** One calm sentence for when the signal is present: what it means and what it does not. */
  meaning: string;
  /** One calm sentence for when it is absent: what is missing, and what that leaves. */
  absentMeaning: string;
  /** For signals that can be not-applicable: why it does not apply. */
  naMeaning?: string;
  /** Anchor on /trust/. */
  anchor: string;
}

export const SIGNALS: Record<SignalKey, SignalInfo> = {
  // The site never downloads the package, so it cannot derive this signal: it is shown in the
  // install panel as a step the host performs (see INSTALL_CHECK), never as a trust row.
  integrity: {
    name: 'File checked',
    absent: 'File not checked',
    meaning:
      'Your host compared the downloaded file with the signed catalog. It says nothing about what the bot does.',
    absentMeaning: 'Your host refuses a file that differs from the signed catalog, so this never installs.',
    anchor: 'integrity',
  },
  signature: {
    name: 'Publisher signature',
    absent: 'No publisher signature',
    meaning:
      'The package is signed with a key this publisher registered. It does not prove who they are in the real world.',
    absentMeaning:
      'Nothing ties this file to a publisher key. Registries refuse unsigned packages, so this comes from a file or a bare URL.',
    anchor: 'publisher-signature',
  },
  github: {
    name: 'GitHub-linked publisher',
    absent: 'No linked GitHub accounts',
    meaning:
      'Only these GitHub accounts can change this listing. GitHub does not vouch for the people behind them.',
    absentMeaning: 'No GitHub account is on record as able to change this listing.',
    anchor: 'github-linked-publisher',
  },
  namespace: {
    name: 'Namespace verified',
    absent: 'Namespace not verified',
    meaning:
      'The publisher proved they control this name. It does not mean any organisation the name suggests is involved.',
    absentMeaning:
      'Nobody has proved control of the name in this app id, so read it as a label the publisher chose.',
    anchor: 'namespace-verified',
  },
  provenance: {
    name: 'Build provenance',
    absent: 'No build provenance',
    meaning:
      'GitHub attests the bot was built by a workflow in this repository. It does not mean the code is safe or the build reproducible.',
    absentMeaning:
      'Nobody attested which workflow built this file, so the listed source is the publisher’s claim.',
    anchor: 'build-provenance',
  },
  source: {
    name: 'Source available',
    absent: 'No source listed',
    meaning:
      'Where the publisher says the code lives. Nobody has necessarily read it, and without build provenance it is their claim.',
    absentMeaning: 'The publisher has not said where the code lives, so nobody outside can read it.',
    anchor: 'source-available',
  },
  community: {
    name: 'Community reviewed',
    absent: 'Not community reviewed',
    meaning:
      'A maintainer reviewed the change, its permissions and its source link before merging. Reviews miss things; this is not an audit.',
    absentMeaning: 'No community registry maintainer reviewed this release.',
    naMeaning: 'This bot is not from the community registry, so its maintainers did not review it.',
    anchor: 'community-reviewed',
  },
  official: {
    name: 'Official',
    absent: 'Not official',
    meaning: 'Published by the Zaun project itself. Official bots can still have bugs.',
    absentMeaning: 'Not published by the Zaun project.',
    naMeaning: 'Not published by the Zaun project; this bot comes from another registry.',
    anchor: 'official',
  },
};

/** The order rows appear in a trust panel. */
export const SIGNAL_ORDER: RowSignalKey[] = [
  'signature',
  'github',
  'namespace',
  'provenance',
  'source',
  'community',
  'official',
];

/** The line in the install panel that stands for the Integrity signal. */
export const INSTALL_CHECK =
  'Your host checks the file against the signed catalog before installing, and refuses one that differs.';

/** The one-line meaning a row shows for a signal in a state. */
export function meaningFor(signal: SignalKey, state: SignalState): string {
  const info = SIGNALS[signal];
  if (state === 'present') return info.meaning;
  if (state === 'na') return info.naMeaning ?? info.absentMeaning;
  return info.absentMeaning;
}

/** Which states each row signal can render in. Community and Official are "na" when the bot is
 * from the other registry; every signal can be present or absent. */
export const STATES_FOR: Record<RowSignalKey, SignalState[]> = {
  signature: ['present', 'absent'],
  github: ['present', 'absent'],
  namespace: ['present', 'absent'],
  provenance: ['present', 'absent'],
  source: ['present', 'absent'],
  community: ['present', 'absent', 'na'],
  official: ['present', 'absent', 'na'],
};

export const STATE_LABEL: Record<SignalState, string> = {
  present: 'Present',
  absent: 'Not present',
  na: 'Does not apply',
};

/** The first 8 characters of a key id or registry id, as the spec shows them. */
export const shortKey = (id: string): string => id.slice(0, 8);

/** "Signed by ⟨publisher⟩ · key ⟨8⟩" */
export const signedBy = (publisher: string, keyId: string): string =>
  `Signed by ${publisher} · key ${shortKey(keyId)}`;
