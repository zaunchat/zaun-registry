// The shape listing components take. Pages map verified catalog data onto it.
import type { Origin } from './trust';

export interface BotSummary {
  appId: string;
  name: string;
  summary: string;
  publisher: { handle: string; name: string };
  origin: Origin;
  /** Third-party origin only. */
  registry?: { name: string; id: string };
  version: string;
  /** ISO date of the latest release. */
  updated: string;
  icon?: string;
  /** Declared command names, without the slash. */
  commands: string[];
  /** What it can reach, for the at-a-glance column. */
  reach: {
    /** Internet hosts it may contact; empty for none. */
    network: string[];
    /** Reads every message in channels it can see (message_content). */
    readsAll: boolean;
  };
}
