// What a bot reads and what it reaches, in the site's two fixed wordings: a short form for rows,
// the home fence, filters and chips, and a long form for a bot's own page and the spotlight.
// One place, so the same fact is never worded five ways. Pure TS: the search island uses it.

/** Reads every message in the channels it can see (the message-content capability). */
export const READS_ALL = { short: 'Reads every message', long: 'Reads every message in the channels it can see' } as const;

/** Reads only what is addressed to it. */
export const READS_ADDRESSED = {
  short: 'Reads only mentions and commands',
  long: 'Reads only messages that mention it, replies to it, and its commands',
} as const;

/** No internet hosts declared. */
export const NO_INTERNET = 'No internet access';

/** "Reaches", then the host (set in mono by the caller), or "Reaches 3 internet hosts". */
export const reachesMany = (n: number): string => `Reaches ${n} internet hosts`;
