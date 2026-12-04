// Prints WCAG contrast ratios for the token pairs that matter, in both themes, and exits
// non-zero when one falls below its minimum. Reads src/styles/tokens.css directly.
//
//   node scripts/contrast.mjs
import { readFileSync } from 'node:fs';

const css = readFileSync(new URL('../src/styles/tokens.css', import.meta.url), 'utf8');

/** token name → { light, dark } oklch strings */
const tokens = {};
for (const m of css.matchAll(/--([\w-]+):\s*(light-dark\((.*?)\)|oklch\([^)]*\));/g)) {
  const [, name, whole] = m;
  if (whole.startsWith('light-dark(')) {
    const parts = [...whole.matchAll(/oklch\([^)]*\)/g)].map((x) => x[0]);
    if (parts.length === 2) tokens[name] = { light: parts[0], dark: parts[1] };
  } else {
    tokens[name] = { light: whole, dark: whole };
  }
}

function oklchToSrgb(str) {
  const [l, c, h, a] = str
    .replace(/oklch\(|\)/g, '')
    .replace('/', ' ')
    .split(/\s+/)
    .filter(Boolean)
    .map((v, i) => (i === 0 && v.endsWith('%') ? parseFloat(v) / 100 : parseFloat(v)));
  const hr = (h * Math.PI) / 180;
  const A = c * Math.cos(hr);
  const B = c * Math.sin(hr);
  const l_ = l + 0.3963377774 * A + 0.2158037573 * B;
  const m_ = l - 0.1055613458 * A - 0.0638541728 * B;
  const s_ = l - 0.0894841775 * A - 1.291485548 * B;
  const L = l_ ** 3, M = m_ ** 3, S = s_ ** 3;
  const lin = [
    4.0767416621 * L - 3.3077115913 * M + 0.2309699292 * S,
    -1.2684380046 * L + 2.6097574011 * M - 0.3413193965 * S,
    -0.0041960863 * L - 0.7034186147 * M + 1.707614701 * S,
  ].map((v) => Math.min(1, Math.max(0, v)));
  return { lin, alpha: Number.isFinite(a) ? a : 1 };
}

const lum = ({ lin }) => 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
function blend(fg, bg) {
  if (fg.alpha >= 1) return fg;
  // Approximate: blend in linear light.
  return { lin: fg.lin.map((v, i) => v * fg.alpha + bg.lin[i] * (1 - fg.alpha)), alpha: 1 };
}
function ratio(a, b) {
  const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

// [foreground, background, minimum, note]
const PAIRS = [
  ['color-text', 'color-bg', 4.5, 'body text'],
  ['color-text', 'color-surface', 4.5, 'text on surface'],
  ['color-text-muted', 'color-bg', 4.5, 'muted text'],
  ['color-text-muted', 'color-surface-2', 4.5, 'muted on surface-2'],
  ['color-text-faint', 'color-bg', 4.5, 'faint text'],
  ['color-text-faint', 'color-surface', 4.5, 'faint on surface'],
  ['color-text', 'color-sunk', 4.5, 'code wells'],
  ['color-link', 'color-bg', 4.5, 'links'],
  ['color-link', 'color-surface', 4.5, 'links on surface'],
  ['color-on-sulphur', 'color-sulphur', 4.5, 'primary button label'],
  ['color-on-sulphur', 'color-sulphur-strong', 4.5, 'primary hover label'],
  ['color-text', 'color-sulphur-wash', 4.5, 'text on paint wash'],
  ['color-on-iron', 'color-iron', 4.5, 'iron fills'],
  ['color-on-danger', 'color-danger', 4.5, 'danger button label'],
  ['color-danger', 'color-bg', 4.5, 'danger text'],
  ['color-danger', 'color-danger-wash', 4.5, 'danger on wash'],
  ['color-warning', 'color-bg', 4.5, 'warning text'],
  ['color-warning', 'color-warning-wash', 4.5, 'warning on wash'],
  ['color-line-strong', 'color-bg', 3, 'control boundary'],
  ['color-line-strong', 'color-surface', 3, 'control boundary on surface'],
  ['color-focus', 'color-bg', 3, 'focus ring'],
  ['color-focus', 'color-surface', 3, 'focus ring on surface'],
  ['color-on-sulphur', 'color-sulphur', 3, 'iron outline on sulphur'],
  ...[0, 1, 2, 3, 4, 5].map((i) => [`tint-${i}-fg`, `tint-${i}-bg`, 4.5, `monogram ${i}`]),
];

let failed = 0;
for (const theme of ['light', 'dark']) {
  console.log(`\n${theme}`);
  for (const [f, b, min, note] of PAIRS) {
    if (!tokens[f] || !tokens[b]) {
      console.log(`  missing token ${f} or ${b}`);
      failed++;
      continue;
    }
    const bg = oklchToSrgb(tokens[b][theme]);
    const fg = blend(oklchToSrgb(tokens[f][theme]), bg);
    const r = ratio(fg, bg);
    const ok = r >= min;
    if (!ok) failed++;
    console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${r.toFixed(2).padStart(5)}  ≥${min}  ${note} (${f} on ${b})`);
  }
}
// Paint discipline: links must not look like paint. Their OKLab distance from Sulphur stays
// large in both themes, so a quiet link never reads as a primary action.
const oklab = (str) => {
  const [l, c, h] = str.replace(/oklch\(|\)/g, '').split(/\s+/).map((v, i) => (i === 0 ? parseFloat(v) / 100 : parseFloat(v)));
  const hr = (h * Math.PI) / 180;
  return [l, c * Math.cos(hr), c * Math.sin(hr)];
};
const deltaE = (a, b) => Math.hypot(...oklab(a).map((v, i) => v - oklab(b)[i]));
console.log('\npaint discipline');
for (const theme of ['light', 'dark']) {
  const d = deltaE(tokens['color-link'][theme], tokens['color-sulphur'][theme]);
  const ok = d >= 0.15;
  if (!ok) failed++;
  console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${d.toFixed(3).padStart(5)}  ≥0.15  ${theme}: link is not paint (ΔE OKLab, color-link vs color-sulphur)`);
  // Informational: links are underlined, so they need not differ from text by colour alone.
  const lr = ratio(oklchToSrgb(tokens['color-link'][theme]), oklchToSrgb(tokens['color-text'][theme]));
  console.log(`  info ${lr.toFixed(2).padStart(5)}        ${theme}: link against body text (links are always underlined)`);
}

// The <meta name="theme-color"> values (src/lib/theme-color.ts) must match --color-bg.
const { THEME_COLOR } = await import('../src/lib/theme-color.ts');
const toHex = (str) =>
  '#' +
  oklchToSrgb(str)
    .lin.map((v) => (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055))
    .map((v) => Math.round(v * 255).toString(16).padStart(2, '0'))
    .join('');
console.log('\ntheme-color');
for (const theme of ['light', 'dark']) {
  const want = toHex(tokens['color-bg'][theme]);
  const have = THEME_COLOR[theme].toLowerCase();
  const diff = Math.max(...[1, 3, 5].map((i) => Math.abs(parseInt(want.slice(i, i + 2), 16) - parseInt(have.slice(i, i + 2), 16))));
  const ok = diff <= 2;
  if (!ok) failed++;
  console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${theme}: theme-color ${have}, --color-bg is ${want}`);
}

if (failed) {
  console.error(`\n${failed} pair(s) below their minimum.`);
  process.exit(1);
}
