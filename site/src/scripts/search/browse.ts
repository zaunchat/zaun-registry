// The browse page, searching in place. The server rendered the first rows A to Z; this script
// loads the index, reads the state from the query string (q, filters, sort), and from then on
// redraws the list whenever the field, a facet or the sort changes. The state goes back into
// the URL (replaceState), so a copied link shows the same list.
import {
  FILTER_KEYS,
  chipText,
  normalizeFilters,
  readState,
  sameFilter,
  writeState,
  type Filter,
  type FilterKey,
  type SearchState,
  type Sort,
} from '../../lib/search/filters.ts';
import { parseIntent, removeFilterText, type IntentContext } from '../../lib/search/intent.ts';
import type { Engine, Hit } from '../../lib/search/engine.ts';
import { loadEngine } from './load';
import { botRow, chip } from './render';

const PAGE = 50;
/** Rows drawn in the same task as the keystroke; the rest of the page follows a yield. */
const FIRST_ROWS = 12;
const root = document.querySelector<HTMLElement>('[data-browse]');
const facets = document.querySelector<HTMLFormElement>('[data-browse-facets]');
const searchForm = document.querySelector<HTMLFormElement>('[data-browse-search]');
const input = document.getElementById('browse-q') as HTMLInputElement | null;
const palette = document.getElementById('search-palette') as HTMLElement | null;

const plural = (n: number): string => `${n.toLocaleString('en')} ${n === 1 ? 'bot' : 'bots'}`;

if (root && facets && searchForm && input && palette) {
  const $ = <T extends Element>(sel: string): T => root.querySelector(sel) as T;
  const list = $<HTMLOListElement>('[data-browse-list]');
  const countEl = $<HTMLElement>('[data-browse-count]');
  const status = $<HTMLElement>('[data-browse-status]');
  const chipsBox = $<HTMLElement>('[data-browse-chips]');
  const chipList = chipsBox.querySelector('ul') as HTMLUListElement;
  const empty = $<HTMLElement>('[data-browse-empty]');
  const moreBox = $<HTMLElement>('[data-browse-more-box]');
  const more = $<HTMLButtonElement>('[data-browse-more]');
  const sortSel = $<HTMLSelectElement>('[data-browse-sort]');
  const filtersBox = $<HTMLDetailsElement>('[data-browse-filters]');
  const filterCount = $<HTMLElement>('[data-filter-count]');
  const pubField = root.querySelector<HTMLInputElement>('[data-browse-pub]');
  const base = palette.dataset.base ?? '/';

  let engine: Engine | undefined;
  let hits: Hit[] = [];
  let shown = 0;
  let announceTimer = 0;
  let typeTimer = 0;
  /** Filters from the URL that no control shows (a topic, say); kept until removed. */
  let extra: Filter[] = [];

  // Filters show beside the list on wide screens; on narrow ones they fold away.
  const wide = window.matchMedia('(width >= 60rem)');
  const fit = (): void => {
    if (wide.matches) filtersBox.open = true;
  };
  fit();
  wide.addEventListener('change', fit);

  const ctx = (): IntentContext => ({ publishers: engine?.ix.pub ?? [] });

  /** Filters chosen in the facets. */
  function facetFilters(): Filter[] {
    const data = new FormData(facets as HTMLFormElement);
    const out: Filter[] = [];
    for (const key of FILTER_KEYS) {
      for (const v of data.getAll(key)) {
        const value = key === 'pub' ? publisherSlug(String(v)) : String(v).trim().replace(/^\//, '').toLowerCase();
        if (value) out.push({ key, value: key === 'perm' || key === 'lic' ? String(v) : value });
      }
    }
    return normalizeFilters(out);
  }

  /** The publisher a typed handle or name means: a handle first, then a name that only one
   *  publisher has. Anything else stays as typed, and matches no bot. */
  function publisherSlug(typed: string): string {
    const t = typed.trim().replace(/^@/, '').toLowerCase();
    const pubs = engine?.ix.pub ?? [];
    if (!t || pubs.some((p) => p[1] === t)) return t;
    const named = pubs.filter((p) => p[0].toLowerCase() === t);
    return named.length === 1 ? (named[0] as [string, string, string])[1] : t;
  }

  /** Suggestions for the publisher field: each handle, labelled with its name and bot count. */
  function fillPublishers(e: Engine): void {
    const list = pubField?.list;
    if (!list) return;
    const counts = new Map<string, number>();
    for (const d of e.docs) counts.set(d.publisher.slug, (counts.get(d.publisher.slug) ?? 0) + 1);
    const options = [...e.ix.pub]
      .sort((a, b) => a[0].localeCompare(b[0], 'en'))
      .map(([name, slug]) => {
        const o = document.createElement('option');
        o.value = slug;
        o.label = `${name} · ${plural(counts.get(slug) ?? 0)}`;
        return o;
      });
    list.replaceChildren(...options);
  }

  function state(): SearchState {
    return { q: input?.value ?? '', filters: normalizeFilters([...facetFilters(), ...extra]), sort: sortSel.value as Sort };
  }

  /** Put a state into the controls (from the URL). */
  function apply(s: SearchState): void {
    if (input) input.value = s.q;
    for (const el of facets?.elements ?? []) {
      if (el instanceof HTMLInputElement && (el.type === 'checkbox' || el.type === 'radio')) {
        el.checked = s.filters.some((f) => f.key === el.name && f.value === el.value);
      } else if (el instanceof HTMLSelectElement && el !== sortSel) {
        const f = s.filters.find((x) => x.key === el.name);
        el.value = f && [...el.options].some((o) => o.value === f.value) ? f.value : '';
      } else if (el instanceof HTMLInputElement && (el.name === 'cmd' || el.name === 'pub')) {
        el.value = s.filters.find((x) => x.key === el.name)?.value ?? '';
      }
    }
    sortSel.value = s.sort;
    const shown = facetFilters();
    extra = s.filters.filter((f) => !shown.some((x) => sameFilter(x, f)));
  }

  /** Remove one facet filter from the controls. */
  function clearFacet(f: Filter): void {
    for (const el of facets?.elements ?? []) {
      if (!(el instanceof HTMLInputElement || el instanceof HTMLSelectElement) || el.name !== f.key) continue;
      if (el instanceof HTMLInputElement && (el.type === 'checkbox' || el.type === 'radio')) {
        if (el.value === f.value) el.checked = false;
      } else el.value = '';
    }
  }

  function announce(text: string): void {
    clearTimeout(announceTimer);
    announceTimer = window.setTimeout(() => {
      status.textContent = status.textContent === text ? `${text} ` : text;
    }, 700);
  }

  function drawRows(from: number, to: number): HTMLLIElement[] {
    return hits.slice(from, to).flatMap((h) => {
      const li = botRow(h.doc, base);
      return li ? [li] : [];
    });
  }

  // The facet count elements and the filter each one counts, read once.
  const countEls = [...root.querySelectorAll<HTMLElement>('[data-count]')];
  const countFilters: Filter[] = countEls.map((el) => {
    const [key, ...rest] = (el.dataset.count ?? '').split(':');
    return { key: key as FilterKey, value: rest.join(':') };
  });

  /** Updates every facet count in one pass over the text's matches (Engine.facetCounts). */
  function updateCounts(text: string, filters: Filter[]): void {
    if (!engine) return;
    const counts = engine.facetCounts(text, filters, countFilters, Date.now());
    countEls.forEach((el, i) => {
      el.textContent = (counts[i] ?? 0).toLocaleString('en');
    });
  }

  /** Lets the browser paint and handle input before less urgent work. */
  const yieldToMain = (): Promise<void> => {
    const sched = (globalThis as unknown as { scheduler?: { yield?: () => Promise<void> } }).scheduler;
    return sched?.yield ? sched.yield() : new Promise((resolve) => setTimeout(resolve, 0));
  };
  let generation = 0;

  function render(push = false): void {
    if (!engine) return;
    const s = state();
    const intent = parseIntent(s.q, ctx());
    const fromText = intent.chips.map((c) => c.filter);
    const filters = normalizeFilters([...s.filters, ...fromText]);
    const r = engine.search({ text: intent.text, filters, sort: s.sort, now: Date.now() });
    hits = r.hits;

    // Chips: facet filters and those read from the text, once each.
    const items: HTMLLIElement[] = [];
    for (const f of filters) {
      const el = chip(chipText(f, engine.publisherName), () => {
        if (s.filters.some((x) => sameFilter(x, f))) clearFacet(f);
        extra = extra.filter((x) => !sameFilter(x, f));
        if (fromText.some((x) => sameFilter(x, f)) && input) input.value = removeFilterText(input.value, f, ctx());
        render(true);
        (chipList.querySelector('button') ?? input)?.focus();
      });
      if (el) items.push(el);
    }
    chipList.replaceChildren(...items);
    chipsBox.hidden = filters.length === 0 && s.q.trim() === '';
    filterCount.textContent = s.filters.length ? `${s.filters.length} on` : '';

    const total = hits.length;
    const words = intent.text.trim();
    // With no words there is nothing to match: the engine sorts by name, and the label says so.
    const best = sortSel.querySelector<HTMLOptionElement>('[data-sort-relevance]');
    if (best) best.textContent = words ? 'Best match' : 'Best match (A to Z)';
    shown = Math.min(PAGE, total);
    // With no words and no filters, the same line the server drew ("The first 50 of 5,000
    // bots, A to Z"), so the bar does not reflow when the index arrives.
    countEl.textContent = r.partial
      ? `No bot matches every word. ${plural(total)} match some.`
      : words || filters.length
        ? `${plural(total)} ${total === 1 ? 'matches' : 'match'}`
        : listLine();
    announce(total === 0 ? 'No bots match.' : countEl.textContent ?? '');

    // The first rows now; the rest of the page and the facet counts in later tasks, so a
    // keystroke never waits for all of it.
    const first = Math.min(FIRST_ROWS, shown);
    list.replaceChildren(...drawRows(0, first));
    moreBox.hidden = shown >= total;
    if (total === 0) {
      empty.hidden = false;
      const what = words ? `“${words}”` : 'these filters';
      empty.textContent =
        filters.length > 0
          ? `No bots match ${what}${words && filters.length ? ' with these filters' : ''}. Remove a filter to see more.`
          : `No bots match ${what}. Try fewer or shorter words.`;
    } else empty.hidden = true;

    const qs = writeState(s);
    const url = `${location.pathname}${qs ? `?${qs}` : ''}${location.hash}`;
    if (url !== `${location.pathname}${location.search}${location.hash}`) {
      if (push) history.pushState(null, '', url);
      else history.replaceState(null, '', url);
    }
    document.documentElement.removeAttribute('data-browse-pending');
    // A newer render wins: the later steps of this one are dropped.
    const mine = ++generation;
    void (async () => {
      await yieldToMain();
      if (mine !== generation) return;
      if (shown > first) list.append(...drawRows(first, shown));
      await yieldToMain();
      if (mine === generation) updateCounts(intent.text, filters);
    })();
  }

  /** "5 bots, A to Z", or "The first 50 of 5,000 bots, A to Z" while more are hidden. */
  function listLine(): string {
    const order = sortSel.value === 'updated' ? 'newest first' : sortSel.value === 'size' ? 'smallest first' : 'A to Z';
    return shown < hits.length ? `The first ${shown.toLocaleString('en')} of ${plural(hits.length)}, ${order}` : `${plural(hits.length)}, ${order}`;
  }

  more.addEventListener('click', () => {
    const from = shown;
    shown = Math.min(shown + PAGE, hits.length);
    if (countEl.textContent?.startsWith('The first ')) countEl.textContent = listLine();
    const rows = drawRows(from, shown);
    list.append(...rows);
    moreBox.hidden = shown >= hits.length;
    // Keep the keyboard where the new rows start.
    rows[0]?.querySelector<HTMLElement>('.bot-row__link')?.focus();
    announce(`Showing ${shown.toLocaleString('en')} of ${plural(hits.length)}.`);
  });

  searchForm.addEventListener('submit', (e) => {
    e.preventDefault();
    clearTimeout(typeTimer);
    render(true);
  });
  facets.addEventListener('submit', (e) => e.preventDefault());
  input.addEventListener('input', () => {
    clearTimeout(typeTimer);
    typeTimer = window.setTimeout(() => render(false), 120);
  });
  // A suggestion picked from the list applies at once; typed text applies on Enter or leaving.
  pubField?.addEventListener('input', () => {
    if (engine?.ix.pub.some((p) => p[1] === pubField.value)) render(true);
  });
  facets.addEventListener('change', (e) => {
    const t = e.target;
    if (t instanceof HTMLInputElement && t.name === 'cmd' && !t.checkValidity()) return;
    render(true);
  });
  $<HTMLButtonElement>('[data-browse-clear]').addEventListener('click', () => {
    apply({ q: '', filters: [], sort: sortSel.value as Sort });
    render(true);
    input.focus();
  });
  window.addEventListener('popstate', () => {
    apply(readState(new URLSearchParams(location.search)));
    render(false);
  });

  const initial = readState(new URLSearchParams(location.search));
  apply(initial);
  loadEngine(palette.dataset.index ?? '')
    .then((e) => {
      engine = e;
      fillPublishers(e);
      // Filters from text can only be read once the index (publishers) is here.
      render(false);
    })
    .catch(() => {
      document.documentElement.removeAttribute('data-browse-pending');
      empty.hidden = false;
      empty.textContent = 'Search could not load, so this is the list A to Z. Reload the page to try again.';
    });
}
