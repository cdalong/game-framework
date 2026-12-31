/** How well the player has chosen, whatever the dice did. */

/** Win chances closer than this are the same, because the saved answers are rounded. */
const SAME = 0.00005;
const MISTAKES = 5;

const emptyCount = () => ({ count: 0, best: 0, lost: 0 });

export const emptyRecord = () => ({ shown: emptyCount(), hidden: emptyCount(), mistakes: [] });

/** What a choice gives away compared with the best one, or 0 if they are within `same`. */
export function cost(choices, choice, same = SAME) {
  const lost = choices[0].win - choice.win;
  return lost < same ? 0 : lost;
}

export const isBest = (choices, choice) => cost(choices, choice) === 0;

/** Adds a choice. `hidden` says whether the best move was out of sight. */
export function note(record, { choices, choice, hidden, position, same = SAME }) {
  if (choices.length < 2) return record;
  const lost = cost(choices, choice, same);
  const key = hidden ? 'hidden' : 'shown';
  const old = record[key];
  const counted = { count: old.count + 1, best: old.best + (lost === 0), lost: old.lost + lost };
  const mistakes = lost === 0
    ? record.mistakes
    : [...record.mistakes, { position, lost, chosen: choice, best: choices[0] }]
      .sort((a, b) => b.lost - a.lost).slice(0, MISTAKES);
  return { ...record, [key]: counted, mistakes };
}

export const summary = ({ count, best, lost }) => ({ count, best, share: count ? best / count : 0, lost });
