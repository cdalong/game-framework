import assert from 'node:assert/strict';
import { test } from 'node:test';
import { compare, endings, facts, rivals } from '../page/why.js';

const roll = (dice_left, turn_points, lost, average, more = {}) => ({
  choice: { kind: 'roll', dice: [[1, 0, 0, 0, 0, 0]], turn_points, dice_left, win: 0.411, ...more },
  detail: { roll: { lost_now: 0.077, lost, lost_win: 0.36, average, bank_win: 0.44, banks: [] } },
});
const bank = (turn_points, dice_left, win = 0.38, offer = null, wins = false) => ({
  choice: { kind: 'bank', dice: [[1, 0, 0, 0, 0, 0]], turn_points, dice_left, win },
  detail: { bank: { wins, offer } },
});

test('rolling against banking weighs the lost turns against the banked ones', () => {
  assert.equal(
    compare(roll(5, 100, 0.281, 642), bank(200, 4)),
    'Banking 200 now wins 38.0% of the time. If you roll, you lose the turn 28.1% of the time and win 36.0% from there. Otherwise you bank 640 on average and win 44.0%.',
  );
});

test('banking against rolling names what is at stake', () => {
  assert.equal(
    compare(bank(450, 1, 0.43), roll(2, 400, 0.52, 900)),
    'Rolling 2 dice instead loses the turn 52.0% of the time, with 400 points at stake. The turns that work out bank 900 on average, which doesn’t make up for it.',
  );
});

test('two ways to roll are compared on risk and size', () => {
  const start = 'Rolling 5 dice loses the turn 28.0% of the time and banks 640 on average otherwise. Rolling 4 dice loses it 39.0% of the time and banks ';
  assert.equal(compare(roll(5, 100, 0.28, 640), roll(4, 200, 0.39, 720)), `${start}720. The lower risk is worth more than the bigger banks.`);
  assert.equal(compare(roll(5, 100, 0.28, 640), roll(4, 200, 0.39, 600)), `${start}600. The first is better on both.`);
  assert.match(compare(roll(4, 200, 0.39, 720), roll(5, 100, 0.28, 640)), /The bigger banks are worth the extra risk\.$/);
  assert.match(compare(roll(4, 200, 0.39, 600), roll(5, 100, 0.28, 640)), /what the opponent can do next/);
});

test('the same dice with more points is simply more points', () => {
  assert.equal(compare(roll(5, 100, 0.28, 640), roll(5, 50, 0.281, 620)), 'It rolls the same dice with 50 more points.');
});

test('stealing and starting fresh are named', () => {
  const steal = roll(3, 900, 0.45, 1300, { kind: 'steal' });
  const fresh = roll(6, 0, 0.3, 700, { kind: 'fresh' });
  assert.match(compare(steal, fresh), /^Stealing loses the turn 45\.0% .* Starting fresh loses it 30\.0%/);
});

test('two banks are compared by points', () => {
  assert.equal(compare(bank(450, 1, 0.43), bank(400, 2)), 'It banks 50 more points.');
  assert.match(compare(bank(400, 2, 0.43), bank(450, 1)), /^It banks 50 fewer points, but/);
});

test('a bank says what it leaves the opponent', () => {
  const offer = { dice: 1, scores: 1 / 3, steal: 0.5, fresh: 0.57 };
  assert.deepEqual(facts(bank(450, 1, 0.43, offer)), [
    ['Opponent’s first roll scores if they steal', '33.3%'],
    ['Opponent wins if they steal', '50.0%'],
    ['Opponent wins if they start fresh', '57.0%'],
  ]);
  assert.deepEqual(facts(bank(100, 4, 1, null, true)), [['Banking this wins the game', '100.0%']]);
  assert.deepEqual(facts(bank(450, 1, 0.43)), [['Nothing left for the opponent to steal. They win', '57.0%']]);
});

test('a roll lists its chances', () => {
  assert.deepEqual(facts(roll(5, 100, 0.281, 642)), [
    ['This roll loses the turn', '7.7%'],
    ['Average bank otherwise', '640'],
    ['You win after losing the turn', '36.0%'],
    ['You win after banking', '44.0%'],
  ]);
});

test('endings group the banks and add up', () => {
  const detail = { roll: { lost: 0.3, banks: [
    { points: 300, chance: 0.2 }, { points: 450, chance: 0.1 }, { points: 500, chance: 0.2 },
    { points: 1500, chance: 0.1 }, { points: 2000, chance: 0.1 }] } };
  const rounded = (list) => list.map(([name, chance]) => [name, Number(chance.toFixed(3))]);
  assert.deepEqual(rounded(endings(detail, 2000)), [
    ['Turn lost', 0.3], ['Bank under 500', 0.3], ['Bank 500 to 950', 0.2], ['Bank 1,000 or more', 0.1], ['Win the game', 0.1]]);
  assert.deepEqual(endings({ bank: {} }, 2000), []);
});

test('the best roll is compared with one that uses other dice, if there is one', () => {
  const list = [[5, 100], [5, 50], [4, 200]].map(([dice_left, turn_points]) => ({ kind: 'roll', dice_left, turn_points }));
  assert.deepEqual(rivals(list), [2]);
  assert.deepEqual(rivals(list.slice(0, 2)), [1]);
});

test('the best move is compared with the best bank and the best other roll', () => {
  const list = ['roll', 'roll', 'bank', 'roll', 'bank'].map((kind) => ({ kind }));
  assert.deepEqual(rivals(list), [2, 1]);
  assert.deepEqual(rivals([{ kind: 'steal' }, { kind: 'fresh' }]), [1]);
  assert.deepEqual(rivals([{ kind: 'roll' }]), []);
});
