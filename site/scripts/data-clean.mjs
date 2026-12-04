// Removes the generated data (src/data/generated/, or $REGISTRY_DATA when it was written by
// zreg aggregate) and public/media/. The site then builds its empty state.
//   npm run data:clean
import { existsSync, readFileSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SITE = fileURLToPath(new URL('..', import.meta.url));
const env = process.env.REGISTRY_DATA;
const DATA = resolve(env && env.length > 0 ? env : join(SITE, 'src', 'data', 'generated'));

// Only remove a directory zreg aggregate wrote (or the default location).
const ours = () => {
  try {
    const m = JSON.parse(readFileSync(join(DATA, 'manifest.json'), 'utf8'));
    return typeof m.generatedBy === 'string' && m.generatedBy.startsWith('zreg aggregate');
  } catch {
    return false;
  }
};
if (existsSync(DATA)) {
  if (!env || ours()) rmSync(DATA, { recursive: true, force: true });
  else console.error(`data:clean: leaving ${DATA}: zreg aggregate did not write it.`);
}
rmSync(join(SITE, 'public', 'media'), { recursive: true, force: true });
console.log('data:clean: removed the generated data and public/media/.');
