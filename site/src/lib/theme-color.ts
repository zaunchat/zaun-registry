// The browser-chrome colour for <meta name="theme-color">, one per theme. Hex, because a few
// user agents do not read oklch() here. The only raw colours outside tokens.css:
// scripts/contrast.mjs fails when they drift from --color-bg.
export const THEME_COLOR = {
  light: '#f4f7f9',
  dark: '#161e2c',
} as const;
