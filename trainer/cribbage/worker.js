/** Runs the compiled coach (crates/cribbage-trainer) away from the page, so that the page never freezes. */

const ready = fetch('gf_cribbage_trainer.wasm')
  .then((response) => {
    if (!response.ok) throw new Error(`The coach didn’t load: ${response.status}`);
    return response.arrayBuffer();
  })
  .then((code) => WebAssembly.instantiate(code))
  .then(({ instance }) => instance.exports);

onmessage = async ({ data: { id, request } }) => {
  try {
    const wasm = await ready;
    const bytes = new TextEncoder().encode(request);
    const data = wasm.buffer(bytes.byteLength);
    new Uint8Array(wasm.memory.buffer, data, bytes.byteLength).set(bytes);
    const reply = wasm.handle(data, bytes.byteLength);
    const text = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, reply, wasm.reply_length()));
    postMessage({ id, text });
  } catch (error) {
    postMessage({ id, failed: String(error) });
  }
};
