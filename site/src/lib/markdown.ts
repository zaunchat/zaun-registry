// Markdown from publishers, rendered at build time and never trusted. Two profiles, as the
// registry specification defines them:
//
// - README: CommonMark with raw HTML removed, then an allowlist sanitizer. Pictures load only
//   from the bot's own verified files, rewritten to the site's own paths; any other picture is
//   dropped (its alt text stays). Links are https only, carry rel="noopener nofollow ugc" and
//   show their host. Headings move down so the README never adds a second page title.
// - Restricted (changelogs, advisory details, descriptions, preview text): the same, but no
//   pictures at all (an image is shown as its text) and headings become bold lines. Inside a
//   preview, links are never clickable: they are shown as text plus their host.
//
// Raw HTML never survives: remark-rehype drops it, and rehype-sanitize runs before our own
// pass, which only removes or rewrites what is left. The output is a string for `set:html`.
import type { Element, ElementContent, Root as HastRoot, Text } from 'hast';
import type { Root as MdastRoot, PhrasingContent } from 'mdast';
import rehypeSanitize, { defaultSchema } from 'rehype-sanitize';
import rehypeStringify from 'rehype-stringify';
import remarkParse from 'remark-parse';
import remarkRehype from 'remark-rehype';
import { unified } from 'unified';

/** A picture the README may show: the URL the site serves it at, and its size if known. */
export interface Picture {
  src: string;
  width?: number;
  height?: number;
}

export interface ReadmeOptions {
  /** The site URL of a file of the bot's own listing (a path like "screenshots/a.png"), or
   * undefined when it is not one of its verified pictures. */
  picture: (path: string) => Picture | undefined;
  /** README `#` becomes this level (default 3: the page has h1 and section h2s). */
  topLevel?: number;
  /** Stop after about this many bytes of HTML (default README_HTML_MAX). */
  maxBytes?: number;
  /** The note shown where a long README stops (plain text). */
  more?: string;
}

export interface RestrictedOptions {
  /** Links may be clickable (outside previews). Default false: text plus host. */
  links?: boolean;
  /** A single newline is a line break, as in chat messages. Default false. */
  breaks?: boolean;
}

const LINK_REL = 'noopener nofollow ugc';

/** The host of an https link that follows the registry's link rules, else null: printable
 * ASCII, no backslash, no user, password or port, and a lowercase DNS name with a dot and a
 * letter-first top-level label (so no IP address, in any spelling). The WHATWG parser must see
 * the same host as written, so "https://0x7f000001/" or a percent-encoded host is refused. */
export function httpsHost(url: string): string | null {
  if (url.length > 2048 || !/^https:\/\/[\x21-\x5b\x5d-\x7e]+$/.test(url)) return null;
  const written = url.slice('https://'.length).split(/[/?#]/)[0];
  if (written.includes('@') || written.includes(':') || !isDnsName(written)) return null;
  try {
    const u = new URL(url);
    if (u.protocol !== 'https:' || u.username || u.password || u.port || u.hostname !== written) return null;
    return written;
  } catch {
    return null;
  }
}

const LABEL = /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/;

/** A lowercase DNS name, as the registry's host rule defines it. */
function isDnsName(host: string): boolean {
  const labels = host.split('.');
  return host.length <= 253 && labels.length >= 2 && labels.every((l) => LABEL.test(l)) && /^[a-z]/.test(labels[labels.length - 1]);
}

/** Bidirectional embedding, override and isolate controls. In publisher text they can make a
 * link's host read backwards, so they are removed from every text node. */
const BIDI_CONTROLS = /[\u202a-\u202e\u2066-\u2069]/g;

/** Markdown nested deeper than this (quotes in quotes, lists in lists) is flattened to text.
 * Real READMEs stay far below it; a hostile one would otherwise exhaust the stack. */
export const MARKDOWN_DEPTH_MAX = 32;

/** A README's rendered HTML stops after about this many bytes, with a note. */
export const README_HTML_MAX = 96 * 1024;

/** Only this much of a README's Markdown is rendered (cut at a line end); the parser's time
 * grows faster than the text on hostile input, and the HTML cap would stop it anyway. */
export const README_SOURCE_MAX = 64 * 1024;

const RUN_MAX = 64;

/** Makes hostile Markdown cheap to parse before the parser sees it: runs of one punctuation
 * character longer than RUN_MAX are shortened, and a line's container markers (quotes, list
 * bullets) stop at MARKDOWN_DEPTH_MAX. Ordinary text is unchanged. */
export function tame(md: string, max?: number): { text: string; cut: boolean } {
  let text = md;
  let cut = false;
  if (max !== undefined && text.length > max) {
    const nl = text.lastIndexOf('\n', max);
    text = text.slice(0, nl > max / 2 ? nl : max);
    cut = true;
  }
  text = text.replace(/([*_`~>#[\]()<!|=+-])\1{64,}/g, (_m, c: string) => c.repeat(RUN_MAX));
  text = text.split('\n').map(capMarkers).join('\n');
  return { text, cut };
}

// One container marker (a quote, a bullet, an ordered item) and the blanks after it. Sticky and
// unambiguous: it is applied one marker at a time, so it cannot backtrack.
const MARKER = /[ \t]{0,3}(>|[-*+](?=[ \t])|\d{1,9}[.)](?=[ \t]))[ \t]*/y;

/** A line whose container markers go deeper than MARKDOWN_DEPTH_MAX keeps only that many. */
function capMarkers(line: string): string {
  const markers: string[] = [];
  MARKER.lastIndex = 0;
  let at = 0;
  for (let m = MARKER.exec(line); m; m = MARKER.exec(line)) {
    if (markers.length < MARKDOWN_DEPTH_MAX) markers.push(m[1] as string);
    at = MARKER.lastIndex;
  }
  if (markers.length < MARKDOWN_DEPTH_MAX) return line;
  return `${markers.join(' ')} ${line.slice(at)}`;
}

// ---------- helpers on the hast tree ----------

const text = (value: string): Text => ({ type: 'text', value });

const elem = (tagName: string, className: string, children: ElementContent[]): Element => ({
  type: 'element',
  tagName,
  properties: { className: [className] },
  children,
});
const span = (className: string, children: ElementContent[]): Element => elem('span', className, children);

function textOf(node: ElementContent): string {
  if (node.type === 'text') return node.value;
  if (node.type === 'element') return node.children.map(textOf).join('');
  return '';
}

/** Replace each element child through `fn` (which returns its replacement nodes), depth first. */
function rewrite(parent: { children: ElementContent[] } | HastRoot, fn: (el: Element) => ElementContent[] | null): void {
  const out: ElementContent[] = [];
  for (const child of parent.children as ElementContent[]) {
    if (child.type !== 'element') {
      out.push(child);
      continue;
    }
    rewrite(child, fn);
    out.push(...(fn(child) ?? [child]));
  }
  (parent as { children: ElementContent[] }).children = out;
}

/** A link: clickable with its host after it, or plain text with its host. */
function link(el: Element, clickable: boolean): ElementContent[] {
  const href = typeof el.properties.href === 'string' ? el.properties.href : '';
  const host = httpsHost(href);
  const label = textOf(el).trim();
  const showHost = host !== null && label !== host && label !== href;
  // <bdi>: the host reads left to right whatever text surrounds it.
  const hostNote = showHost ? [text(' '), elem('bdi', 'md-host', [text(`(${host})`)])] : [];
  if (host === null) return el.children;
  if (!clickable) return [span('md-link', el.children), ...hostNote];
  el.properties = { href, rel: LINK_REL.split(' '), className: ['link-external'] };
  return [el, ...hostNote];
}

const HEADING = /^h([1-6])$/;

// ---------- the two profiles ----------

/** Splits text on newlines into hard breaks (chat Markdown). */
function remarkBreaks() {
  return (tree: MdastRoot) => {
    const visit = (node: { children?: unknown[] }) => {
      if (!Array.isArray(node.children)) return;
      const out: unknown[] = [];
      for (const child of node.children as { type: string; value?: string }[]) {
        if (child.type === 'text' && child.value?.includes('\n')) {
          child.value.split('\n').forEach((part, i) => {
            if (i > 0) out.push({ type: 'break' } satisfies PhrasingContent);
            if (part) out.push({ type: 'text', value: part } satisfies PhrasingContent);
          });
        } else {
          visit(child as { children?: unknown[] });
          out.push(child);
        }
      }
      node.children = out;
    };
    visit(tree);
  };
}

// The sanitizer's allowlist: GitHub's, with element ids prefixed. Classes it would keep on code
// (`language-*`) are harmless; nothing else carries attributes we did not set ourselves.
const SCHEMA = { ...defaultSchema, clobberPrefix: 'readme-' };

interface MdNode {
  type: string;
  value?: string;
  children?: MdNode[];
}

// Block nodes: flattened to a paragraph of their text. Anything else becomes a text node.
const BLOCK = new Set(['blockquote', 'list', 'listItem', 'paragraph', 'heading', 'code', 'html', 'thematicBreak', 'table', 'definition']);

/** The text inside `node`, without recursion. */
function plainText(node: MdNode): string {
  const parts: string[] = [];
  const stack: MdNode[] = [node];
  while (stack.length) {
    const n = stack.pop() as MdNode;
    if (typeof n.value === 'string') parts.push(n.value);
    if (n.children) for (let i = n.children.length - 1; i >= 0; i--) stack.push(n.children[i]);
  }
  return parts.join(' ').replace(/\s+/g, ' ').trim();
}

/** Flattens every node deeper than MARKDOWN_DEPTH_MAX into plain text, walking with an explicit
 * stack, so no later step (which recurses) can run out of stack on hostile nesting. */
function remarkFlattenDeep() {
  return (tree: MdastRoot) => {
    const stack: [MdNode, number][] = [[tree as unknown as MdNode, 0]];
    while (stack.length) {
      const [node, depth] = stack.pop() as [MdNode, number];
      if (!node.children) continue;
      if (depth + 1 >= MARKDOWN_DEPTH_MAX) {
        node.children = node.children.map((c) => {
          if (!c.children) return c;
          const value = plainText(c);
          return BLOCK.has(c.type) ? { type: 'paragraph', children: [{ type: 'text', value }] } : { type: 'text', value };
        });
        continue;
      }
      for (const c of node.children) stack.push([c, depth + 1]);
    }
  };
}

/** Removes bidirectional controls from every text node (the tree is shallow by now). */
function stripBidi(node: { children?: ElementContent[] } | HastRoot): void {
  for (const c of (node.children ?? []) as ElementContent[]) {
    if (c.type === 'text') c.value = c.value.replace(BIDI_CONTROLS, '');
    else if (c.type === 'element') stripBidi(c);
  }
}

/** Bytes of `s` as UTF-8 (the budget counts bytes; CJK text is 3 bytes a character). */
const utf8Bytes = (s: string): number => new TextEncoder().encode(s).length;

const escapeHtml = (s: string): string => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

function processor(breaks: boolean, after: (tree: HastRoot) => void) {
  return unified()
    .use(remarkParse)
    .use(remarkFlattenDeep)
    .use(breaks ? remarkBreaks : () => undefined)
    // allowDangerousHtml stays false: raw HTML in the Markdown is dropped here.
    .use(remarkRehype)
    .use(rehypeSanitize, SCHEMA)
    .use(() => (tree: HastRoot) => {
      stripBidi(tree);
      after(tree);
    })
    .use(rehypeStringify);
}

/** Renders `md`. Markdown that still fails to render (a parser limit we did not foresee) is
 * shown as escaped text with a build warning: one publisher's file never stops the build. With
 * `maxBytes`, top-level blocks are kept only while the HTML fits, then `more` is added. */
function render(source: string, breaks: boolean, after: (tree: HastRoot) => void, maxBytes?: number, more?: string): string {
  const { text: md, cut } = tame(source, maxBytes === undefined ? undefined : README_SOURCE_MAX);
  try {
    const p = processor(breaks, after);
    const tree = p.runSync(p.parse(md)) as HastRoot;
    if (maxBytes === undefined) return String(p.stringify(tree));
    const parts: string[] = [];
    let used = 0;
    for (const child of tree.children) {
      const html = String(p.stringify({ type: 'root', children: [child] } as HastRoot));
      const size = utf8Bytes(html);
      if (used + size > maxBytes) {
        // One block too long on its own (a huge paragraph): keep the start of its text.
        if (parts.length === 0 && child.type === 'element') parts.push(`<p>${escapeHtml(textOf(child).slice(0, Math.floor(maxBytes / 6)))}…</p>`);
        if (more) parts.push(more);
        break;
      }
      parts.push(html);
      used += size;
    }
    if (cut && more && parts[parts.length - 1] !== more) parts.push(more);
    return parts.join('');
  } catch (e) {
    console.warn(`markdown: shown as plain text, it could not be rendered (${e instanceof Error ? e.message : String(e)})`);
    const raw = md.replace(BIDI_CONTROLS, '');
    const shown = maxBytes !== undefined && raw.length > maxBytes / 6 ? `${raw.slice(0, Math.floor(maxBytes / 6))}…` : raw;
    return `<pre class="md-raw">${escapeHtml(shown)}</pre>`;
  }
}

/** A bot's README as safe HTML. */
export function renderReadme(md: string, options: ReadmeOptions): string {
  const top = options.topLevel ?? 3;
  const more = `<p class="md-more">${escapeHtml(options.more ?? 'The README continues in the bot’s source.')}</p>`;
  return render(
    md,
    false,
    (tree) =>
    rewrite(tree, (el) => {
      const h = HEADING.exec(el.tagName);
      if (h) {
        el.tagName = `h${Math.min(6, Number(h[1]) + top - 1)}`;
        return null;
      }
      if (el.tagName === 'a') return link(el, true);
      if (el.tagName === 'img') {
        const alt = typeof el.properties.alt === 'string' ? el.properties.alt : '';
        const raw = typeof el.properties.src === 'string' ? el.properties.src : '';
        const pic = options.picture(raw.replace(/^\.\//, ''));
        if (!pic) return alt ? [span('md-dropped', [text(alt)])] : [];
        el.properties = {
          src: pic.src,
          alt,
          loading: 'lazy',
          decoding: 'async',
          ...(pic.width && pic.height ? { width: pic.width, height: pic.height } : {}),
        };
        return null;
      }
      return null;
    }),
    options.maxBytes ?? README_HTML_MAX,
    more,
  );
}

/** Restricted Markdown (changelogs, advisory details, preview text) as safe HTML. */
export function renderRestricted(md: string, options: RestrictedOptions = {}): string {
  return render(md, options.breaks ?? false, (tree) =>
    rewrite(tree, (el) => {
      if (HEADING.test(el.tagName)) {
        return [{ type: 'element', tagName: 'p', properties: {}, children: [{ ...el, tagName: 'strong', properties: {} }] }];
      }
      if (el.tagName === 'a') return link(el, options.links ?? false);
      if (el.tagName === 'img') {
        const alt = typeof el.properties.alt === 'string' ? el.properties.alt : '';
        return alt ? [text(alt)] : [];
      }
      return null;
    }),
  );
}

/** Restricted Markdown for one line (an inline span): the outer paragraph is removed. */
export function renderInline(md: string): string {
  const html = renderRestricted(md);
  const m = /^<p>([\s\S]*)<\/p>$/.exec(html.trim());
  return m ? m[1] : html;
}
