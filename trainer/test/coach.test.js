import assert from 'node:assert/strict';
import { test } from 'node:test';
import { openCoach } from '../page/coach.js';
import { read, turnStart } from './built.js';

test('advice needs only the saved scores in play', async () => {
  const asked = [];
  const coach = await openCoach((path) => { asked.push(path); return read(path); });
  assert.deepEqual(asked.sort(), ['data/starts.txt', 'gf_trainer.wasm']);

  const position = { ...turnStart([4200, 5100]), roll: [2, 0, 1, 1, 1, 1] };
  const reply = await coach.ask({ op: 'look', position });
  assert.equal(asked.at(-1), 'data/steals-5100.txt');
  assert.deepEqual(reply.choices[0].dice, [[1, 0, 0, 0, 0, 0]]);
  assert.equal(reply.choices[0].kind, 'roll');
  assert.equal((100 * reply.win).toFixed(1), '41.1');

  await coach.ask({ op: 'look', position });
  assert.equal(asked.length, 3, 'nothing is fetched twice');
});

test('a roll keeps its result while a table is fetched', async () => {
  const coach = await openCoach(read);
  const reply = await coach.ask({ op: 'roll', position: turnStart([4200, 6000]), seed: [1, 2] });
  assert.equal(reply.rolled.reduce((a, b) => a + b), 6);
  assert.ok(['scored', 'nothing', 'past'].includes(reply.result));
  assert.ok(reply.win > 0 && reply.win < 1);
});

test('a refused request is an error with the reason', async () => {
  const coach = await openCoach(read);
  await assert.rejects(coach.ask({ op: 'look', position: turnStart([950, 0]) }), /Scores are 0, or from 1,000/);
});

test('a failed download can be tried again', async () => {
  let broken = true;
  const coach = await openCoach((path) => {
    if (broken && path.includes('steals')) throw new Error('offline');
    return read(path);
  });
  const look = { op: 'look', position: turnStart([4200, 5100]) };
  await assert.rejects(coach.ask(look), /offline/);
  broken = false;
  assert.ok((await coach.ask(look)).win > 0);
});

test('any choice can be explained without another download', async () => {
  const asked = [];
  const coach = await openCoach((path) => { asked.push(path); return read(path); });
  const position = { ...turnStart([4200, 5100]), roll: [2, 0, 1, 1, 1, 1] };
  const { choices } = await coach.ask({ op: 'look', position });
  const before = asked.length;
  const start = performance.now();
  const details = choices.map((_, index) => coach.explain(position, index));
  console.log(`explaining ${choices.length} choices took ${(performance.now() - start).toFixed(0)} ms`);
  assert.ok(details[0].roll.lost > details[0].roll.lost_now);
  assert.equal(details.filter((d) => d.bank).length, choices.filter((c) => c.kind === 'bank').length);
  assert.equal(asked.length, before);
});
