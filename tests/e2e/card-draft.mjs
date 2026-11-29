// Plays a whole game of Card Draft through real main-screen and phone tabs:
// three phones pick in secret (with Baskets when they have one), the main
// screen only ever shows face-down picks until everyone is in, then flips
// them all at once; round scores, three rounds, the final table and a new
// game. Then one phone against three bots.
//   node tests/e2e/card-draft.mjs                # check
//   node tests/e2e/card-draft.mjs --screenshots  # also refresh docs/games/card-draft/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/card-draft' : null;
const T = 20000;
const errorsOf = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

/** Face-up cards on the main screen's blankets (flipping ones included). */
const faceUp = (tv) => tv.eval(`document.querySelectorAll('.cd-blankets .cd-card:not(.cd-backcard):not(.cd-slot)').length`);
const canPick = (p) => p.eval(`!!document.querySelector('[data-card]:not([disabled])')`);
const topLine = (tv) => tv.eval(`document.querySelector('.cd-top')?.innerText || ''`);

/** One phone locks in: a second card too when it holds a Basket. */
async function pickOn(p, k) {
  const n = await p.eval(`document.querySelectorAll('[data-card]').length`);
  if (await p.eval(`!!document.querySelector('[data-two]')`) && n >= 2) {
    await p.click('[data-two]');
    await p.click(`[data-card="${k % n}"]`);
    await p.click(`[data-card="${(k + 1) % n}"]`);
    await p.until(`document.querySelector('[data-lock]:not([disabled])')?.textContent.includes('+')`, T);
    await p.click('[data-lock]:not([disabled])');
    return 2;
  }
  await p.click(`[data-card="${k % n}"]`);
  await p.until(`document.querySelector('.cd-detail:not(.empty)')`, T);
  await p.click('[data-lock]:not([disabled])');
  return 1;
}

// 1. Three phones play a whole game.
{
  const s = await startSession({ players: 3, game: 'card-draft' });
  const { tv, phones, sleep } = s;
  try {
    await tv.until(`document.querySelector('.cd-blankets')`, T);
    assert.equal(await tv.eval(`document.querySelectorAll('.cd-blanket').length`), 3);
    assert.equal(await phones[0].eval(`document.querySelectorAll('[data-card]').length`), 9, 'nine cards each with three players');
    let picks = 0, baskets = 0, shots = false;
    for (let guard = 0; guard < 200; guard++) {
      if (await tv.eval(`!!document.querySelector('.cd-sheet-wrap.over')`)) break;
      // Round scored: everyone taps Next round.
      if (await phones[0].eval(`!!document.querySelector('[data-a="ready"]')`)) {
        await tv.until(`document.querySelector('.cd-sheet')`, T);
        assert.match(await tv.eval(`document.querySelector('.cd-sheet h2').textContent`), /Round \d scores/);
        if (DOCS && await tv.eval(`document.querySelector('.cd-sheet h2').textContent.includes('Round 1')`)) {
          await phones[1].shot(`${DOCS}/phone-scores.png`);
        }
        for (const p of phones) if (await p.eval(`!!document.querySelector('[data-a="ready"]')`)) await p.click('[data-a="ready"]');
        await tv.until(`/Pick 1 of/.test(document.querySelector('.cd-top').innerText)`, T);
        continue;
      }
      if (!(await canPick(phones[0]))) { await sleep(200); continue; }
      const line = await topLine(tv);
      const before = await faceUp(tv);
      // Two phones lock in; the main screen shows two face-down cards and nothing new face up.
      for (const [i, p] of phones.slice(0, 2).entries()) baskets += (await pickOn(p, picks + i)) - 1;
      await tv.until(`document.querySelectorAll('.cd-slot.locked').length === 2`, T);
      assert.equal(await faceUp(tv), before, 'no pick shows on the main screen before everyone is in');
      assert.equal(await tv.eval(`document.querySelectorAll('[data-card], .cd-hand, .cd-pick').length`), 0, 'no hand on the main screen');
      assert.match(await tv.eval(`document.querySelector('.cd-top').innerText`), /2 \/ 3 locked in/);
      assert.ok(!/Locked in/.test(await phones[2].eval(`document.querySelector('.cd-ph-top h2').textContent`)), 'the third phone is still choosing');

      // The screenshots: round 2, a few picks in, two locked in.
      if (DOCS && !shots && /Round 2 of 3 · Pick 4/.test(line)) {
        shots = true;
        await phones[2].click('[data-card="1"]');
        await phones[2].until(`document.querySelector('.cd-detail:not(.empty)')`, T);
        await s.theme('night');
        await tv.shot(`${DOCS}/tv-night.png`);
        await phones[0].shot(`${DOCS}/phone-locked-night.png`);
        await s.theme('day');
        await tv.shot(`${DOCS}/tv-day.png`);
        await phones[2].shot(`${DOCS}/phone-hand.png`);
      }
      baskets += (await pickOn(phones[2], picks + 2)) - 1;
      picks++;
      // Everyone is in: all the new cards flip at once.
      await tv.until(`document.querySelectorAll('.cd-card.flip').length >= 3 || document.querySelector('.cd-sheet')`, T);
      await tv.until(`document.querySelectorAll('.cd-slot.locked').length === 0`, T);
    }
    await tv.until(`document.querySelector('.cd-sheet-wrap.over')`, T);
    assert.equal(picks, 27, 'nine picks a round: a used Basket goes back into the hand');
    const texts = await Promise.all(phones.map((p) => p.text()));
    assert.ok(texts.every((t) => /Play again/.test(t)), 'every phone offers a new game');
    assert.ok(texts.some((t) => /You win the picnic!|You share the win!/.test(t)), 'someone wins');
    assert.ok(await tv.eval(`/wins the picnic|share the win/.test(document.querySelector('.cd-sheet h2').textContent)`));
    await phones[1].click('[data-a="again"]');
    await tv.until(`/Round 1 of 3 · Pick 1 of 9/.test(document.querySelector('.cd-top').innerText)`, T);
    assert.deepEqual(errorsOf(s), [], 'no page errors');
    console.log(`three phones, whole game (${picks} picks, ${baskets} baskets): ok`);
  } finally {
    await s.close();
  }
}

// 2. One phone and three bots.
{
  const s = await startSession({ players: 1 });
  const { tv, phones: [ann], sleep } = s;
  try {
    for (let i = 0; i < 3; i++) {
      await ann.click('[data-addbot]');
      await tv.until(`document.querySelectorAll('.lb-seat.bot').length === ${i + 1}`, T);
    }
    await ann.click('[data-start="card-draft"]:not([disabled])');
    await tv.until(`document.querySelector('.cd-blankets')`, T);
    assert.ok(await tv.eval(`document.querySelectorAll('.cd-bot').length >= 3`), 'bot seats are marked');
    // The bots lock in on their own.
    await tv.until(`document.querySelectorAll('.cd-slot.locked').length === 3`, T);
    let mine = 0;
    const end = Date.now() + 240000;
    while (Date.now() < end) {
      if (await tv.eval(`!!document.querySelector('.cd-sheet-wrap.over')`)) break;
      if (await ann.eval(`!!document.querySelector('[data-a="ready"]')`)) await ann.click('[data-a="ready"]');
      else if (await canPick(ann)) { await pickOn(ann, mine); mine++; }
      await sleep(300);
    }
    if (!(await tv.eval(`!!document.querySelector('.cd-sheet-wrap.over')`))) {
      throw new Error(`no final yet. TV: ${await tv.eval(`document.querySelector('.cd-tv')?.innerText`)}\nAnn: ${await ann.text()}`);
    }
    assert.ok(mine >= 20, `Ann picked ${mine} times`);
    assert.ok(await ann.eval(`!!document.querySelector('[data-a="again"]')`));
    assert.deepEqual(errorsOf(s), [], 'no page errors');
    console.log(`one phone and three bots (${mine} picks by Ann): ok`);
  } finally {
    await s.close();
  }
}
console.log('card-draft e2e: ok');
