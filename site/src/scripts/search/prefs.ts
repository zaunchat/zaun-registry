// The "/" shortcut setting, shared by the boot script and the palette. Kept per browser in
// localStorage; with storage blocked it lasts for the page.

const SLASH_KEY = 'zaun-search-slash';

export function slashEnabled(): boolean {
  try {
    return localStorage.getItem(SLASH_KEY) !== 'off';
  } catch {
    return document.documentElement.hasAttribute('data-search-noslash') === false;
  }
}

/** Reflect the setting: hide the "/" hint and keep aria-keyshortcuts honest. */
export function applySlash(on: boolean): void {
  document.documentElement.toggleAttribute('data-search-noslash', !on);
  for (const t of document.querySelectorAll('[data-search-open]')) {
    t.setAttribute('aria-keyshortcuts', on ? 'Control+K Meta+K /' : 'Control+K Meta+K');
  }
}

export function setSlash(on: boolean): void {
  try {
    if (on) localStorage.removeItem(SLASH_KEY);
    else localStorage.setItem(SLASH_KEY, 'off');
  } catch {
    // Storage blocked: applySlash below still holds for this page.
  }
  applySlash(on);
}
