// The one place that decides where the engine runs: native in the desktop app (a Tauri
// command, `simulate`), else WebAssembly in a worker. Both take the same JSON request and
// give the same JSON result, so nothing else in the web app knows the difference.

export interface Reply { ok: boolean; text: string }
type Progress = (done: number, total: number) => void;

/** True inside the desktop app's webview. */
export const isNative = () => "__TAURI_INTERNALS__" in window;

/** Runs one request (the JSON `crates/engine/src/request.rs` reads); resolves with the result JSON or `{"error"}`. */
export function runEngine(request: string, progress?: Progress): Promise<Reply> {
  return isNative() ? runNative(request, progress) : runWasm(request, progress);
}

async function runNative(request: string, progress?: Progress): Promise<Reply> {
  const { invoke, Channel } = await import("@tauri-apps/api/core");
  const channel = new Channel<[number, number]>();
  channel.onmessage = ([done, total]) => progress?.(done, total);
  try {
    return { ok: true, text: await invoke<string>("simulate", { request, progress: channel }) };
  } catch (e) {
    // The command rejects with the `{"error"}` JSON; anything else is an IPC failure.
    const text = typeof e === "string" && e.startsWith("{") ? e : JSON.stringify({ error: String(e) });
    return { ok: false, text };
  }
}

// The WASM engine runs in a worker (engine.worker.ts); calls are answered in order.
let worker: Worker | undefined;
let nextId = 0;
const waiting = new Map<number, { resolve: (r: Reply) => void; progress?: Progress }>();

function getWorker(): Worker {
  if (!worker) {
    worker = new Worker(new URL("./engine.worker.ts", import.meta.url), { type: "module" });
    worker.onmessage = (m: MessageEvent<{ id: number; ok: boolean; text: string } | { id: number; done: number; total: number }>) => {
      if ("done" in m.data) { waiting.get(m.data.id)?.progress?.(m.data.done, m.data.total); return; }
      const w = waiting.get(m.data.id);
      waiting.delete(m.data.id);
      w?.resolve({ ok: m.data.ok, text: m.data.text });
    };
  }
  return worker;
}

/** Stops the running request: the browser's worker is ended and the next request starts a new one. The desktop engine cannot be stopped. */
export function cancelEngine() {
  worker?.terminate();
  worker = undefined;
  const open = [...waiting.values()];
  waiting.clear();
  for (const w of open) w.resolve({ ok: false, text: JSON.stringify({ error: "cancelled" }) });
}

function runWasm(request: string, progress?: Progress): Promise<Reply> {
  const id = nextId++;
  return new Promise((resolve) => {
    waiting.set(id, { resolve, progress });
    getWorker().postMessage({ id, request });
  });
}
