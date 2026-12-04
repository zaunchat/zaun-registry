// /llms-full.txt: every listed bot's permissions and trust signals in words, from verified data.
import type { APIRoute } from 'astro';
import { llmsFull } from '../components/discovery/llms';

export const GET: APIRoute = ({ site }) =>
  new Response(llmsFull(site), { headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
