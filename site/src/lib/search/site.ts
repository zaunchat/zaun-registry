// Build time only: the site's search index, built once per build from the verified data and
// shared by /search-index.json and the browse page. Never import this from a browser script
// (it reads the data directory).
import { botDetail, bots, manifest, mediaUrl } from '../data';
import { buildIndex, previewFeatures } from './build.ts';
import { Engine } from './engine.ts';
import type { IndexFile } from './model.ts';

let memo: { index: IndexFile; engine: Engine } | undefined;

function build(): { index: IndexFile; engine: Engine } {
  const inputs = bots().map((row) => ({ row, ...previewFeatures(botDetail(row.appId)?.previews ?? []) }));
  const index = buildIndex(inputs, manifest()?.generatedAt ?? 0, mediaUrl('media/'));
  return { index, engine: new Engine(index) };
}

/** The index as search-index.json serves it. */
export function siteIndex(): IndexFile {
  memo ??= build();
  return memo.index;
}

/** An engine over the same index, for server-rendered counts and lists. */
export function siteEngine(): Engine {
  memo ??= build();
  return memo.engine;
}
