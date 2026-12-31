/** Cards and choices in words. */

// The last character asks for a plain symbol rather than an emoji.
const SUITS = { C: '♣\uFE0E', D: '♦\uFE0E', H: '♥\uFE0E', S: '♠\uFE0E' };
const SPOKEN = { C: 'clubs', D: 'diamonds', H: 'hearts', S: 'spades' };
const RANKS = { A: 'ace', J: 'jack', Q: 'queen', K: 'king' };

export const rankName = (rank) => (rank === 'T' ? '10' : rank);
export const suitName = (card) => SUITS[card[1]];
export const cardName = (card) => rankName(card[0]) + suitName(card);
export const spokenName = (card) => `${RANKS[card[0]] ?? rankName(card[0])} of ${SPOKEN[card[1]]}`;
export const isRed = (card) => 'DH'.includes(card[1]);

export const percent = (chance) => `${(100 * chance).toFixed(1)}%`;
export const average = (points) => points.toFixed(1);
export const pointWord = (n) => `${n} ${n === 1 ? 'point' : 'points'}`;

export const describe = (choice) =>
  (choice.throw ? `Throw ${choice.throw.map(cardName).join(' ')}` : `Play ${cardName(choice.play)}`);
