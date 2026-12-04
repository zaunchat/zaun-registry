// Loaded on every page (kept tiny): upgrades the header trigger and listens for the shortcuts.
// The palette code and the index load only on first use (or when the trigger is hovered or
// focused), so pages that never search pay almost nothing.
//
// Shortcuts: ⌘K / Ctrl+K always; "/" only while focus is not in a text field, and only while
// the setting in the palette's footer is on (WCAG 2.1.4: single-key shortcuts can be turned off).
import { applySlash, slashEnabled } from './prefs';

const dialog = document.getElementById('search-palette') as HTMLDialogElement | null;

let palette: Promise<typeof import('./palette')> | undefined;
const load = (): Promise<typeof import('./palette')> => (palette ??= import('./palette'));

/** On the browse page, search there instead of opening the palette over it. */
function browseField(): HTMLInputElement | null {
  return document.getElementById('browse-q') as HTMLInputElement | null;
}

function open(): void {
  const field = browseField();
  if (field && !field.closest('[hidden]')) {
    field.focus();
    field.select();
    field.scrollIntoView({ block: 'center' });
    return;
  }
  if (!dialog || dialog.open) return;
  // Open first, so the field has focus at once; the code fills it in when it arrives.
  dialog.showModal();
  void load()
    .then((p) => p.start(dialog))
    .catch(() => {
      const msg = dialog.querySelector<HTMLElement>('[data-palette-message]');
      if (msg) {
        msg.hidden = false;
        msg.textContent = 'Search could not load. Browse all bots instead.';
      }
    });
}

function typing(el: Element | null): boolean {
  if (!el) return false;
  if (el instanceof HTMLElement && el.isContentEditable) return true;
  if (el instanceof HTMLTextAreaElement || el instanceof HTMLSelectElement) return true;
  if (el instanceof HTMLInputElement) {
    return !['checkbox', 'radio', 'button', 'submit', 'reset', 'range', 'color', 'file'].includes(el.type);
  }
  return false;
}

if (dialog) {
  document.documentElement.setAttribute('data-search', '');
  applySlash(slashEnabled());
  for (const t of document.querySelectorAll<HTMLElement>('[data-search-open]')) {
    t.setAttribute('aria-haspopup', 'dialog');
    t.addEventListener('click', (e) => {
      if (e.metaKey || e.ctrlKey || e.shiftKey || e.button !== 0) return;
      e.preventDefault();
      open();
    });
    // Warm up on intent, so the first open is instant.
    const warm = (): void => void load().then((p) => p.warm(dialog));
    t.addEventListener('pointerenter', warm, { once: true });
    t.addEventListener('focus', warm, { once: true });
  }
  document.addEventListener('keydown', (e) => {
    if (e.defaultPrevented || e.isComposing) return;
    const k = e.key.toLowerCase();
    if (k === 'k' && (e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey) {
      e.preventDefault();
      if (dialog.open) dialog.querySelector<HTMLInputElement>('#palette-q')?.select();
      else open();
      return;
    }
    if (e.key === '/' && !e.metaKey && !e.ctrlKey && !e.altKey && slashEnabled() && !typing(document.activeElement)) {
      if (dialog.open) return;
      e.preventDefault();
      open();
    }
  });
}
