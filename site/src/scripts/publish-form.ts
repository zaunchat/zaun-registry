// The listing.toml builder on /publish/: reads the form, shows each field's problem once the
// person has finished with it (on blur, or on download), clears it as soon as it is fixed,
// keeps the preview current, and downloads the file. Nothing leaves the browser.
// Rules and output: ./publish-listing.ts. Markup: components/publisher/ListingGenerator.astro.
import { type ListingInput, type Problem, toToml, validate } from './publish-listing';

const MAX_ROWS = { command: 100, why: 64 } as const;
type RowKind = keyof typeof MAX_ROWS;

export function start(): void {
  const found = document.querySelector<HTMLFormElement>('[data-listing-form]');
  if (!found) return;
  const form: HTMLFormElement = found;
  const out = form.querySelector<HTMLElement>('[data-listing-out]')!;
  const summary = form.querySelector<HTMLElement>('#listing-problems')!;
  const announcer = form.querySelector<HTMLElement>('[data-announcer]')!;
  const savePath = form.querySelector<HTMLElement>('[data-save-path]')!;
  const placeholder = out.textContent ?? '';
  /** Fields the person has finished with: only these show their problem. */
  const touched = new Set<string>();
  let shown = new Map<string, string>();

  const value = (id: string): string => form.querySelector<HTMLInputElement>(`#${CSS.escape(id)}`)?.value ?? '';
  const rows = (kind: RowKind) => [...form.querySelectorAll<HTMLElement>(`[data-rows="${kind}"] > li`)];

  function read(): ListingInput {
    const pair = (kind: RowKind, a: string, b: string) =>
      rows(kind).map((_, i) => [value(`${kind}-${a}-${i}`), value(`${kind}-${b}-${i}`)] as const);
    return {
      appId: value('appId').trim(),
      publisher: value('publisher').trim(),
      summary: value('summary'),
      categories: [...form.querySelectorAll<HTMLInputElement>('input[name="categories"]:checked')].map((c) => c.value),
      tags: value('tags'),
      license: value('license').trim(),
      repo: value('repo').trim(),
      homepage: value('homepage').trim(),
      docs: value('docs').trim(),
      support: value('support').trim(),
      commands: pair('command', 'name', 'description').map(([name, description]) => ({ name: name.trim(), description })),
      why: pair('why', 'key', 'text').map(([key, text]) => ({ key: key.trim(), text })),
    };
  }

  /** The control a problem points at (the first checkbox for a group). */
  const control = (field: string): HTMLElement | null =>
    form.querySelector<HTMLElement>(`#${CSS.escape(field)}`)?.matches('fieldset')
      ? form.querySelector<HTMLElement>(`#${CSS.escape(field)} input`)
      : form.querySelector<HTMLElement>(`#${CSS.escape(field)}`);

  function describe(el: HTMLElement, errorId: string, on: boolean): void {
    const ids = (el.getAttribute('aria-describedby') ?? '').split(/\s+/).filter((x) => x && x !== errorId);
    if (on) ids.push(errorId);
    if (ids.length) el.setAttribute('aria-describedby', ids.join(' '));
    else el.removeAttribute('aria-describedby');
  }

  /** Show the problems of touched fields; hide the rest. */
  function paint(problems: Problem[]): void {
    const next = new Map(problems.filter((p) => touched.has(p.field)).map((p) => [p.field, p.message]));
    for (const err of form.querySelectorAll<HTMLElement>('.form-field__error')) {
      const field = err.id.replace(/-error$/, '');
      const msg = next.get(field);
      err.hidden = !msg;
      err.textContent = msg ?? '';
      const target = form.querySelector<HTMLElement>(`#${CSS.escape(field)}`);
      if (!target) continue;
      target.setAttribute('aria-invalid', msg ? 'true' : 'false');
      describe(target, err.id, !!msg);
    }
    shown = next;
  }

  function render(): Problem[] {
    const input = read();
    const problems = validate(input);
    out.textContent = problems.length === 0 ? toToml(input) : placeholder;
    // Name the folder only once the app id is valid: never echo a malformed one as a path.
    const folder = input.appId && !problems.some((p) => p.field === 'appId') ? input.appId : '‹app id›';
    savePath.querySelector('code')!.textContent = `bots/${folder}/listing.toml`;
    for (const el of form.querySelectorAll<HTMLElement>('[data-count-for]')) {
      const n = [...value(el.dataset.countFor ?? '')].length;
      el.textContent = `${n} of ${el.dataset.max} characters`;
    }
    return problems;
  }

  /** The visible name of a field, for the problem summary and announcements. */
  const labelOf = (field: string): string => {
    const el = form.querySelector(`label[for="${CSS.escape(field)}"]`) ?? form.querySelector(`#${CSS.escape(field)} > legend`);
    const text = el?.textContent?.replace(/[*]|\(optional\)/g, '').trim();
    const row = /-(\d+)$/.exec(field);
    return text ? (row ? `${text} ${Number(row[1]) + 1}` : text) : field;
  };

  const fieldOf = (el: EventTarget | null): string | undefined => {
    if (!(el instanceof HTMLInputElement)) return undefined;
    return el.name === 'categories' ? 'categories' : el.id || undefined;
  };

  form.addEventListener('input', (e) => {
    const problems = render();
    const field = fieldOf(e.target);
    // A checkbox commits on change, so the category group counts as finished at once; a text
    // field only clears or updates a problem it already shows while the person types.
    if (field === 'categories') touched.add(field);
    if (field && (shown.has(field) || field === 'categories')) paint(problems);
    // A problem that is fixed is no longer announced.
    if (field && !shown.has(field) && announcer.textContent?.startsWith(`${labelOf(field)}:`)) announcer.textContent = '';
  });

  form.addEventListener('focusout', (e) => {
    const field = fieldOf(e.target);
    if (!field || field === 'categories') return;
    // Leaving an empty field that was never filled in is not a mistake yet.
    if ((e.target as HTMLInputElement).value === '' && !touched.has(field)) return;
    touched.add(field);
    const had = shown.has(field);
    paint(render());
    const msg = shown.get(field);
    if (msg && !had) {
      announcer.textContent = '';
      // After the next field has been announced.
      setTimeout(() => (announcer.textContent = `${labelOf(field)}: ${msg}`), 400);
    }
  });

  function renumber(kind: RowKind): void {
    rows(kind).forEach((li, i) => {
      for (const el of li.querySelectorAll<HTMLElement>('[data-id]')) {
        const old = el.id;
        el.id = `${el.dataset.id!.replace(/^(command|why)-([a-z]+)(-error)?$/, `$1-$2-${i}$3`)}`;
        if (old && touched.delete(old)) touched.add(el.id);
      }
      for (const l of li.querySelectorAll<HTMLLabelElement>('label[data-for]')) l.htmlFor = `${l.dataset.for}-${i}`;
      const label = li.querySelector('[data-remove-label]');
      if (label) label.textContent = `Remove ${kind === 'command' ? 'command' : 'reason'} ${i + 1}`;
    });
    const add = form.querySelector<HTMLElement>(`[data-add-row="${kind}"]`);
    if (add) add.hidden = rows(kind).length >= MAX_ROWS[kind];
  }

  function addRow(kind: RowKind): void {
    const tpl = form.querySelector<HTMLTemplateElement>(`#row-${kind}`);
    const list = form.querySelector(`[data-rows="${kind}"]`);
    if (!tpl || !list) return;
    list.append(tpl.content.cloneNode(true));
    renumber(kind);
    rows(kind).at(-1)?.querySelector<HTMLInputElement>('input')?.focus();
    render();
  }

  form.addEventListener('click', (e) => {
    const t = e.target as HTMLElement;
    const add = t.closest<HTMLElement>('[data-add-row]');
    if (add) return addRow(add.dataset.addRow as RowKind);
    const remove = t.closest<HTMLElement>('[data-remove-row]');
    if (remove) {
      const li = remove.closest('li')!;
      const kind = li.parentElement?.dataset.rows as RowKind;
      const next = li.nextElementSibling ?? li.previousElementSibling;
      for (const el of li.querySelectorAll<HTMLElement>('[id]')) touched.delete(el.id);
      li.remove();
      renumber(kind);
      paint(render());
      (next?.querySelector<HTMLElement>('input') ?? form.querySelector<HTMLElement>(`[data-add-row="${kind}"]`))?.focus();
    }
  });

  form.addEventListener('submit', (e) => {
    e.preventDefault();
    const problems = render();
    for (const p of problems) touched.add(p.field);
    paint(problems);
    const list = summary.querySelector('[data-problem-list]')!;
    list.replaceChildren();
    if (problems.length > 0) {
      summary.querySelector('[data-problem-count]')!.textContent =
        problems.length === 1 ? 'Fix 1 problem to download the file' : `Fix ${problems.length} problems to download the file`;
      for (const p of problems) {
        const li = document.createElement('li');
        const a = document.createElement('a');
        a.href = `#${p.field}`;
        a.textContent = `${labelOf(p.field)}: ${p.message}`;
        a.addEventListener('click', (ev) => {
          ev.preventDefault();
          control(p.field)?.focus();
        });
        li.append(a);
        list.append(li);
      }
      summary.hidden = false;
      summary.focus();
      return;
    }
    summary.hidden = true;
    const input = read();
    const url = URL.createObjectURL(new Blob([toToml(input)], { type: 'application/toml' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = 'listing.toml';
    a.hidden = true;
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 10_000);
    announcer.textContent = 'listing.toml downloaded.';
  });

  for (const el of form.querySelectorAll<HTMLElement>('input')) el.setAttribute('aria-invalid', 'false');
  render();
}
