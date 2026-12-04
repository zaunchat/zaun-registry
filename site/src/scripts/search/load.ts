// Fetches search-index.json once per page and builds the engine. Same origin only (the CSP's
// connect-src is 'self'). A warm-up fetch asks for low priority; an open palette or the browse
// page asks at normal priority, and both share the one request.
import { Engine } from '../../lib/search/engine.ts';
import { INDEX_VERSION, type IndexFile } from '../../lib/search/model.ts';

let pending: Promise<Engine> | undefined;

export function loadEngine(url: string, priority: 'low' | 'auto' = 'auto'): Promise<Engine> {
  pending ??= fetch(url, { priority, credentials: 'same-origin' } as RequestInit)
    .then((r) => {
      if (!r.ok) throw new Error(`search index: HTTP ${r.status}`);
      return r.json() as Promise<IndexFile>;
    })
    .then((ix) => {
      if (ix?.v !== INDEX_VERSION || !Array.isArray(ix.docs)) throw new Error('search index: unknown format');
      return new Engine(ix);
    });
  pending.catch(() => {
    // Let a later attempt try again.
    pending = undefined;
  });
  return pending;
}
