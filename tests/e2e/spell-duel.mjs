// Plays Spell Duel through real TV and phone tabs, then one phone against a bot.
//   node tests/e2e/spell-duel.mjs                # check
//   node tests/e2e/spell-duel.mjs --screenshots  # also refresh docs/games/spell-duel/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/spell-duel' : null;
const TRACE = process.env.TRACE ? (...a) => console.log('  ·', ...a) : () => {};
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

// A watchdog so a stuck run fails instead of hanging.
const watchdog = setTimeout(() => { console.error('spell-duel e2e: watchdog fired'); process.exit(1); }, 8 * 60 * 1000);

const handNames = (p) => p.eval(`[...document.querySelectorAll('.sd-hand .sd-row .sd-rt b')].map((b) => b.textContent)`);
const has = (p, sel) => p.eval(`!!document.querySelector(${JSON.stringify(sel)})`);

/** Taps an element, retrying when a redraw swallows the tap, until `after` holds. */
async function tap(p, sel, after, tries = 8) {
  for (let i = 0; i < tries; i++) {
    await p.eval(`document.querySelector(${JSON.stringify(sel)})?.click()`);
    try { await p.until(after, 1500); return true; } catch { /* again */ }
  }
  return false;
}

/** The main screen's hand counts match the phones, and no hand row is on it. */
async function assertHandsHidden(s, phones) {
  assert.equal(await s.tv.eval(`document.querySelectorAll('.sd-row, .sd-hand').length`), 0, 'no hand on the main screen');
  const counts = await s.tv.eval(`[...document.querySelectorAll('.sd-handcount b')].map((b) => +b.textContent)`);
  const mine = [];
  for (const p of phones) mine.push((await handNames(p)).length);
  assert.deepEqual([...counts].sort(), [...mine].sort(), 'hand counts on the main screen');
}

/** Whoever is on turn plays what they can, attacks, and ends the turn.
 *  The other phone blocks with its first creature when asked. */
async function playTurn(s, phones, { attack = true } = {}) {
  const end = Date.now() + 30000;
  let p, other;
  for (;;) {
    for (const [i, q] of phones.entries()) if (await has(q, '.sd-phone.myturn')) { p = q; other = phones[1 - i]; }
    if (p) break;
    if (await s.tv.eval(`!!document.querySelector('.sd-splash.over')`)) return null;
    if (Date.now() > end) throw new Error('nobody is on turn');
    await s.sleep(150);
  }
  TRACE(p.label, 'turn');
  // Play up to three cards.
  for (let k = 0; k < 3; k++) {
    if (!(await has(p, '.sd-row.live'))) break;
    const name = await p.eval(`document.querySelector('.sd-row.live .sd-rt b').textContent`);
    if (!(await tap(p, '.sd-row.live', `document.querySelector('.sd-sheet')`))) break;
    const before = (await handNames(p)).length;
    if (await has(p, '.sd-sheet [data-target]')) {
      const sel = (await has(p, '.sd-sheet [data-target].enemy')) ? '.sd-sheet [data-target].enemy'
        : (await has(p, '.sd-sheet [data-target].face')) ? '.sd-sheet [data-target].face' : '.sd-sheet [data-target]';
      await tap(p, sel, `!document.querySelector('.sd-sheet') || document.querySelectorAll('.sd-hand .sd-row').length !== ${before}`);
    } else {
      await tap(p, '.sd-sheet [data-a="play"]', `!document.querySelector('.sd-sheet')`);
    }
    TRACE(p.label, 'played', name);
    await s.tv.until(`document.querySelector('.sd-stack') || document.querySelector('.sd-splash.over')`);
    if (await s.tv.eval(`!!document.querySelector('.sd-splash.over')`)) return null;
  }
  if (attack && (await has(p, '[data-a="attack-mode"]:not([disabled])'))) {
    await tap(p, '[data-a="attack-mode"]:not([disabled])', `document.querySelector('[data-a="attack"]')`);
    await tap(p, '[data-a="attack"]:not([disabled])', `!document.querySelector('[data-a="attack"]')`);
    TRACE(p.label, 'attacks');
    // The defender may be asked to block.
    await s.sleep(400);
    if (await has(other, '[data-a="block"]')) {
      await s.tv.until(`document.querySelector('.sd-unit.attacking')`);
      if (await has(other, '[data-blocker]:not([disabled]):not(.off)')) {
        await tap(other, '[data-blocker]:not([disabled]):not(.off)', `document.querySelector('[data-blocker].on')`);
      }
      await tap(other, '[data-a="block"]', `!document.querySelector('[data-a="block"]')`);
      TRACE(other.label, 'blocked');
    }
    await s.tv.until(`document.querySelector('.sd-clash') || document.querySelector('.sd-splash.over')`);
    if (await s.tv.eval(`!!document.querySelector('.sd-splash.over')`)) return null;
  }
  await p.until(`document.querySelector('[data-a="end"]')`);
  await tap(p, '[data-a="end"]', `!document.querySelector('.sd-phone.myturn')`);
  return p;
}

// ------------------------------------------------------ 1. two phones
{
  const s = await startSession({ players: 2, game: 'spell-duel' });
  try {
    const [ann, ben] = s.phones;
    await s.tv.until(`document.querySelector('.sd-pick')`);
    await ann.click('[data-pick="0"]');
    await s.tv.until(`document.querySelectorAll('.sd-chip.done').length === 1`);
    // The pick stays secret until both have picked.
    assert.ok(!(await s.tv.text()).includes('Wildfire ✓'));
    await ben.click('[data-pick="2"]');
    await ann.until(`document.querySelector('[data-a="keep"]')`);
    await ben.until(`document.querySelector('[data-a="keep"]')`);
    // Opening hands: none of the cards in them are on the main screen.
    await s.tv.until(`document.body.innerText.includes('Opening hands')`);
    const tvText = await s.tv.text();
    for (const p of s.phones) {
      const names = await handNames(p);
      assert.equal(names.length, 7, 'seven cards');
      for (const n of names) assert.ok(!tvText.includes(n), `${n} from a hand is on the main screen`);
    }
    if (DOCS) await ann.shot('tests/e2e/out/spell-duel/phone-mulligan.png');
    const annFirst = await handNames(ann);
    await ann.click('[data-a="mulligan"]');
    await ann.until(`document.body.innerText.includes('Waiting for')`);
    assert.notDeepEqual(await handNames(ann), annFirst, 'a new hand');
    await ben.click('[data-a="keep"]');
    await s.tv.until(`document.querySelector('.sd-side.turn')`);
    assert.match(await s.tv.text(), /Wildfire/);
    assert.match(await s.tv.text(), /Deep Roots/);
    console.log('deck picks and mulligan: ok');

    let turns = 0, shotTv = false, shotPhone = false;
    for (let k = 0; k < 12; k++) {
      // Before a turn, show a card sheet on the phone for the screenshots.
      if (DOCS && !shotPhone && k >= 6) {
        for (const p of s.phones) {
          if ((await has(p, '.sd-phone.myturn')) && (await has(p, '.sd-row.live'))) {
            await tap(p, '.sd-row.live', `document.querySelector('.sd-sheet')`);
            await p.shot(`${DOCS}/phone-play.png`);
            await s.theme('night');
            await p.shot(`${DOCS}/phone-play-night.png`);
            await s.theme('day');
            await tap(p, '.sd-sheet [data-a="cancel"]', `!document.querySelector('.sd-sheet')`);
            shotPhone = true;
          }
        }
      }
      const who = await playTurn(s, s.phones);
      if (!who) break;
      turns++;
      await s.sleep(300);
      await assertHandsHidden(s, s.phones);
      if (DOCS && !shotTv && turns >= 9) {
        await s.sleep(2500);
        await s.theme('night');
        await s.tv.shot(`${DOCS}/tv-night.png`);
        await s.theme('day');
        await s.tv.shot(`${DOCS}/tv-day.png`);
        shotTv = true;
      }
    }
    assert.ok(turns >= 8, `${turns} turns by tap`);
    console.log(`${turns} turns by tap: ok`);

    // One more attack, this time stopping at the block screen for a shot.
    if (DOCS) {
      for (let k = 0; k < 6; k++) {
        let p = null, other = null;
        for (const [i, q] of s.phones.entries()) if (await has(q, '.sd-phone.myturn')) { p = q; other = s.phones[1 - i]; }
        if (!p) break;
        if (await has(p, '[data-a="attack-mode"]:not([disabled])')) {
          await tap(p, '[data-a="attack-mode"]:not([disabled])', `document.querySelector('[data-a="attack"]')`);
          await tap(p, '[data-a="attack"]:not([disabled])', `!document.querySelector('[data-a="attack"]')`);
          await s.sleep(500);
          if (await has(other, '[data-a="block"]')) {
            if (await has(other, '[data-blocker]:not([disabled]):not(.off)')) await tap(other, '[data-blocker]:not([disabled]):not(.off)', `document.querySelector('[data-blocker].on')`);
            await other.shot(`${DOCS}/phone-block.png`);
            await tap(other, '[data-a="block"]', `!document.querySelector('[data-a="block"]')`);
            break;
          }
        }
        if (!(await playTurn(s, s.phones, { attack: false }))) break;
      }
    }
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('spell duel table e2e: ok');
  } finally {
    await s.close();
  }
}

// ------------------------------------------- 2. one phone against a bot
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
    await ann.click('[data-start="spell-duel"]:not([disabled])');
    await ann.click('[data-pick="1"]');
    await ann.click('[data-a="keep"]', 15000);
    await s.tv.until(`document.querySelector('.sd-side.turn')`, 20000);
    assert.equal(await s.tv.eval(`[...document.querySelectorAll('.sd-av')].filter((a) => a.textContent === '🤖').length`), 1, 'the bot is marked');
    let mine = 0;
    for (let k = 0; k < 8; k++) {
      await ann.until(`document.querySelector('.sd-phone.myturn') || document.querySelector('[data-a="block"]') || document.querySelector('[data-a="rematch"]')`, 60000);
      if (await has(ann, '[data-a="rematch"]')) break;
      if (await has(ann, '[data-a="block"]')) {
        await tap(ann, '[data-a="block"]', `!document.querySelector('[data-a="block"]')`);
        continue;
      }
      if (await has(ann, '.sd-row.live')) {
        await tap(ann, '.sd-row.live', `document.querySelector('.sd-sheet')`);
        const sel = (await has(ann, '.sd-sheet [data-target]')) ? '.sd-sheet [data-target]' : '.sd-sheet [data-a="play"]';
        await tap(ann, sel, `!document.querySelector('.sd-sheet')`);
      }
      await tap(ann, '[data-a="end"]', `!document.querySelector('.sd-phone.myturn')`);
      mine++;
    }
    assert.ok(mine >= 4, `Ann played ${mine} turns against the bot`);
    const log = await s.tv.eval(`document.querySelector('.sd-log')?.innerText || ''`);
    assert.ok(log.length > 0, 'the bot plays');
    console.log(`single player vs a bot, ${mine} turns: ok`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
clearTimeout(watchdog);
console.log('spell-duel e2e: ok');
