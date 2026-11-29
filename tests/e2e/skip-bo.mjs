// Plays Skip-Bo through real main screen and phone tabs, then a single
// player with bots and teams.
//   node tests/e2e/skip-bo.mjs                # check
//   node tests/e2e/skip-bo.mjs --screenshots  # also refresh docs/games/skip-bo/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/skip-bo' : null;
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

/** The main screen shows stockpile tops and discard piles, never a hand or a buried stockpile card. */
async function assertNoHandsOnTV(tv) {
  const bad = await tv.eval(`(() => {
    if (document.querySelector('.sb-hand, .sb-hcard')) return 'a hand is drawn';
    for (const s of document.querySelectorAll('.sb-stock-cards')) {
      const faces = s.querySelectorAll('.sb-card:not(.sb-back):not(.sb-slot)').length;
      if (faces > 1) return 'more than the top of a stockpile is face up';
    }
    return '';
  })()`);
  assert.equal(bad, '', bad);
}

let discards = 0;
const myTurn = (p) => p.eval(`!!document.querySelector('.sb-phone.turn')`);

/**
 * One tap-driven play for the phone whose turn it is: a stockpile card if it
 * fits, else any card that fits, else a discard to end the turn. Returns
 * 'stock', 'play', 'discard', 'pass' or null when it isn't this phone's move.
 */
async function step(p, { shot } = {}) {
  if (!(await myTurn(p))) return null;
  // Try the stockpile first, then everything else.
  const order = await p.eval(`(() => {
    const all = [...document.querySelectorAll('[data-src]:not([disabled])')];
    const key = (b) => (b.dataset.src === 'stock' ? 0 : b.dataset.src === 'mate_stock' ? 1 : b.dataset.src === 'discard' ? 2 : 3);
    return all.map((b, k) => [key(b), k]).sort((a, b) => a[0] - b[0]).map((x) => x[1]);
  })()`);
  for (const k of order) {
    const from = await p.eval(`(() => { const b = [...document.querySelectorAll('[data-src]:not([disabled])')][${k}]; if (!b) return null; b.click(); return b.dataset.src; })()`);
    if (!from) continue;
    await p.until(`document.querySelector('.picked')`, 3000).catch(() => null);
    if (await p.eval(`!!document.querySelector('.sb-target.lit')`)) {
      if (shot) await shot('lit');
      await p.click('.sb-target.lit');
      return from.includes('stock') ? 'stock' : 'play';
    }
    if (from === 'hand' && await p.eval(`!!document.querySelector('[data-drop]')`)) {
      if (shot) await shot('drop');
    }
    // Put it back and try the next one.
    await p.eval(`document.querySelector('.picked')?.click()`);
    await p.until(`!document.querySelector('.picked')`, 3000);
  }
  if (await p.eval(`!!document.querySelector('[data-a="pass"]')`)) {
    await p.click('[data-a="pass"]');
    return 'pass';
  }
  await p.click('.sb-hcard');
  await p.until(`document.querySelector('[data-drop]')`);
  // Spread the discards over the four piles.
  discards++;
  await p.eval(`[...document.querySelectorAll('[data-drop]')][${discards % 4}].click()`);
  return 'discard';
}

/** Plays one whole turn for whichever phone is up. Returns { i, did: [...] }. */
async function turn(s, opts = {}) {
  const end = Date.now() + 20000;
  for (;;) {
    for (const [i, p] of s.phones.entries()) {
      if (!(await myTurn(p))) continue;
      const did = [];
      for (let k = 0; k < 40; k++) {
        const r = await step(p, opts.shot ? { shot: (what) => opts.shot(p, what) } : {});
        if (!r) break;
        did.push(r);
        await s.sleep(200);
        if (r === 'discard' || r === 'pass') break;
        if (await s.tv.eval(`!!document.querySelector('.sb-result')`)) break;
      }
      return { i, did };
    }
    if (await s.tv.eval(`!!document.querySelector('.sb-result')`)) return null;
    if (Date.now() > end) throw new Error('nobody could move');
    await s.sleep(150);
  }
}

// ------------------------------------------------ 1. three phones
{
  const s = await startSession({ players: 3, game: 'skip-bo' });
  try {
    const [ann, ben] = s.phones;
    await ben.until(`document.body.innerText.includes('is choosing')`);
    assert.equal(await ann.eval(`!!document.querySelector('[data-teams]')`), false, 'no teams with three');
    await ann.click('[data-quick="true"]');
    await ann.until(`document.querySelector('[data-quick="true"].on')`);
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelectorAll('.sb-build').length === 4`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.sb-seat').length`), 3);
    assert.match(await s.tv.text(), /15 cards each/);
    assert.equal(await s.tv.eval(`[...document.querySelectorAll('.sb-count')].map((c) => c.textContent).join()`), '15,15,15');
    await ann.until(`document.querySelectorAll('.sb-hcard').length === 5`);
    assert.equal(await ben.eval(`document.querySelectorAll('.sb-hcard').length`), 0, 'Ben draws on his turn');
    await assertNoHandsOnTV(s.tv);

    let shots = { lit: false, drop: false };
    const shot = DOCS ? async (p, what) => {
      if (shots[what]) return;
      const cards = await p.eval(`document.querySelectorAll('.sb-hcard').length`);
      const stacked = await p.eval(`document.querySelectorAll('.sb-dp .sb-card:not(.sb-slot)').length`);
      if (what === 'lit' && cards >= 3 && stacked >= 2) {
        shots.lit = true;
        await p.shot(`${DOCS}/phone-play.png`);
        await s.theme('night');
        await p.shot(`${DOCS}/phone-play-night.png`);
        await s.theme('day');
      }
      if (what === 'drop' && cards >= 3 && stacked >= 2) {
        shots.drop = true;
        await p.shot(`${DOCS}/phone-discard.png`);
      }
    } : null;

    let stockPlays = 0, turns = 0, tvShot = false;
    for (let k = 0; k < 60; k++) {
      const t = await turn(s, { shot });
      if (!t) break;
      turns++;
      stockPlays += t.did.filter((d) => d === 'stock').length;
      await assertNoHandsOnTV(s.tv);
      const fanned = await s.tv.eval(`[...document.querySelectorAll('.sb-dpile')].filter((d) => d.querySelectorAll('.sb-card:not(.sb-slot)').length >= 2).length`);
      if (DOCS && !tvShot && k >= 15 && fanned >= 4) {
        await s.sleep(2600);
        await s.theme('night');
        await s.tv.shot(`${DOCS}/tv-night.png`);
        await s.theme('day');
        await s.tv.shot(`${DOCS}/tv-day.png`);
        tvShot = true;
      }
      if (k >= 12 && stockPlays >= 2 && (!DOCS || (tvShot && shots.lit && shots.drop))) break;
    }
    assert.ok(turns >= 6, `played ${turns} turns`);
    assert.ok(stockPlays >= 1, 'a stockpile card was played');
    assert.match(await s.tv.text(), /plays|discards|reached 12|emptied their hand|passes/);
    const counts = await s.tv.eval(`[...document.querySelectorAll('.sb-count')].map((c) => +c.textContent)`);
    assert.ok(counts.some((c) => c < 15), `stockpiles went down: ${counts}`);
    console.log(`${turns} turns by tap, ${stockPlays} stockpile cards played: ok`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('three-phone table e2e: ok');
  } finally {
    await s.close();
  }
}

// ------------------------------- 2. one phone, three bots, teams of two
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    for (let k = 1; k <= 3; k++) {
      await ann.click('[data-addbot]');
      await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === ${k}`);
    }
    await ann.click('[data-start="skip-bo"]:not([disabled])');
    await ann.click('[data-teams="true"]');
    await ann.click('[data-quick="true"]');
    await ann.until(`document.querySelector('[data-teams="true"].on') && document.querySelector('[data-quick="true"].on')`);
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelectorAll('.sb-seat').length === 4`);
    assert.match(await s.tv.text(), /Teams/);
    assert.equal(await s.tv.eval(`[...document.querySelectorAll('.sb-seat .sb-av')].filter((a) => a.textContent === '🤖').length`), 3, 'bots are marked');
    assert.equal(await s.tv.eval(`document.querySelectorAll('.sb-team').length`), 4);
    await ann.until(`document.querySelector('.sb-mate')`);
    assert.match(await ann.text(), /your partner/i);
    let mine = 0;
    for (let k = 0; k < 4; k++) {
      await ann.until(`document.querySelector('.sb-phone.turn') || document.querySelector('.sb-verdict')`, 90000);
      if (await ann.eval(`!!document.querySelector('.sb-verdict')`)) break;
      if (k === 1) await ann.shot('tests/e2e/out/skip-bo/phone-teams.png');
      const t = await turn(s);
      if (t) mine++;
      await assertNoHandsOnTV(s.tv);
    }
    assert.ok(mine >= 2, `Ann played ${mine} turns between the bots`);
    // Every turn ends with a discard: the bots' discard piles fill up too.
    const botDiscards = await s.tv.eval(`[...document.querySelectorAll('.sb-seat')].slice(1).reduce((a, el) => a + el.querySelectorAll('.sb-dpile .sb-card:not(.sb-slot)').length, 0)`);
    assert.ok(botDiscards >= 3, `the bots discarded ${botDiscards} cards`);
    await s.tv.shot('tests/e2e/out/skip-bo/tv-teams.png');
    console.log(`single player with bots in teams, ${mine} turns: ok`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
console.log('skip-bo e2e: ok');
