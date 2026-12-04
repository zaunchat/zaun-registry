// Builds search-index.json from the verified bot rows (build time only).
import type { BotRow } from '../types';
import {
  CAPABILITY_ORDER,
  CATEGORY_ORDER,
  FIELD,
  FLAG,
  INDEX_VERSION,
  dayOf,
  encodeVarints,
  type DocRow,
  type IndexFile,
} from './model.ts';
import { tokenize } from './text.ts';

/** What the index needs of a bot: its row, plus what its preview scripts show. */
export interface BuildInput {
  row: BotRow;
  /** A preview shows message buttons. */
  buttons?: boolean;
  /** A preview opens a form (modal). */
  form?: boolean;
}

/** Interns strings into a table and returns their index. */
class Table {
  readonly items: string[] = [];
  private readonly at = new Map<string, number>();
  id(s: string): number {
    let i = this.at.get(s);
    if (i === undefined) {
      i = this.items.length;
      this.items.push(s);
      this.at.set(s, i);
    }
    return i;
  }
}

const mask = <T>(order: readonly T[], values: readonly T[]): number =>
  values.reduce((m, v) => {
    const b = order.indexOf(v);
    return b < 0 ? m : m | (1 << b);
  }, 0);

/** Build the index. Rows keep the order given (bots.json is ordered by app id). `media` is the
 * URL prefix icons were resolved against ("/zaun-registry/media/"); an icon elsewhere is left out. */
export function buildIndex(inputs: readonly BuildInput[], generatedAt = 0, media = '/media/'): IndexFile {
  const reg = new Map<string, number>();
  const regs: IndexFile['reg'] = [];
  const pubKey = new Map<string, number>();
  const pubs: IndexFile['pub'] = [];
  const lic = new Table();
  const world = new Table();
  const perm = new Table();
  const host = new Table();
  const docs: DocRow[] = [];
  // term → (row → field bits)
  const inverted = new Map<string, Map<number, number>>();

  const add = (text: string, field: number, row: number): void => {
    for (const t of tokenize(text)) {
      let rows = inverted.get(t);
      if (!rows) inverted.set(t, (rows = new Map()));
      rows.set(row, (rows.get(row) ?? 0) | field);
    }
  };

  inputs.forEach(({ row: b, buttons = false, form = false }, i) => {
    let r = reg.get(b.registry.id);
    if (r === undefined) {
      r = regs.length;
      regs.push([b.registry.name, b.registry.id, b.registry.origin]);
      reg.set(b.registry.id, r);
    }
    let p = pubKey.get(b.publisher.slug);
    if (p === undefined) {
      p = pubs.length;
      pubs.push([b.publisher.name, b.publisher.slug, b.publisher.handle]);
      pubKey.set(b.publisher.slug, p);
    }
    let flags = 0;
    if (b.reach.readsAll) flags |= FLAG.readsAll;
    if (b.trust.namespace) flags |= FLAG.namespace;
    if (b.trust.provenance) flags |= FLAG.provenance;
    if (buttons) flags |= FLAG.buttons;
    if (form) flags |= FLAG.form;
    if (b.channel === 'prerelease') flags |= FLAG.prerelease;
    if (b.advisories.length > 0) flags |= FLAG.advisory;
    if (b.localNetwork.length > 0) flags |= FLAG.localNetwork;
    docs.push([
      b.appId,
      b.name,
      b.summary,
      p,
      r,
      b.version,
      dayOf(b.updated),
      iconPath(b, media),
      b.commands,
      b.reach.network.map((h) => host.id(h)),
      flags,
      mask(CATEGORY_ORDER, b.categories),
      mask(CAPABILITY_ORDER, b.capabilities),
      b.permissions.map((x) => perm.id(x)),
      lic.id(b.license),
      world.id(b.world),
      b.size,
      b.memoryBytes ?? 0,
    ]);
    add(b.name, FIELD.name, i);
    for (const c of b.commands) add(c, FIELD.command, i);
    for (const t of b.tags) add(t, FIELD.tag, i);
    for (const c of b.categories) add(c, FIELD.category, i);
    add(`${b.publisher.name} ${b.publisher.handle}`, FIELD.publisher, i);
    add(b.appId, FIELD.appId, i);
    for (const h of b.reach.network) add(h, FIELD.host, i);
    add(b.summary, FIELD.summary, i);
  });

  const terms = [...inverted.keys()].sort();
  const freq = new Map<number, number>();
  for (const rows of inverted.values()) for (const bits of rows.values()) freq.set(bits, (freq.get(bits) ?? 0) + 1);
  const fields = [...freq].sort((a, b) => b[1] - a[1] || a[0] - b[0]).map(([bits]) => bits);
  const rank = new Map(fields.map((bits, i) => [bits, i]));
  const post = terms.map((t) => {
    const rows = [...(inverted.get(t) ?? new Map<number, number>())].sort((a, b) => a[0] - b[0]);
    const flat: number[] = [];
    let last = 0;
    for (const [row, bits] of rows) {
      flat.push(row - last, rank.get(bits) ?? 0);
      last = row;
    }
    return encodeVarints(flat);
  });

  return {
    v: INDEX_VERSION,
    at: generatedAt,
    reg: regs,
    pub: pubs,
    lic: lic.items,
    world: world.items,
    perm: perm.items,
    host: host.items,
    docs,
    terms,
    media,
    fields,
    post,
  };
}

function iconPath(b: BotRow, media: string): string {
  const prefix = `${media}${b.registry.id}/${b.appId}/`;
  return b.icon?.startsWith(prefix) ? b.icon.slice(prefix.length) : '';
}

/** Whether a preview script shows message buttons or opens a form. Reads the verified preview
 * JSON loosely: anything unexpected simply counts as "no". */
export function previewFeatures(previews: readonly { preview: unknown }[]): { buttons: boolean; form: boolean } {
  let buttons = false;
  let form = false;
  const walk = (c: unknown): void => {
    if (!c || typeof c !== 'object') return;
    const o = c as { type?: unknown; components?: unknown; component?: unknown };
    if (o.type === 2) buttons = true;
    if (Array.isArray(o.components)) o.components.forEach(walk);
    if (o.component) walk(o.component);
  };
  for (const { preview } of previews) {
    const steps = (preview as { steps?: unknown })?.steps;
    if (!Array.isArray(steps)) continue;
    for (const s of steps as { kind?: unknown; message?: { components?: unknown }; modal?: unknown }[]) {
      if (s?.kind === 'modal') form = true;
      if (s?.kind === 'bot_message' && Array.isArray(s.message?.components)) s.message.components.forEach(walk);
    }
  }
  return { buttons, form };
}
