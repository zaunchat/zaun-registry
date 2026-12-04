// /llms.txt: a plain-text index of the site and every listed bot, from verified data.
import type { APIRoute } from 'astro';
import { llmsIndex } from '../components/discovery/llms';

export const GET: APIRoute = ({ site }) =>
  new Response(llmsIndex(site), { headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
