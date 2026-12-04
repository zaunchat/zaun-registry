// The catalog form: read catalog.json and its .sig (from files, or fetched from an https
// address), read the pinned key (pasted, or from a .key.pub file), and report what
// verifyCatalog found. The registry's own name and profile are claims; whether this site
// shows the registry is decided by its key id alone.
import { badge, bytes, el, errorList, facts, part, token, utc, verdict, type ErrorReport } from './verify-dom';

/** verifyCatalog's JSON. */
export interface CatalogReport {
  ok: boolean;
  installable: boolean;
  registry_id: string | null;
  name: string | null;
  profile: string | null;
  serial: number | null;
  issued_at: number | null;
  expires: number | null;
  expired: boolean;
  bots: number;
  sha3: string | null;
  errors: ErrorReport[];
}

export interface CatalogInput {
  bytes: ArrayBuffer;
  sig: string;
  key: string;
  from: string;
}

/** The catalog limit the registry enforces (16 MiB); the signature is far smaller. */
const CATALOG_MAX = 16 * 1024 * 1024;
const SIG_MAX = 64 * 1024;

/** A problem with the form, tied to the field to fix. */
export class FieldError extends Error {
  constructor(readonly field: string, message: string) {
    super(message);
  }
}

/** The key value from pasted text: a bare base64url key, or a .key.pub / registry.toml. */
export function keyFrom(text: string): string {
  const line = text.match(/^\s*key\s*=\s*"([A-Za-z0-9_-]+)"\s*$/m);
  return (line?.[1] ?? text).replace(/\s+/g, '');
}

/** How long a typed catalog address may take to answer, in all. */
const FETCH_TIMEOUT_MS = 20_000;

async function fetchCapped(url: string, max: number): Promise<ArrayBuffer> {
  const res = await fetch(url, {
    credentials: 'omit',
    referrerPolicy: 'no-referrer',
    cache: 'no-store',
    redirect: 'follow',
    signal: AbortSignal.timeout(FETCH_TIMEOUT_MS),
  });
  if (!res.ok) throw new Error(`${url} answered ${res.status}`);
  const len = Number(res.headers.get('content-length') ?? '0');
  if (len > max) throw new Error(`${url} is ${bytes(len)}; the limit is ${bytes(max)}`);
  // Read as a stream and stop at the cap: a chunked answer has no length to check first.
  const reader = res.body?.getReader();
  if (!reader) return new ArrayBuffer(0);
  const parts: Uint8Array[] = [];
  let total = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    total += value.byteLength;
    if (total > max) {
      await reader.cancel();
      throw new Error(`${url} is larger than the limit of ${bytes(max)}`);
    }
    parts.push(value);
  }
  const out = new Uint8Array(total);
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.byteLength;
  }
  return out.buffer;
}

/** Reads the form into what verifyCatalog needs, or throws a FieldError. */
export async function readCatalogForm(form: HTMLFormElement): Promise<CatalogInput> {
  const get = <T extends HTMLElement>(name: string) => form.elements.namedItem(name) as T;
  const key = keyFrom(get<HTMLTextAreaElement>('key').value);
  if (!key) throw new FieldError('key', 'Add the registry’s public key, or choose its .key.pub file.');
  const catalogFile = get<HTMLInputElement>('catalog').files?.[0];
  const sigFile = get<HTMLInputElement>('sig').files?.[0];
  if (catalogFile) {
    if (!sigFile) throw new FieldError('sig', 'Choose the catalog.json.sig file that came with the catalog.');
    if (catalogFile.size > CATALOG_MAX) throw new FieldError('catalog', `The catalog is ${bytes(catalogFile.size)}; catalogs are at most ${bytes(CATALOG_MAX)}.`);
    if (sigFile.size > SIG_MAX) throw new FieldError('sig', 'That file is too large to be a catalog signature.');
    return { bytes: await catalogFile.arrayBuffer(), sig: await sigFile.text(), key, from: catalogFile.name };
  }
  const raw = get<HTMLInputElement>('url').value.trim();
  if (!raw) throw new FieldError('url', 'Add the catalog’s https address, or choose the catalog and signature files.');
  let url: URL;
  try {
    url = new URL(raw);
  } catch {
    throw new FieldError('url', 'That is not a full address. It should start with https://.');
  }
  if (url.protocol !== 'https:') throw new FieldError('url', 'Only https addresses can be fetched. Download the files over https, or choose them from your device.');
  try {
    const [cat, sig] = await Promise.all([fetchCapped(url.href, CATALOG_MAX), fetchCapped(`${url.href}.sig`, SIG_MAX)]);
    return { bytes: cat, sig: new TextDecoder().decode(sig), key, from: url.href };
  } catch (e) {
    const why =
      e instanceof TypeError
        ? 'the server did not allow this site to read it, or it could not be reached'
        : (e as Error).name === 'TimeoutError'
          ? `it did not answer within ${FETCH_TIMEOUT_MS / 1000} seconds`
          : (e as Error).message;
    throw new FieldError('url', `Could not fetch the catalog: ${why}. Download catalog.json and catalog.json.sig and choose them as files instead.`);
  }
}

/** The report's sections. */
export function catalogReport(r: CatalogReport, from: string, shown: { id: string; name: string }[]): Node[] {
  const title = 'vf-cat-report-title';
  const out: Node[] = [];
  if (r.ok && r.installable) {
    out.push(verdict(title, 'ok', 'The catalog checks out',
      `It was signed by the key you pinned and is current until ${r.expires ? utc(r.expires) : 'its expiry'}.`));
  } else if (r.ok) {
    out.push(verdict(title, 'fail', 'Signed by the key you pinned, but expired',
      'Hosts still apply its advisories and withdrawals, but never install or update from an expired catalog.'));
  } else {
    out.push(verdict(title, 'fail', 'The catalog does not check out',
      'Do not use it with this key. See what failed below.'));
  }
  if (r.ok) {
    const match = r.registry_id ? shown.find((s) => s.id === r.registry_id) : undefined;
    out.push(part('What it says',
      facts([
        ['Registry id', r.registry_id ? token(r.registry_id) : null],
        ['Name', r.name ? [r.name, el('span', { class: 'small muted' }, ' (the registry’s own name)')] : null],
        ['Profile', r.profile ? [r.profile, el('span', { class: 'small muted' }, ' (its own claim; marks come only from pinned keys)')] : null],
        ['Serial', r.serial === null ? null : String(r.serial)],
        ['Signed', r.issued_at === null ? null : utc(r.issued_at)],
        ['Expires', r.expires === null ? null : utc(r.expires)],
        ['Bots', String(r.bots)],
        ['SHA3-256', r.sha3 ? token(r.sha3) : null],
        ['Read from', from],
      ]),
      match
        ? el('p', {}, 'This is the key of a registry this site shows: ', badge(match.id) ?? match.name, '.')
        : el('p', {}, 'This site does not show a registry with this key.')));
  }
  if (r.errors.length > 0) out.push(part(r.ok ? 'Notes' : 'What failed', errorList(r.errors)));
  return out;
}
