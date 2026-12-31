/** The page. It draws what the coach says, and never works out rules or odds itself. */

import { openCoach, Refused } from './coach.js';
import { cost, emptyRecord, note, summary } from './record.js';
import { compare, facts, handBars, replyBars, rivals } from './why.js';
import { average, cardName, describe, isRed, percent, pointWord, rankName, spokenName, suitName } from './words.js';

const KEY = 'cribbage-trainer';
/** How long the opponent takes over a card, in milliseconds. Tests set it to 0. */
const PACE = window.trainerPace ?? 900;
/** Hands the coach draws for the opponent. More are steadier but slower. */
const HANDS = { throw: 4000, play: 3000 };
/** Win chances closer than this can't be told apart with that many hands. */
const SAME = 0.002;
const RANKS = 'A23456789TJQK';
const $ = (id) => document.getElementById(id);
const show = (id, on) => { $(id).hidden = !on; };
const seed = () => [...crypto.getRandomValues(new Uint32Array(2))];
const pause = (ms) => new Promise((done) => { setTimeout(done, ms); });

/** Everything that survives a reload. */
const fresh = () => ({
  deal: null,
  /** Who dealt first in this game. */
  first: 0,
  /** Where each player's back peg is. */
  behind: [0, 0],
  feedback: null,
  hide: false,
  record: emptyRecord(),
});

function load() {
  try {
    return { ...fresh(), ...JSON.parse(localStorage.getItem(KEY)) };
  } catch {
    return fresh();
  }
}

function save() {
  try {
    localStorage.setItem(KEY, JSON.stringify(state));
  } catch { /* Playing on without saving is fine. */ }
}

let state = load();
let coach = openCoach();
/** The coach's view of `state.deal`. */
let view = null;
/** The player's choices, best first, once they are worked out. */
let choices = null;
let chance = null;
let selected = [];
let revealed = false;
/** Goes up whenever the game moves on, so that late answers are dropped. */
let round = 0;

function element(tag, text = '', className = '') {
  const result = document.createElement(tag);
  result.textContent = text;
  result.className = className;
  return result;
}

function moveTo(reply) {
  if (view) reply.scores.forEach((score, seat) => { if (score !== view.scores[seat]) state.behind[seat] = view.scores[seat]; });
  view = reply;
  state.deal = reply.deal;
  choices = null;
  selected = [];
  revealed = false;
}

/** Moves the game on until the player has something to do. */
async function run(request) {
  const mine = ++round;
  const current = () => mine === round;
  show('problem', false);
  try {
    let next = request;
    while (next) {
      const reply = await coach.ask(next);
      if (!current()) return;
      moveTo(reply);
      save();
      draw();
      next = await follow(current);
      if (!current()) return;
    }
  } catch (error) {
    if (!current()) return;
    if (error instanceof Refused) throw error;
    console.error(error);
    $('problem').firstElementChild.textContent = 'The coach stopped working. Your game is saved.';
    $('problem').querySelector('button').onclick = () => {
      coach.close();
      coach = openCoach();
      run(request);
    };
    show('problem', true);
  }
}

/** What happens next without the player. Works out the advice if it is their turn. */
async function follow(current) {
  const { deal, phase, turn } = view;
  if (phase === 'cut') {
    await pause(PACE);
    return { op: 'cut', deal, seed: seed() };
  }
  if (turn === null) return null;
  const advise = coach.ask({ op: 'advise', deal, hands: HANDS[phase] });
  if (turn === 0) {
    const advice = await advise;
    if (!current()) return null;
    choices = advice.choices;
    chance = choices[0].win;
    draw();
    return null;
  }
  const [advice] = await Promise.all([advise, pause(phase === 'play' ? PACE : 0)]);
  return { op: 'act', deal, action: action(advice.choices[0]) };
}

const action = (choice) => (choice.throw ? { throw: choice.throw } : { play: choice.play });
const slim = ({ throw: thrown, play, win }) => (thrown ? { throw: thrown, win } : { play, win });

function choose(choice) {
  const hidden = state.hide && !revealed;
  const position = state.deal;
  state.record = note(state.record, { choices: choices.map(slim), choice: slim(choice), hidden, position, same: SAME });
  const lost = cost(choices, choice, SAME);
  state.feedback = {
    chosen: slim(choice), best: slim(choices[0]), lost, only: choices.length === 1,
    why: lost ? compare(choices[0], choice) : '',
  };
  run({ op: 'act', deal: position, action: action(choice) });
}

const sameCards = (choice) => (choice.throw ?? [choice.play]).slice().sort().join() === selected.slice().sort().join();
const chosen = () => choices?.find(sameCards);
const yourTurn = () => view.turn === 0;
const answerShown = () => yourTurn() && choices && (!state.hide || revealed);
const cribOwner = () => (state.deal.dealer === 0 ? 'your crib' : 'the opponent’s crib');

function card(name, tag = 'span', className = '') {
  const result = element(tag, rankName(name[0]), `card ${isRed(name) ? 'red' : ''} ${className}`);
  result.append(element('span', suitName(name)));
  result.dataset.card = name;
  result.setAttribute('aria-label', spokenName(name));
  if (tag === 'span') result.setAttribute('role', 'img');
  return result;
}

const byRank = (a, b) => RANKS.indexOf(a[0]) - RANKS.indexOf(b[0]) || a.localeCompare(b);

/** Three streets of 40 holes for each player, and the last hole that they share. */
function drawBoard() {
  const at = (score, seat) => {
    if (score >= 121) return [434, 51];
    const place = (Math.max(score, 1) - 1) % 40;
    const street = Math.floor((Math.max(score, 1) - 1) / 40);
    return [score ? 14 + 10 * place + 2.6 * Math.floor(place / 5) : 5, 9 + 36 * street + 12 * seat];
  };
  const circle = ([x, y], r, fill) => `<circle cx="${x}" cy="${y}" r="${r}" fill="${fill}"/>`;
  const holes = [0, 1].flatMap((seat) => Array.from({ length: 121 }, (_, n) => circle(at(n, seat), 2.1, 'var(--hole)')));
  const pegs = ['var(--mine)', 'var(--theirs)'].flatMap((colour, seat) =>
    [state.behind[seat], view.scores[seat]].map((score) => circle(at(score, seat), 4.6, colour)));
  $('pegs').innerHTML = holes.join('') + circle([434, 51], 3, 'var(--hole)') + pegs.join('');
  $('pegs').setAttribute('aria-label', `Pegging board: you ${view.scores[0]}, opponent ${view.scores[1]}`);
}

function drawTable() {
  const { phase, left, pile, deal, log } = view;
  const counting = view.counts.length > 0;
  show('playing', !counting && phase !== 'over');
  $('theirs-left').replaceChildren(...left[1].map(() => {
    const back = element('span', '', 'card small back');
    back.setAttribute('role', 'img');
    back.setAttribute('aria-label', 'hidden card');
    return back;
  }));
  show('middle', phase !== 'throw');
  $('starter').replaceChildren(...(deal.starter ? [card(deal.starter, 'span', 'small')] : []));
  const who = (name) => log.find((played) => played.card === name).seat;
  $('pile').replaceChildren(...pile.map((name) => card(name, 'span', `small ${who(name) ? 'other' : ''}`)));
  $('count').textContent = phase === 'play' ? `= ${view.count}` : '';

  const best = answerShown() ? choices[0].throw ?? [choices[0].play] : [];
  $('hand').replaceChildren(...left[0].slice().sort(byRank).map((name) => {
    const button = card(name, 'button');
    const allowed = choices && (phase === 'throw' || choices.some((choice) => choice.play === name));
    button.disabled = !yourTurn() || !allowed;
    button.setAttribute('aria-pressed', selected.includes(name));
    button.classList.toggle('best', best.includes(name));
    if (best.includes(name)) button.setAttribute('aria-label', `${spokenName(name)}, in the best move`);
    button.onclick = () => {
      if (selected.includes(name)) selected = selected.filter((other) => other !== name);
      else selected = [...selected.slice(phase === 'throw' ? -1 : 1), name];
      draw();
      $('hand').querySelector(`[data-card="${name}"]`).focus({ preventScroll: true });
    };
    return button;
  }));
}

function drawActions() {
  const { phase, winner, log } = view;
  const go = $('go');
  const choice = yourTurn() ? chosen() : null;
  go.dataset.does = { counted: 'next', over: 'again' }[phase] ?? 'act';
  show('go', (yourTurn() && choices) || phase === 'counted' || phase === 'over');
  go.disabled = yourTurn() && !choice;
  go.classList.toggle('best', Boolean(answerShown() && choice === choices[0]));
  let hint = '';
  if (phase === 'over') {
    go.textContent = 'Play again';
    hint = winner === 0 ? 'You win!' : 'The opponent wins.';
  } else if (phase === 'counted') go.textContent = 'Next deal';
  else if (phase === 'cut') hint = 'Turning up the starter.';
  else if (!yourTurn()) hint = phase === 'throw' ? 'The opponent is throwing two cards.' : 'The opponent is choosing.';
  else {
    go.textContent = phase === 'throw' ? `Throw two to ${cribOwner()}` : 'Play a card';
    if (choice) go.textContent = choice.throw ? `Throw these to ${cribOwner()}` : `Play ${cardName(choice.play)}`;
    if (!choices) hint = 'Working out every choice.';
    else if (phase === 'throw') hint = `Tap two cards for ${cribOwner()}.`;
    else {
      const last = log.at(-1);
      const scored = last?.seat === 1 && last.points ? `Opponent scored ${pointWord(last.points)}: ${last.for.join(', ')}. ` : '';
      hint = `${scored}Tap a card to play.`;
    }
  }
  $('hint').textContent = hint;
}

function drawAdvice() {
  const shown = answerShown();
  show('advice', yourTurn() && choices);
  show('all', shown);
  show('why', shown);
  show('pick', shown);
  show('reveal', yourTurn() && choices && !shown);
  if (!yourTurn() || !choices) return;
  const best = choices[0];
  $('advice').querySelector('strong').textContent = shown ? describe(best) : 'Hidden until you choose';
  $('advice').querySelector('span').textContent = shown ? `Best move, ${percent(best.win)} to win` : 'Best move';
  $('pick').textContent = best.throw ? 'Throw these' : 'Play it';
  if (!shown) {
    $('reasons').replaceChildren();
    $('options').replaceChildren();
    return;
  }
  const reasons = rivals(choices).map((index) => {
    const text = element('p');
    text.append(element('b', `Over “${describe(choices[index])}”: `), compare(best, choices[index]));
    if (!cost(choices, choices[index], SAME)) text.append(' It is too close to call, so either is fine.');
    return text;
  });
  const only = element('p', choices.length === 1 ? 'It is the only card you can play.' : 'Your choices differ only in suit.');
  $('reasons').replaceChildren(...(reasons.length ? reasons : [only]), breakdown(best));
  $('options').replaceChildren(...choices.map((choice) => {
    const item = element('li');
    const more = element('details');
    const heading = element('summary');
    heading.append(element('span', describe(choice)), element('b', percent(choice.win)), bar(choice.win));
    more.append(heading);
    more.ontoggle = () => { if (more.open && more.children.length === 1) more.append(breakdown(choice)); };
    item.append(more);
    return item;
  }));
}

function bar(share, className = '') {
  const track = element('u', '', className);
  const fill = element('i');
  fill.style.width = `${Math.min(100, 100 * share)}%`;
  track.append(fill);
  return track;
}

function bars(rows) {
  const list = element('ul');
  list.append(...rows.map(({ name, chance: share, bad }) => {
    const item = element('li');
    item.append(element('span', name), element('b', percent(share)), bar(share, bad ? 'bad' : ''));
    return item;
  }));
  return list;
}

/** The odds behind a choice: how its hand and crib may count, or what the opponent may play next. */
function breakdown(choice) {
  const box = element('div', '', 'breakdown');
  if (choice.throw) {
    const rows = (part) => bars(handBars(part.chances).filter(([, share]) => share >= 0.0005).map(([name, share]) => ({ name: `${name} points`, chance: share })));
    const most = Math.max(...choice.hand.starters);
    const cuts = element('div', '', 'cuts');
    cuts.append(...choice.hand.starters.map((points, rank) => {
      const cut = element('span', rankName(RANKS[rank]), points === most ? 'top-cut' : '');
      cut.append(element('b', points));
      return cut;
    }));
    box.append(element('h3', 'If the starter is, your hand counts'), cuts, element('h3', `Your hand, ${average(choice.hand.average)} on average`), rows(choice.hand));
    box.append(element('h3', `${choice.my_crib ? 'Your' : 'Opponent’s'} crib, ${average(choice.crib.average)} on average`), rows(choice.crib));
  } else if (choice.replies.length) {
    box.append(element('h3', 'What the opponent plays next'), bars(replyBars(choice).map((row) => ({ ...row, bad: row.scores }))));
  } else box.append(element('p', 'The opponent can’t play after this card.', 'note'));
  box.append(element('h3', 'Average points'));
  const table = element('table');
  for (const pair of facts(choice)) {
    const row = element('tr');
    row.append(...pair.map((cell) => element('td', cell)));
    table.append(row);
  }
  box.append(table);
  return box;
}

const pointsLost = (lost) => `${(100 * lost).toFixed(1)} points`;

function drawFeedback() {
  const { feedback } = state;
  show('feedback', feedback);
  if (!feedback) return;
  const parts = [`You chose: ${describe(feedback.chosen)}. `];
  if (feedback.only) parts.push('It was the only choice.');
  else if (!feedback.lost) parts.push(element('b', 'Best move.'));
  else {
    parts.push(element('b', `That cost ${pointsLost(feedback.lost)} of win chance.`));
    parts.push(` Best was: ${describe(feedback.best)} (${percent(feedback.best.win)}). ${feedback.why}`);
  }
  $('feedback').replaceChildren(...parts);
}

function drawCounts() {
  const { counts, deal } = view;
  show('counts', counts.length);
  $('counts').replaceChildren(...counts.map(({ seat, crib, cards, parts, points }) => {
    const item = element('li');
    const row = element('div');
    row.append(...cards.slice().sort(byRank).map((name) => card(name, 'span', 'small')), card(deal.starter, 'span', 'small cut'));
    const text = parts.map(([name, value]) => `${name} ${value}`).join(', ') || 'Nothing scores';
    item.append(element('span', `${seat ? 'Opponent’s' : 'Your'} ${crib ? 'crib' : 'hand'}`), element('b', points), row, element('p', text));
    return item;
  }));
}

function drawLog() {
  show('played', view.log.length);
  $('log').replaceChildren(...view.log.map((played) => {
    const item = element('li', '', played.ends ? 'ends' : '');
    const points = played.points ? `. ${pointWord(played.points)} for ${played.for.join(', ')}` : '';
    item.append(element('span', played.seat ? 'Opponent' : 'You'), element('span', `${cardName(played.card)} makes ${played.count}${points}`));
    return item;
  }));
}

function drawRecord() {
  const tile = (title, counted) => {
    const { count, best, share, lost } = summary(counted);
    const box = element('p', title);
    box.append(element('b', count ? `${Math.round(100 * share)}%` : 'None yet'));
    box.append(count ? `${best} of ${count} best, ${(100 * lost).toFixed(1)} points given away` : '');
    return box;
  };
  $('tally').replaceChildren(tile('Best move showing', state.record.shown), tile('Best move hidden', state.record.hidden));
  $('mistakes').replaceChildren(...state.record.mistakes.map(({ position, lost, chosen: made, best }) => {
    const item = element('li');
    const hand = position.hands[0].slice().sort(byRank).map(cardName).join(' ');
    const again = element('button', 'Retry');
    again.onclick = () => start({ op: 'look', deal: position });
    item.append(element('span', `Holding ${hand}: ${describe(made)}. Best: ${describe(best)}. Cost ${pointsLost(lost)}.`), again);
    return item;
  }));
}

function draw() {
  const { phase, scores, deal } = view;
  $('my-total').textContent = scores[0];
  $('their-total').textContent = scores[1];
  $('turn').textContent = phase === 'over' ? 'Game over' : `${deal.dealer === 0 ? 'You deal' : 'Opponent deals'}`;
  $('chance').textContent = chance === null || phase === 'over' ? '' : `Your chance: ${percent(chance)}`;
  $('hide').checked = state.hide;
  drawBoard();
  drawTable();
  drawActions();
  drawAdvice();
  drawFeedback();
  drawCounts();
  drawLog();
  drawRecord();
}

/** Starts from a new position, keeping the record. */
async function start(request) {
  const old = [view, state, chance];
  view = null;
  chance = null;
  const { scores } = request.deal ?? request;
  state = { ...state, feedback: null, behind: [...scores] };
  try {
    await run(request);
    scrollTo({ top: 0 });
  } catch (error) {
    [view, state, chance] = old;
    throw error;
  }
}

function newGame() {
  state.first = 1 - state.first;
  $('new').textContent = 'New game';
  return start({ op: 'deal', scores: [0, 0], dealer: state.first, seed: seed() });
}

async function open() {
  if (!state.deal) return newGame();
  try {
    return await run({ op: 'look', deal: state.deal });
  } catch (error) {
    if (!(error instanceof Refused)) throw error;
    state = fresh();
    return newGame();
  }
}

$('go').onclick = () => {
  if (view.phase === 'over') newGame();
  else if (view.phase === 'counted') {
    state.feedback = null;
    run({ op: 'next', deal: state.deal, seed: seed() });
  } else if (chosen()) choose(chosen());
};
$('pick').onclick = () => { if (choices) choose(choices[0]); };
$('reveal').onclick = () => { revealed = true; draw(); };
$('hide').onchange = () => {
  state.hide = $('hide').checked;
  save();
  if (view) draw();
};
$('new').onclick = () => {
  const midGame = view && view.phase !== 'over' && view.scores.some((score) => score > 0);
  if (midGame && $('new').textContent === 'New game') {
    $('new').textContent = 'Tap again to start over';
    setTimeout(() => { $('new').textContent = 'New game'; }, 4000);
    return;
  }
  if (view) newGame();
};

let practised = [];
$('pick-cards').append(...[...RANKS].flatMap((rank) => [...'CDHS'].map((suit) => {
  const name = rank + suit;
  const button = element('button', cardName(name), isRed(name) ? 'red' : '');
  button.type = 'button';
  button.dataset.card = name;
  button.setAttribute('aria-label', spokenName(name));
  button.setAttribute('aria-pressed', false);
  button.onclick = () => {
    if (practised.includes(name)) practised = practised.filter((other) => other !== name);
    else if (practised.length < 6) practised = [...practised, name];
    button.setAttribute('aria-pressed', practised.includes(name));
  };
  return button;
})));
$('practise').querySelector('form').onsubmit = (event) => {
  event.preventDefault();
  const scores = [Number($('my-score').value), Number($('their-score').value)];
  let problem = '';
  if (practised.length !== 6) problem = `Pick six cards. You have ${practised.length}.`;
  else if (!scores.every((score) => Number.isInteger(score) && score >= 0 && score <= 120)) problem = 'Scores are whole numbers from 0 to 120.';
  $('practise-problem').textContent = problem;
  show('practise-problem', problem);
  if (!problem) start({ op: 'deal', scores, dealer: $('i-deal').checked ? 0 : 1, seed: seed(), hand: practised });
};

open();
