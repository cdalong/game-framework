import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { after, before, test } from 'node:test';
import { chromium } from 'playwright';
import { openCoach } from '../page/coach.js';
import { read, turnStart } from './built.js';

const TYPES = { html: 'text/html', js: 'text/javascript', wasm: 'application/wasm', txt: 'text/plain' };
const KEY = 'dice-trainer';
let server, browser, address;

before(async () => {
  server = createServer(async (request, response) => {
    const path = request.url === '/' ? 'index.html' : request.url.slice(1);
    try {
      const body = await read(path);
      response.writeHead(200, { 'content-type': TYPES[path.split('.').pop()] }).end(body);
    } catch {
      response.writeHead(404).end();
    }
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  address = `http://127.0.0.1:${server.address().port}/`;
  browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL });
});

after(async () => {
  await browser?.close();
  server.close();
});

/** Opens the page on a phone, from a saved game if one is given. Fails the test on any page error. */
async function open(t, saved, prepare = async () => {}) {
  const context = await browser.newContext({ viewport: { width: 360, height: 740 }, hasTouch: true, isMobile: true });
  t.after(() => context.close());
  const page = await context.newPage();
  page.setDefaultTimeout(5000);
  page.errors = [];
  page.on('pageerror', (error) => page.errors.push(error.message));
  await page.route(/fonts\./, (route) => route.abort());
  await prepare(page);
  await page.clock.install();
  if (saved) {
    await page.addInitScript(([key, value]) => {
      if (!localStorage.getItem(key)) localStorage.setItem(key, value);
    }, [KEY, JSON.stringify(saved)]);
  }
  await page.goto(address);
  return page;
}

const rolled = (roll, scores = [4200, 5100], turn_points = 0) => ({
  position: { ...turnStart(scores), roll, turn_points, dice: roll.reduce((a, b) => a + b) },
});
const text = (page, id) => page.locator(`#${id}`).innerText();
const tap = async (page, ...faces) => {
  for (const face of faces) await page.locator(`#dice button[aria-pressed=false][data-face="${face}"]`).first().tap();
};
const saved = (page) => page.evaluate((key) => JSON.parse(localStorage.getItem(key)), KEY);

test('the best move shows before choosing, and following it is praised', async (t) => {
  const page = await open(t, rolled([2, 0, 1, 1, 1, 1]));
  await page.locator('#advice', { hasText: 'Keep 1, roll 5 dice' }).waitFor();
  assert.match(await text(page, 'advice'), /41\.1%/);
  assert.equal(await page.locator('#dice .best').count(), 1);
  await tap(page, 1);
  await page.locator('#roll', { hasText: 'Roll 5 dice' }).tap();
  await page.locator('#feedback', { hasText: 'Best move' }).waitFor();
  assert.deepEqual((await saved(page)).record.shown, { count: 1, best: 1, lost: 0 });
  assert.deepEqual(page.errors, []);
});

test('a worse move says what it cost', async (t) => {
  const page = await open(t, rolled([2, 0, 1, 1, 1, 1]));
  await tap(page, 1, 1);
  await page.locator('#roll').tap();
  await page.locator('#feedback', { hasText: '0.6 points' }).waitFor();
  assert.match(await text(page, 'feedback'), /Keep 1, roll 5 dice/);
});

test('the best move stays hidden until a choice is made', async (t) => {
  const page = await open(t, { ...rolled([2, 0, 1, 1, 1, 1]), hide: true });
  await page.locator('#dice button').first().waitFor();
  assert.doesNotMatch(await page.locator('body').innerText(), /Keep 1, roll 5/);
  assert.equal(await page.locator('#dice .best').count(), 0);
  await tap(page, 1, 1);
  await page.locator('#roll').tap();
  await page.locator('#feedback', { hasText: 'Keep 1, roll 5 dice' }).waitFor();
  assert.equal((await saved(page)).record.hidden.count, 1);
});

test('the best move is explained, with its chances', async (t) => {
  const page = await open(t, rolled([2, 0, 1, 1, 1, 1]));
  await page.locator('#why', { hasText: 'Banking 250 now wins' }).waitFor();
  assert.match(await text(page, 'why'), /This roll loses the turn\s*7\.7%/);
  assert.match(await text(page, 'why'), /Rolling 4 dice loses it/);
  await page.locator('#all > summary').tap();
  await page.locator('#options details').nth(1).locator('summary').tap();
  await page.locator('#options details[open]', { hasText: 'Average bank otherwise' }).waitFor();
  await tap(page, 1, 1);
  await page.locator('#roll').tap();
  await page.locator('#feedback', { hasText: 'Rolling 5 dice loses the turn' }).waitFor();
  assert.deepEqual(page.errors, []);
});

test('the reason stays hidden with the best move', async (t) => {
  const page = await open(t, { ...rolled([2, 0, 1, 1, 1, 1]), hide: true });
  await page.locator('#reveal').waitFor();
  assert.ok(await page.locator('#why').isHidden());
  await page.locator('#reveal').tap();
  await page.locator('#why', { hasText: 'Banking 250 now wins' }).waitFor();
});

test('only dice that score can be kept', async (t) => {
  const page = await open(t, rolled([2, 0, 1, 1, 1, 1]));
  await tap(page, 3);
  await page.locator('#hint', { hasText: 'don’t all score' }).waitFor();
  assert.ok(await page.locator('#roll').isDisabled());
  assert.ok(await page.locator('#bank').isDisabled());
});

test('getting on the board is explained', async (t) => {
  const page = await open(t, rolled([1, 2, 1, 1, 0, 1], [0, 0]));
  await tap(page, 1);
  await page.locator('#hint', { hasText: '1,000' }).waitFor();
  assert.ok(await page.locator('#bank').isDisabled());
  assert.ok(await page.locator('#roll').isEnabled());
});

test('dice worth the same as the listed ones can be kept', async (t) => {
  const page = await open(t, rolled([1, 3, 0, 0, 2, 0]));
  await tap(page, 1, 5, 5);
  assert.ok(await page.locator('#bank', { hasText: 'Bank 200' }).isEnabled());
});

test('reloading keeps the same roll', async (t) => {
  const page = await open(t);
  await page.locator('#roll').tap();
  await page.waitForFunction((key) => JSON.parse(localStorage.getItem(key))?.faces?.length === 6, KEY);
  const before = (await saved(page)).faces;
  await page.reload();
  await page.locator('#dice').waitFor();
  assert.deepEqual((await saved(page)).faces, before);
});

test('two quick taps act once', async (t) => {
  const page = await open(t, rolled([2, 0, 1, 1, 1, 1]));
  await tap(page, 1);
  await page.locator('#roll').evaluate((button) => { button.click(); button.click(); });
  await page.locator('#feedback', { hasText: 'Best move' }).waitFor();
  assert.equal((await saved(page)).record.shown.count, 1);
});

test('a lost connection offers another try, with the same dice', async (t) => {
  let offline = true;
  const page = await open(t, rolled([2, 0, 1, 1, 1, 1]), (p) =>
    p.route(/steals/, (route) => (offline ? route.abort() : route.continue())));
  const again = page.locator('#problem button');
  await again.waitFor();
  offline = false;
  await again.tap();
  await page.locator('#advice', { hasText: 'Keep 1, roll 5 dice' }).waitFor();
  assert.ok(await page.locator('#problem').isHidden());
});

test('losing the connection on the roll after a choice says so', async (t) => {
  const start = rolled([1, 0, 1, 0, 0, 0], [4200, 5100], 400);
  // A lost turn needs the saved play for the other player's side.
  const coach = await openCoach(read);
  const after = { ...start.position, roll: null, turn_points: 500, dice: 1 };
  let seed = [0, 1];
  while ((await coach.ask({ op: 'roll', position: after, seed })).result === 'scored') seed = [seed[0] + 1, 1];

  let offline = true;
  const page = await open(t, { ...start, seed }, (p) =>
    p.route(/steals-4200/, (route) => (offline ? route.abort() : route.continue())));
  await tap(page, 1);
  await page.locator('#roll').tap();
  await page.locator('#problem button').waitFor();
  offline = false;
  await page.locator('#problem button').tap();
  await page.locator('#hint', { hasText: 'You lose 500 points' }).waitFor();
  assert.equal((await saved(page)).record.shown.count, 1);
});

test('an offer to steal is coached', async (t) => {
  const page = await open(t, { position: { ...turnStart([4200, 5100]), offer: { points: 900, dice: 3 } } });
  await page.locator('#advice', { hasText: 'Steal 900, roll 3 dice' }).waitFor();
  await page.locator('#fresh').tap();
  await page.locator('#feedback', { hasText: 'Steal 900' }).waitFor();
});

test('a lost turn shows the dice before the opponent plays', async (t) => {
  // At 9,950 a single die loses the turn unless it is a 5.
  const position = { ...turnStart([9900, 5100]), turn_points: 50, dice: 1 };
  const page = await open(t, { position, seed: [1, 1] });
  for (let seed = 1; seed < 30; seed++) {
    await page.evaluate(([key, value]) => localStorage.setItem(key, value), [KEY, JSON.stringify({ position, seed: [seed, 1] })]);
    await page.reload();
    await page.locator('#roll').tap();
    await page.waitForFunction((key) => JSON.parse(localStorage.getItem(key)).faces.length === 1, KEY);
    if ((await saved(page)).lost) break;
  }
  await page.locator('#hint', { hasText: 'lose' }).waitFor();
  await page.clock.runFor(5000);
  assert.equal((await saved(page)).theirs.length, 0, 'the opponent waits');
  await page.locator('#continue').tap();
  await page.clock.runFor(2000);
  assert.ok((await saved(page)).theirs.length > 0);
});

test('any possible position can be practised', async (t) => {
  const page = await open(t);
  await page.locator('#practise summary').tap();
  const fill = async (values) => {
    for (const [id, value] of Object.entries(values)) await page.locator(`#${id}`).fill(String(value));
    await page.locator('#practise button[type=submit]').tap();
  };
  await fill({ 'my-score': 950, 'their-score': 5000, 'turn-points': 300, 'dice-left': 2 });
  await page.locator('#practise-problem', { hasText: 'Scores are 0, or from 1,000' }).waitFor();
  await fill({ 'my-score': 10000 });
  await page.locator('#practise-problem', { hasText: 'already won' }).waitFor();
  await fill({ 'my-score': 4000 });
  await page.locator('#roll', { hasText: 'Roll 2 dice' }).waitFor();
  assert.deepEqual((await saved(page)).position.scores, [4000, 5000]);
});

test('a broken saved game starts a new one', async (t) => {
  const page = await open(t, { position: turnStart([75, 12]) });
  await page.locator('#roll', { hasText: 'Roll 6 dice' }).waitFor();
  assert.deepEqual((await saved(page)).position.scores, [0, 0]);
});

test('a whole game can be played by following the advice', async (t) => {
  const page = await open(t);
  for (let step = 0; step < 1500; step++) {
    const action = await page.evaluate(() => {
      const visible = (id) => { const e = document.getElementById(id); return e && !e.hidden && e.offsetParent && !e.disabled ? e : null; };
      if (visible('again')) return 'over';
      if (visible('continue')) { visible('continue').click(); return 'on'; }
      if (visible('pick')) {
        visible('pick').click();
        document.querySelector('#actions .best:not(:disabled)').click();
        return 'on';
      }
      const offered = document.querySelector('#actions .best:not(:disabled)');
      if (offered?.offsetParent) { offered.click(); return 'on'; }
      if (visible('roll')) { visible('roll').click(); return 'on'; }
      return 'wait';
    });
    if (action === 'over') break;
    await page.clock.runFor(1000);
    const width = await page.evaluate(() => document.documentElement.scrollWidth);
    assert.ok(width <= 360, `the page is ${width} wide`);
  }
  assert.match(await text(page, 'hint'), /win/i);
  const { record } = await saved(page);
  assert.ok(record.shown.count > 3);
  assert.equal(record.shown.best, record.shown.count);
  assert.deepEqual(page.errors, []);
});
