// The date of a bot's first release, from its row when zreg aggregate wrote one, else from its
// detail file. Pure, so it can be tested without a dataset.
import type { BotDetail, BotRow } from '../types';

/** The first release date (YYYY-MM-DD) the registry lists for `row`: `row.firstReleased` when the
 * data has it, else the earliest release date in `detail` (yanked ones count: they were listed),
 * else the shown release's date. */
export function firstReleaseOf(row: Pick<BotRow, 'firstReleased' | 'updated'>, detail?: () => BotDetail | undefined): string {
  if (row.firstReleased) return row.firstReleased;
  const dates = detail?.()?.releases.map((r) => r.release.date) ?? [];
  return dates.sort()[0] ?? row.updated;
}
