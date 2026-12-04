// The /verify/ island. It wires the two forms to a worker that runs the registry's checks
// (crates/zaun-registry-wasm), and shows each result in plain words. The worker and the
// WebAssembly module load on first use only, from this site. Nothing is uploaded: files are
// read in the browser, and the only requests are the module, one small listing index shard,
// and a catalog address the person types in.
import { catalogReport, FieldError, keyFrom, readCatalogForm, type CatalogReport } from './verify-catalog';
import { bytes, el, show, verdict } from './verify-dom';
import { packageReport, type Context, type Inspection } from './verify-package';

interface Reply {
  id: number;
  json?: string;
  error?: string;
}

let worker: Worker | undefined;
let seq = 0;
const pending = new Map<number, (r: Reply) => void>();

function call(root: HTMLElement, msg: Record<string, unknown>, transfer: Transferable[]): Promise<Reply> {
  if (!worker) {
    worker = new Worker(new URL('./verify-worker.ts', import.meta.url), { type: 'module' });
    worker.addEventListener('message', (e: MessageEvent<Reply>) => {
      pending.get(e.data.id)?.(e.data);
      pending.delete(e.data.id);
    });
    worker.addEventListener('error', () => {
      for (const [id, done] of pending) done({ id, error: 'the checker could not start' });
      pending.clear();
      worker = undefined;
    });
  }
  const id = ++seq;
  const glue = new URL(root.dataset.wasmJs ?? '', location.href).href;
  const wasm = new URL(root.dataset.wasm ?? '', location.href).href;
  return new Promise((resolve) => {
    pending.set(id, resolve);
    worker?.postMessage({ id, glue, wasm, ...msg }, transfer);
  });
}

function busy(root: HTMLElement, which: string, on: boolean): void {
  const p = root.querySelector<HTMLElement>(`[data-vf-progress="${which}"]`);
  if (p) p.hidden = !on;
  root.querySelector(`[data-vf-report="${which}"]`)?.setAttribute('aria-busy', String(on));
}

function failed(report: HTMLElement, title: string, why: string): void {
  show(report, verdict(`${report.dataset.vfReport}-failed`, 'fail', title, why));
}

async function checkPackage(root: HTMLElement, ctx: Context, file: File): Promise<void> {
  const report = root.querySelector<HTMLElement>('[data-vf-report="package"]');
  if (!report) return;
  const max = Number(root.dataset.packageMax);
  if (file.size > max) {
    failed(report, 'This file is too large to be a bot package', `It is ${bytes(file.size)}; packages are at most ${bytes(max)}.`);
    return;
  }
  busy(root, 'package', true);
  try {
    const buf = await file.arrayBuffer();
    const reply = await call(root, { op: 'inspect', bytes: buf }, [buf]);
    if (reply.json === undefined) {
      failed(report, 'The checker did not load', `Reload the page and try again (${reply.error ?? 'unknown error'}).`);
      return;
    }
    show(report, ...packageReport(JSON.parse(reply.json) as Inspection, file.name, ctx));
  } catch (e) {
    failed(report, 'The file could not be read', `Your browser refused to read it (${(e as Error).message}).`);
  } finally {
    busy(root, 'package', false);
  }
}

// Start loading the module as soon as someone reaches for a file: the download (about half a
// megabyte compressed) then overlaps the time spent in the file picker.
let warmed = false;
function warm(root: HTMLElement): void {
  if (warmed) return;
  warmed = true;
  void call(root, { op: 'warm' }, []);
}

function wirePackage(root: HTMLElement, ctx: Context): void {
  const input = root.querySelector<HTMLInputElement>('#vf-pkg-file');
  const drop = root.querySelector<HTMLElement>('[data-vf-drop]');
  if (!input || !drop || input.disabled) return;
  for (const type of ['pointerdown', 'focusin', 'dragenter']) drop.addEventListener(type, () => warm(root), { once: true });
  root.querySelector('[data-vf-form="package"]')?.addEventListener('submit', (e) => e.preventDefault());
  input.addEventListener('change', () => {
    const f = input.files?.[0];
    if (f) void checkPackage(root, ctx, f);
  });
  const over = (on: boolean) => (on ? drop.setAttribute('data-over', '') : drop.removeAttribute('data-over'));
  drop.addEventListener('dragover', (e) => {
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
    over(true);
  });
  drop.addEventListener('dragleave', (e) => {
    if (!drop.contains(e.relatedTarget as Node | null)) over(false);
  });
  drop.addEventListener('drop', (e) => {
    e.preventDefault();
    over(false);
    const f = e.dataTransfer?.files[0];
    if (f) void checkPackage(root, ctx, f);
  });
}

function wireCatalog(root: HTMLElement, ctx: Context): void {
  const form = root.querySelector<HTMLFormElement>('[data-vf-form="catalog"]');
  const report = root.querySelector<HTMLElement>('[data-vf-report="catalog"]');
  const error = form?.querySelector<HTMLElement>('[data-vf-form-error]');
  if (!form || !report || !error) return;
  const key = form.elements.namedItem('key') as HTMLTextAreaElement;
  const clear = () => {
    error.hidden = true;
    for (const f of form.querySelectorAll('[aria-invalid]')) {
      f.removeAttribute('aria-invalid');
      f.setAttribute('aria-describedby', (f.getAttribute('aria-describedby') ?? '').replace(error.id, '').trim());
    }
  };
  form.addEventListener('input', clear);
  form.addEventListener('focusin', () => warm(root), { once: true });
  (form.elements.namedItem('keyfile') as HTMLInputElement).addEventListener('change', async (e) => {
    const f = (e.target as HTMLInputElement).files?.[0];
    if (f && f.size < 64 * 1024) key.value = keyFrom(await f.text());
  });
  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    clear();
    busy(root, 'catalog', true);
    try {
      const input = await readCatalogForm(form);
      const reply = await call(root, { op: 'catalog', bytes: input.bytes, sig: input.sig, key: input.key }, [input.bytes]);
      if (reply.json === undefined) failed(report, 'The checker did not load', `Reload the page and try again (${reply.error ?? 'unknown error'}).`);
      else show(report, ...catalogReport(JSON.parse(reply.json) as CatalogReport, input.from, ctx.registries));
    } catch (err) {
      const field = err instanceof FieldError ? (form.elements.namedItem(err.field) as HTMLElement | null) : null;
      error.replaceChildren(el('span', {}, (err as Error).message));
      error.hidden = false;
      if (field) {
        field.setAttribute('aria-invalid', 'true');
        field.setAttribute('aria-describedby', `${field.getAttribute('aria-describedby') ?? ''} ${error.id}`.trim());
        field.focus();
      }
    } finally {
      busy(root, 'catalog', false);
    }
  });
}

/** Starts the page's behaviour. Does nothing when the checker is not part of the build. */
export function start(): void {
  const root = document.querySelector<HTMLElement>('[data-verify]');
  if (!root?.dataset.wasm) return;
  let registries: Context['registries'] = [];
  try {
    registries = JSON.parse(root.dataset.registries ?? '[]') as Context['registries'];
  } catch {
    registries = [];
  }
  const ctx: Context = { sha3Base: root.dataset.sha3Base ?? '', botsBase: root.dataset.botsBase ?? '', registries };
  wirePackage(root, ctx);
  wireCatalog(root, ctx);
}
