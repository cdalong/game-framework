/** Why one choice beats another, in words and numbers. Every number comes from the coach. */

import { average, percent, rankName } from './words.js';

const ranks = (choice) => (choice.throw ?? [choice.play]).map((card) => card[0]).sort().join('');

/** The places of up to two choices worth comparing the best one with. Cards that differ only in suit are the same. */
export function rivals(choices) {
  const seen = new Set([ranks(choices[0])]);
  const found = [];
  choices.forEach((choice, index) => {
    if (seen.has(ranks(choice)) || found.length === 2) return;
    seen.add(ranks(choice));
    found.push(index);
  });
  return found;
}

const net = ([mine, theirs]) => mine - theirs;
/** Average points a throw is worth to the player, less what it is worth to the opponent. */
const worth = ({ hand, crib, my_crib, pegs }) => hand.average + (my_crib ? crib.average : -crib.average) + net(pegs);
const scoring = ({ replies }) => replies.filter((r) => r.points > 0).reduce((sum, r) => sum + r.chance, 0);

/** Why `better` is worth more than `worse`. */
export const compare = (better, worse) => (better.throw ? compareThrows(better, worse) : compareCards(better, worse));

function compareThrows(a, b) {
  const parts = [];
  const differs = (x, y) => average(x) !== average(y);
  if (differs(a.hand.average, b.hand.average)) {
    parts.push(`Your hand averages ${average(a.hand.average)} points, not ${average(b.hand.average)}.`);
  } else parts.push(`Your hand averages ${average(a.hand.average)} points either way.`);
  if (differs(a.crib.average, b.crib.average)) {
    const [x, y] = [average(a.crib.average), average(b.crib.average)];
    parts.push(a.my_crib ? `Your crib averages ${x}, not ${y}.` : `The opponent’s crib gets ${x}, not ${y}.`);
  }
  const pegs = net(a.pegs) - net(b.pegs);
  if (Math.abs(pegs) >= 0.15) parts.push(`The card play goes ${average(Math.abs(pegs))} points ${pegs > 0 ? 'better' : 'worse'} for you.`);
  const more = worth(a) - worth(b);
  if (more >= 0.05) parts.push(`Altogether it is worth ${average(more)} points more.`);
  else if (more <= -0.05) parts.push(`That is ${average(-more)} points fewer on average, but it wins more often from this score.`);
  else parts.push('They are worth about the same.');
  return parts.join(' ');
}

function compareCards(a, b) {
  const [x, y] = [a, b].map(({ play }) => rankName(play[0]));
  const parts = [];
  if (a.points !== b.points) {
    const says = (points) => (points ? `scores ${points}` : 'scores nothing');
    parts.push(`The ${x} ${says(a.points)} now, and the ${y} ${says(b.points)}.`);
  }
  parts.push(`The opponent scores next ${percent(scoring(a))} of the time after the ${x}, and ${percent(scoring(b))} after the ${y}.`);
  const more = net(a.pegs) - net(b.pegs);
  if (more >= 0.05) parts.push(`Over the rest of the card play the ${x} is worth ${average(more)} points more.`);
  else if (more <= -0.05) parts.push(`The ${x} makes ${average(-more)} points fewer on average, but it wins more often from this score.`);
  else parts.push('Over the rest of the card play they are worth about the same.');
  return parts.join(' ');
}

const BUCKETS = [[0, 3], [4, 7], [8, 11], [12, 15], [16, 29]];

/** The chance of each range of points in a hand or crib, as pairs of a name and a chance. */
export const handBars = (chances) => BUCKETS.map(([from, to]) => [
  to === 29 ? `${from} or more` : `${from} to ${to}`,
  chances.slice(from, to + 1).reduce((sum, chance) => sum + chance, 0),
]);

/** What the opponent may play next: every card that scores, then the likeliest others. */
export function replyBars({ replies }) {
  const bars = replies.filter((r) => r.points > 0)
    .map(({ rank, chance, points }) => ({ name: `${rankName(rank)}, scores ${points}`, chance, scores: true }));
  const others = replies.filter((r) => r.points === 0);
  const named = others.slice(0, 4);
  bars.push(...named.map(({ rank, chance }) => ({ name: rankName(rank), chance, scores: false })));
  const sum = (list) => list.reduce((total, { chance }) => total + chance, 0);
  const rest = sum(others) - sum(named);
  if (rest > 0.0005) bars.push({ name: 'Another card', chance: rest, scores: false });
  const stuck = 1 - sum(replies);
  if (stuck > 0.0005) bars.push({ name: 'Can’t play', chance: stuck, scores: false });
  return bars;
}

/** The numbers behind a choice, as pairs of a name and a value. */
export function facts(choice) {
  const [mine, theirs] = choice.pegs.map(average);
  if (choice.throw) {
    return [
      ['Your hand', average(choice.hand.average)],
      [choice.my_crib ? 'Your crib' : 'Opponent’s crib', average(choice.crib.average)],
      ['You in the card play', mine],
      ['Opponent in the card play', theirs],
    ];
  }
  return [
    ['Points for this card', String(choice.points)],
    ['Opponent scores next', percent(scoring(choice))],
    ['You, rest of the card play', mine],
    ['Opponent, rest of the card play', theirs],
  ];
}
