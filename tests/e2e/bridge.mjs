// Plays Bridge through real TV and phone tabs: four phones bid 1NT – 3NT,
// doubled, and play the first tricks (declarer playing dummy's cards from
// their phone); then one phone plays a whole deal against three bots.
//   node tests/e2e/bridge.mjs                # check
//   node tests/e2e/bridge.mjs --screenshots  # also refresh docs/games/bridge/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/bridge' : null;
const t0 = Date.now();
const step = (m) => { if (process.env.VERBOSE) console.log(((Date.now() - t0) / 1000).toFixed(1), m); };
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

/** The main screen shows face-up cards only in the trick and in dummy. */
async function assertNoHandsOnTV(tv) {
  const leak = await tv.eval(`[...document.querySelectorAll('.br-felt .br-card:not(.br-back)')]
    .filter((c) => !c.closest('.br-dummy') && !c.closest('.br-slot') && !c.closest('.br-burst')).length`);
  const over = await tv.eval(`!!document.querySelector('.br-diag')`);
  if (!over) assert.equal(leak, 0, 'no hand is face up on the main screen');
}

const auctionLen = (tv) => tv.eval(`document.querySelectorAll('.br-mid-auction .br-call').length`);

/** One call from a phone through the bidding box. */
async function call(s, p, what) {
  step(`call ${JSON.stringify(what)}`);
  const n = await auctionLen(s.tv);
  await p.until(`document.querySelector('.br-bidbox')`);
  if (typeof what === 'string') await p.click(`[data-call="${what}"]:not([disabled])`);
  else await p.click(`[data-level="${what[0]}"][data-strain="${what[1]}"]`);
  await p.until(`!document.querySelector('[data-a="call"]').disabled`);
  await p.click('[data-a="call"]');
  await s.tv.until(`document.querySelectorAll('.br-mid-auction .br-call').length > ${n} || !document.querySelector('.br-mid-auction')`);
}

/** The phone whose turn it is in play picks a lit card and plays it. */
async function playOne(s) {
  const end = Date.now() + 15000;
  for (;;) {
    for (const [i, p] of s.phones.entries()) {
      const where = await p.eval(`document.querySelector('.br-hand.live .br-card.lit') ? 'hand' : document.querySelector('.br-dummy.live .br-card.lit') ? 'dummy' : null`);
      const sel0 = where === 'hand' ? '.br-hand.live .br-card.lit.picked, .br-hand.live .br-card.lit' : '.br-dummy.live .br-card.lit.picked, .br-dummy.live .br-card.lit';
      if (!where) continue;
      const sel = sel0;
      const cardId = await p.eval(`document.querySelector('${sel}').dataset.card`);
      if (!await p.eval(`document.querySelector('${sel}').classList.contains('picked')`)) await p.click(sel);
      await p.until(`!document.querySelector('[data-a="play"]').disabled`);
      await p.click('[data-a="play"]');
      await s.tv.until(`document.querySelector('.br-slot .br-card') || document.querySelector('.br-result')`);
      await p.until(`!document.querySelector('[data-card="${cardId}"].lit')`);
      step(`played ${i} ${where} ${cardId}`);
      return { i, where };
    }
    if (Date.now() > end) throw new Error('nobody could play');
    await s.sleep(150);
  }
}

// ---------------------------------------------- 1. four phones at the table
{
  step('part 1');
  const s = await startSession({ players: 4, game: 'bridge' });
  step('session up');
  try {
    const [ann, ben, cas, dee] = s.phones; // North, East, South, West
    await s.tv.until(`document.querySelector('.br-mid-auction')`);
    for (const p of s.phones) await p.until(`document.querySelectorAll('.br-hand .br-card').length === 13`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.br-plate').length`), 4);
    assert.match(await s.tv.text(), /North deals/);
    await assertNoHandsOnTV(s.tv);
    assert.equal(await ben.eval(`!!document.querySelector('.br-bidbox')`), false, 'East waits for the dealer');
    assert.equal(await ann.eval(`document.querySelectorAll('.br-bb[data-level]').length`), 35, 'every bid is open to the dealer');

    if (DOCS) {
      await ann.click('[data-level="1"][data-strain="N"]');
      await ann.shot(`${DOCS}/phone-bid.png`);
    }
    await call(s, ann, [1, 'N']);
    // East can double North's 1NT; the bidding box starts above 1NT.
    assert.equal(await ben.eval(`document.querySelectorAll('.br-bb[data-level]').length`), 30);
    assert.equal(await ben.eval(`document.querySelector('[data-call="double"]').disabled`), false);
    assert.equal(await ben.eval(`document.querySelector('[data-call="redouble"]').disabled`), true);
    await call(s, ben, 'pass');
    assert.equal(await cas.eval(`document.querySelector('[data-call="double"]').disabled`), true, 'no doubling partner');
    await call(s, cas, [3, 'N']);
    await call(s, dee, 'double');
    assert.equal(await ann.eval(`document.querySelector('[data-call="redouble"]').disabled`), false, 'North may redouble');
    await call(s, ann, 'pass');
    assert.equal(await ben.eval(`document.querySelector('[data-call="redouble"]').disabled`), true, 'East is on the doubling side');
    await call(s, ben, 'pass');
    await call(s, cas, 'pass');
    await s.tv.until(`document.querySelector('.br-trick')`);
    assert.match(await s.tv.text(), /Ann makes|Ben makes/);
    assert.match(await s.tv.text(), /DECLARER/i);
    assert.equal(await s.tv.eval(`!!document.querySelector('.br-felt .br-dummy')`), false, 'dummy stays hidden until the lead');
    assert.match(await ann.text(), /North/);
    await assertNoHandsOnTV(s.tv);
    console.log('auction 1NT – 3NT – X, legal calls only: ok');

    // East leads; then dummy (South) goes face up and North plays its cards.
    const first = await playOne(s);
    assert.equal(first.i, 1, 'East makes the opening lead');
    await s.tv.until(`document.querySelectorAll('.br-felt .br-dummy .br-card').length === 13`);
    await cas.until(`document.body.innerText.includes('You are dummy')`);
    await ann.until(`document.querySelector('.br-dummy.live')`);
    assert.match(await ann.text(), /Play from dummy/);
    if (DOCS) {
      await ann.click('.br-dummy.live .br-card.lit');
      await ann.shot(`${DOCS}/phone-dummy.png`);
    }
    const second = await playOne(s);
    assert.deepEqual(second, { i: 0, where: 'dummy' }, 'declarer plays dummy from their phone');
    assert.equal(await cas.eval(`!!document.querySelector('.br-card.lit')`), false, "dummy's phone never plays");
    await assertNoHandsOnTV(s.tv);

    let shot = false;
    for (let k = 0; k < 10; k++) {
      await playOne(s);
      await assertNoHandsOnTV(s.tv);
      if (DOCS && !shot && k >= 6 && await s.tv.eval(`document.querySelectorAll('.br-slot .br-card').length >= 2`)) {
        await s.sleep(500);
        await s.tv.shot(`${DOCS}/tv-day.png`);
        await s.theme('night');
        await s.tv.shot(`${DOCS}/tv-night.png`);
        for (const p of [ben, dee, ann]) {
          if (await p.eval(`!!document.querySelector('.br-hand.live .br-card.lit')`)) { await p.shot(`${DOCS}/phone-play-night.png`); break; }
        }
        await s.theme('day');
        shot = true;
      }
    }
    const tricks = await s.tv.eval(`document.querySelector('.br-tricks').innerText`);
    assert.match(tricks, /\d/);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.br-felt .br-dummy .br-card').length < 13`), true, 'dummy shrinks as it plays');
    console.log('twelve cards played by tapping, dummy face up on the main screen: ok');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}

// ------------------------------------------------- 2. one phone, three bots
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    for (let i = 1; i <= 3; i++) {
      await ann.click('[data-addbot]');
      await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === ${i}`);
    }
    await ann.click('[data-start="bridge"]:not([disabled])');
    await s.tv.until(`document.querySelector('.br-tv')`);
    assert.equal(await s.tv.eval(`[...document.querySelectorAll('.br-plate .br-av')].filter((a) => a.textContent === '🤖').length`), 3, 'bots are marked');
    let mine = 0;
    for (let k = 0; k < 400; k++) {
      await ann.until(`document.querySelector('.br-bidbox') || document.querySelector('.br-card.lit') || document.querySelector('.br-verdict')`, 150000);
      if (await ann.eval(`!!document.querySelector('.br-verdict')`)) break;
      if (await ann.eval(`!!document.querySelector('.br-bidbox')`)) {
        // Ann deals: she opens 1NT, then passes.
        const first = await ann.eval(`document.querySelectorAll('.br-bb[data-level]').length === 35`);
        await call(s, ann, first ? [1, 'N'] : 'pass');
      } else {
        await playOne(s);
      }
      mine++;
      await assertNoHandsOnTV(s.tv);
    }
    assert.ok(mine >= 2, `Ann acted ${mine} times between the bots`);
    await ann.until(`document.querySelector('.br-verdict')`);
    const passedOut = await ann.eval(`document.body.innerText.includes('Passed out')`);
    if (!passedOut) {
      await s.tv.until(`document.querySelector('.br-result')`);
      assert.match(await s.tv.text(), /Made|Down/);
      assert.equal(await s.tv.eval(`document.querySelectorAll('.br-diag').length`), 4, 'every hand is shown once the deal is over');
      assert.match(await s.tv.text(), /Chicago score/i);
      await s.sleep(3800);
      await ann.shot('tests/e2e/out/bridge/phone-result.png');
      await s.tv.shot('tests/e2e/out/bridge/tv-result.png');
    }
    await ann.click('[data-a="next"]');
    await s.tv.until(`document.querySelector('.br-mid-auction')`, 20000);
    assert.match(await s.tv.text(), passedOut ? /Deal 1 of 4/ : /Deal 2 of 4/);
    console.log(`single player vs three bots, ${mine} actions, next deal: ok`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
console.log('bridge e2e: ok');
