// Copies the verified pictures of the generated data into public/media/, so the site serves
// them from its own origin: media/<registry id>/<app id>/<path>. Only .png and .webp files are
// copied (README and preview scripts are build inputs, not served). public/media/ is
// generated and ignored by Git; it is cleared first so nothing stale is served.
// With no data directory it only clears. Runs before `astro build` and `astro dev`.
//   node scripts/data-media.mjs
import { cpSync, existsSync, mkdirSync, readdirSync, rmSync, statSync } from 'node:fs';
import { join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const SITE = fileURLToPath(new URL('..', import.meta.url));
const env = process.env.REGISTRY_DATA;
const DATA = resolve(env && env.length > 0 ? env : join(SITE, 'src', 'data', 'generated'));
const FROM = join(DATA, 'media');
const TO = join(SITE, 'public', 'media');
const SERVED = /\.(png|webp)$/;

rmSync(TO, { recursive: true, force: true });
if (!existsSync(FROM)) {
  console.log(`data-media: no media in ${relative(SITE, DATA) || DATA}; public/media/ is empty.`);
  process.exit(0);
}

let copied = 0;
const walk = (dir) => {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    const st = statSync(p);
    if (st.isDirectory()) walk(p);
    else if (st.isFile() && SERVED.test(name)) {
      const rel = relative(FROM, p);
      if (rel.startsWith('..') || rel.split(sep).includes('..')) throw new Error(`data-media: refusing ${p}`);
      const dest = join(TO, rel);
      mkdirSync(join(dest, '..'), { recursive: true });
      cpSync(p, dest);
      copied += 1;
    }
  }
};
walk(FROM);
console.log(`data-media: copied ${copied} pictures to public/media/.`);
