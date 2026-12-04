// The two node:fs functions the build-time data loader uses. The site does not depend on
// @types/node; if it ever does, delete this file.
declare module 'node:fs' {
  export function existsSync(path: string): boolean;
  export function readFileSync(path: string, encoding: 'utf8'): string;
}
