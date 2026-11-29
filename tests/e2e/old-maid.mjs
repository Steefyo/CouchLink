// Plays Old Maid through real TV and phone tabs, then one phone against bots.
//   node tests/e2e/old-maid.mjs                # check
//   node tests/e2e/old-maid.mjs --screenshots  # also refresh docs/games/old-maid/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/old-maid' : null;
const TRACE = process.env.TRACE ? (...a) => console.log('  ·', ...a) : () => {};
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

const handOf = (p) => p.eval(`[...document.querySelectorAll('.om-hand .om-card')].map((c) => c.getAttribute('aria-label'))`);

/** The main screen only ever shows card faces that are on the pile (or flying to it). */
async function assertNoHandsOnTV(s) {
  const faces = await s.tv.eval(`[...document.querySelectorAll('.om-felt .om-card:not(.om-back)')]
    .filter((c) => !c.classList.contains('pile') && !c.classList.contains('pairfly') && !c.closest('.om-flip')).length`);
  assert.equal(faces, 0, 'no loose face-up cards on the main screen');
  const onTV = new Set(await s.tv.eval(`[...document.querySelectorAll('.om-felt .om-card:not(.om-back)')].map((c) => c.getAttribute('aria-label'))`));
  const inPlay = await s.tv.eval(`!document.querySelector('.om-reveal')`);
  if (!inPlay) return;
  for (const p of s.phones) {
    for (const c of await handOf(p)) assert.ok(!onTV.has(c), `${c} from a hand is on the main screen`);
  }
}

/** One draw by whichever phone is up: eye a card, then take it. */
async function drawTurn(s, pick = 0) {
  const end = Date.now() + 20000;
  for (;;) {
    for (const [i, p] of s.phones.entries()) {
      if (!(await p.eval(`!!document.querySelector('.om-phone.turn [data-pos]')`))) continue;
      const n = await p.eval(`document.querySelectorAll('[data-pos]').length`);
      const pos = pick % n;
      TRACE(p.label, 'eyes', pos, 'of', n);
      // Eye it first (unless it already is), then take it.
      // A redraw can swallow a tap, so tap again until it shows.
      const eyed = `!!document.querySelector('.om-backs .eye[data-pos="${pos}"]')`;
      for (let t = 0; t < 10 && !(await p.eval(eyed)); t++) {
        await p.eval(`document.querySelector('[data-pos="${pos}"]:not(.eye)')?.click()`);
        await p.until(eyed, 1500).catch(() => {});
      }
      await p.until(eyed);
      await s.tv.until(`document.querySelector('.om-seat.target .om-card.eye')`);
      TRACE('take');
      for (let t = 0; t < 10 && (await p.eval(`!!document.querySelector('.om-backs .eye')`)); t++) {
        await p.eval(`document.querySelector('[data-a="take"]:not([disabled])')?.click()`);
        await p.until(`!document.querySelector('.om-backs .eye')`, 1500).catch(() => {});
      }
      await p.until(`!document.querySelector('.om-backs .eye')`);
      TRACE('taken');
      await s.sleep(200);
      return i;
    }
    if (await s.tv.eval(`!!document.querySelector('.om-reveal')`)) return -1;
    if (Date.now() > end) throw new Error('nobody could draw');
    await s.sleep(150);
  }
}

// ------------------------------------------------ 1. four phones at a table
{
  const s = await startSession({ players: 4, game: 'old-maid' });
  try {
    const [ann, ben] = s.phones;
    await ben.until(`document.body.innerText.includes('is choosing')`);
    if (DOCS) await ann.shot('tests/e2e/out/old-maid/phone-setup.png');
    await ann.click('[data-rounds="3"]');
    await s.tv.until(`document.querySelectorAll('.om-seat').length === 4 && document.querySelector('.om-pile')`);
    for (const p of s.phones) await p.until(`document.querySelectorAll('.om-hand .om-card').length > 0 || document.body.innerText.includes('safe')`);
    // Nobody holds a pair after the deal.
    for (const p of s.phones) {
      const ranks = (await handOf(p)).map((l) => l.split(' of ')[0]);
      assert.equal(new Set(ranks).size, ranks.length, 'pairs were thrown away');
    }
    assert.match(await s.tv.text(), /draws from/);
    await assertNoHandsOnTV(s);

    // The holder being drawn from is locked; others may rearrange.
    const target = s.phones[1];
    await target.until(`document.querySelector('.om-phone.offering')`);
    assert.ok(await target.eval(`document.querySelector('[data-a="shuffle"]').disabled`), 'locked while being drawn from');
    const cas = s.phones[2];
    const before = await handOf(cas);
    if (before.length >= 3) {
      await cas.click('.om-hand.live [data-i="0"]');
      await cas.click('.om-hand.live [data-i="2"]');
      await cas.until(`document.querySelector('.om-hand [data-i="2"]').getAttribute('aria-label') === ${JSON.stringify(before[0])}`);
      await cas.click('[data-a="shuffle"]:not([disabled])');
      await s.tv.until(`/shuffles/.test(document.body.innerText)`);
      console.log('rearranging and shuffling a hand: ok');
    }

    // Real draws, through taps.
    let draws = 0, shotTv = false, shotPhone = false;
    for (let k = 0; k < 10; k++) {
      const who = await drawTurn(s, k * 3 + 1);
      if (who < 0) break;
      draws++;
      if (draws % 10 === 0) console.log(`  ${draws} draws…`);
      await assertNoHandsOnTV(s);
      TRACE('checked');
      const news = await s.phones[who].eval(`document.querySelector('.om-news')?.innerText || ''`);
      assert.match(news, /You took/, 'the drawer sees what they took');
      if (DOCS && !shotTv && draws >= 6) {
        // Bring the main screen to the front and let the draw finish flying.
        await s.tv.shot('tests/e2e/out/old-maid/warm.png');
        await s.sleep(2500);
        await s.theme('night');
        await s.tv.shot(`${DOCS}/tv-night.png`);
        await s.theme('day');
        await s.tv.shot(`${DOCS}/tv-day.png`);
        shotTv = true;
      }
      if (DOCS && !shotPhone && draws >= 4) {
        for (const p of s.phones) {
          if (await p.eval(`!!document.querySelector('.om-phone.turn [data-pos]')`)) {
            await p.click('[data-pos="1"]');
            await p.until(`document.querySelector('.om-backs .eye')`);
            await p.shot(`${DOCS}/phone-draw.png`);
            for (const q of s.phones) {
              if (await q.eval(`!!document.querySelector('.om-phone.offering')`)) { await q.shot(`${DOCS}/phone-offer.png`); break; }
            }
            await s.theme('night');
            await p.shot(`${DOCS}/phone-draw-night.png`);
            await s.theme('day');
            shotPhone = true;
            break;
          }
        }
      }
    }
    assert.ok(draws >= 8, `${draws} draws by tap`);
    console.log(`${draws} draws by tap at a table of four: ok`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('old maid table e2e: ok');
  } finally {
    await s.close();
  }
}

// ------------------------------- 2. two phones play a round to the reveal
{
  const s = await startSession({ players: 2, game: 'old-maid' });
  try {
    await s.phones[0].click('[data-rounds="3"]');
    await s.tv.until(`document.querySelector('.om-pile')`);
    let draws = 0;
    for (let k = 0; k < 200; k++) {
      const who = await drawTurn(s, k * 5 + 2);
      if (who < 0) break;
      draws++;
      await assertNoHandsOnTV(s);
    }
    console.log(`${draws} draws by tap to the end of a round: ok`);
    // The reveal: one phone holds the queen and is told so.
    await s.tv.until(`document.querySelector('.om-reveal')`);
    assert.match(await s.tv.text(), /is the Old Maid/);
    let losers = 0;
    for (const p of s.phones) if (await p.eval(`!!document.querySelector('.om-verdict.lost')`)) losers++;
    assert.equal(losers, 1, 'one Old Maid');
    if (DOCS) {
      await s.sleep(2500);
      await s.tv.shot(`${DOCS}/tv-reveal.png`);
      for (const p of s.phones) if (await p.eval(`!!document.querySelector('.om-verdict.lost')`)) { await p.shot(`${DOCS}/phone-lost.png`); break; }
    }
    for (const p of s.phones) await p.click('[data-a="next"]');
    await s.tv.until(`document.body.innerText.includes('Round 2 of 3')`);
    console.log('reveal and next round: ok');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}

// -------------------------------------------- 3. one phone against two bots
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="old-maid"]:not([disabled])');
    await ann.click('[data-rounds="1"]');
    await s.tv.until(`document.querySelector('.om-pile')`);
    assert.equal(await s.tv.eval(`[...document.querySelectorAll('.om-seat .om-av')].filter((a) => a.textContent === '🤖').length`), 2, 'bots are marked');
    let mine = 0;
    for (let k = 0; k < 200; k++) {
      await ann.until(`document.querySelector('.om-phone.turn [data-pos]') || document.querySelector('.om-verdict') || document.body.innerText.includes("You're safe")`, 40000);
      if (await ann.eval(`!!document.querySelector('.om-verdict') || document.body.innerText.includes("You're safe")`)) break;
      await ann.click('[data-pos="0"]');
      await ann.click('[data-a="take"]:not([disabled])');
      await ann.until(`!document.querySelector('.om-phone.turn [data-pos]') || !document.querySelector('.om-backs .eye')`);
      mine++;
      await s.sleep(300);
      await assertNoHandsOnTV(s);
    }
    assert.ok(mine >= 2, `Ann drew ${mine} times between the bots`);
    console.log(`single player vs two bots, ${mine} draws: ok`);
    await ann.until(`document.querySelector('.om-verdict')`, 60000);
    await s.tv.until(`document.querySelector('.om-reveal')`);
    assert.match(await s.tv.text(), /wins?!|equally/);
    await ann.click('[data-a="rematch"]');
    await s.tv.until(`document.querySelector('.om-pile')`);
    console.log('one round over, play again: ok');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
console.log('old-maid e2e: ok');
