import assert from 'node:assert/strict';
import { test } from 'node:test';
import { describe, percent, findChoice } from '../page/words.js';

test('describes each kind of choice', () => {
  const at = (kind, dice, turn_points, dice_left) => describe({ kind, dice: [dice], turn_points, dice_left });
  assert.equal(at('roll', [1, 0, 0, 0, 0, 0], 100, 5), 'Keep 1, roll 5 dice');
  assert.equal(at('roll', [2, 0, 0, 0, 1, 0], 250, 1), 'Keep 1 1 5, roll 1 die');
  assert.equal(at('bank', [0, 3, 0, 0, 1, 0], 650, 2), 'Keep 2 2 2 5, bank 650');
  assert.equal(describe({ kind: 'steal', dice: [], turn_points: 1900, dice_left: 3 }), 'Steal 1,900, roll 3 dice');
  assert.equal(describe({ kind: 'fresh', dice: [], turn_points: 0, dice_left: 6 }), 'Start fresh, roll 6 dice');
});

test('percentages have one decimal', () => {
  assert.equal(percent(0.41118), '41.1%');
});

test('finds a choice by any dice that come to it', () => {
  const choices = [
    { kind: 'roll', dice: [[0, 3, 0, 0, 0, 0], [1, 0, 0, 0, 2, 0]] },
    { kind: 'bank', dice: [[1, 0, 0, 0, 0, 0]] },
  ];
  assert.equal(findChoice(choices, 'roll', [1, 0, 0, 0, 2, 0]), choices[0]);
  assert.equal(findChoice(choices, 'bank', [1, 0, 0, 0, 2, 0]), undefined);
});
