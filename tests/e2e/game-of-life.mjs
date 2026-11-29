// Plays The Game of Life through real main-screen and phone tabs.
//   node tests/e2e/game-of-life.mjs                # check
//   node tests/e2e/game-of-life.mjs --screenshots  # also refresh docs/games/game-of-life/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/game-of-life' : null;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const t0 = Date.now();
const log = (m) => console.log(`[${((Date.now() - t0) / 1000).toFixed(1)}s] ${m}`);
const has = (p, sel) => p.eval(`!!document.querySelector(${JSON.stringify(sel)})`);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

// Taps whatever decision this phone faces and returns its name. Phones with
// an index pick the first or second option so both routes get used.
const decide = (pick = 0) => `(() => {
  if (document.querySelector('.gl-sent')) return null;
  for (const a of ['route', 'career', 'buy', 'cover', 'invest', 'done', 'play', 'spin']) {
    const bs = [...document.querySelectorAll('[data-a="' + a + '"]:not([disabled])')];
    if (!bs.length) continue;
    (bs[${pick}] || bs[0]).click();
    return a;
  }
  return null;
})()`;

// Every action card text a phone is holding.
const handTexts = (p) => p.eval(`[...document.querySelectorAll('.gl-acard span')].map((x) => x.textContent)`);

// ------------------------------------------------------------ 1. three phones
{
  const s = await startSession({ players: 3, game: 'game-of-life' });
  try {
    const phones = s.phones;
    await phones[0].until(`document.querySelector('[data-a="route"]')`);
    assert.ok((await s.tv.text()).includes('College'));
    if (DOCS) await phones[0].shot(`${DOCS}/phone-route.png`);

    let spins = 0, choices = 0, shotChoice = false, shotTv = false;
    const deadline = Date.now() + 300000;
    while ((spins < 18 || choices < 4) && Date.now() < deadline) {
      let acted = false;
      for (const [i, p] of phones.entries()) {
        if (DOCS && !shotChoice && (await has(p, '[data-a="career"], [data-a="buy"]'))) {
          shotChoice = true;
          await p.shot(`${DOCS}/phone-career.png`);
        }
        const did = await p.eval(decide(i % 2));
        if (!did) continue;
        acted = true;
        if (did === 'spin') spins++;
        else if (did !== 'done') choices++;
        log(`${['Ann', 'Ben', 'Cas'][i]}: ${did}`);
        // The main screen never shows a held action card.
        const tvText = await s.tv.text();
        for (const ph of phones) for (const t of await handTexts(ph)) assert.ok(!tvText.includes(t), `main screen leaks a held card: ${t}`);
        assert.equal(await has(s.tv, '.gl-acard, [data-a]'), false, 'main screen shows phone-only controls');
        if (DOCS && !shotTv && did === 'spin' && spins >= 14) {
          shotTv = true;
          await s.theme('night');
          await sleep(1700);
          await s.tv.shot(`${DOCS}/tv-night.png`);
          await p.shot(`${DOCS}/phone-life-night.png`);
          await s.theme('day');
          await sleep(5000);
          await s.tv.shot(`${DOCS}/tv-day.png`);
        }
      }
      if (!acted) await sleep(300);
    }
    log(`${spins} spins, ${choices} choices`);
    assert.ok(spins >= 18, `played ${spins} spins`);
    assert.ok(choices >= 4, 'made decisions');
    const cars = await s.tv.eval(`document.querySelectorAll('.gl-car').length`);
    assert.equal(cars, 3);
    const jobs = await s.tv.eval(`[...document.querySelectorAll('.gl-pl-n small')].filter((x) => x.textContent.includes('$')).length`);
    assert.ok(jobs >= 1, 'someone has a career');
    if (DOCS) {
      for (let k = 0; k < 80; k++) {
        const p = phones.find(() => true);
        if (await has(p, '[data-a="spin"]')) break;
        for (const [i, x] of phones.entries()) if (i) await x.eval(decide());
        if (!(await has(p, '[data-a="spin"]'))) await p.eval(decide());
        await sleep(400);
      }
      if (await has(phones[0], '[data-a="spin"]')) await phones[0].shot(`${DOCS}/phone-spin.png`);
    }
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } catch (e) {
    console.error(s.logs().split('\n').slice(-30).join('\n'));
    throw e;
  } finally {
    await s.close();
  }
}

// --------------------------------------------- 2. one phone against two bots
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="game-of-life"]:not([disabled])');
    await s.tv.until(`document.querySelector('.gl-board')`);
    assert.ok((await s.tv.text()).includes('🤖'), 'bot seats are marked');
    let mine = 0;
    const until = Date.now() + 200000;
    while (Date.now() < until && mine < 5) {
      const did = await ann.eval(decide());
      if (did === 'spin') { mine++; log(`single player: spin ${mine}`); }
      if (!did) await sleep(400);
    }
    assert.ok(mine >= 5, 'Ann played her turns while the bots played theirs');
    const moved = await s.tv.eval(`document.querySelectorAll('.gl-log li').length`);
    assert.ok(moved > 0);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
console.log('game-of-life e2e: ok');
