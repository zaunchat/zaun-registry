// Behaviour for the design-system primitives, delegated on document so markup that islands
// insert later works too. Loaded once by the Base layout. Every listener is idempotent.
//
//   [data-theme-toggle]      two-state theme toggle (see ThemeToggle.astro)
//   [data-tabs] [role=tab]   ARIA tabs with arrow keys, Home and End
//   [data-copy]              copy the text of the element whose id it names
//   .toggletip__pop          keep the trigger's aria-expanded in sync
//   .boticon__img, .avatar__img   hide a broken image so the monogram shows

const THEME_KEY = 'zaun-color-scheme';
const META = 'meta[name="color-scheme"]';
type Scheme = 'light' | 'dark';

// ---------- Theme ----------
const systemDark = window.matchMedia('(prefers-color-scheme: dark)');

function readStored(): Scheme | null {
  try {
    const v = localStorage.getItem(THEME_KEY);
    return v === 'light' || v === 'dark' ? v : null;
  } catch {
    return null;
  }
}

function writeStored(v: Scheme | null): void {
  try {
    if (v) localStorage.setItem(THEME_KEY, v);
    else localStorage.removeItem(THEME_KEY);
  } catch {
    // Storage blocked: the choice still applies to this page.
  }
}

function applyScheme(v: Scheme | null): void {
  const meta = document.querySelector<HTMLMetaElement>(META);
  if (meta) meta.content = v ?? 'light dark';
  // Browser chrome follows the override too: the matching theme-color applies to all media.
  for (const m of document.querySelectorAll<HTMLMetaElement>('meta[name="theme-color"][data-scheme]')) {
    const own = m.dataset.scheme;
    m.media = v ? (own === v ? 'all' : 'not all') : `(prefers-color-scheme: ${own})`;
  }
}

function override(): Scheme | null {
  const c = document.querySelector<HTMLMetaElement>(META)?.content;
  return c === 'light' || c === 'dark' ? c : null;
}

function toggleTheme(): void {
  const system: Scheme = systemDark.matches ? 'dark' : 'light';
  const shown = override() ?? system;
  const target: Scheme = shown === 'dark' ? 'light' : 'dark';
  // Choosing what the system already shows undoes the override instead of pinning it.
  const next = target === system ? null : target;
  writeStored(next);
  applyScheme(next);
}

window.addEventListener('storage', (e) => {
  if (e.key === THEME_KEY) applyScheme(readStored());
});

// ---------- Tabs ----------
function selectTab(tab: HTMLElement, focus: boolean): void {
  const list = tab.closest('[role="tablist"]');
  const root = tab.closest('[data-tabs]');
  if (!list || !root) return;
  for (const t of list.querySelectorAll<HTMLElement>('[role="tab"]')) {
    const on = t === tab;
    t.setAttribute('aria-selected', String(on));
    t.tabIndex = on ? 0 : -1;
    const panel = document.getElementById(t.getAttribute('aria-controls') ?? '');
    if (panel) panel.toggleAttribute('data-inactive', !on);
  }
  if (focus) tab.focus();
  // Only the tablist scrolls (container: 'nearest'), so a clipped tab comes into view.
  tab.scrollIntoView({ block: 'nearest', inline: 'nearest', container: 'nearest' } as ScrollIntoViewOptions);
}

document.addEventListener('keydown', (e) => {
  const tab = (e.target as Element | null)?.closest?.<HTMLElement>('[data-tabs] [role="tab"]');
  if (!tab) return;
  const tabs = [...(tab.closest('[role="tablist"]')?.querySelectorAll<HTMLElement>('[role="tab"]') ?? [])];
  const i = tabs.indexOf(tab);
  const rtl = getComputedStyle(tab).direction === 'rtl';
  let next: HTMLElement | undefined;
  if (e.key === (rtl ? 'ArrowLeft' : 'ArrowRight')) next = tabs[(i + 1) % tabs.length];
  else if (e.key === (rtl ? 'ArrowRight' : 'ArrowLeft')) next = tabs[(i - 1 + tabs.length) % tabs.length];
  else if (e.key === 'Home') next = tabs[0];
  else if (e.key === 'End') next = tabs[tabs.length - 1];
  if (next) {
    e.preventDefault();
    selectTab(next, true);
  }
});

// ---------- Copy ----------
const copyTimers = new WeakMap<Element, number>();
let lastMessage = '';

function report(button: HTMLElement, ok: boolean): void {
  const tip = button.nextElementSibling;
  clearTimeout(copyTimers.get(button));
  button.removeAttribute('data-copied');
  button.removeAttribute('data-failed');
  let message = ok ? 'Copied' : 'Copy failed. Select the text and copy it.';
  // VoiceOver skips a message identical to the last one; a no-break space makes it differ.
  if (message === lastMessage) message += ' ';
  lastMessage = message;
  if (tip) tip.textContent = '';
  void button.offsetWidth;
  button.setAttribute(ok ? 'data-copied' : 'data-failed', '');
  requestAnimationFrame(() => {
    if (tip) tip.textContent = message;
  });
  copyTimers.set(
    button,
    window.setTimeout(() => {
      button.removeAttribute('data-copied');
      button.removeAttribute('data-failed');
      if (tip) tip.textContent = '';
    }, 2000),
  );
}

async function copyFrom(button: HTMLElement): Promise<void> {
  const target = document.getElementById(button.dataset.copy ?? '');
  if (!target) return;
  const text =
    target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement
      ? target.value
      : target.innerText.trim();
  if (!text) return;
  try {
    await navigator.clipboard.writeText(text);
    report(button, true);
  } catch {
    report(button, false);
  }
}

// ---------- Clicks ----------
document.addEventListener('click', (e) => {
  if (e.defaultPrevented) return;
  const el = e.target as Element | null;
  if (!el?.closest) return;
  if (el.closest('[data-theme-toggle]')) {
    toggleTheme();
    return;
  }
  const tab = el.closest<HTMLElement>('[data-tabs] [role="tab"]');
  if (tab) {
    selectTab(tab, false);
    return;
  }
  const copy = el.closest<HTMLElement>('[data-copy]');
  if (copy) void copyFrom(copy);
});

// ---------- Toggletips ----------
// `toggle` does not bubble: listen in the capture phase.
document.addEventListener(
  'toggle',
  (e) => {
    const pop = e.target as HTMLElement;
    if (!pop.classList?.contains('toggletip__pop')) return;
    const open = (e as ToggleEvent).newState === 'open';
    for (const b of document.querySelectorAll(`[popovertarget="${CSS.escape(pop.id)}"]`)) {
      b.setAttribute('aria-expanded', String(open));
    }
  },
  true,
);

// ---------- Broken icons fall back to the monogram ----------
const ICON_IMG = '.boticon__img, .avatar__img';
document.addEventListener(
  'error',
  (e) => {
    const img = e.target;
    if (img instanceof HTMLImageElement && img.matches(ICON_IMG)) img.hidden = true;
  },
  true,
);
for (const img of document.querySelectorAll<HTMLImageElement>(ICON_IMG)) {
  if (img.complete && img.naturalWidth === 0) img.hidden = true;
}
