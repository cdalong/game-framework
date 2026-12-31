import assert from 'node:assert/strict';
import { test } from 'node:test';
import { emptyRecord, note, isBest, summary } from '../page/record.js';

const choices = [{ win: 0.5 }, { win: 0.49996 }, { win: 0.47 }];
const make = (record, index, hidden = false) =>
  note(record, { choices, choice: choices[index], hidden, position: { id: index } });

test('ties within rounding count as best', () => {
  assert.equal(isBest(choices, choices[1]), true);
  assert.equal(isBest(choices, choices[2]), false);
});

test('choices with the answer hidden are counted apart', () => {
  let record = make(emptyRecord(), 0);
  record = make(record, 2);
  record = make(record, 1, true);
  assert.deepEqual(summary(record.shown), { count: 2, best: 1, share: 0.5, lost: 0.5 - 0.47 });
  assert.deepEqual(summary(record.hidden), { count: 1, best: 1, share: 1, lost: 0 });
});

test('a choice with no alternative is not counted', () => {
  const only = [{ win: 0.4 }];
  const record = note(emptyRecord(), { choices: only, choice: only[0], hidden: false, position: {} });
  assert.equal(record.shown.count, 0);
});

test('the five costliest mistakes are kept, worst first', () => {
  let record = emptyRecord();
  for (const cost of [1, 5, 3, 7, 2, 6, 4]) {
    const list = [{ win: 0.5 }, { win: 0.5 - cost / 100 }];
    record = note(record, { choices: list, choice: list[1], hidden: false, position: { cost } });
  }
  assert.deepEqual(record.mistakes.map((m) => m.position.cost), [7, 6, 5, 4, 3]);
});
