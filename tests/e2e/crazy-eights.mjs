// Plays Pesten through real TV and phone tabs, then Crazy Eights as a single
// player against bots.
//   node tests/e2e/crazy-eights.mjs                # check
//   node tests/e2e/crazy-eights.mjs --screenshots  # also refresh docs/games/crazy-eights/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/crazy-eights' : null;
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

/** The main screen may show only the last few played cards on the pile, never a hand. */
async function assertNoHandsOnTV(tv) {
  const faces = await tv.eval(`document.querySelectorAll('.c8-felt .c8-card:not(.c8-back):not(.c8-empty)').length`);
  const playing = await tv.eval(`!!document.querySelector('.c8-discard')`);
  if (playing) assert.ok(faces <= 4, `only the discard pile is face up on the main screen (saw ${faces})`);
}

const handSize = (p) => p.eval(`document.querySelectorAll('.c8-hand .c8-card').length`);

/**
 * One move for the phone whose turn it is. `last`: call "last card" when it
 * applies. Returns what it did, or null when it isn't this phone's move.
 */
async function move(p, { last = true, suit = 'hearts' } = {}) {
  if (last && (await handSize(p)) === 2 && await p.eval(`!!document.querySelector('[data-a="last"]:not([disabled])')`)) {
    await p.click('[data-a="last"]:not([disabled])');
    await p.until(`document.querySelector('[data-a="last"]')?.textContent.includes('✓')`);
  }
  const did = await p.eval(`(() => {
    const q = (s) => document.querySelector(s);
    if (!q('.c8-phone.turn')) return null;
    const pick = (s, what) => { const el = q(s); if (el) { el.click(); return what; } return null; };
    return pick('.c8-hand.live .c8-card.lit', 'play') || pick('[data-a="keep"]', 'keep')
      || pick('[data-a="take"]', 'take') || pick('[data-a="draw"]:not([disabled])', 'draw');
  })()`);
  if (did === 'play' && await p.eval(`!!document.querySelector('.c8-sheet')`)) {
    await p.click(`[data-suit="${suit}"]`);
    return 'wild';
  }
  return did;
}

/** Waits for some phone to have the move, then makes it. */
async function turn(s, opts = {}) {
  const end = Date.now() + 15000;
  for (;;) {
    for (const [i, p] of s.phones.entries()) {
      const did = await move(p, typeof opts === 'function' ? opts(i) : opts);
      if (did) { await s.sleep(250); return { i, did }; }
    }
    if (await s.tv.eval(`!!document.querySelector('.c8-result')`)) {
      if (await s.phones[0].eval(`!!document.querySelector('[data-a="rematch"]')`)) {
        if (opts.noRematch) return null;
        await s.phones[0].click('[data-a="rematch"]');
      } else {
        for (const p of s.phones) await p.click('[data-a="next"]');
      }
      await s.tv.until(`document.querySelector('.c8-discard')`);
      return { i: -1, did: 'next' };
    }
    if (Date.now() > end) throw new Error('nobody could move');
    await s.sleep(150);
  }
}

// ------------------------------------------------ 1. three phones play Pesten
{
  const s = await startSession({ players: 3, game: 'crazy-eights' });
  try {
    const [ann, ben, cas] = s.phones;
    await ben.until(`document.body.innerText.includes('is choosing')`);
    await ann.click('[data-rules="pesten"]');
    await ann.until(`document.querySelector('[data-rules="pesten"].on')`);
    assert.equal(await ann.eval(`!!document.querySelector('[data-until]')`), false, 'draw-until is a Crazy Eights option');
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelector('.c8-discard .c8-card')`);
    for (const p of s.phones) await p.until(`document.querySelectorAll('.c8-hand .c8-card').length >= 7`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.c8-seat').length`), 3);
    assert.match(await s.tv.text(), /Pesten/);
    assert.match(await s.tv.text(), /is up/);
    await assertNoHandsOnTV(s.tv);

    // Play real turns. Ben "forgets" his last card; Cas catches him.
    let caught = false, shotHand = false, stacked = false;
    for (let k = 0; k < 400; k++) {
      const t = await turn(s, (i) => ({ last: i !== 1 }));
      if (!t) break;
      if (t.did === 'next') { console.log(`round over after ${k} turns, next round`); continue; }
      await assertNoHandsOnTV(s.tv);
      if (!stacked && await s.tv.eval(`!!document.querySelector('.c8-owed')`)) {
        stacked = true;
        console.log('a draw stack is on the table');
        if (DOCS) {
          await s.sleep(2600);
          await s.tv.shot(`${DOCS}/tv-day.png`);
          for (const ph of s.phones) {
            if (await ph.eval(`!!document.querySelector('.c8-phone.owed')`)) { await ph.shot(`${DOCS}/phone-stack.png`); break; }
          }
        }
      }
      if (DOCS && !shotHand && k >= 3) {
        for (const ph of s.phones) {
          if (await ph.eval(`!!document.querySelector('.c8-phone.turn:not(.owed) .c8-card.lit') && !document.querySelector('[data-a="keep"]') && document.querySelectorAll('.c8-hand .c8-card').length >= 5`)) {
            await ph.shot(`${DOCS}/phone-hand.png`);
            await s.theme('night');
            await ph.shot(`${DOCS}/phone-hand-night.png`);
            await s.theme('day');
            shotHand = true;
            break;
          }
        }
      }
      const exposed = t.i === 1 && ['play', 'wild'].includes(t.did)
        && await cas.until(`document.querySelector('.c8-catch')`, 2500).then(() => true, () => false);
      if (exposed && !caught) {
        if (DOCS) await cas.shot(`${DOCS}/phone-catch.png`);
        await cas.click('.c8-catch');
        await s.tv.until(`/caught/.test(document.body.innerText)`);
        if (DOCS) {
          await s.sleep(300);
          await s.theme('night');
          await s.tv.shot(`${DOCS}/tv-night.png`);
          await s.theme('day');
        }
        caught = true;
        assert.ok((await handSize(ben)) >= 3, 'Ben drew two');
        if (stacked) break;
      }
    }
    assert.ok(caught, 'Ben forgot his last card and was caught');
    console.log(`played turns, Ben was caught without calling: ok (stack seen: ${stacked})`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('pesten table e2e: ok');
  } finally {
    await s.close();
  }
}

// ------------------------------------- 2. Crazy Eights: one phone, two bots
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="crazy-eights"]:not([disabled])');
    await ann.click('[data-single="true"]');
    await ann.until(`document.querySelector('[data-single="true"].on')`);
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelector('.c8-discard .c8-card')`);
    assert.match(await s.tv.text(), /Crazy Eights/);
    assert.equal(await s.tv.eval(`[...document.querySelectorAll('.c8-seat .c8-av')].filter((a) => a.textContent === '🤖').length`), 2, 'bots are marked');
    assert.equal(await ann.eval(`!!document.querySelector('[data-a="last"]')`), false, 'no last-card button in Crazy Eights');
    let mine = 0;
    for (let k = 0; k < 200; k++) {
      await ann.until(`document.querySelector('.c8-phone.turn') || document.querySelector('.c8-verdict')`, 30000);
      if (await ann.eval(`!!document.querySelector('.c8-verdict')`)) break;
      if (await move(ann, { suit: 'spades' })) mine++;
      await s.sleep(300);
      await assertNoHandsOnTV(s.tv);
    }
    assert.ok(mine >= 3, `Ann moved ${mine} times between the bots`);
    console.log(`single player vs two bots, ${mine} turns: ok`);
    await ann.until(`document.querySelector('.c8-verdict')`, 30000);
    await s.tv.until(`document.querySelector('.c8-result')`);
    assert.match(await s.tv.text(), /wins the game/);
    await s.sleep(1500);
    await s.tv.shot('tests/e2e/out/crazy-eights/tv-result.png');
    await ann.shot('tests/e2e/out/crazy-eights/phone-result.png');
    await ann.click('[data-a="rematch"]');
    await s.tv.until(`document.querySelector('.c8-discard .c8-card')`);
    console.log('single round over, play again: ok');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
console.log('crazy-eights e2e: ok');
