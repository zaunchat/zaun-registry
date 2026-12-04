// The fallback mark for a bot without an icon: up to two letters on one of six tints.
// The tint is a stable hash of the app id, so a bot keeps its colour everywhere.

export const TINTS = 6;

/** "io.github.example.ping" or "Ping pong" → "PP"-style initials (one or two letters). */
export function initials(name: string): string {
  const words = name
    .replace(/[^\p{L}\p{N}\s-]/gu, ' ')
    .split(/[\s-]+/)
    .filter(Boolean);
  if (words.length === 0) return '?';
  const first = words[0] ?? '';
  const second = words[1];
  const a = [...first][0] ?? '';
  const b = second ? ([...second][0] ?? '') : ([...first][1] ?? '');
  return (a + b).toLocaleUpperCase();
}

/** A tint index in [0, TINTS) from a stable string hash (FNV-1a). */
export function tintOf(key: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < key.length; i++) {
    h ^= key.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return (h >>> 0) % TINTS;
}
