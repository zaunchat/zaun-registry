// /verify/sha3/<xx>.json: every release this site shows, by the first two hex digits of its
// package's SHA3-256 digest. /verify/ fetches one shard after checking a file, to say whether
// that exact file is listed. 256 small files instead of one large one, so the lookup costs a
// few kilobytes at any catalog size. Each entry keeps the yank, revocation and advisory state,
// so a match never reads as "fine" by itself.
import type { APIRoute, GetStaticPaths } from 'astro';
import { botDetail, botIds } from '../../../lib/data';

/** One listed release, as /verify/ shows it. */
export interface Sha3Entry {
  sha3: string;
  appId: string;
  name: string;
  version: string;
  channel: string;
  registryId: string;
  yanked?: string;
  revoked?: true;
  advisories?: string[];
}

let memo: Map<string, Sha3Entry[]> | undefined;

function shards(): Map<string, Sha3Entry[]> {
  if (memo) return memo;
  memo = new Map();
  for (let i = 0; i < 256; i++) memo.set(i.toString(16).padStart(2, '0'), []);
  for (const id of botIds()) {
    const d = botDetail(id);
    if (!d) continue;
    for (const r of d.releases) {
      const sha3 = r.release.sha3.toLowerCase();
      const entry: Sha3Entry = {
        sha3,
        appId: d.summary.appId,
        name: d.summary.name,
        version: r.release.version,
        channel: r.release.channel,
        registryId: d.summary.registry.id,
      };
      if (r.release.yanked) entry.yanked = r.release.yanked;
      if (r.revoked) entry.revoked = true;
      if (r.advisories.length > 0) entry.advisories = r.advisories;
      memo.get(sha3.slice(0, 2))?.push(entry);
    }
  }
  return memo;
}

export const getStaticPaths = (() =>
  Array.from({ length: 256 }, (_, i) => ({ params: { shard: i.toString(16).padStart(2, '0') } }))) satisfies GetStaticPaths;

export const GET: APIRoute = ({ params }) => {
  const list = shards().get(String(params.shard)) ?? [];
  return new Response(JSON.stringify(list), { headers: { 'content-type': 'application/json' } });
};
