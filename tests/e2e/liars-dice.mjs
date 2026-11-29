// Plays rounds of Liar's Dice through real TV and phone tabs, then a single
// player game against two bots.
//   node tests/e2e/liars-dice.mjs                # check
//   node tests/e2e/liars-dice.mjs --screenshots  # also refresh docs/games/liars-dice/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/liars-dice' : null;
const facesOnTV = (s) => s.tv.eval(`document.querySelectorAll('.ldc-hand .ldc-die').length`);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

/** The phone whose turn it is (it shows the bid button), or null. */
async function whoseTurn(phones) {
  for (const p of phones) if (await p.eval(`!!document.querySelector('[data-a="bid"]')`)) return p;
  return null;
}

async function waitTurn(s, phones, ms = 15000) {
  const end = Date.now() + ms;
  for (;;) {
    const p = await whoseTurn(phones);
    if (p) return p;
    if (Date.now() > end) throw new Error(`nobody's turn\n${s.logs().split('\n').slice(-20).join('\n')}`);
    await s.sleep(150);
  }
}

/** Every phone still in taps its cup; the main screen moves on to bidding. */
async function rollAll(s, phones) {
  for (const p of phones) {
    await p.until(`document.querySelector('[data-a="roll"]') || document.body.innerText.includes('You are out')`, 15000);
    if (await p.eval(`!!document.querySelector('[data-a="roll"]')`)) await p.click('[data-a="roll"]');
  }
  await s.tv.until(`!document.querySelector('.ldc-tv.revealing') && /opens the bidding|bids/.test(document.querySelector('.ldc-center')?.innerText || '')`, 15000);
}

// ---------------------------------------------------------- three phones
{
  const s = await startSession({ players: 3, game: 'liars-dice' });
  const phones = s.phones;
  try {
    await s.tv.until(`document.querySelectorAll('.ldc-seat').length === 3`);
    assert.equal(await facesOnTV(s), 0, 'no dice faces on the main screen at the start');

    // House rule: switch Spot on off and back on before the first round.
    await phones[0].click('[data-rule="0"]');
    await s.tv.until(`document.querySelector('.ldc-rules').innerText.includes('Spot on off')`);
    await phones[1].click('[data-rule="1"]');
    await s.tv.until(`document.querySelector('.ldc-rules').innerText.includes('allowed')`);

    if (DOCS) await phones[0].shot(`${DOCS}/phone-roll.png`);

    let challenges = 0;
    for (let round = 1; round <= 3; round++) {
      await rollAll(s, phones);
      assert.equal(await facesOnTV(s), 0, `round ${round}: TV shows no faces while bidding`);
      for (const p of phones) {
        const n = await p.eval(`document.querySelectorAll('.ldc-ph-dice .ldc-die.face').length`);
        const alive = !(await p.text()).includes('You are out');
        if (alive) assert.ok(n >= 1 && n <= 5, 'each phone sees its own dice');
      }
      const totalDice = await s.tv.eval(`+document.querySelector('.ldc-rules b').textContent`);

      // Three raises (one with the stepper), then a challenge.
      for (let k = 0; k < 3; k++) {
        const p = await waitTurn(s, phones);
        if (k === 1) {
          const before = await p.eval(`+document.querySelector('.ldc-qv b').textContent`);
          await p.click('[data-q="1"]:not([disabled])');
          await p.until(`+document.querySelector('.ldc-qv b').textContent === ${before + 1}`);
        }
        if (k === 2) await p.click('.ldc-face[data-face="6"]:not([disabled]), .ldc-face[data-face="5"]:not([disabled])');
        const label = await p.eval(`document.querySelector('[data-a="bid"]').innerText`);
        if (DOCS && round === 1 && k === 2) {
          await p.click('[data-a="lift"]');
          await p.until(`document.querySelector('.ldc-ph-cup.lifted')`);
          await p.shot(`${DOCS}/phone-bid.png`);
          await s.theme('night');
          await p.shot(`${DOCS}/phone-bid-night.png`);
          await s.theme('day');
          await p.click('[data-a="lift"]');
        }
        await p.click('[data-a="bid"]:not([disabled])');
        await s.tv.until(`document.querySelectorAll('.ldc-hist li:not(.ldc-empty)').length === ${k + 1}`);
        assert.match(label, /^Bid \d+ ×/);
      }
      assert.equal(await facesOnTV(s), 0, 'still no faces before the challenge');
      const caller = await waitTurn(s, phones);
      await s.tv.send('Page.bringToFront');
      await caller.click(round === 2 ? '[data-a="spot"]' : '[data-a="liar"]');
      challenges++;

      // The moment: every cup lifts, the matches count up, the verdict lands.
      await s.tv.until(`document.querySelector('.ldc-tv.revealing')`);
      assert.equal(await facesOnTV(s), totalDice, 'all cups lift on the main screen');
      assert.ok(await s.tv.eval(`+getComputedStyle(document.querySelector('.ldc-verdict')).opacity < 1`), 'the verdict waits for the cups');
      assert.ok(await phones[0].eval(`!document.querySelector('.ldc-ph-verdict')`), 'phones hold the verdict back too');
      await s.tv.until(`getComputedStyle(document.querySelector('.ldc-verdict')).opacity === '1'`, 15000);
      const verdict = await s.tv.eval(`document.querySelector('.ldc-verdict').innerText`);
      console.log(`round ${round}: ${verdict.replace(/\s+/g, ' ')}`);
      for (const p of phones) await p.until(`document.querySelector('.ldc-ph-verdict')`, 15000);
      if (DOCS && round === 1) {
        await s.sleep(2000);
        await s.theme('night');
        await s.tv.shot(`${DOCS}/tv-night.png`);
        await s.theme('day');
        await s.tv.shot(`${DOCS}/tv-day.png`);
      }
      if (await s.tv.eval(`!!document.querySelector('.ldc-winner')`)) break;
    }
    assert.ok(challenges >= 2, 'played several challenges');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('three phones: ok');
  } finally {
    await s.close();
  }
}

// ------------------------------------------------ one phone and two bots
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="liars-dice"]:not([disabled])');
    await s.tv.until(`document.querySelectorAll('.ldc-seat').length === 3`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.ldc-bot').length`), 2, 'bot seats are marked');

    let reveals = 0;
    for (let round = 0; round < 2; round++) {
      await ann.click('[data-a="roll"]', 15000);
      // The bots roll and bid on their own; Ann bids once, then calls.
      let bids = 0;
      const end = Date.now() + 60000;
      while (!(await s.tv.eval(`!!document.querySelector('.ldc-tv.revealing')`))) {
        assert.ok(Date.now() < end, 'a challenge happens');
        assert.equal(await facesOnTV(s), 0);
        if (await ann.eval(`!!document.querySelector('[data-a="bid"]')`)) {
          if (bids > 0 && await ann.eval(`!!document.querySelector('[data-a="liar"]')`)) await ann.click('[data-a="liar"]');
          else { await ann.click('[data-a="bid"]:not([disabled])'); bids++; }
        }
        await s.sleep(250);
      }
      reveals++;
      await ann.until(`document.querySelector('.ldc-ph-verdict')`, 20000);
      if (await ann.eval(`!!document.querySelector('[data-a="rematch"]') || document.body.innerText.includes('You are out')`)) break;
    }
    assert.ok(reveals >= 1);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('one phone with bots: ok');
  } finally {
    await s.close();
  }
}
console.log('liars-dice e2e: ok');
