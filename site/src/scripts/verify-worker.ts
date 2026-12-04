// The verifier's worker: loads the WebAssembly checker once and runs each check off the main
// thread, so a 65 MiB package never freezes the page. Messages:
//   in:  { id, glue, wasm, op: 'warm' }                      (load the module, check nothing)
//        { id, glue, wasm, op: 'inspect', bytes }            (bytes: ArrayBuffer, transferred)
//        { id, glue, wasm, op: 'catalog', bytes, sig, key }
//   out: { id, json } (the export's JSON string) or { id, error } (the module failed to load)
// The exports never throw; their failures are in the JSON.

interface Exports {
  default: (init: { module_or_path: string }) => Promise<unknown>;
  inspectPackage: (bytes: Uint8Array) => string;
  verifyCatalog: (bytes: Uint8Array, sig: string, key: string) => string;
}

type Job =
  | { id: number; glue: string; wasm: string; op: 'warm' }
  | { id: number; glue: string; wasm: string; op: 'inspect'; bytes: ArrayBuffer }
  | { id: number; glue: string; wasm: string; op: 'catalog'; bytes: ArrayBuffer; sig: string; key: string };

// The site's TypeScript setup has the DOM library, not the worker one: type the scope here.
interface Scope {
  postMessage(message: unknown): void;
  addEventListener(type: 'message', fn: (event: MessageEvent<Job>) => void): void;
}
const scope = self as unknown as Scope;

let ready: Promise<Exports> | undefined;

function load(glue: string, wasm: string): Promise<Exports> {
  ready ??= (async () => {
    const mod = (await import(/* @vite-ignore */ glue)) as Exports;
    await mod.default({ module_or_path: wasm });
    return mod;
  })();
  return ready;
}

scope.addEventListener('message', (event) => {
  const req = event.data;
  void (async () => {
    try {
      const z = await load(req.glue, req.wasm);
      if (req.op === 'warm') {
        scope.postMessage({ id: req.id, json: '{}' });
        return;
      }
      const bytes = new Uint8Array(req.bytes);
      const json = req.op === 'inspect' ? z.inspectPackage(bytes) : z.verifyCatalog(bytes, req.sig, req.key);
      scope.postMessage({ id: req.id, json });
    } catch (e) {
      ready = undefined;
      scope.postMessage({ id: req.id, error: e instanceof Error ? e.message : String(e) });
    }
  })();
});

export {};
