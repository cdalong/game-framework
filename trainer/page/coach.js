/** Runs the compiled coach (crates/trainer) and fetches the saved perfect play it asks for. */

/** The coach's reason for turning a request down, in words for the player. */
export class Refused extends Error {}

/** `read` takes a path beside the page, and gives its bytes as a Uint8Array. */
export async function openCoach(read) {
  const [code, starts] = await Promise.all([read('gf_trainer.wasm'), read('data/starts.bin')]);
  const { instance } = await WebAssembly.instantiate(code);
  const wasm = instance.exports;

  /** Copies bytes into the coach, which frees them once used. */
  const give = (bytes) => {
    const data = wasm.buffer(bytes.byteLength);
    new Uint8Array(wasm.memory.buffer, data, bytes.byteLength).set(bytes);
    return [data, bytes.byteLength];
  };
  if (!wasm.start(...give(starts))) throw new Error('The saved answers don’t fit this version');

  const call = (request) => {
    const reply = wasm.handle(...give(new TextEncoder().encode(JSON.stringify(request))));
    const text = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, reply, wasm.reply_length()));
    const answer = JSON.parse(text);
    if (answer.error) throw new Refused(answer.error);
    return answer;
  };

  return {
    /** Answers a request, once the saved play for the scores it leads to is here. */
    async ask(request) {
      const reply = call(request);
      if (reply.needs === null) return reply;
      const steals = await read(`data/steals-${reply.needs}.bin`);
      if (!wasm.add_steals(reply.needs, ...give(steals))) throw new Error('The saved answers don’t fit this version');
      const { rolled, result } = reply;
      return { ...call({ op: 'look', position: reply.position }), rolled, result };
    },
  };
}
