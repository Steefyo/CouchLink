// Plays UNO through real TV and phone tabs, then a single player against bots.
//   node tests/e2e/uno.mjs                # check
//   node tests/e2e/uno.mjs --screenshots  # also refresh docs/games/uno/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/uno' : null;
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

/** The main screen may show at most the few played cards on the pile, never a hand. */
async function assertNoHandsOnTV(tv) {
  const faces = await tv.eval(`document.querySelectorAll('.un-felt .un-card:not(.un-back):not(.un-empty)').length`);
  const playing = await tv.eval(`!!document.querySelector('.un-discard')`);
  if (playing) assert.ok(faces <= 3, `only the discard pile is face up on the main screen (saw ${faces})`);
}

const handSize = (p) => p.eval(`document.querySelectorAll('.un-hand .un-card').length`);

/**
 * One move for the phone whose turn it is. `uno`: call UNO when it applies.
 * Returns what it did, or null when it isn't this phone's move.
 */
async function move(p, { uno = true, colour = 'blue', stack = false } = {}) {
  if (uno && (await handSize(p)) === 2 && await p.eval(`!!document.querySelector('[data-a="uno"]:not([disabled])')`)) {
    await p.click('[data-a="uno"]:not([disabled])');
    await p.until(`document.querySelector('[data-a="uno"]')?.textContent.includes('✓')`);
  }
  const did = await p.eval(`(() => {
    const q = (s) => document.querySelector(s);
    if (!q('.un-phone.turn')) return null;
    const pick = (s, what) => { const el = q(s); if (el) { el.click(); return what; } return null; };
    if (${stack}) {
      // Stack a +2 when facing one, and lead with +2s, so stacks happen.
      const two = pick('.un-hand.live .un-card.lit[aria-label$="Draw Two"]', 'play');
      if (two) return q('.un-ph-text h2')?.textContent.includes('coming your way') ? 'stack' : two;
    }
    return pick('[data-a="accept"]', 'accept') || pick('.un-hand.live .un-card.lit', 'play')
      || pick('[data-a="keep"]', 'keep') || pick('[data-a="draw"]:not([disabled])', 'draw');
  })()`);
  if ((did === 'play' || did === 'stack') && await p.eval(`!!document.querySelector('.un-sheet')`)) {
    await p.click(`[data-colour="${colour}"]`);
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
    if (await s.tv.eval(`!!document.querySelector('.un-result')`)) {
      // Round over: everyone taps Next round (or the game is over).
      if (!(await s.phones[0].eval(`!!document.querySelector('[data-a="next"]')`))) return null;
      for (const p of s.phones) await p.click('[data-a="next"]');
      await s.tv.until(`document.querySelector('.un-discard')`);
      return { i: -1, did: 'next' };
    }
    if (Date.now() > end) throw new Error('nobody could move');
    await s.sleep(150);
  }
}

// ------------------------------------------------ 1. three phones at a table
{
  const s = await startSession({ players: 3, game: 'uno' });
  try {
    const [ann, ben, cas] = s.phones;
    await ben.until(`document.body.innerText.includes('is choosing')`);
    await ann.click('[data-mode="points"]');
    await s.tv.until(`document.querySelector('.un-discard .un-card')`);
    for (const p of s.phones) await p.until(`document.querySelectorAll('.un-hand .un-card').length >= 7`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.un-seat').length`), 3);
    assert.match(await s.tv.text(), /is up/);
    await assertNoHandsOnTV(s.tv);

    // Play real turns. Ben "forgets" UNO; someone else catches him.
    let caught = false, shotHand = false;
    for (let k = 0; k < 300; k++) {
      // Ben forgets UNO, the others always call it.
      const t = await turn(s, (i) => ({ uno: i !== 1 }));
      if (!t) break;
      if (t.did === 'next') { console.log(`round over after ${k} turns, next round`); continue; }
      await assertNoHandsOnTV(s.tv);
      if (DOCS && !shotHand && k >= 4) {
        // A phone with playable cards lit, in the middle of the game.
        for (const ph of s.phones) {
          if (await ph.eval(`!!document.querySelector('.un-phone.turn .un-card.lit') && !document.querySelector('[data-a="keep"]')`)) {
            await ph.shot(`${DOCS}/phone-hand.png`);
            shotHand = true;
            break;
          }
        }
      }
      const catcher = cas;
      const exposed = t.i === 1 && ['play', 'wild'].includes(t.did)
        && await catcher.until(`document.querySelector('.un-catch')`, 2500).then(() => true, () => false);
      if (exposed) {
        if (DOCS) await catcher.shot(`${DOCS}/phone-catch.png`);
        await catcher.click('.un-catch');
        await s.tv.until(`/caught/.test(document.body.innerText)`);
        if (DOCS) {
          await s.theme('night');
          await s.tv.shot(`${DOCS}/tv-night.png`);
          await s.theme('day');
        }
        caught = true;
        assert.ok((await handSize(ben)) >= 3, 'Ben drew two');
        break;
      }
    }
    assert.ok(caught, 'Ben forgot UNO and was caught');
    console.log('played turns, Ben was caught without UNO: ok');

    if (DOCS) {
      // A few more turns for a busy day shot, and a phone at night.
      for (let k = 0; k < 3; k++) if (!(await turn(s))) break;
      await s.tv.shot(`${DOCS}/tv-day.png`);
      await s.theme('night');
      for (const p of s.phones) {
        if (await p.eval(`!!document.querySelector('.un-hand')`)) { await p.shot(`${DOCS}/phone-hand-night.png`); break; }
      }
      await s.theme('day');
    }
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('uno table e2e: ok');
  } finally {
    await s.close();
  }
}

// -------------------------------------------- 2. one phone against two bots
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="uno"]:not([disabled])');
    await ann.click('[data-mode="single"]');
    await s.tv.until(`document.querySelector('.un-discard .un-card')`);
    assert.equal(await s.tv.eval(`[...document.querySelectorAll('.un-seat .un-av')].filter((a) => a.textContent === '🤖').length`), 2, 'bots are marked');
    // Ann plays every turn she gets until the single round is over.
    let mine = 0;
    for (let k = 0; k < 150; k++) {
      await ann.until(`document.querySelector('.un-phone.turn') || document.querySelector('.un-verdict')`, 30000);
      if (await ann.eval(`!!document.querySelector('.un-verdict')`)) break;
      if (await move(ann)) mine++;
      await s.sleep(300);
      await assertNoHandsOnTV(s.tv);
    }
    assert.ok(mine >= 3, `Ann moved ${mine} times between the bots`);
    console.log(`single player vs two bots, ${mine} turns: ok`);
    await ann.until(`document.querySelector('.un-verdict')`, 30000);
    await s.tv.until(`document.querySelector('.un-result')`);
    assert.match(await s.tv.text(), /wins the game/);
    await s.sleep(1500);
    await s.tv.shot('tests/e2e/out/uno/tv-result.png');
    await ann.shot('tests/e2e/out/uno/phone-result.png');
    await ann.click('[data-a="rematch"]');
    await s.tv.until(`document.querySelector('.un-discard .un-card')`);
    console.log('single round over, play again: ok');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}


// --------------------------- 3. house rules: jump-in and +2 stacking by taps
{
  const s = await startSession({ players: 4, game: 'uno' });
  try {
    const [ann, ben] = s.phones;
    await ann.until(`document.querySelector('[data-rule="jump_in"]')`);
    assert.ok(await ann.eval(`document.querySelector('[data-rule="stack4"]').disabled`), '+4 stacking needs +2 stacking');
    await ann.click('[data-rule="jump_in"]');
    await s.tv.until(`document.querySelector('.un-rule-chip[data-rule="jump_in"]')`);
    await ann.click('[data-rule="stack"]');
    await s.tv.until(`document.querySelector('.un-rule-chip[data-rule="stack"]')`);
    await ann.until(`!document.querySelector('[data-rule="stack4"]').disabled`);
    await ben.until(`document.querySelector('.un-rule-chip[data-rule="stack"]')`);
    if (DOCS) await ann.shot(`${DOCS}/phone-rules.png`);
    await ann.click('[data-mode="points"]');
    await s.tv.until(`document.querySelector('.un-discard .un-card')`);
    assert.ok(await s.tv.eval(`!!document.querySelector('.un-foot-tv .un-rule-chip[data-rule="jump_in"]')`), 'rule chips on the main screen');

    let jumped = 0, stacked = 0, shotJump = false, shotStack = false;
    for (let k = 0; k < 500 && !(jumped >= 2 && stacked >= 1); k++) {
      // A jump-in chance beats the player who is up.
      let jumper = -1;
      for (const [i, p] of s.phones.entries()) {
        if (await p.eval(`!!document.querySelector('.un-jump')`)) { jumper = i; break; }
      }
      if (jumper >= 0) {
        const p = s.phones[jumper];
        if (DOCS && !shotJump) { await p.shot(`${DOCS}/phone-jump.png`); shotJump = true; }
        const before = await handSize(p);
        await p.click('.un-jump');
        const ok = await s.tv.until(`/jumped in/.test(document.querySelector('.un-feed')?.innerText || '') || document.querySelector('.un-result')`, 4000).then(() => true, () => false);
        // Someone may have moved first and taken the chance away.
        if (ok && (await handSize(p)) === before - 1) {
          jumped++;
          await assertNoHandsOnTV(s.tv);
          if (jumped === 1) {
            await s.tv.until(`document.querySelector('.un-burst.jump')`, 3000).catch(() => {});
            if (DOCS) await s.tv.shot(`${DOCS}/tv-jump.png`);
          }
          console.log(`turn ${k}: ${s.phones[jumper].label} jumped in`);
        }
        await s.sleep(300);
        continue;
      }
      const t = await turn(s, { stack: true });
      if (!t) break;
      if (t.did === 'next') continue;
      if (t.did === 'stack') {
        await s.tv.until(`+(document.querySelector('.un-stack')?.textContent || '0') >= 4 || document.querySelector('.un-result')`, 4000);
        if (await s.tv.eval(`!!document.querySelector('.un-stack')`)) {
          stacked++;
          console.log(`turn ${k}: stacked, the main screen shows ${await s.tv.eval(`document.querySelector('.un-stack').textContent`)}`);
          if (DOCS && !shotStack) {
            await s.theme('night');
            await s.tv.shot(`${DOCS}/tv-stack-night.png`);
            await s.theme('day');
            shotStack = true;
          }
        }
      }
    }
    assert.ok(jumped >= 2, `jumped in ${jumped} times`);
    assert.ok(stacked >= 1, `stacked ${stacked} times`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log(`jump-in (${jumped}) and +2 stacking (${stacked}) by phone taps: ok`);
  } finally {
    await s.close();
  }
}

// ------------------------------------------- 4. teams: the partner's hand
{
  const s = await startSession({ players: 4, game: 'uno' });
  try {
    const [ann, ben, cas, dee] = s.phones;
    await ann.click('[data-rule="teams"]');
    await s.tv.until(`document.querySelector('.un-rule-chip[data-rule="teams"]')`);
    await ann.click('[data-mode="points"]');
    await s.tv.until(`document.querySelector('.un-discard .un-card')`);
    const pairs = [[ann, cas, 'Cas'], [cas, ann, 'Ann'], [ben, dee, 'Dee'], [dee, ben, 'Ben']];
    const check = async () => {
      for (const [me, mate, name] of pairs) {
        await me.until(`document.querySelector('.un-partner')?.innerText.includes(${JSON.stringify(name)})`);
        assert.equal(await me.eval(`document.querySelectorAll('.un-partner').length`), 1, 'one partner strip');
        const want = await handSize(mate);
        await me.until(`document.querySelectorAll('.un-partner-cards .un-card').length === ${want}`, 4000);
      }
      assert.equal(await s.tv.eval(`document.querySelectorAll('.un-partner, .un-hand').length`), 0, 'no hand on the main screen');
      await assertNoHandsOnTV(s.tv);
    };
    await check();
    assert.match(await s.tv.text(), /Team A/);
    assert.match(await s.tv.text(), /Team Ann & Cas/);
    for (let k = 0; k < 8; k++) {
      const t = await turn(s);
      if (!t || t.did === 'next') break;
      await s.sleep(300);
      await check();
    }
    if (DOCS) {
      await ann.shot(`${DOCS}/phone-partner.png`);
      await s.tv.shot(`${DOCS}/tv-teams.png`);
    }
    console.log('teams: partner strips match the partner hands, the main screen shows none: ok');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
console.log('uno e2e: ok');
