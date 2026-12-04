// The report for a .zbot file: what inspectPackage found, then whether this exact file is
// listed in a registry this site shows. Identity is stated as fact only when the signature
// verifies; otherwise every value is marked as the file's own claim.
import {
  badge,
  bytes,
  claimed,
  disclosure,
  el,
  errorList,
  facts,
  part,
  token,
  utc,
  verdict,
  type ErrorReport,
} from './verify-dom';

/** What a package says about itself (inspectPackage's identity fields). */
export interface Identity {
  app_id: string | null;
  version: string | null;
  world: string | null;
  publisher_id: string | null;
  created_at: number | null;
  manifest: { name?: unknown } & Record<string, unknown> | null;
}

/** inspectPackage's JSON. */
export interface Inspection extends Identity {
  claimed: Identity | null;
  signed_ok: boolean;
  valid: boolean;
  sha3: string | null;
  header_hash: string | null;
  manifest_sha3: string | null;
  component_size: number | null;
  size: number;
  errors: ErrorReport[];
}

/** One listed release (see src/pages/verify/sha3/[shard].json.ts). */
export interface Sha3Entry {
  sha3: string;
  appId: string;
  name: string;
  version: string;
  channel: string;
  registryId: string;
  yanked?: string;
  revoked?: true;
  advisories?: string[];
}

export interface Context {
  sha3Base: string;
  botsBase: string;
  registries: { id: string; name: string }[];
}

const TITLE = 'vf-pkg-report-title';

function identityFacts(id: Identity, isClaim: boolean): HTMLDListElement {
  const tag = (v: Node | string | null) => (v && isClaim ? [v, claimed()] : v);
  const name = typeof id.manifest?.name === 'string' ? id.manifest.name : null;
  return facts([
    ['Name', tag(name)],
    ['App id', tag(id.app_id ? token(id.app_id) : null)],
    ['Version', tag(id.version)],
    ['World', tag(id.world ? token(id.world) : null)],
    ['Signing key id', tag(id.publisher_id ? token(id.publisher_id) : isClaim ? 'none (unsigned)' : null)],
    ['Packed', tag(id.created_at ? utc(Math.floor(id.created_at / 1000)) : null)],
  ]);
}

function headline(r: Inspection): HTMLElement {
  if (r.signed_ok && r.valid) {
    return verdict(TITLE, 'ok', 'Signed, and passes the registry’s package checks',
      'The file has not changed since the key below signed it. That says nothing about who holds the key: a registry listing is what ties a key to a publisher.');
  }
  if (r.signed_ok) {
    return verdict(TITLE, 'fail', 'Signed, but it fails the registry’s package checks',
      'The signature checks out, but a registry would refuse this file. See what failed below.');
  }
  if (!r.claimed) {
    return verdict(TITLE, 'fail', 'This is not a bot package that can be read',
      'Nothing in it can be checked. See what failed below.');
  }
  if (!r.claimed.publisher_id) {
    return verdict(TITLE, 'fail', 'This file is not signed',
      'Anyone could have made it. What it says about itself is shown below as a claim only.');
  }
  return verdict(TITLE, 'fail', 'The signature does not check out',
    'The file changed after it was signed, or the signature was made with another key. What it says about itself is shown below as a claim only.');
}

/** The report's sections; the listing section fills in when its lookup returns. */
export function packageReport(r: Inspection, fileName: string, ctx: Context): Node[] {
  const out: Node[] = [headline(r)];
  if (r.signed_ok) out.push(part('What the file says', identityFacts(r, false)));
  else if (r.claimed) {
    out.push(part('What the file claims',
      el('p', { class: 'small muted' }, 'These values come from the file itself and are not verified. Do not rely on them.'),
      identityFacts(r.claimed, true)));
  }
  if (r.errors.length > 0) out.push(part('What failed', errorList(r.errors)));
  if (r.sha3) out.push(listing(r.sha3, ctx));
  const manifest = r.signed_ok ? r.manifest : r.claimed?.manifest;
  out.push(disclosure('Technical details',
    facts([
      ['File', fileName],
      ['Size', `${bytes(r.size)} (${r.size} bytes)`],
      ['SHA3-256', r.sha3 ? token(r.sha3) : null],
      ['Header hash', r.header_hash ? token(r.header_hash) : null],
      ['Manifest SHA3-256', r.manifest_sha3 ? token(r.manifest_sha3) : null],
      ['Component', r.component_size === null ? null : bytes(r.component_size)],
    ]),
    manifest ? el('p', { class: 'small muted' }, r.signed_ok ? 'Manifest, as signed:' : 'Manifest, as the file claims it (not verified):') : null,
    manifest ? el('pre', { class: 'vf-pre' }, el('code', {}, JSON.stringify(manifest, null, 2))) : null,
  ));
  return out;
}

function listing(sha3: string, ctx: Context): HTMLElement {
  const body = el('div', { class: 'vf-listed', 'aria-busy': 'true' }, el('p', { class: 'muted' }, 'Looking for this exact file in the registries this site shows…'));
  const section = part('Is it listed?', body);
  if (ctx.registries.length === 0) {
    body.replaceChildren(el('p', {}, 'This site shows no registries yet, so it cannot say whether this file is listed anywhere.'));
    body.removeAttribute('aria-busy');
    return section;
  }
  void lookup(sha3, ctx).then((found) => {
    body.removeAttribute('aria-busy');
    if (found === null) {
      body.replaceChildren(el('p', {}, 'The listing could not be checked: the site’s index did not load. Try again, or compare the SHA3-256 below with the one on the bot’s page.'));
    } else if (found.length === 0) {
      body.replaceChildren(el('p', {}, 'This exact file is not listed in any registry this site shows. That alone does not make it harmful; it means no registry here vouches for it. Your host will only install it if a registry it trusts lists it, or if you install the file directly.'));
    } else {
      body.replaceChildren(...found.map((e) => entry(e, ctx)));
    }
  });
  return section;
}

function entry(e: Sha3Entry, ctx: Context): HTMLElement {
  const page = `${ctx.botsBase}${encodeURIComponent(e.appId)}/`;
  const link = el('a', { href: page }, `${e.name} ${e.version}`);
  const advisories = (e.advisories ?? []).flatMap((id, i) => [
    i > 0 ? ', ' : '',
    el('a', { href: `${page}#advisory-${encodeURIComponent(id)}` }, id),
  ]);
  const notes: (HTMLElement | null)[] = [
    e.yanked ? el('p', {}, `The registry withdrew this release: ${e.yanked}`) : null,
    e.revoked ? el('p', {}, 'The key that signed this release has since been revoked.') : null,
    advisories.length ? el('p', {}, advisories.length > 2 ? 'Named in advisories ' : 'Named in advisory ', ...advisories, '.') : null,
  ];
  const where = badge(e.registryId);
  return el('div', { class: 'stack' },
    el('p', {}, 'Listed as ', link, e.channel === 'prerelease' ? ' (pre-release)' : '', ' in ', where ?? e.registryId, '.'),
    ...notes);
}

async function lookup(sha3: string, ctx: Context): Promise<Sha3Entry[] | null> {
  try {
    const res = await fetch(`${ctx.sha3Base}${sha3.slice(0, 2)}.json`, { credentials: 'omit' });
    if (!res.ok) return null;
    const list = (await res.json()) as Sha3Entry[];
    return list.filter((e) => e.sha3 === sha3.toLowerCase());
  } catch {
    return null;
  }
}
