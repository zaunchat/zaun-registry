// The command palette's behaviour (loaded on first use by boot.ts). ARIA combobox pattern: the
// field keeps focus, aria-activedescendant names the active option, ↑/↓ move it, Enter opens
// it, Esc closes the dialog (native). The result count is announced from a polite status
// region inside the dialog (the page behind it is inert), debounced while people type.
import { chipText, writeState, type Filter } from '../../lib/search/filters.ts';
import { parseIntent, removeFilterText, type IntentContext } from '../../lib/search/intent.ts';
import type { Engine, Hit } from '../../lib/search/engine.ts';
import { loadEngine } from './load';
import { setSlash, slashEnabled } from './prefs';
import { chip, compactOption } from './render';

const LIMIT = 8;
const RECENT = 5;
let wired: HTMLDialogElement | undefined;

/** Start fetching the index early, at low priority (the trigger was hovered or focused). */
export function warm(dialog: HTMLDialogElement): void {
  void loadEngine(dialog.dataset.index ?? '', 'low').catch(() => undefined);
}

/** Wire the palette (once) and show its current state. Called right after showModal(). */
export function start(dialog: HTMLDialogElement): void {
  if (wired !== dialog) {
    wired = dialog;
    wire(dialog);
  }
}

const plural = (n: number): string => `${n.toLocaleString('en')} ${n === 1 ? 'bot' : 'bots'}`;

function wire(dialog: HTMLDialogElement): void {
  const q = <T extends Element>(sel: string): T => dialog.querySelector(sel) as T;
  const input = q<HTMLInputElement>('#palette-q');
  const list = q<HTMLUListElement>('#palette-list');
  const form = q<HTMLFormElement>('[data-palette-form]');
  const chipsBox = q<HTMLElement>('[data-palette-chips]');
  const chipList = chipsBox.querySelector('ul') as HTMLUListElement;
  const startBox = q<HTMLElement>('[data-palette-start]');
  const heading = q<HTMLElement>('[data-palette-heading]');
  const message = q<HTMLElement>('[data-palette-message]');
  const status = q<HTMLElement>('[data-palette-status]');
  const all = q<HTMLAnchorElement>('[data-palette-all]');
  const slash = q<HTMLInputElement>('[data-palette-slash]');
  const base = dialog.dataset.base ?? '/';

  let engine: Engine | undefined;
  let failed = false;
  let hits: Hit[] = [];
  let active = -1;
  let announceTimer = 0;
  let lastAnnounced = '';

  const ctx = (): IntentContext => ({ publishers: engine?.ix.pub ?? [] });

  function announce(text: string): void {
    clearTimeout(announceTimer);
    announceTimer = window.setTimeout(() => {
      // A repeat would not be read again: vary it invisibly.
      const t = text === lastAnnounced ? `${text} ` : text;
      lastAnnounced = t;
      status.textContent = t;
    }, 700);
  }

  function setActive(i: number): void {
    const options = list.querySelectorAll<HTMLElement>('[role="option"]');
    active = options.length === 0 || i < 0 ? -1 : i % options.length;
    options.forEach((o, k) => o.setAttribute('aria-selected', String(k === active)));
    const el = options[active];
    if (el) {
      input.setAttribute('aria-activedescendant', el.id);
      el.scrollIntoView({ block: 'nearest' });
    } else input.removeAttribute('aria-activedescendant');
  }

  function render(): void {
    const text = input.value;
    const intent = parseIntent(text, ctx());
    const filters: Filter[] = intent.chips.map((c) => c.filter);

    chipList.replaceChildren(
      ...intent.chips.flatMap((c) => {
        const el = chip(chipText(c.filter, engine?.publisherName), () => {
          input.value = removeFilterText(input.value, c.filter, ctx());
          render();
          input.focus();
        });
        return el ? [el] : [];
      }),
    );
    chipsBox.hidden = intent.chips.length === 0;

    const empty = text.trim() === '';
    startBox.hidden = !empty;
    const params = writeState({ q: text, filters: [], sort: 'relevance' });
    all.href = `${base}bots/${params ? `?${params}` : ''}`;

    if (!engine) {
      list.replaceChildren();
      heading.hidden = true;
      message.hidden = false;
      message.textContent = failed ? 'Search could not load. Browse all bots instead.' : 'Loading the bot index…';
      input.setAttribute('aria-expanded', 'false');
      setActive(-1);
      return;
    }

    let partial = false;
    if (empty) {
      hits = engine.search({ text: '', filters: [], sort: 'updated', now: Date.now() }).hits.slice(0, RECENT);
      heading.textContent = 'Recently updated';
    } else {
      const r = engine.search({ text: intent.text, filters, sort: 'relevance', now: Date.now() }, LIMIT);
      partial = r.partial;
      const total = r.hits.length;
      hits = r.hits.slice(0, LIMIT);
      heading.textContent = partial ? 'No bot matches every word. Closest matches:' : `${plural(total)}${total > LIMIT ? `, best ${LIMIT} shown` : ''}`;
      all.textContent = total > LIMIT ? `See all ${plural(total)}` : 'Browse all bots';
      announce(
        total === 0
          ? engine.docs.length === 0
            ? 'No registries are loaded yet, so there is nothing to search.'
            : 'No bots match.'
          : partial
            ? `No bot matches every word. ${plural(total)} match some.`
            : `${total === 1 ? '1 bot matches' : `${plural(total)} match`}.`,
      );
    }
    if (empty) all.textContent = 'Browse all bots';
    heading.hidden = hits.length === 0;

    const query = intent.text;
    list.replaceChildren(
      ...hits.flatMap((h, i) => {
        const el = compactOption(h.doc, { base, query, command: h.command, id: `palette-opt-${i}` });
        return el ? [el] : [];
      }),
    );
    if (hits.length === 0 && !empty) {
      message.hidden = false;
      message.textContent =
        engine.docs.length === 0
          ? 'No registries are loaded yet, so there is nothing to search.'
          : intent.chips.length
            ? 'No bots match. Remove a filter to see more.'
            : `No bots match “${text.trim()}”. Try fewer or shorter words.`;
    } else {
      message.hidden = true;
    }
    input.setAttribute('aria-expanded', String(hits.length > 0));
    setActive(hits.length > 0 && !empty ? 0 : -1);
  }

  input.addEventListener('input', render);
  // An option is not a link: a click (or Ctrl/Cmd+click, or a middle click) follows its data-href.
  const go = (to: string, newTab: boolean): void => {
    if (newTab) window.open(to, '_blank', 'noopener');
    else window.location.assign(to);
  };
  list.addEventListener('click', (e) => {
    const to = (e.target as Element | null)?.closest<HTMLElement>('[role="option"][data-href]')?.dataset.href;
    if (to) go(to, e.metaKey || e.ctrlKey);
  });
  list.addEventListener('auxclick', (e) => {
    const to = (e.target as Element | null)?.closest<HTMLElement>('[role="option"][data-href]')?.dataset.href;
    if (to && e.button === 1) go(to, true);
  });
  input.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      if (hits.length === 0) return;
      e.preventDefault();
      const down = e.key === 'ArrowDown';
      // Wrap at both ends.
      setActive(active < 0 ? (down ? 0 : hits.length - 1) : (active + (down ? 1 : hits.length - 1)) % hits.length);
      return;
    }
    if (e.key === 'Enter') {
      // An IME is confirming a word, not submitting.
      if (e.isComposing || (e as { keyCode?: number }).keyCode === 229) return;
      const to = list.querySelector<HTMLElement>(`#palette-opt-${active}`)?.dataset.href;
      if (to) {
        e.preventDefault();
        go(to, e.metaKey || e.ctrlKey);
      }
    }
  });
  // Enter with nothing chosen: the full results on the browse page.
  form.addEventListener('submit', (e) => {
    e.preventDefault();
    window.location.assign(all.href);
  });
  dialog.querySelector('[data-palette-close]')?.addEventListener('click', () => dialog.close());
  for (const b of dialog.querySelectorAll<HTMLButtonElement>('[data-example]')) {
    b.addEventListener('click', () => {
      input.value = b.dataset.example ?? '';
      render();
      input.focus();
    });
  }
  slash.checked = slashEnabled();
  slash.addEventListener('change', () => setSlash(slash.checked));
  dialog.addEventListener('close', () => {
    clearTimeout(announceTimer);
    status.textContent = '';
  });
  // Light dismiss where `closedby` is not supported: a press and release outside the box.
  if (!('closedBy' in HTMLDialogElement.prototype)) {
    const outside = (e: PointerEvent): boolean => {
      const r = dialog.getBoundingClientRect();
      return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
    };
    let pressedOutside = false;
    dialog.addEventListener('pointerdown', (e) => {
      pressedOutside = outside(e);
    });
    dialog.addEventListener('pointerup', (e) => {
      if (pressedOutside && outside(e)) dialog.close();
    });
  }
  // Re-render whenever it opens, so the field and list match what is there.
  new MutationObserver(() => {
    if (dialog.open) render();
  }).observe(dialog, { attributes: true, attributeFilter: ['open'] });

  render();
  loadEngine(dialog.dataset.index ?? '')
    .then((e) => {
      engine = e;
      render();
    })
    .catch(() => {
      failed = true;
      render();
    });
}
