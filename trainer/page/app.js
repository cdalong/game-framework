/** The page. It draws what the coach says, and never works out rules or odds itself. */

import { openCoach, Refused } from './coach.js';
import { cost, emptyRecord, isBest, note, summary } from './record.js';
import { compare, endings, facts, rivals } from './why.js';
import { describe, diceWord, faces, findChoice, percent, points } from './words.js';

const KEY = 'dice-trainer';
const TARGET = 10000;
/** How long each step of the opponent's turn stays up, in milliseconds. */
const PACE = 1000;
const $ = (id) => document.getElementById(id);
const show = (id, on) => { $(id).hidden = !on; };

const turnStart = (current = 0) => ({
  scores: [0, 0], current, turn_points: 0, dice: 6, roll: null, offer: null,
});

/** Everything that survives a reload. */
const fresh = (starter = 0) => ({
  position: turnStart(starter),
  starter,
  /** The dice on the table, in the order shown. */
  faces: [],
  /** Why the player's last roll lost the turn, until they carry on. */
  lost: null,
  /** Kept until the roll it is for has worked, so that trying again gives the same dice. */
  seed: null,
  /** The opponent's latest turn, step by step. */
  theirs: [],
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
let coach;
/** The coach's view of `state.position`. */
let view = null;
let selected = new Set();
let revealed = false;
let busy = false;
let timer;

async function read(path) {
  const response = await fetch(path);
  if (!response.ok) throw new Error(`${path}: ${response.status}`);
  return new Uint8Array(await response.arrayBuffer());
}

/**
 * Runs one step at a time, and then the step it returns, if any. If one fails, nothing has changed
 * since the step before, and the player can try it again.
 */
async function run(step) {
  if (busy) return;
  busy = true;
  clearTimeout(timer);
  let next;
  try {
    next = await step();
    show('problem', false);
  } catch (error) {
    console.error(error);
    $('problem').firstElementChild.textContent = 'The answers didn’t load. Check your connection.';
    $('problem').querySelector('button').onclick = () => run(step);
    show('problem', true);
    busy = false;
    return;
  }
  busy = false;
  save();
  draw();
  if (next) {
    await run(next);
  } else if (view.position.current === 1 && view.phase !== 'over' && !state.lost) {
    timer = setTimeout(() => run(opponentStep), PACE);
  }
}

function moveTo(reply) {
  view = reply;
  state.position = reply.position;
  selected = new Set();
  revealed = false;
}

function shuffled(list) {
  const result = [...list];
  for (let i = result.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [result[i], result[j]] = [result[j], result[i]];
  }
  return result;
}

async function rollDice(position) {
  state.seed ??= [...crypto.getRandomValues(new Uint32Array(2))];
  save();
  const reply = await coach.ask({ op: 'roll', position, seed: state.seed });
  state.seed = null;
  state.faces = shuffled(faces(reply.rolled));
  $('dice').classList.remove('rolling');
  void $('dice').offsetWidth;
  $('dice').classList.add('rolling');
  return reply;
}

async function roll() {
  const before = state.position;
  const reply = await rollDice(before);
  if (reply.result !== 'scored') state.lost = { result: reply.result, points: before.turn_points };
  moveTo(reply);
}

const counts = () => {
  const result = [0, 0, 0, 0, 0, 0];
  for (const index of selected) result[state.faces[index] - 1] += 1;
  return result;
};

/** Makes the player’s choice, says how good it was, and goes on to roll if that is what they chose. */
async function choose(kind) {
  const dice = counts();
  const { choices, position } = view;
  const choice = view.phase === 'offer' ? choices.find((c) => c.kind === kind) : findChoice(choices, kind, dice);
  const reply = await coach.ask({ op: 'act', position, kind, dice });
  const hidden = state.hide && !revealed;
  state.record = note(state.record, { choices, choice, hidden, position });
  const lost = cost(choices, choice);
  const move = (one) => ({ choice: one, detail: coach.explain(position, choices.indexOf(one)) });
  const why = lost ? compare(move(choices[0]), move(choice)) : '';
  const chosen = choice.dice.length ? { ...choice, dice: [dice] } : choice;
  state.feedback = { chosen, best: choices[0], lost, why, only: choices.length === 1 };
  moveTo(reply);
  state.theirs = [];
  return reply.phase === 'roll' && reply.position.current === 0 ? roll : null;
}

async function opponentStep() {
  const { phase, position, choices } = view;
  if (phase === 'roll') {
    const reply = await rollDice(position);
    const step = { faces: state.faces, text: '' };
    if (reply.result !== 'scored') step.text = `${lostWords(reply.result)} Turn lost.`;
    state.theirs = [...state.theirs, step];
    moveTo(reply);
    return;
  }
  const best = choices[0];
  const reply = await coach.ask({ op: 'act', position, kind: best.kind, dice: best.dice[0] });
  const step = phase === 'offer' ? { faces: [] } : state.theirs.at(-1);
  const done = { ...step, kept: best.dice[0], text: `${describe(best)}. ${percent(best.win)} to win.` };
  state.theirs = phase === 'offer' ? [done] : [...state.theirs.slice(0, -1), done];
  moveTo(reply);
}

const lostWords = (result) =>
  result === 'nothing' ? 'Nothing scores.' : `The scoring dice go past ${points(TARGET)}.`;

/** Which of the dice on the table make up `kept`. */
function marked(list, kept) {
  const left = [...(kept ?? [])];
  return list.map((face) => (left[face - 1] > 0 ? Boolean(left[face - 1]--) : false));
}

const PIPS = { 1: [5], 2: [1, 9], 3: [1, 5, 9], 4: [1, 3, 7, 9], 5: [1, 3, 5, 7, 9], 6: [1, 3, 4, 6, 7, 9] };

function die(face, tag = 'span') {
  const element = document.createElement(tag);
  element.className = 'die';
  for (const place of face ? PIPS[face] : []) {
    const pip = document.createElement('i');
    pip.style.gridArea = `${Math.ceil(place / 3)} / ${((place - 1) % 3) + 1}`;
    element.append(pip);
  }
  if (!face) element.classList.add('blank');
  return element;
}

function element(tag, text, className = '') {
  const result = document.createElement(tag);
  result.textContent = text;
  result.className = className;
  return result;
}

const yourChoice = () => view.position.current === 0 && !state.lost && ['choose', 'offer'].includes(view.phase);
const answerShown = () => yourChoice() && (!state.hide || revealed);

function drawDice() {
  const tray = $('dice');
  const { phase, position } = view;
  const mine = position.current === 0;
  if (phase === 'over' || state.lost) {
    tray.replaceChildren(...state.faces.map((face) => die(face)));
    if (state.lost) for (const d of tray.children) d.classList.add('dull');
    return;
  }
  if (!mine) {
    const step = state.theirs.at(-1);
    if (step?.faces.length) {
      const kept = marked(step.faces, step.kept);
      tray.replaceChildren(...step.faces.map((face, index) => {
        const d = die(face);
        d.classList.toggle('kept', kept[index]);
        return d;
      }));
      return;
    }
  }
  if (phase !== 'choose' || !mine) {
    const count = phase === 'offer' ? position.offer.dice : position.dice;
    tray.replaceChildren(...Array.from({ length: count }, () => die(0)));
    return;
  }
  const best = marked(state.faces, answerShown() ? view.choices[0].dice[0] : null);
  tray.replaceChildren(...state.faces.map((face, index) => {
    const d = die(face, 'button');
    d.dataset.face = face;
    d.setAttribute('aria-label', `${face}${best[index] ? ', in the best move' : ''}`);
    d.setAttribute('aria-pressed', selected.has(index));
    d.classList.toggle('best', best[index]);
    d.onclick = () => {
      if (!selected.delete(index)) selected.add(index);
      tray.classList.remove('rolling');
      draw();
      $('dice').children[index].focus({ preventScroll: true });
    };
    return d;
  }));
}

function drawActions() {
  const { phase, position, choices } = view;
  const mine = position.current === 0 && !state.lost;
  const choosing = mine && phase === 'choose';
  const offered = mine && phase === 'offer';
  show('bank', choosing);
  show('roll', choosing || (mine && phase === 'roll'));
  show('steal', offered);
  show('fresh', offered);
  show('continue', Boolean(state.lost));
  show('again', phase === 'over');
  $('roll').classList.toggle('wide', !choosing);
  let hint = '';
  const best = answerShown() ? choices[0] : null;
  for (const id of ['bank', 'roll', 'steal', 'fresh']) $(id).classList.remove('best');

  if (choosing) {
    const dice = counts();
    const bank = findChoice(choices, 'bank', dice);
    const again = findChoice(choices, 'roll', dice);
    const either = bank ?? again;
    $('bank').disabled = !bank;
    $('roll').disabled = !again;
    $('bank').textContent = bank ? `Bank ${points(bank.turn_points)}` : 'Bank';
    $('roll').textContent = again ? `Roll ${diceWord(again.dice_left)}` : 'Roll';
    $('bank').classList.toggle('best', Boolean(bank && bank === best));
    $('roll').classList.toggle('best', Boolean(again && again === best));
    if (!selected.size) hint = 'Tap the dice you want to keep.';
    else if (!either) hint = 'Those dice don’t all score.';
    else if (!bank) hint = `${points(either.turn_points)} so far. Your first bank has to be 1,000 or more.`;
    else if (position.scores[0] + bank.turn_points === TARGET) hint = 'Bank this to win.';
    else hint = `${points(either.turn_points)} this turn.`;
  } else if (offered) {
    const { offer } = position;
    $('steal').textContent = `Steal, roll ${diceWord(offer.dice)}`;
    $('fresh').textContent = 'Start fresh, roll 6';
    for (const id of ['steal', 'fresh']) $(id).classList.toggle('best', best?.kind === id);
    hint = `You can steal ${points(offer.points)} points with ${diceWord(offer.dice)} left.`;
  } else if (state.lost) {
    hint = `${lostWords(state.lost.result)} You lose ${state.lost.points ? `${points(state.lost.points)} points` : 'the turn'}.`;
  } else if (phase === 'over') {
    hint = view.winner === 0 ? 'You win!' : 'The opponent wins.';
  } else if (mine) {
    $('roll').disabled = false;
    $('roll').textContent = `Roll ${diceWord(position.dice)}`;
  } else {
    hint = state.theirs.at(-1)?.text || 'The opponent is playing.';
  }
  $('hint').textContent = hint;
}

function drawAdvice() {
  show('advice', yourChoice());
  show('all', answerShown());
  if (!yourChoice()) {
    show('why', false);
    return;
  }
  const shown = answerShown();
  const best = view.choices[0];
  $('advice').querySelector('strong').textContent = shown ? describe(best) : 'Hidden until you choose';
  $('advice').querySelector('span').textContent = shown ? `Best move, ${percent(best.win)} to win` : 'Best move';
  show('pick', shown && view.phase === 'choose');
  show('reveal', !shown);
  drawWhy(shown);
  $('options').replaceChildren(...(shown ? view.choices : []).map((choice, index) => {
    const item = document.createElement('li');
    const more = document.createElement('details');
    const summary = document.createElement('summary');
    summary.append(element('span', describe(choice)), element('b', percent(choice.win)), bar(choice.win));
    more.append(summary);
    // Worked out only when opened, because a long list takes a phone a moment.
    more.ontoggle = () => { if (more.open && more.children.length === 1) more.append(breakdown(index)); };
    item.append(more);
    return item;
  }));
}

function bar(share, className = '') {
  const track = element('u', '', className);
  const fill = document.createElement('i');
  fill.style.width = `${100 * share}%`;
  track.append(fill);
  return track;
}

const explained = (index) => ({ choice: view.choices[index], detail: coach.explain(view.position, index) });

/** How the turn can end after a choice, and the numbers behind its win chance. */
function breakdown(index) {
  const move = explained(index);
  const box = element('div', '', 'breakdown');
  const ends = endings(move.detail, TARGET - view.position.scores[0]);
  if (ends.length) {
    const list = document.createElement('ul');
    list.append(...ends.map(([name, chance]) => {
      const item = document.createElement('li');
      item.append(element('span', name), element('b', percent(chance)), bar(chance, name === 'Turn lost' ? 'lost' : ''));
      return item;
    }));
    box.append(element('h3', 'How your turn ends'), list);
  }
  const table = document.createElement('table');
  for (const pair of facts(move)) {
    const row = document.createElement('tr');
    row.append(...pair.map((cell) => element('td', cell)));
    table.append(row);
  }
  box.append(table);
  return box;
}

function drawWhy(shown) {
  show('why', shown);
  if (!shown) return;
  const reasons = rivals(view.choices).map((index) => {
    const rival = explained(index);
    const text = element('p', '');
    text.append(element('b', `Over “${describe(rival.choice)}”: `), compare(explained(0), rival));
    return text;
  });
  $('reasons').replaceChildren(...(reasons.length ? reasons : [element('p', 'It is the only choice.')]), breakdown(0));
}

const pointsLost = (lost) => {
  const value = 100 * lost;
  return value < 0.1 ? 'less than 0.1 points' : `${value.toFixed(1)} points`;
};

function drawFeedback() {
  const { feedback } = state;
  show('feedback', feedback);
  if (!feedback) return;
  const { chosen, best, lost, why, only } = feedback;
  const parts = [`You chose: ${describe(chosen)}. `];
  if (only) parts.push('It was the only choice.');
  else if (!lost) parts.push(element('b', 'Best move.'));
  else {
    parts.push(element('b', `That cost ${pointsLost(lost)} of win chance.`));
    parts.push(` Best was: ${describe(best)} (${percent(best.win)}). ${why ?? ''}`);
  }
  $('feedback').replaceChildren(...parts);
}

function drawRecord() {
  const tile = (title, counted) => {
    const { count, best, share, lost } = summary(counted);
    const box = document.createElement('p');
    box.append(title, element('b', count ? `${Math.round(100 * share)}%` : 'None yet'));
    box.append(count ? `${best} of ${count} best, ${(100 * lost).toFixed(1)} points given away` : '');
    return box;
  };
  $('tally').replaceChildren(tile('Best move showing', state.record.shown), tile('Best move hidden', state.record.hidden));
  $('mistakes').replaceChildren(...state.record.mistakes.map(({ position, lost, chosen, best }) => {
    const item = document.createElement('li');
    const [me, them] = position.scores;
    const about = `At ${points(me)} to ${points(them)}: ${describe(chosen)}. Best: ${describe(best)}. Cost ${pointsLost(lost)}.`;
    const again = element('button', 'Retry');
    again.onclick = () => run(() => playFrom(position));
    item.append(element('span', about), again);
    return item;
  }));
}

function drawLog() {
  show('theirs', state.theirs.length);
  $('log').replaceChildren(...state.theirs.map((step) => {
    const item = document.createElement('li');
    const row = element('span', '', 'faces');
    const kept = marked(step.faces, step.kept);
    row.append(...step.faces.map((face, index) => {
      const d = die(face);
      d.classList.toggle('kept', kept[index]);
      return d;
    }));
    item.append(row, element('span', step.text || 'Choosing'));
    return item;
  }));
}

function draw() {
  const { position, phase, win } = view;
  $('my-total').textContent = points(position.scores[0]);
  $('their-total').textContent = points(position.scores[1]);
  const mine = state.lost ? true : position.current === 0;
  $('me').classList.toggle('turn', phase !== 'over' && mine);
  $('them').classList.toggle('turn', phase !== 'over' && !mine);
  $('turn').textContent = phase === 'over' ? 'Game over' : `This turn: ${points(state.lost ? 0 : position.turn_points)}`;
  $('chance').textContent = win === null ? '' : `Your chance: ${percent(position.current === 0 ? win : 1 - win)}`;
  $('hide').checked = state.hide;
  drawDice();
  drawActions();
  drawAdvice();
  drawFeedback();
  drawRecord();
  drawLog();
}

/** Starts from a position, keeping the record. */
async function playFrom(position) {
  const reply = await coach.ask({ op: 'look', position });
  const { hide, record, starter } = state;
  state = { ...fresh(starter), hide, record, faces: position.roll ? shuffled(faces(position.roll)) : [] };
  moveTo(reply);
  $('dice').classList.remove('rolling');
  $('new').textContent = 'New game';
  scrollTo({ top: 0 });
}

function newGame() {
  const starter = 1 - state.starter;
  return run(async () => {
    await playFrom(turnStart(starter));
    state.starter = starter;
  });
}

async function open() {
  coach ??= await openCoach(read);
  try {
    moveTo(await coach.ask({ op: 'look', position: state.position }));
    const onTable = faces(state.position.roll ?? []).join();
    if (onTable && [...state.faces].sort().join() !== onTable) state.faces = shuffled(faces(state.position.roll));
  } catch (error) {
    if (!(error instanceof Refused)) throw error;
    state = fresh();
    moveTo(await coach.ask({ op: 'look', position: state.position }));
  }
}

for (const id of ['bank', 'steal', 'fresh']) $(id).onclick = () => run(() => choose(id));
$('roll').onclick = () => run(() => (view.phase === 'roll' ? roll() : choose('roll')));
$('continue').onclick = () => run(async () => { state.lost = null; state.theirs = []; });
$('again').onclick = newGame;
$('new').onclick = () => {
  const midGame = view && view.phase !== 'over' && view.position.scores.some((score) => score > 0);
  if (midGame && $('new').textContent === 'New game') {
    $('new').textContent = 'Tap again to start over';
    setTimeout(() => { $('new').textContent = 'New game'; }, 4000);
    return;
  }
  if (view) newGame();
};
$('hide').onchange = () => {
  state.hide = $('hide').checked;
  save();
  if (view) draw();
};
$('reveal').onclick = () => { revealed = true; draw(); };
$('pick').onclick = () => {
  const best = marked(state.faces, view.choices[0].dice[0]);
  selected = new Set(best.flatMap((kept, index) => (kept ? [index] : [])));
  $('dice').classList.remove('rolling');
  draw();
};
$('practise').querySelector('form').onsubmit = (event) => {
  event.preventDefault();
  if (!coach) return;
  const value = (id) => Number($(id).value);
  const scores = [value('my-score'), value('their-score')];
  const position = { ...turnStart(), scores, turn_points: value('turn-points'), dice: value('dice-left') };
  const problem = (text) => {
    $('practise-problem').textContent = text;
    show('practise-problem', text);
  };
  problem('');
  if (Object.values(position).flat().some((n) => typeof n === 'number' && (!Number.isInteger(n) || n < 0))) {
    problem('Use whole numbers, 0 or more.');
    return;
  }
  if (scores.includes(TARGET)) {
    problem('Someone on 10,000 has already won.');
    return;
  }
  run(async () => {
    try {
      await playFrom(position);
    } catch (error) {
      if (!(error instanceof Refused)) throw error;
      problem(error.message);
    }
  });
};

run(open);
