// A bot's own verified pictures, for pages and the preview: only files zreg aggregate checked
// against the signed catalog, only .png and .webp (the only kinds the site serves), with their
// pixel size read from the file header at build time so nothing shifts while they load.
// 'fs' rather than 'node:fs': src/lib/data/node-fs.d.ts narrows 'node:fs' to two text-only
// functions; switch back once that file is gone (@types/node is now installed).
import { existsSync, readFileSync } from 'fs';
import { dataDir } from '../../lib/data';
import type { Picture } from '../../lib/markdown';
import type { BotDetail } from '../../lib/types';

const SERVED = /\.(png|webp)$/;

const u32be = (b: Uint8Array, i: number) => ((b[i] << 24) | (b[i + 1] << 16) | (b[i + 2] << 8) | b[i + 3]) >>> 0;
const u24le = (b: Uint8Array, i: number) => b[i] | (b[i + 1] << 8) | (b[i + 2] << 16);
const u16le = (b: Uint8Array, i: number) => b[i] | (b[i + 1] << 8);

/** Width and height from a PNG or WebP header, or undefined. */
export function sizeOf(b: Uint8Array): { width: number; height: number } | undefined {
  if (b.length >= 24 && b[0] === 0x89 && b[1] === 0x50 && b[12] === 0x49 && b[13] === 0x48) {
    return { width: u32be(b, 16), height: u32be(b, 20) };
  }
  const tag = (i: number) => String.fromCharCode(b[i], b[i + 1], b[i + 2], b[i + 3]);
  if (b.length < 30 || tag(0) !== 'RIFF' || tag(8) !== 'WEBP') return undefined;
  const chunk = tag(12);
  if (chunk === 'VP8X') return { width: u24le(b, 24) + 1, height: u24le(b, 27) + 1 };
  if (chunk === 'VP8 ') return { width: u16le(b, 26) & 0x3fff, height: u16le(b, 28) & 0x3fff };
  if (chunk === 'VP8L') {
    const bits = b[21] | (b[22] << 8) | (b[23] << 16) | (b[24] << 24);
    return { width: (bits & 0x3fff) + 1, height: ((bits >>> 14) & 0x3fff) + 1 };
  }
  return undefined;
}

const sizes = new Map<string, { width: number; height: number } | undefined>();

/** One of the bot's verified pictures by its listing path ("screenshots/a.png"). */
export function pictureOf(detail: BotDetail, path: string): Picture | undefined {
  if (!SERVED.test(path)) return undefined;
  const file = detail.files.find((f) => f.path === path);
  if (!file) return undefined;
  // `file.media` is already a URL; the data directory holds the same file under media/.
  const rel = `media/${detail.summary.registry.id}/${detail.summary.appId}/${path}`;
  if (!sizes.has(rel)) {
    const disk = `${dataDir()}/${rel}`;
    sizes.set(rel, existsSync(disk) ? sizeOf(readFileSync(disk)) : undefined);
  }
  return { src: file.media, ...sizes.get(rel) };
}
