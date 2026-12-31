/** Asks the coach, which runs in worker.js. */

/** The coach's reason for turning a request down, in words for the player. */
export class Refused extends Error {}

export function openCoach() {
  const waiting = new Map();
  let next = 0;
  const worker = new Worker('worker.js');
  const failAll = (error) => {
    for (const { reject } of waiting.values()) reject(error);
    waiting.clear();
  };
  worker.onerror = (event) => failAll(new Error(event.message));
  worker.onmessage = ({ data: { id, text, failed } }) => {
    const { resolve, reject } = waiting.get(id);
    waiting.delete(id);
    if (failed) return reject(new Error(failed));
    const answer = JSON.parse(text);
    return answer.error ? reject(new Refused(answer.error)) : resolve(answer);
  };
  return {
    ask: (request) => new Promise((resolve, reject) => {
      const id = next++;
      waiting.set(id, { resolve, reject });
      worker.postMessage({ id, request: JSON.stringify(request) });
    }),
    close: () => worker.terminate(),
  };
}
