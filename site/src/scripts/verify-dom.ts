// Small DOM helpers for the verifier's reports. Everything a report shows comes from a file
// someone picked, so text goes in through textContent only: no HTML strings, ever. Icons and
// badges are cloned from <template>s the page rendered with the design system's components.

/** The JSON shape of one finding from the WebAssembly exports. */
export interface ErrorReport {
  code: string;
  message: string;
  hint: string;
  severity: 'error' | 'warning';
}

type Child = Node | string | null | undefined | false;

/** An element with attributes and children; strings become text nodes. */
export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attrs: Record<string, string> = {},
  ...children: Child[]
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
  for (const c of children) if (c) node.append(c);
  return node;
}

/** A copy of the page's icon template (`check`, `alert`, `info`). */
export function icon(name: string): Node {
  const t = document.querySelector<HTMLTemplateElement>(`template[data-vf-icon="${name}"]`);
  return t ? t.content.cloneNode(true) : document.createTextNode('');
}

/** The source badge of a registry this site shows, or null. */
export function badge(registryId: string): Node | null {
  for (const t of document.querySelectorAll<HTMLTemplateElement>('template[data-vf-badge]')) {
    if (t.dataset.vfBadge === registryId) return t.content.cloneNode(true);
  }
  return null;
}

/** A "claimed, not verified" tag for a value the file states about itself. */
export const claimed = (): HTMLElement => el('span', { class: 'vf-claimed' }, 'claimed, not verified');

/** A definition list of label and value rows; rows with no value are left out. */
export function facts(rows: [string, Child | Child[]][]): HTMLDListElement {
  const dl = el('dl', { class: 'vf-facts' });
  for (const [label, value] of rows) {
    const parts = Array.isArray(value) ? value : [value];
    if (!parts.some((p) => p !== null && p !== undefined && p !== false && p !== '')) continue;
    dl.append(el('dt', {}, label), el('dd', {}, ...parts));
  }
  return dl;
}

/** Monospace text that wraps anywhere (ids, digests). */
export const token = (text: string): HTMLElement => el('code', { class: 'token' }, text);

/** The verdict block that opens a report; the heading takes focus when it is shown. */
export function verdict(id: string, kind: 'ok' | 'fail', title: string, ...lines: Child[]): HTMLElement {
  const h = el('h3', { id, tabindex: '-1', class: 'h3' }, title);
  const body = el('div', {}, h, ...lines.map((l) => (typeof l === 'string' ? el('p', {}, l) : l)));
  const cls = kind === 'ok' ? 'callout vf-verdict' : 'callout callout--warning vf-verdict';
  return el('div', { class: cls }, icon(kind === 'ok' ? 'check' : 'alert'), body);
}

/** Findings as a list: code, what is wrong, what to do. */
export function errorList(errors: readonly ErrorReport[]): HTMLElement {
  const ul = el('ul', { class: 'vf-errors', role: 'list' });
  for (const e of errors) {
    ul.append(
      el(
        'li',
        {},
        el('span', {}, el('code', { class: 'vf-error__code' }, e.code), e.severity === 'warning' ? ' (warning)' : ''),
        el('span', {}, sentence(e.message)),
        e.hint ? el('span', { class: 'vf-error__hint' }, `What to do: ${e.hint}`) : null,
      ),
    );
  }
  return ul;
}

/** A section of a report with its own heading. */
export function part(title: string, ...children: Child[]): HTMLElement {
  return el('section', { class: 'stack' }, el('h4', { class: 'h4' }, title), ...children);
}

/** A native disclosure, styled like the design system's. */
export function disclosure(summary: string, ...children: Child[]): HTMLDetailsElement {
  return el(
    'details',
    { class: 'disclosure disclosure--plain' },
    el('summary', { class: 'disclosure__summary' }, el('span', { class: 'disclosure__title' }, summary)),
    el('div', { class: 'disclosure__body stack' }, ...children),
  );
}

/** Capitalised, with a full stop: the exports' messages are clauses. */
export function sentence(s: string): string {
  const t = s.trim();
  if (!t) return t;
  const first = t.charAt(0).toUpperCase() + t.slice(1);
  return /[.!?]$/.test(first) ? first : `${first}.`;
}

/** Bytes in words: "306 KB", "1.2 MB" (decimal, as file managers show them). */
export function bytes(n: number): string {
  if (n < 1000) return `${n} bytes`;
  if (n < 1_000_000) return `${Math.round(n / 1000)} KB`;
  return `${(n / 1_000_000).toFixed(1)} MB`;
}

/** A Unix time (seconds) as a UTC date and time. */
export function utc(secs: number): string {
  const d = new Date(secs * 1000);
  return Number.isNaN(d.getTime()) ? String(secs) : `${d.toISOString().slice(0, 16).replace('T', ' ')} UTC`;
}

/** Replace a report's contents, show it, and move focus to its heading. */
export function show(report: HTMLElement, ...children: Node[]): void {
  report.replaceChildren(...children);
  report.hidden = false;
  report.querySelector<HTMLElement>('h3[tabindex]')?.focus();
}
