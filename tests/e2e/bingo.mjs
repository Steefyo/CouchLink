// Plays Bingo through real TV and phone tabs: the caller draws balls, one
// phone daubs by tapping, one uses auto-mark with two cards, a false claim
// gets benched, a line and a full house are claimed and checked on the main screen,
// then a new round; then one phone with two bots.
//   node tests/e2e/bingo.mjs                # check
//   node tests/e2e/bingo.mjs --screenshots  # also refresh docs/games/bingo/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/bingo' : null;
const T = 20000;
const FREE = 12;
const LINES = [
  ...[0, 1, 2, 3, 4].map((r) => [0, 1, 2, 3, 4].map((c) => r * 5 + c)),
  ...[0, 1, 2, 3, 4].map((c) => [0, 1, 2, 3, 4].map((r) => r * 5 + c)),
  [0, 6, 12, 18, 24], [4, 8, 12, 16, 20],
];

const errorsOf = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
const mockVibrate = (p) => p.eval(`(() => { window.__vib = []; Object.defineProperty(navigator, 'vibrate', { configurable: true, value: (x) => { window.__vib.push(x); return true; } }); })()`);

/** Called numbers as the main screen board shows them. */
const calledOn = (tv) => tv.eval(`[...document.querySelectorAll('.bn-num.on, .bn-num.last')].map((e) => +e.textContent)`);
const ballCount = (tv) => tv.eval(`document.querySelectorAll('.bn-num.on, .bn-num.last').length`);

/** The card on a phone's current tab: [{ n, dab }]. */
const cardOf = (p) => p.eval(`[...document.querySelectorAll('.bn-card.phone .bn-sq')].map((e) => ({ n: e.classList.contains('free') ? 0 : +e.textContent, dab: e.classList.contains('dab') }))`);
const tabsOf = (p) => p.eval(`document.querySelectorAll('[data-tab]').length || 1`);

async function showTab(p, k) {
  if ((await tabsOf(p)) > 1) {
    await p.click(`[data-tab="${k}"]`);
    await p.until(`document.querySelector('[data-tab="${k}"]').classList.contains('on')`);
  }
}

/** Taps every called number that is not daubed yet, on every card. */
async function daubAll(p, called) {
  const set = new Set(called);
  for (let k = 0; k < (await tabsOf(p)); k++) {
    await showTab(p, k);
    const card = await cardOf(p);
    for (const [i, c] of card.entries()) {
      if (i !== FREE && !c.dab && set.has(c.n)) {
        await p.click(`.bn-card.live .bn-sq[data-i="${i}"]`);
        await p.until(`document.querySelector('.bn-sq[data-i="${i}"]').classList.contains('dab')`);
      }
    }
  }
  await showTab(p, 0);
}

/** Which tab of a phone has a daubed line (or a full card): its index, or -1. */
async function winningTab(p, prize) {
  for (let k = 0; k < (await tabsOf(p)); k++) {
    await showTab(p, k);
    const card = await cardOf(p);
    const m = card.map((c, i) => i === FREE || c.dab);
    const ok = prize === 'house' ? m.every(Boolean) : LINES.some((l) => l.every((i) => m[i]));
    if (ok) return k;
  }
  await showTab(p, 0);
  return -1;
}

async function callBall(caller, tv) {
  const n = await ballCount(tv);
  await caller.click('[data-a="call"]:not([disabled])');
  await tv.until(`document.querySelectorAll('.bn-num.on, .bn-num.last').length === ${n + 1}`, T);
}

async function settledShot(tab, file, ms = 1200) {
  await tab.send('Page.bringToFront');
  await new Promise((r) => setTimeout(r, ms));
  return tab.shot(file);
}

// ------------------------------------------------------------ 3 phones
{
  const s = await startSession({ players: 3, game: 'bingo' });
  try {
    const { tv, phones } = s;
    const [ann, ben, cas] = phones;
    await tv.until(`document.querySelector('.bn-board')`, T);
    for (const p of phones) await p.until(`document.querySelector('.bn-card.phone')`, T);
    for (const p of phones) await mockVibrate(p);
    assert.ok((await ann.text()).includes('You call the balls'));
    assert.equal(await ben.eval(`document.querySelectorAll('[data-a="call"]').length`), 0, 'only the caller draws');

    // Cas plays two cards with auto-mark; Ann and Ben tap.
    await cas.click('[data-cards="2"]');
    await cas.until(`document.querySelectorAll('[data-tab]').length === 2`);
    await cas.click('.bn-switch');
    await cas.until(`document.querySelector('[data-a="auto"]').checked`);
    await tv.until(`document.querySelector('.bn-people').textContent.includes('2 cards')`);

    // Tapping a number that was not called does nothing.
    await ben.click('.bn-card.live .bn-sq[data-i="0"]');
    await new Promise((r) => setTimeout(r, 300));
    assert.equal(await ben.eval(`document.querySelector('.bn-sq[data-i="0"]').classList.contains('dab')`), false);

    await callBall(ann, tv);
    // A false claim: a buzzer on the main screen, Ben benched for three balls.
    await ben.click('[data-a="claim"]:not([disabled])');
    await tv.until(`document.querySelector('.bn-sheet.bad')`, T);
    await ben.until(`document.body.innerText.includes('On the bench: 3 more balls')`, T);
    await ben.until(`window.__vib.some((x) => Array.isArray(x) && x[0] === 450)`, T);
    assert.ok(await ben.eval(`document.querySelector('[data-a="claim"]').disabled`));
    assert.ok((await tv.text()).includes('Benched'));
    console.log('false claim: ok');

    // Play for a line, then a full house.
    let shotMid = false;
    for (const prize of ['line', 'house']) {
      let winner = null;
      for (let guard = 0; guard < 80 && !winner; guard++) {
        const claimNow = async () => {
          for (const p of phones) {
            const tab = await winningTab(p, prize);
            if (tab >= 0 && (await p.eval(`!document.querySelector('[data-a="claim"]').disabled`))) return p;
          }
          return null;
        };
        winner = await claimNow();
        if (winner) break;
        await callBall(ann, tv);
        const called = await calledOn(tv);
        await daubAll(ann, called);
        await daubAll(ben, called);
        await cas.until(`(() => { const s = new Set(${JSON.stringify(called)}); return [...document.querySelectorAll('.bn-card.phone .bn-sq:not(.free)')].every((e) => e.classList.contains('dab') === s.has(+e.textContent)); })()`, T);
        if (DOCS && !shotMid && prize === 'line' && called.length >= 8) {
          shotMid = true;
          await settledShot(tv, `${DOCS}/tv-day.png`);
          await settledShot(ben, `${DOCS}/phone-card.png`);
          await s.theme('night');
          await settledShot(ben, `${DOCS}/phone-card-night.png`);
          await s.theme('day');
        }
      }
      assert.ok(winner, `someone gets ${prize}`);
      const who = winner.label;
      await winner.click('[data-a="claim"]:not([disabled])');
      await tv.until(`document.querySelector('.bn-sheet.win')`, T);
      await winner.until(`window.__vib.some((x) => Array.isArray(x) && x.length === 5)`, T);
      await winner.until(`document.querySelector('.bn-claim.won')`, T);
      const lit = await tv.eval(`document.querySelectorAll('.bn-sheet.win .bn-sq.lit').length`);
      assert.equal(lit, prize === 'line' ? 5 : 25, 'the winning cells light up');
      assert.ok(await ann.eval(`!document.querySelector('[data-a="call"]')`), 'no balls while the main screen checks');
      console.log(`${prize} won by ${who}: ok`);
      if (DOCS && prize === 'line') {
        await s.theme('night');
        await settledShot(tv, `${DOCS}/tv-night.png`, 3400);
        await settledShot(winner, `${DOCS}/phone-bingo.png`);
        await s.theme('day');
      }
      await ann.click('[data-a="continue"]');
      await tv.until(`!document.querySelector('.bn-sheet.win')`, T);
    }

    await tv.until(`document.querySelector('.bn-sheet.over')`, T);
    assert.ok((await tv.text()).includes('Round 1 is over'));
    await ben.click('[data-a="rematch"]');
    for (const p of phones) await p.until(`document.querySelector('.bn-card.live') && !document.querySelector('[data-a="rematch"]')`, T);
    await tv.until(`!document.querySelector('.bn-sheet') && document.querySelectorAll('.bn-num.on, .bn-num.last').length === 0`, T);
    assert.equal(await cas.eval(`document.querySelectorAll('[data-tab]').length`), 2, 'card count kept');
    console.log('new round: ok');
    assert.deepEqual(errorsOf(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}

// ------------------------------------------------------ 1 phone, 2 bots
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    for (let n = 1; n <= 2; n++) {
      await ann.click('[data-addbot]');
      await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === ${n}`);
    }
    await ann.click('[data-start="bingo"]:not([disabled])');
    await ann.until(`document.querySelector('.bn-card.phone')`, T);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.bn-people .bn-bot').length`), 2, 'bots are marked');
    await ann.click('.bn-switch');
    // Ann calls; the bots daub on their own and claim when they really win.
    let claimed = false;
    for (let i = 0; i < 75 && !claimed; i++) {
      await ann.until(`document.querySelector('[data-a="call"]:not([disabled])') || document.querySelector('[data-a="continue"]')`, T);
      if (await ann.eval(`!!document.querySelector('[data-a="continue"]')`)) { claimed = true; break; }
      const tab = await winningTab(ann, 'line');
      if (tab >= 0) { await ann.click('[data-a="claim"]:not([disabled])'); claimed = true; break; }
      await callBall(ann, s.tv);
      // Give the bots a few ticks to daub and claim.
      await new Promise((r) => setTimeout(r, 2600));
    }
    assert.ok(claimed);
    await s.tv.until(`document.querySelector('.bn-sheet.win')`, T);
    const text = await s.tv.text();
    console.log('one phone with two bots:', /BINGO!\s*(\S+)/.exec(text)?.[1], 'claims the line: ok');
    assert.deepEqual(errorsOf(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
console.log('bingo e2e: ok');
