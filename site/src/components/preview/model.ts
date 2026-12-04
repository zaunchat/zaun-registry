// Turns a verified preview script into what the player draws: one entry per step, with who
// acts, what each step hides when it plays (a replaced message, a closed form), and a short
// sentence the player announces. Nothing here runs the bot; the publisher wrote every word.
import type { PreviewComponent, PreviewMessage, PreviewStep } from '../../lib/types';

// Local, narrowed views of the component objects (the shared type keeps them open).
export interface Btn { type: 2; style: number; label?: string; emoji?: string; custom_id?: string; url?: string; disabled?: boolean }
export interface Opt { label: string; value: string; description?: string; emoji?: string; default?: boolean }
export interface Sel { type: 3 | 5 | 6 | 7 | 8; custom_id: string; options?: Opt[]; placeholder?: string; min_values?: number; max_values?: number; disabled?: boolean }
export interface Input { type: 4; custom_id: string; style: 1 | 2; placeholder?: string; value?: string; min_length?: number; max_length?: number; required?: boolean }
export interface Labelled { type: 18; label: string; description?: string; component: PreviewComponent }
export interface Choice { type: 21 | 22; custom_id: string; options: Opt[] }
export interface Check { type: 23; custom_id: string; default?: boolean }

export const as = <T>(c: PreviewComponent): T => c as unknown as T;

export const children = (c: PreviewComponent): PreviewComponent[] =>
  Array.isArray(c.components) ? (c.components as PreviewComponent[]) : [];

/** Every component in a list, nested ones included (rows, sections, containers, labels). */
export function flatten(list: PreviewComponent[]): PreviewComponent[] {
  return list.flatMap((c) => [
    c,
    ...flatten(children(c)),
    ...(c.accessory ? flatten([c.accessory as PreviewComponent]) : []),
    ...(c.component ? flatten([c.component as PreviewComponent]) : []),
  ]);
}

const ENTITY: Record<number, string> = { 5: 'a member', 6: 'a role', 7: 'a member or role', 8: 'a channel' };

export interface StepView {
  step: PreviewStep;
  /** "you" or "bot": whose turn it is (draws the avatar). */
  actor: 'you' | 'bot';
  /** Index of an earlier step this one hides when it plays. */
  hides?: number;
  /** For replace: true. */
  replaces?: number;
  /** One sentence for the live region. */
  say: string;
  /** For click and select: the label of what was pressed or chosen. */
  picked?: string[];
  /** For submit: the values with their field labels. */
  submitted?: { label: string; value: string }[];
}

/** A sentence ends with one stop. */
const stop = (s: string): string => (/[.!?…”]$/.test(s) ? s : `${s}.`);

/** Plain text of restricted Markdown, for announcements: markers dropped, one line. */
export function plain(md: string, max = 140): string {
  const t = md
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/[*_~`>#|]+/g, '')
    .replace(/\s+/g, ' ')
    .trim();
  return t.length > max ? `${t.slice(0, max - 1)}…` : t;
}

function describe(m: PreviewMessage): string {
  const parts: string[] = [];
  if (m.content) parts.push(plain(m.content));
  for (const e of m.embeds ?? []) {
    const title = typeof e.title === 'string' ? e.title : undefined;
    parts.push(title ? `a card, “${plain(title, 80)}”` : 'a card');
  }
  const texts = flatten(m.components ?? []).filter((c) => c.type === 10);
  for (const t of texts.slice(0, 2)) parts.push(plain(String(t.content ?? '')));
  const buttons = flatten(m.components ?? []).filter((c) => c.type === 2).length;
  if (buttons) parts.push(buttons === 1 ? 'with one button' : `with ${buttons} buttons`);
  if (flatten(m.components ?? []).some((c) => [3, 5, 6, 7, 8].includes(c.type))) parts.push('with a menu');
  return parts.map((p) => p.replace(/[.;:,]$/, '')).join('; ') || 'a message';
}

/** The views of every step of a script, for a bot called `bot`. */
export function stepViews(steps: PreviewStep[], bot: string): StepView[] {
  let lastBot: number | undefined;
  let lastModal: number | undefined;
  return steps.map((step, i): StepView => {
    switch (step.kind) {
      case 'invoke': {
        const opts = (step.options ?? []).map((o) => `${o.name}: ${o.value}`).join(', ');
        return { step, actor: 'you', say: `You run /${step.command}${opts ? ` with ${opts}` : ''}.` };
      }
      case 'user_message':
        return { step, actor: 'you', say: `You write: ${stop(plain(step.content))}` };
      case 'bot_message': {
        const replaces = step.replace ? lastBot : undefined;
        const eph = (step.message.flags ?? 0) & 64 ? ' Only you can see it.' : '';
        const view: StepView = {
          step,
          actor: 'bot',
          replaces,
          hides: replaces,
          say: `${bot} ${replaces !== undefined ? 'updates its message' : 'replies'}: ${stop(describe(step.message))}${eph}`,
        };
        lastBot = i;
        return view;
      }
      case 'click': {
        const prev = lastBot !== undefined ? (steps[lastBot] as Extract<PreviewStep, { kind: 'bot_message' }>) : undefined;
        const btn = flatten(prev?.message.components ?? [])
          .filter((c) => c.type === 2)
          .map((c) => as<Btn>(c))
          .find((b) => b.custom_id === step.custom_id);
        const label = btn ? [btn.emoji, btn.label].filter(Boolean).join(' ') : step.custom_id;
        return { step, actor: 'you', picked: [label], say: `You click “${label}”.` };
      }
      case 'select': {
        const prev = lastBot !== undefined ? (steps[lastBot] as Extract<PreviewStep, { kind: 'bot_message' }>) : undefined;
        const sel = flatten(prev?.message.components ?? [])
          .map((c) => as<Sel>(c))
          .find((c) => c.custom_id === step.custom_id && [3, 5, 6, 7, 8].includes(c.type));
        const labels = step.values.map((v) => sel?.options?.find((o) => o.value === v)?.label ?? (sel && sel.type !== 3 ? ENTITY[sel.type] : v));
        return { step, actor: 'you', picked: labels, say: `You choose ${labels.join(', ')}.` };
      }
      case 'modal':
        lastModal = i;
        return { step, actor: 'bot', say: `${bot} opens a form, “${step.modal.title}”, with ${step.modal.components.length === 1 ? 'one field' : `${step.modal.components.length} fields`}.` };
      case 'submit': {
        const modal = lastModal !== undefined ? (steps[lastModal] as Extract<PreviewStep, { kind: 'modal' }>) : undefined;
        const fields = (modal?.modal.components ?? []).filter((c) => c.type === 18).map((c) => as<Labelled>(c));
        const submitted = (step.values ?? []).map((v) => {
          const f = fields.find((x) => (x.component as { custom_id?: string }).custom_id === v.custom_id);
          // A choice is shown by its label, as the person saw it.
          const opts = (f?.component as { options?: Opt[] } | undefined)?.options;
          const value = opts ? v.value.split(',').map((x) => opts.find((o) => o.value === x)?.label ?? x).join(', ') : v.value;
          return { label: f?.label ?? v.custom_id, value };
        });
        return {
          step,
          actor: 'you',
          hides: lastModal,
          submitted,
          say: stop(`You send the form${submitted.length ? `: ${submitted.map((s) => `${s.label}: ${plain(s.value, 60)}`).join('; ')}` : ''}`),
        };
      }
    }
  });
}

/** Which of the six tints an embed or container colour is closest to (by OKLab hue), or
 * undefined for greys and missing colours. The site never paints a publisher's raw colour. */
export function accentOf(rgb: unknown): number | undefined {
  if (typeof rgb !== 'number' || !Number.isFinite(rgb)) return undefined;
  const lin = (x: number) => {
    const c = x / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  const r = lin((rgb >> 16) & 255);
  const g = lin((rgb >> 8) & 255);
  const b = lin(rgb & 255);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const A = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const B = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  if (Math.hypot(A, B) < 0.04) return undefined;
  const hue = ((Math.atan2(B, A) * 180) / Math.PI + 360) % 360;
  const tints = [25, 75, 140, 200, 255, 320];
  const dist = (t: number) => Math.min(Math.abs(hue - t), 360 - Math.abs(hue - t));
  return tints.reduce((best, t, i) => (dist(t) < dist(tints[best]) ? i : best), 0);
}
