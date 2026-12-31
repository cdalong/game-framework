/** Choices in words. */

export const points = (n) => n.toLocaleString('en-US');
export const percent = (chance) => `${(100 * chance).toFixed(1)}%`;
export const diceWord = (n) => `${n} ${n === 1 ? 'die' : 'dice'}`;

/** The faces in a set of counts, in order: [2, 0, 0, 0, 1, 0] is 1, 1 and 5. */
export const faces = (counts) => counts.flatMap((n, index) => Array(n).fill(index + 1));

export function describe({ kind, dice, turn_points, dice_left }) {
  if (kind === 'fresh') return `Start fresh, roll ${diceWord(dice_left)}`;
  if (kind === 'steal') return `Steal ${points(turn_points)}, roll ${diceWord(dice_left)}`;
  const keep = `Keep ${faces(dice[0]).join(' ')}`;
  return kind === 'bank' ? `${keep}, bank ${points(turn_points)}` : `${keep}, roll ${diceWord(dice_left)}`;
}

/** The choice that keeping `counts` comes to, if it is allowed. */
export const findChoice = (choices, kind, counts) =>
  choices.find((c) => c.kind === kind && c.dice.some((d) => d.join() === counts.join()));
