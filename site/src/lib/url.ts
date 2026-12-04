// Every internal URL goes through `href`, so the site works under any base path
// (`/zaun-registry/` on GitHub Pages, `/` on a custom domain).

const BASE = import.meta.env.BASE_URL.replace(/\/$/, '');

/** An internal path ("/trust/", "bots/x/") resolved against the site's base path. */
export function href(path: string): string {
  const p = path.startsWith('/') ? path : `/${path}`;
  return `${BASE}${p}`;
}

/** True for a URL that leaves the site. */
export const isExternal = (url: string): boolean => /^https?:\/\//.test(url);
