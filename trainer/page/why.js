/**
 * Why one choice beats another, in words and numbers. A move here is `{choice, detail}`: a choice from
 * the coach, and what the coach says is behind its win chance.
 */

import { diceWord, percent, points } from './words.js';

const about = (n) => points(10 * Math.round(n / 10));
const isBank = ({ kind }) => kind === 'bank';

/**
 * The places of the choices worth comparing the best one with: the best of the other sort, then the best
 * of its own. A choice that leaves other dice says more than one that only scores fewer points.
 */
export function rivals(choices) {
  const best = isBank(choices[0]);
  const other = choices.findIndex((c) => isBank(c) !== best);
  const alike = (c, index) => index > 0 && isBank(c) === best;
  const others = choices.findIndex((c, index) => alike(c, index) && c.dice_left !== choices[0].dice_left);
  return [other, others > 0 ? others : choices.findIndex(alike)].filter((index) => index > 0);
}

function action({ kind, dice_left }) {
  if (kind === 'steal') return 'Stealing';
  if (kind === 'fresh') return 'Starting fresh';
  return `Rolling ${diceWord(dice_left)}`;
}

/** Why `better` is worth more than `worse`. */
export function compare(better, worse) {
  const [a, b] = [better.choice, worse.choice];
  if (isBank(a) && isBank(b)) {
    const more = a.turn_points - b.turn_points;
    return more > 0
      ? `It banks ${points(more)} more points.`
      : `It banks ${points(-more)} fewer points, but the score and dice it leaves suit you better.`;
  }
  if (isBank(b)) {
    const { lost, lost_win, average, bank_win } = better.detail.roll;
    return `Banking ${points(b.turn_points)} now wins ${percent(b.win)} of the time. `
      + `If you roll, you lose the turn ${percent(lost)} of the time and win ${percent(lost_win)} from there. `
      + `Otherwise you bank ${about(average)} on average and win ${percent(bank_win)}.`;
  }
  if (isBank(a)) {
    const { lost, average } = worse.detail.roll;
    return `${action(b)} instead loses the turn ${percent(lost)} of the time, with ${points(b.turn_points)} points at stake. `
      + `The turns that work out bank ${about(average)} on average, which doesn’t make up for it.`;
  }
  const more = a.turn_points - b.turn_points;
  if (a.dice_left === b.dice_left && more > 0) return `It rolls the same dice with ${points(more)} more points.`;
  const [first, second] = [better.detail.roll, worse.detail.roll];
  const safer = first.lost < second.lost;
  const bigger = first.average > second.average;
  let verdict = 'They are close, and what the opponent can do next makes the difference.';
  if (safer && bigger) verdict = 'The first is better on both.';
  else if (safer) verdict = 'The lower risk is worth more than the bigger banks.';
  else if (bigger) verdict = 'The bigger banks are worth the extra risk.';
  return `${action(a)} loses the turn ${percent(first.lost)} of the time and banks ${about(first.average)} on average otherwise. `
    + `${action(b)} loses it ${percent(second.lost)} of the time and banks ${about(second.average)}. ${verdict}`;
}

/** The numbers behind a move, as pairs of a name and a value. */
export function facts({ choice, detail }) {
  if (detail.bank) {
    const { wins, offer } = detail.bank;
    if (wins) return [['Banking this wins the game', percent(1)]];
    if (!offer) return [['Nothing left for the opponent to steal. They win', percent(1 - choice.win)]];
    return [
      ['Opponent’s first roll scores if they steal', percent(offer.scores)],
      ['Opponent wins if they steal', percent(offer.steal)],
      ['Opponent wins if they start fresh', percent(offer.fresh)],
    ];
  }
  const { lost_now, average, lost_win, bank_win } = detail.roll;
  return [
    ['This roll loses the turn', percent(lost_now)],
    ['Average bank otherwise', about(average)],
    ['You win after losing the turn', percent(lost_win)],
    ['You win after banking', percent(bank_win)],
  ];
}

/** How a turn can end, as pairs of a name and a chance. `needed` is the turn total that wins the game. */
export function endings(detail, needed) {
  if (!detail.roll) return [];
  const { lost, banks } = detail.roll;
  const from = (least, most) => banks
    .filter((b) => b.points >= least && b.points < most && b.points !== needed)
    .reduce((sum, b) => sum + b.chance, 0);
  return [
    ['Turn lost', lost],
    ['Bank under 500', from(0, 500)],
    ['Bank 500 to 950', from(500, 1000)],
    ['Bank 1,000 or more', from(1000, Infinity)],
    ['Win the game', banks.find((b) => b.points === needed)?.chance ?? 0],
  ].filter(([, chance]) => chance >= 0.0005);
}
