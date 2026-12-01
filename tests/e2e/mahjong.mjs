// Plays Mahjong through real main-screen and phone tabs: four phones set up,
// roll, discard by tapping tiles twice and answer claims (claiming a set
// when one is offered, letting one window run out); then one phone plays
// against three bots.
//   node tests/e2e/mahjong.mjs                # check
//   node tests/e2e/mahjong.mjs --screenshots  # also refresh docs/games/mahjong/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/mahjong' : null;
const t0 = Date.now();
const step = (m) => { if (process.env.VERBOSE) console.log(((Date.now() - t0) / 1000).toFixed(1), m); };
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

/** The game state the main screen keeps (for checking what it shows). */
const stateOf = (tv) => tv.eval(`JSON.parse(sessionStorage.getItem('couchlink-host')).game`);

/** Hands stay hidden: each seat shows backs for its hand and face-up tiles
 *  only for exposed sets and flowers; the pools only hold discards. */
async function assertNoLeaks(tv) {
  const g = await stateOf(tv);
  if (g.phase !== 'play') return;
  const shown = await tv.eval(`['b','r','t','l'].map((p) => {
    const s = document.querySelector('.mj-seat.at-' + p);
    return { backs: s.querySelectorAll('.mj-backs i').length, up: s.querySelectorAll('.mj-sets .mj-t:not(.mj-back)').length,
      down: s.querySelectorAll('.mj-sets .mj-back').length,
      pool: document.querySelectorAll('.mj-pool.p-' + p + ' .mj-t').length };
  })`);
  g.seats.forEach((x, i) => {
    const open = x.melds.filter((m) => m.kind !== 'concealed_kong').reduce((a, m) => a + (m.kind === 'pung' || m.kind === 'chow' ? 3 : 4), 0);
    const hidden = x.melds.filter((m) => m.kind === 'concealed_kong').length * 4;
    assert.equal(shown[i].backs, x.hand.length, `seat ${i}: one back per tile in hand`);
    assert.equal(shown[i].up, open + x.flowers.length, `seat ${i}: only sets and flowers face up`);
    assert.equal(shown[i].down, hidden, `seat ${i}: concealed kongs face down`);
    assert.equal(shown[i].pool, x.discards.filter((d) => !d.taken).length, `seat ${i}: the pool holds the discards`);
  });
  assert.equal(await tv.eval(`!!document.querySelector('.mj-hand, .hd')`), false);
}

/** One move by whichever phone has something to do. Returns what it did. */
async function move(s, { claim = true, letTimeout = false } = {}) {
  const end = Date.now() + 20000;
  for (;;) {
    for (const [i, p] of s.phones.entries()) {
      const what = await p.eval(`document.querySelector('.mj-claim') ? 'claim' : document.querySelector('.mj-hand.live [data-i]') ? 'turn' : document.querySelector('[data-a="next"]') ? 'next' : null`);
      if (what === 'claim') {
        if (letTimeout) {
          step(`phone ${i} lets the window run out`);
          await p.until(`!document.querySelector('.mj-claim')`, 12000);
          return { i, what: 'timeout' };
        }
        const call = claim ? await p.eval(`(document.querySelector('[data-call="pung"], [data-call="chow"], [data-call="kong"], [data-call="win"]') || {}).dataset?.call || null`) : null;
        step(`phone ${i} ${call || 'pass'}`);
        await p.click(call ? `[data-call="${call}"]` : '[data-call="pass"]');
        await p.until(`!document.querySelector('.mj-claim')`);
        return { i, what: call || 'pass' };
      }
      if (what === 'turn') {
        const n = await p.eval(`document.querySelectorAll('.mj-hand [data-i]').length`);
        const k = n - 1;
        const t = await p.eval(`document.querySelector('.mj-hand [data-i="${k}"]').dataset.t`);
        await p.click(`.mj-hand [data-i="${k}"]`);
        await p.until(`document.querySelector('.mj-hand .sel')`);
        await p.click(`.mj-hand [data-i="${k}"]`);
        await p.until(`!document.querySelector('.mj-hand.live') || document.querySelectorAll('.mj-hand [data-i]').length !== ${n}`);
        step(`phone ${i} discards ${t}`);
        return { i, what: 'discard', t };
      }
      if (what === 'next') {
        await p.click('[data-a="next"]');
        return { i, what: 'next' };
      }
    }
    if (Date.now() > end) throw new Error('nobody had a move');
    await s.sleep(150);
  }
}

// ------------------------------------------------------- four phones
{
  step('part 1');
  const s = await startSession({ players: 4, game: 'mahjong' });
  try {
    const [ann, ben] = s.phones;
    await s.tv.until(`document.querySelector('.mj-table.setup')`);
    assert.match(await s.tv.text(), /sets up the game/);
    assert.equal(await ben.eval(`!!document.querySelector('[data-a="start"]')`), false, 'only the first seat sets up');
    await ann.click('[data-min="1"]');
    await s.tv.until(`document.body.innerText.includes('Minimum 1 faan')`);
    await ann.click('[data-a="start"]');
    await ann.click('[data-a="roll"]');
    await s.tv.until(`document.querySelectorAll('.mj-st').length === 72`);
    for (const [i, p] of s.phones.entries()) await p.until(`document.querySelectorAll('.mj-hand [data-i]').length === ${i === 0 ? 14 : 13}`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.mj-seat').length`), 4);
    await assertNoLeaks(s.tv);
    console.log('setup, roll and deal: ok');

    const did = [];
    let timedOut = false, claimed = null;
    for (let k = 0; k < 40; k++) {
      const g = await stateOf(s.tv);
      if (g.phase !== 'play') break;
      const r = await move(s, { letTimeout: !timedOut && claimed != null });
      if (r.what === 'timeout') timedOut = true;
      if (['pung', 'chow', 'kong'].includes(r.what) && !claimed) {
        claimed = r.what;
        await s.tv.until(`document.querySelector('.mj-banner')?.innerText.includes('${r.what.toUpperCase()}!')`);
        if (DOCS) await s.tv.shot(`tests/e2e/out/mahjong-claim.png`);
      }
      did.push(r.what);
      await assertNoLeaks(s.tv);
      if (timedOut && claimed && did.filter((x) => x === 'discard').length >= 14) break;
    }
    assert.ok(did.filter((x) => x === 'discard').length >= 8, `phones discarded: ${did.join(' ')}`);
    console.log(`phones played by taps: ${did.length} moves${claimed ? `, claimed a ${claimed}` : ''}${timedOut ? ', a claim window timed out' : ''}`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}

// ------------------------------------------- one phone against three bots
{
  step('part 2');
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    for (let i = 0; i < 3; i++) await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 3`);
    await ann.click('[data-start="mahjong"]:not([disabled])');
    await ann.click('[data-a="start"]');
    await ann.click('[data-a="roll"]');
    await ann.until(`document.querySelectorAll('.mj-hand [data-i]').length === 14`);
    let shots = false;
    for (let k = 0; k < 12; k++) {
      const g = await stateOf(s.tv);
      if (g.phase !== 'play') break;
      const r = await move(s, { claim: true });
      await assertNoLeaks(s.tv);
      const discards = g.seats.reduce((a, x) => a + x.discards.length, 0);
      if (DOCS && !shots && discards >= 18) {
        // Wait for Ann's next turn, passing on any claim meanwhile.
        const until = Date.now() + 30000;
        let live = false;
        while (Date.now() < until && !(live = await ann.eval(`!!document.querySelector('.mj-hand.live')`))) {
          if ((await stateOf(s.tv)).phase !== 'play') break;
          if (await ann.eval(`!!document.querySelector('.mj-claim')`)) await ann.click('[data-call="pass"]');
          await s.sleep(200);
        }
        if (!live) continue;
        shots = true;
        await ann.click('.mj-hand [data-i="3"]');
        await s.theme('night');
        await s.tv.shot(`${DOCS}/tv-night.png`);
        await ann.shot(`${DOCS}/phone-turn-night.png`);
        await s.theme('day');
        await s.tv.shot(`${DOCS}/tv-day.png`);
        await ann.shot(`${DOCS}/phone-turn.png`);
      }
      step(`single ${k} ${r.what}`);
    }
    // Bots moved: someone other than Ann discarded.
    const g = await stateOf(s.tv);
    assert.ok(g.seats.slice(1).some((x) => x.discards.length > 0), 'bots discard');
    console.log('one phone with three bots: ok');
    if (DOCS) {
      // A claim on the phone, if one comes up in the next few moves.
      for (let k = 0; k < 30; k++) {
        if (await ann.eval(`!!document.querySelector('.mj-claim')`)) { await ann.shot(`${DOCS}/phone-claim.png`); break; }
        const gg = await stateOf(s.tv);
        if (gg.phase !== 'play') break;
        if (await ann.eval(`!!document.querySelector('.mj-hand.live')`)) await move(s);
        await s.sleep(300);
      }
    }
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
console.log('mahjong e2e: ok');
