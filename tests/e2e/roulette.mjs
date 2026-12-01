// Plays real spins of Roulette through TV and phone tabs, then a table of
// one phone and two bots.
//   node tests/e2e/roulette.mjs                # check
//   node tests/e2e/roulette.mjs --screenshots  # also refresh docs/games/roulette/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/roulette' : null;

const shot = async (s, tab, file) => {
  await tab.send('Page.bringToFront');
  await s.sleep(900);
  await tab.shot(`${DOCS}/${file}`);
};
const chipsOf = (p) => p.eval(`+document.querySelector('.ru-ph-chips').textContent.replace(/,/g, '')`);
const feltOf = (p) => p.eval(`+document.querySelector('.ru-ph-down b').textContent.replace(/,/g, '')`);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

/** Waits for the spin on the main screen to start, the ball to land and the payouts to show. */
async function watchSpin(s, phones) {
  await s.tv.send('Page.bringToFront');
  await s.tv.until(`document.querySelector('.ru-wheel.spinning')`, 30000);
  for (const p of phones) await p.until(`document.querySelector('.ru-ph-card.spin')`, 10000);
  await s.tv.until(`!document.querySelector('.ru-wheel.spinning') && document.querySelector('.ru-banner.result')`, 20000);
  const text = await s.tv.eval(`document.querySelector('.ru-banner').innerText`);
  for (const p of phones) await p.until(`!document.querySelector('.ru-ph-card.spin')`, 10000);
  return text.replace(/\s+/g, ' ');
}

// ------------------------------------------------------- three phones
{
  const s = await startSession({ players: 3, game: 'roulette' });
  try {
    const [ann, ben, cas] = s.phones;
    await s.tv.until(`document.querySelector('.ru-felt.tv')`, 15000);
    let annBefore = 1000;
    for (let round = 1; round <= 3; round++) {
      // Ann: 25 straight up on 17, a split 17/20 by two taps, and 100 on red.
      if (round < 3) {
        await ann.click('[data-chip="25"]:not([disabled])');
        await ann.click('[data-mode="straight"]');
        await ann.click('.ru-cell[data-n="17"]');
        await ann.until(`[...document.querySelectorAll('.ru-bet')].some((b) => b.textContent.includes('17'))`);
        await ann.click('[data-mode="split"]');
        await ann.click('.ru-cell[data-n="17"]');
        await ann.until(`document.querySelector('.ru-cell.anchor[data-n="17"]') && document.querySelector('.ru-cell.glow[data-n="20"]')`);
        await ann.click('.ru-cell[data-n="20"]');
        await ann.until(`document.body.innerText.includes('17/20')`);
        await ann.click('[data-chip="100"]');
        await ann.click('.ru-box[data-spot="red"]');
        await ann.until(`document.querySelectorAll('.ru-bet').length === 3`);
        assert.equal(await feltOf(ann), 150);
        assert.equal(await chipsOf(ann), annBefore - 150);
      } else {
        // Round 3: the same bets again with one tap.
        await ann.click('[data-a="repeat"]:not([disabled])');
        await ann.until(`document.querySelectorAll('.ru-bet').length === 3`);
      }
      // Ben: black and the second dozen, then undoes the dozen; a street.
      await ben.click('[data-chip="25"]');
      await ben.click('.ru-box[data-spot="black"]');
      await ben.click('.ru-box[data-spot="dozen:2"]');
      await ben.until(`document.querySelectorAll('.ru-bet').length === 2`);
      await ben.click('[data-a="undo"]');
      await ben.until(`document.querySelectorAll('.ru-bet').length === 1`);
      await ben.click('[data-mode="street"]');
      await ben.click('.ru-cell[data-n="8"]');
      await ben.until(`document.body.innerText.includes('Street 7–9')`);
      // The main screen shows everyone's chips in their colours.
      await s.tv.until(`document.querySelectorAll('.ru-felt.tv .ru-chip').length === 5`);
      if (DOCS && round === 1) await shot(s, ann, 'phone-bets.png');
      await ann.click('[data-a="ready"]');
      await ben.click('[data-a="ready"]');
      await s.tv.until(`document.querySelectorAll('.ru-st.ready').length === 2`);
      if (round === 1) {
        // Cas changes his mind once, then sits the spin out.
        await cas.click('.ru-box[data-spot="odd"]');
        await cas.click('[data-a="clear"]');
        await cas.until(`document.querySelector('[data-a="pass"]:not([disabled])')`);
        await cas.click('[data-a="pass"]');
      } else {
        await cas.click('[data-chip="5"]');
        await cas.click('[data-mode="corner"]');
        await cas.click('.ru-cell[data-n="2"]');
        await cas.click('.ru-cell[data-n="4"]');
        await cas.until(`document.body.innerText.includes('Corner 1-2-4-5')`);
        await cas.click('[data-a="ready"]');
      }
      const banner = await watchSpin(s, s.phones);
      assert.match(banner, /The ball landed on \d+/);
      const n = +banner.match(/landed on (\d+)/)[1];
      await s.tv.until(`document.querySelector('.ru-cell.win[data-n="${n}"]')`);
      // Ann's books: 25 on 17 pays 36×, 25 on 17/20 pays 18×, 100 on red pays 2× (half back on 0).
      const red = new Set([1, 3, 5, 7, 9, 12, 14, 16, 18, 19, 21, 23, 25, 27, 30, 32, 34, 36]);
      const back = (n === 17 ? 900 : 0) + (n === 17 || n === 20 ? 450 : 0) + (red.has(n) ? 200 : n === 0 ? 50 : 0);
      await ann.until(`+document.querySelector('.ru-ph-chips').textContent.replace(/,/g, '') === ${annBefore - 150 + back}`, 8000);
      annBefore = annBefore - 150 + back;
      console.log(`spin ${round}: ${banner}`);
      if (DOCS && round === 1) {
        await shot(s, s.tv, 'tv-day.png');
        await s.theme('night');
        await shot(s, s.tv, 'tv-night.png');
        await shot(s, ann, 'phone-result-night.png');
        await s.theme('day');
      }
      // The next round is open on every phone.
      for (const p of s.phones) await p.until(`document.querySelector('[data-a="pass"]:not([disabled])')`, 15000);
    }
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}

// ------------------------------------------------- one phone, two bots
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="roulette"]:not([disabled])');
    await s.tv.until(`document.querySelector('.ru-felt.tv')`, 15000);
    for (let round = 1; round <= 2; round++) {
      await ann.click('[data-chip="25"]:not([disabled])', 15000);
      await ann.click('.ru-box[data-spot="dozen:1"]');
      await ann.click('[data-a="ready"]');
      const banner = await watchSpin(s, [ann]);
      assert.match(banner, /landed on/);
      assert.match(await s.tv.text(), /🤖/, 'bots are marked on the main screen');
      console.log(`bots spin ${round}: ${banner}`);
      if (DOCS && round === 2) await shot(s, ann, 'phone-result.png');
    }
    // The bots put chips down on their own.
    const s2 = await s.tv.eval(`document.querySelectorAll('.ru-seat').length`);
    assert.equal(s2, 3);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
console.log('roulette e2e: ok');
