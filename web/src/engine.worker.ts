// Runs the Rust engine (WebAssembly) off the page's main thread, so clicks
// stay responsive while a simulation runs.
import engineUrl from "./generated/engine.wasm?url";

interface Exports {
  memory: WebAssembly.Memory;
  alloc(len: number): number;
  run(ptr: number, len: number): number;
  output_ptr(): number;
  output_len(): number;
}

/** The request being run; the engine reports its progress through `env.progress`. */
let current = -1;
const imports = { env: { progress: (done: number, total: number) => self.postMessage({ id: current, done, total }) } };

const engine: Promise<Exports> = WebAssembly.instantiateStreaming(fetch(engineUrl), imports)
  .then((r) => r.instance.exports as unknown as Exports);

self.onmessage = async (msg: MessageEvent<{ id: number; request: string }>) => {
  const { id, request } = msg.data;
  try {
    const e = await engine;
    current = id;
    const input = new TextEncoder().encode(request);
    const ptr = e.alloc(input.length);
    new Uint8Array(e.memory.buffer, ptr, input.length).set(input);
    const code = e.run(ptr, input.length);
    const text = new TextDecoder().decode(new Uint8Array(e.memory.buffer, e.output_ptr(), e.output_len()));
    self.postMessage({ id, ok: code === 0, text });
  } catch (err) {
    self.postMessage({ id, ok: false, text: JSON.stringify({ error: String(err) }) });
  }
};
