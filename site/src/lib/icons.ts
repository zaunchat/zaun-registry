// The Zaun Bots icon set: 24px grid, 1.75px stroke, square caps and mitred joins (posts and
// rails, not pebbles). Each value is the inner SVG markup. Use the Icon component in .astro
// files, or `iconSvg()` from vanilla TS islands.

export const ICONS = {
  search: '<circle cx="10.5" cy="10.5" r="6.5"/><path d="m15.5 15.5 5 5"/>',
  x: '<path d="M6 6l12 12M18 6 6 18"/>',
  check: '<path d="m5 12.5 4.5 4.5L19 7"/>',
  copy: '<path d="M8 8h12v12H8z"/><path d="M5 16H4V4h12v1"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2.5V5M12 19v2.5M2.5 12H5M19 12h2.5M5.3 5.3l1.8 1.8M16.9 16.9l1.8 1.8M5.3 18.7l1.8-1.8M16.9 7.1l1.8-1.8"/>',
  moon: '<path d="M19.5 14.6A8 8 0 0 1 9.4 4.5a8 8 0 1 0 10.1 10.1z"/>',
  'chevron-down': '<path d="m6 9 6 6 6-6"/>',
  'chevron-right': '<path d="m9 6 6 6-6 6"/>',
  external: '<path d="M14 4h6v6M20 4l-8.5 8.5M18 14v6H4V6h6"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v6M12 7.5v.01"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.5 2.6 3.8 5.6 3.8 9s-1.3 6.4-3.8 9c-2.5-2.6-3.8-5.6-3.8-9S9.5 5.6 12 3z"/>',
  lan: '<path d="M9 3h6v5H9zM3 16h6v5H3zM15 16h6v5h-6zM12 8v4M6 16v-4h12v4"/>',
  eye: '<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="3"/>',
  mention: '<circle cx="12" cy="12" r="3.5"/><path d="M15.5 12v1.5a2.5 2.5 0 0 0 5 0V12a8.5 8.5 0 1 0-3.4 6.8"/>',
  message: '<path d="M4 4.5h16v11.5H10l-6 4z"/>',
  members: '<circle cx="9" cy="8" r="3.5"/><path d="M2.5 20c0-3.6 2.9-6 6.5-6s6.5 2.4 6.5 6M15.5 4.6a3.5 3.5 0 0 1 0 6.8M18 14.4c2 .9 3.5 2.9 3.5 5.6"/>',
  presence: '<circle cx="12" cy="12" r="2.5"/><path d="M7.8 7.8a6 6 0 0 0 0 8.4M16.2 7.8a6 6 0 0 1 0 8.4M5 5a10 10 0 0 0 0 14M19 5a10 10 0 0 1 0 14"/>',
  clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3.5 2"/>',
  upload: '<path d="M14 3H5v18h14V8z"/><path d="M14 3v5h5M12 18v-6.5M9 14l3-3 3 3"/>',
  mic: '<path d="M9 3h6v11H9z"/><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21"/>',
  mail: '<path d="M3 5h18v14H3z"/><path d="m3 7 9 6 9-6"/>',
  storage: '<ellipse cx="12" cy="6" rx="7" ry="2.5"/><path d="M5 6v12c0 1.4 3.1 2.5 7 2.5s7-1.1 7-2.5V6M5 12c0 1.4 3.1 2.5 7 2.5s7-1.1 7-2.5"/>',
  key: '<circle cx="8" cy="15" r="4.5"/><path d="m11.2 11.8 8.3-8.3M16.5 6.5l2.5 2.5M14 9l2 2"/>',
  person: '<circle cx="12" cy="8" r="4"/><path d="M4.5 20.5c.8-3.6 3.9-6 7.5-6s6.7 2.4 7.5 6"/>',
  namespace: '<path d="M4 4h7v7H4zM13 13h7v7h-7z"/><path d="M11 7.5h5.5V13"/>',
  build: '<path d="M3 20.5V10l5 3v-3l5 3v-3l5 3V3.5h3v17z"/>',
  code: '<path d="M8.5 7 3.5 12l5 5M15.5 7l5 5-5 5M13.5 4.5l-3 15"/>',
  commit: '<circle cx="12" cy="12" r="3.5"/><path d="M3 12h5.5M15.5 12H21"/>',
  review: '<path d="M5 4h14v17H5z"/><path d="M9 4V2.5h6V4M8.5 13l2.5 2.5 5-5"/>',
  'file-check': '<path d="M14 3H5v18h14V8z"/><path d="M14 3v5h5M8.5 14.5l2.5 2.5 4.5-4.5"/>',
  admin: '<path d="M3 19h18M4 16 3 7l5 4 4-6 4 6 5-4-1 9z"/>',
  moderate: '<circle cx="10" cy="8" r="4"/><path d="M3 20.5c.7-3.4 3.6-6 7-6 1.5 0 2.9.5 4 1.3M16 15l5 5M21 15l-5 5"/>',
  channel: '<path d="M5 9h15M4 15h15M10.5 4 8.5 20M16.5 4l-2 16"/>',
  resources: '<path d="M6 6h12v12H6zM9.5 9.5h5v5h-5zM9 3v3M15 3v3M9 18v3M15 18v3M3 9h3M3 15h3M18 9h3M18 15h3"/>',
  download: '<path d="M12 4v11M7 10l5 5 5-5M5 20h14"/>',
  terminal: '<path d="M3 4h18v16H3z"/><path d="m7 9 3 3-3 3M12.5 15H17"/>',
  minus: '<path d="M6 12h12"/>',
  alert: '<path d="M12 3 2 20.5h20z"/><path d="M12 9.5v5M12 17.2v.01"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  slash: '<path d="M15.5 3.5 8.5 20.5"/>',
  send: '<path d="M4 4l17 8-17 8 3-8z"/><path d="M7 12h6"/>',
  arrow: '<path d="M4 12h15M14 6.5l5.5 5.5-5.5 5.5"/>',
} as const;

export type IconName = keyof typeof ICONS;

/** The full <svg> for an icon, for vanilla TS islands. Decorative: aria-hidden. */
export function iconSvg(name: IconName, size = 20, cls = 'icon'): string {
  return `<svg class="${cls}" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="square" stroke-linejoin="miter" aria-hidden="true" focusable="false">${ICONS[name]}</svg>`;
}

/** The registry marks, filled, on a 16px grid. Shapes differ; weight is equal: Official and
 * Community each fill about 89–90 of the grid's 256 units (measured; keep them within 5%). */
export const MARKS = {
  // One pointed post: the Zaun core team's own fence.
  official: '<path d="M4 7 8 1.5 12 7v8.5H4z"/>',
  // Three round-topped posts of different heights joined by a rail: built by many hands.
  community:
    '<path d="M1 9a1.5 1.5 0 0 1 3 0v6.5H1zM6.5 6a1.5 1.5 0 0 1 3 0v9.5h-3zM12 9a1.5 1.5 0 0 1 3 0v6.5h-3z"/><path d="M0 10.5h16V12H0z"/>',
  // A gate between two posts: a fence someone else built, whose gate you chose to open.
  // No slash or brace (those read as "blocked"); the leaf is an open frame.
  third_party:
    '<path d="M.5 5 2.25 2.5 4 5v10.5H.5zM12 5l1.75-2.5L15.5 5v10.5H12z"/><path fill-rule="evenodd" d="M5 6.5h6v7.5H5zm1.5 1.5v4.5h3V8z"/>',
} as const;

export type MarkName = keyof typeof MARKS;
