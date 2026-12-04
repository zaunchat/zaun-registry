// /fonts/<family>.txt: the SIL Open Font License of each self-hosted font family, copied from
// the installed package, so the licence ships with the font files it covers. Linked from the
// brand page's type section, where the fonts are credited.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import type { APIRoute, GetStaticPaths } from 'astro';

/** Each served family and its package; the brand page links to `/fonts/<family>.txt`. */
const FONT_PACKAGES = {
  'bricolage-grotesque': '@fontsource-variable/bricolage-grotesque',
  'atkinson-hyperlegible-next': '@fontsource-variable/atkinson-hyperlegible-next',
  'atkinson-hyperlegible-mono': '@fontsource-variable/atkinson-hyperlegible-mono',
} as const;

const require = createRequire(import.meta.url);

export const getStaticPaths = (() =>
  Object.entries(FONT_PACKAGES).map(([font, pkg]) => ({
    params: { font },
    props: { text: readFileSync(require.resolve(`${pkg}/LICENSE`), 'utf8') },
  }))) satisfies GetStaticPaths;

export const GET: APIRoute = ({ props }) =>
  new Response(props.text, { headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
