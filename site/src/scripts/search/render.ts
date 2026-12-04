// Result markup for the palette and the browse page, cloned from server-rendered <template>s
// (the design system's own BotRowCompact, BotRow and Chip). Text from catalogs goes in only
// through textContent, never as HTML.
import { initials, tintOf } from '../../lib/monogram.ts';
import { nameMatch } from '../../lib/search/engine.ts';
import type { ChipText } from '../../lib/search/filters.ts';
import { FLAG, type Doc } from '../../lib/search/model.ts';
import { NO_INTERNET, reachesMany } from '../../lib/reach.ts';

function clone<T extends Element>(id: string): T | null {
  const tpl = document.getElementById(id);
  return tpl instanceof HTMLTemplateElement ? (tpl.content.firstElementChild?.cloneNode(true) as T | null) : null;
}

const set = (root: ParentNode, sel: string, text: string): void => {
  const el = root.querySelector(sel);
  if (el) el.textContent = text;
};

function fillIcon(root: ParentNode, doc: Doc): void {
  const box = root.querySelector<HTMLElement>('.boticon');
  if (!box) return;
  box.dataset.tint = String(tintOf(doc.appId));
  set(box, '.boticon__mono', initials(doc.name));
  const img = box.querySelector('img');
  if (img && doc.icon) img.src = doc.icon;
  else img?.remove();
}

function fillName(a: HTMLAnchorElement, doc: Doc, base: string, query: string): void {
  a.href = `${base}bots/${doc.appId}/`;
  const range = query ? nameMatch(doc.name, query) : null;
  if (!range) {
    a.textContent = doc.name;
    return;
  }
  const mark = document.createElement('mark');
  mark.textContent = doc.name.slice(range[0], range[1]);
  a.replaceChildren(doc.name.slice(0, range[0]), mark, doc.name.slice(range[1]));
}

function fillBadge(root: ParentNode, doc: Doc): void {
  set(root, '.source-badge__registry', doc.registry.name || 'Unnamed registry');
  set(root, '.source-badge__key', doc.registry.id.slice(0, 8));
}

/** A palette option: BotRowCompact with role=option. Its links leave the tab order (the field
 * keeps focus; arrows move the active option) and its hidden badge hint is dropped, since an
 * option is read as one line. */
export function compactOption(doc: Doc, o: { base: string; query: string; command?: string; id: string }): HTMLLIElement | null {
  const li = clone<HTMLLIElement>(`tpl-compact-${doc.origin}`);
  if (!li) return null;
  li.id = o.id;
  li.setAttribute('role', 'option');
  li.setAttribute('aria-selected', 'false');
  li.removeAttribute('data-selected');
  fillIcon(li, doc);
  const a = li.querySelector<HTMLAnchorElement>('.bot-compact__name');
  if (a) fillName(a, doc, o.base, o.query);
  fillBadge(li, doc);
  // An option holds no links (they would nest interactive content in it): each becomes a span
  // with the same class and content, and the option keeps the bot's address in data-href.
  if (a) li.dataset.href = a.href;
  for (const link of li.querySelectorAll('a')) {
    const span = document.createElement('span');
    span.className = link.className;
    span.replaceChildren(...link.childNodes);
    link.replaceWith(span);
  }
  for (const hint of li.querySelectorAll('.source-badge .visually-hidden')) hint.remove();
  set(li, '.bot-compact__summary', doc.summary);
  const cmd = li.querySelector('.cmd--match');
  if (o.command && cmd) cmd.textContent = `/${o.command}`;
  else cmd?.remove();
  return li;
}

const dateText = (d: string): string =>
  new Date(`${d}T00:00:00Z`).toLocaleDateString('en-GB', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' });

/** A browse row: BotRow. */
export function botRow(doc: Doc, base: string): HTMLLIElement | null {
  const li = clone<HTMLLIElement>(`tpl-row-${doc.origin}`);
  if (!li) return null;
  fillIcon(li, doc);
  const a = li.querySelector<HTMLAnchorElement>('.bot-row__link');
  if (a) fillName(a, doc, base, '');
  fillBadge(li, doc);
  set(li, '.bot-row__summary', doc.summary);
  const list = li.querySelector('.bot-row__commands');
  if (list) {
    if (doc.commands.length === 0) list.remove();
    else {
      const items: HTMLLIElement[] = doc.commands.slice(0, 4).map((c) => {
        const item = document.createElement('li');
        const code = document.createElement('code');
        code.className = 'cmd';
        code.textContent = `/${c}`;
        item.append(code);
        return item;
      });
      if (doc.commands.length > 4) {
        const more = document.createElement('li');
        more.className = 'bot-row__more';
        more.textContent = `and ${doc.commands.length - 4} more`;
        items.push(more);
      }
      list.replaceChildren(...items);
    }
  }
  const meta = li.querySelectorAll('.bot-row__meta > span');
  if (meta[0]) meta[0].textContent = `by ${doc.publisher.name}`;
  if (meta[1]) meta[1].textContent = `v${doc.version}`;
  const time = li.querySelector('.bot-row__meta time');
  if (time) {
    time.setAttribute('datetime', doc.updated);
    time.textContent = dateText(doc.updated);
  }
  const reads = clone<HTMLUListElement>(doc.flags & FLAG.readsAll ? 'tpl-reads-all' : 'tpl-reads-mentions')?.querySelector('li');
  const items = li.querySelectorAll<HTMLElement>('.reach__item');
  if (reads && items[0]) items[0].replaceWith(reads);
  const net = items[1];
  if (net) {
    const hosts = doc.network;
    net.dataset.level = hosts.length ? 'sensitive' : 'ordinary';
    const span = net.querySelector('span');
    if (span) {
      if (hosts.length === 1) {
        const token = document.createElement('span');
        token.className = 'token';
        token.textContent = hosts[0];
        span.replaceChildren('Reaches ', token);
      } else span.textContent = hosts.length === 0 ? NO_INTERNET : reachesMany(hosts.length);
    }
  }
  return li;
}

/** A removable filter chip. `onRemove` runs when its button is pressed. */
export function chip(text: ChipText, onRemove: () => void): HTMLLIElement | null {
  const li = clone<HTMLLIElement>('tpl-chip');
  if (!li) return null;
  set(li, '.chip__kind', text.kind);
  li.querySelector<HTMLElement>('.chip__kind')?.toggleAttribute('hidden', text.kind === '');
  set(li, '.chip__label', text.label);
  li.querySelector('.chip')?.classList.toggle('chip--mono', text.mono === true);
  const btn = li.querySelector('button');
  btn?.setAttribute('aria-label', `Remove filter: ${text.kind ? `${text.kind}: ` : ''}${text.label}`);
  btn?.addEventListener('click', onRemove);
  return li;
}
