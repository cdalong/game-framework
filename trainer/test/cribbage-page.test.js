import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { after, before, test } from 'node:test';
import { chromium } from 'playwright';

const built = new URL('../../results/cribbage-trainer/', import.meta.url);
const TYPES = { html: 'text/html', js: 'text/javascript', wasm: 'application/wasm' };
const KEY = 'cribbage-trainer';
let server, browser, address;

before(async () => {
  server = createServer(async (request, response) => {
    const path = request.url === '/' ? 'index.html' : request.url.slice(1);
    try {
      const body = await readFile(new URL(path, built));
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

/** Opens the page on a phone, from a saved game if one is given. */
async function open(t, saved) {
  const context = await browser.newContext({ viewport: { width: 360, height: 740 }, hasTouch: true, isMobile: true });
  t.after(() => context.close());
  const page = await context.newPage();
  page.setDefaultTimeout(10000);
  page.errors = [];
  page.on('pageerror', (error) => page.errors.push(error.message));
  await page.route(/fonts\./, (route) => route.abort());
  await page.addInitScript(([key, value]) => {
    window.trainerPace = 0;
    if (value && !localStorage.getItem(key)) localStorage.setItem(key, value);
  }, [KEY, saved && JSON.stringify(saved)]);
  await page.goto(address);
  return page;
}

/** The player is seat 0, and the opponent deals. */
const deal = (more = {}) => ({
  deal: {
    scores: [10, 20], dealer: 1,
    hands: [['5H', '6S', '7C', 'QD', '2H', 'KS'], ['AH', '3S', '8C', '9D', 'QH', 'QS']],
    thrown: [null, null], starter: null, plays: [], ...more,
  },
});
const playing = (more) => deal({ thrown: [['2H', 'KS'], ['QH', 'QS']], starter: '4H', ...more });
const text = (page, id) => page.locator(`#${id}`).innerText();
const saved = (page) => page.evaluate((key) => JSON.parse(localStorage.getItem(key)), KEY);
const tap = async (page, ...cards) => {
  for (const card of cards) await page.locator(`#hand button[data-card="${card}"]`).tap();
};

test('the best throw shows with the reasons and the odds', async (t) => {
  const page = await open(t, deal());
  await page.locator('#advice', { hasText: 'Throw Q♦' }).waitFor();
  assert.match(await text(page, 'advice'), /K♠.*/s);
  assert.equal(await page.locator('#hand .best').count(), 2);
  const why = await text(page, 'why');
  for (const part of ['Your hand', 'Opponent’s crib', 'averages', 'If the starter is']) assert.ok(why.includes(part), `no ${part} in ${why}`);
  await tap(page, 'QD', 'KS');
  await page.locator('#go', { hasText: 'opponent’s crib' }).tap();
  await page.locator('#feedback', { hasText: 'Best move' }).waitFor();
  await page.waitForFunction((key) => JSON.parse(localStorage.getItem(key)).deal.starter, KEY);
  assert.equal((await saved(page)).record.shown.best, 1);
  assert.deepEqual(page.errors, []);
});

test('a worse throw says what it cost and why', async (t) => {
  const page = await open(t, deal());
  await page.locator('#advice', { hasText: 'Throw Q♦' }).waitFor();
  await tap(page, '5H', '6S');
  await page.locator('#go').tap();
  await page.locator('#feedback', { hasText: 'That cost' }).waitFor();
  assert.match(await text(page, 'feedback'), /hand averages/);
  assert.equal(await page.locator('#mistakes li').count(), 1);
  await page.locator('#mistakes button').tap();
  await page.locator('#advice', { hasText: 'Throw Q♦' }).waitFor();
  assert.equal((await saved(page)).deal.thrown[0], null);
});

test('the best move stays hidden until a choice is made', async (t) => {
  const page = await open(t, { ...deal(), hide: true });
  await page.locator('#advice', { hasText: 'Hidden until you choose' }).waitFor();
  assert.equal(await page.locator('#hand .best').count(), 0);
  assert.ok(await page.locator('#why').isHidden());
  await tap(page, '5H', '6S');
  await page.locator('#go').tap();
  await page.locator('#feedback', { hasText: 'Throw Q♦' }).waitFor();
  assert.equal((await saved(page)).record.hidden.count, 1);
});

test('the opponent’s cards are never on the page before they are played', async (t) => {
  const page = await open(t, playing());
  await page.locator('#advice', { hasText: 'Play' }).waitFor();
  const html = await page.locator('main').innerHTML();
  assert.ok(html.includes('data-card="QD"'));
  for (const card of ['AH', '3S', '8C', '9D']) assert.ok(!html.includes(`data-card="${card}"`), card);
  assert.equal(await page.locator('#theirs-left .back').count(), 4);
  assert.equal(await page.locator('#pile .card').count(), 0);
});

test('a card is explained by what the opponent may play next', async (t) => {
  const page = await open(t, playing());
  await page.locator('#advice', { hasText: 'Play' }).waitFor();
  const why = await text(page, 'why');
  assert.ok(why.includes('What the opponent plays next'), why);
  assert.ok(why.includes('Opponent scores next'), why);
});

test('only cards that fit under 31 can be played', async (t) => {
  // 7 15 21 24 29, and the opponent's ace makes 30. Then 10 to the queen.
  const page = await open(t, playing({ plays: ['QD', '9D', '5H', '3S'] }));
  // At 27 the six and seven don't fit, so the opponent goes on, and the player leads.
  await page.waitForFunction((key) => JSON.parse(localStorage.getItem(key)).deal.plays.length > 4, KEY);
  await page.locator('#hand button:not(:disabled)').first().waitFor();
  assert.match(await text(page, 'log'), /go/);
});

test('counting shows each hand, then the next deal begins', async (t) => {
  const page = await open(t, playing({ plays: ['7C', '8C', '6S', '3S', '5H', 'AH', 'QD', '9D'] }));
  await page.locator('#counts li').nth(2).waitFor();
  const counts = await text(page, 'counts');
  for (const part of ['Your hand', 'Opponent’s hand', 'Opponent’s crib', 'Fifteens 4', 'Runs 4']) assert.ok(counts.includes(part), counts);
  await page.locator('#go', { hasText: 'Next deal' }).tap();
  await page.waitForFunction((key) => JSON.parse(localStorage.getItem(key)).deal.dealer === 0, KEY);
  await page.locator('#advice', { hasText: 'Throw' }).waitFor();
});

test('a hand can be practised', async (t) => {
  const page = await open(t);
  await page.locator('#practise summary').tap();
  await page.locator('#my-score').fill('115');
  await page.locator('#their-score').fill('112');
  await page.locator('#practise button[type=submit]').tap();
  await page.locator('#practise-problem', { hasText: 'six cards' }).waitFor();
  for (const card of ['5H', '5S', '5C', 'JD', '2C', '9H']) await page.locator(`#pick-cards button[data-card="${card}"]`).tap();
  await page.locator('#i-deal').check();
  await page.locator('#practise button[type=submit]').tap();
  await page.locator('#my-total', { hasText: '115' }).waitFor();
  const now = await saved(page);
  assert.deepEqual([now.deal.scores, now.deal.dealer], [[115, 112], 0]);
  assert.deepEqual([...now.deal.hands[0]].sort(), ['2C', '5C', '5H', '5S', '9H', 'JD']);
});

test('a broken saved game starts a new one', async (t) => {
  const page = await open(t, deal({ scores: [300, 0] }));
  await page.locator('#hand button').first().waitFor();
  assert.deepEqual((await saved(page)).deal.scores, [0, 0]);
});

test('a whole game can be played by following the advice', async (t) => {
  const page = await open(t);
  let last = '';
  for (let step = 0; step < 400; step++) {
    const ready = page.locator('#pick:not([hidden]), #go[data-does=next], #go[data-does=again]').filter({ visible: true }).first();
    await ready.waitFor();
    last = await ready.getAttribute('data-does') ?? 'pick';
    const width = await page.evaluate(() => document.documentElement.scrollWidth);
    assert.ok(width <= 360, `the page is ${width} wide`);
    if (last === 'again') break;
    const before = JSON.stringify((await saved(page)).deal);
    await ready.tap();
    await page.waitForFunction(([key, old]) => JSON.stringify(JSON.parse(localStorage.getItem(key)).deal) !== old, [KEY, before]);
  }
  assert.equal(last, 'again');
  assert.match(await text(page, 'hint'), /win/i);
  const { record } = await saved(page);
  assert.ok(record.shown.count > 15);
  assert.equal(record.shown.best, record.shown.count);
  assert.deepEqual(page.errors, []);
});
