import assert from 'node:assert/strict';
import { test } from 'node:test';
import { cardName, describe } from '../cribbage/words.js';
import { compare, facts, handBars, replyBars, rivals } from '../cribbage/why.js';

const spread = (points) => ({ average: points, chances: Array.from({ length: 30 }, (_, p) => Number(p === points)) });
const throwing = (cards, win, hand, crib, pegs, mine = false) => ({
  throw: cards, win, hand: { ...spread(hand), starters: Array(13).fill(hand) }, crib: spread(crib), my_crib: mine, pegs,
});
const playing = (card, win, points, pegs, replies = []) => ({ play: card, win, points, pegs, replies });

test('cards and choices have plain names', () => {
  assert.equal(cardName('TH'), '10♥\uFE0E');
  assert.equal(describe({ throw: ['2H', 'KS'] }), 'Throw 2♥\uFE0E K♠\uFE0E');
  assert.equal(describe({ play: '7C' }), 'Play 7♣\uFE0E');
});

test('a throw is compared part by part, and a crib counts for whoever owns it', () => {
  const best = throwing(['2H', 'KS'], 0.6, 8, 4, [3, 2]);
  const other = throwing(['5H', '5S'], 0.5, 6, 9, [3, 2]);
  const text = compare(best, other);
  assert.match(text, /hand averages 8\.0 points, not 6\.0/);
  assert.match(text, /opponent’s crib gets 4\.0, not 9\.0/);
  assert.match(text, /worth 7\.0 points more/);
  const mine = compare({ ...best, my_crib: true }, { ...other, my_crib: true });
  assert.match(mine, /your crib averages 4\.0, not 9\.0/i);
  assert.match(mine, /3\.0 points fewer on average, but it wins more often from this score/);
});

test('a card is compared by its points and what it lets the opponent do', () => {
  const best = playing('7C', 0.6, 0, [2.5, 2], [{ rank: '8', chance: 0.2, points: 2 }, { rank: 'K', chance: 0.8, points: 0 }]);
  const other = playing('5C', 0.55, 0, [2, 3], [{ rank: 'T', chance: 0.6, points: 2 }, { rank: '4', chance: 0.4, points: 0 }]);
  const text = compare(best, other);
  assert.match(text, /scores next 20\.0% of the time after the 7/);
  assert.match(text, /60\.0% after the 5/);
  const scoring = compare(playing('8C', 0.7, 2, [4, 2]), other);
  assert.match(scoring, /scores 2 now, and the 5 scores nothing/);
});

test('rivals leave out cards that are the same in all but suit', () => {
  const choices = [playing('4H', 0.6, 0, [1, 1]), playing('4C', 0.6, 0, [1, 1]), playing('9C', 0.5, 0, [1, 1]), playing('KC', 0.4, 0, [1, 1])];
  assert.deepEqual(rivals(choices), [2, 3]);
});

test('chances are put into bars that add up', () => {
  const chances = Array(30).fill(1 / 30);
  const total = handBars(chances).reduce((sum, [, chance]) => sum + chance, 0);
  assert.ok(Math.abs(total - 1) < 1e-9);
  const replies = ['A', '2', '3', '4', '5', '6', '7'].map((rank) => ({ rank, chance: 0.1, points: rank === '5' ? 2 : 0 }));
  const bars = replyBars(playing('KC', 0.5, 0, [1, 1], replies));
  assert.ok(Math.abs(bars.reduce((sum, bar) => sum + bar.chance, 0) - 1) < 1e-9);
  assert.deepEqual(bars[0], { name: '5, scores 2', chance: 0.1, scores: true });
  assert.ok(bars.some((bar) => bar.name === 'Can’t play'));
});

test('facts name whose crib it is', () => {
  const names = (choice) => facts(choice).map(([name]) => name).join();
  assert.match(names(throwing(['2H', 'KS'], 0.6, 8, 4, [3, 2], true)), /Your crib/);
  assert.match(names(throwing(['2H', 'KS'], 0.6, 8, 4, [3, 2])), /Opponent’s crib/);
});
