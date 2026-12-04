// /search-index.json: the prebuilt search index (see src/lib/search/model.ts), built from the
// data `zreg aggregate` verified. With no data it is a valid, empty index.
import type { APIRoute } from 'astro';
import { siteIndex } from '../lib/search/site';

export const GET: APIRoute = () =>
  new Response(JSON.stringify(siteIndex()), { headers: { 'content-type': 'application/json; charset=utf-8' } });
