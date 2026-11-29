// Plays the opening and several turns of Catan through real TV and phone tabs.
//   node tests/e2e/catan.mjs                # check
//   node tests/e2e/catan.mjs --screenshots  # also refresh docs/games/catan/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/catan' : null;
const TURNS = DOCS ? 36 : 18;
const s = await startSession({ players: 3, game: 'catan' });

const tvData = (k) => s.tv.eval(`document.querySelector('.ct-tv')?.dataset.${k} ?? ''`);
const tvPhase = () => tvData('phase');
const tvSeq = async () => +(await tvData('seq'));
const isCurrent = (p) => p.eval(`(() => { const d = document.querySelector('.ct-phone')?.dataset; return !!d && d.me === d.turn; })()`);

async function current() {
  for (const p of s.phones) if (await isCurrent(p)) return p;
  throw new Error('no phone has the turn');
}

/** Headless Chrome only paints the focused tab, so focus it before a screenshot. */
async function shot(tab, file) {
  await tab.send('Page.bringToFront');
  await s.sleep(500);
  await tab.shot(file);
}

/** Waits until the main screen has drawn a state newer than `seq`. */
async function changed(seq) {
  await s.tv.until(`+document.querySelector('.ct-tv')?.dataset.seq > ${seq}`);
  await s.sleep(200); // let the phones catch up
}

async function untilPhase(...ph) {
  await s.tv.until(`${JSON.stringify(ph)}.includes(document.querySelector('.ct-tv')?.dataset.phase)`);
  await s.sleep(150);
}

/** Taps a glowing spot on the phone's mini-map, then confirms. */
async function place(p, frac) {
  await p.until(`document.querySelectorAll('.ct-spot').length > 0`);
  const n = await p.eval(`document.querySelectorAll('.ct-spot').length`);
  const i = Math.min(n - 1, Math.floor(n * frac));
  const seq = await tvSeq();
  await p.click(`.ct-spots > .ct-spot:nth-child(${i + 1})`);
  await p.click('[data-a="confirm"]:not([disabled])');
  await changed(seq);
}

/** Trades the biggest pile with the bank for a missing resource. */
async function bankTrade(p) {
  await p.click('[data-a="trade"]');
  const gives = await p.eval(`[...document.querySelectorAll('[data-bg]:not([disabled])')].map((b) => +b.dataset.bg)`);
  if (!gives.length) { await p.click('[data-a="back"]'); return false; }
  const res = await p.eval(`[...document.querySelectorAll('.ct-hand .ct-card b')].map((b) => +b.textContent)`);
  const give = gives.sort((a, b) => res[b] - res[a])[0];
  const want = [0, 1, 3, 2, 4].find((i) => i !== give && res[i] === 0) ?? [0, 1, 2, 3, 4].find((i) => i !== give);
  await p.click(`[data-bg="${give}"]`);
  await p.click(`[data-bt="${want}"]:not([disabled])`);
  const seq = await tvSeq();
  await p.click('[data-a="bank"]:not([disabled])');
  await changed(seq);
  await p.click('[data-a="back"]');
  return true;
}

/** Offers one card for one to everyone; someone accepts or all decline. */
async function playerTrade(p) {
  await p.click('[data-a="trade"]');
  const res = await p.eval(`[...document.querySelectorAll('.ct-hand .ct-card b')].map((b) => +b.textContent)`);
  const give = res.indexOf(Math.max(...res));
  const want = res.findIndex((n, i) => n === 0 && i !== give);
  if (res[give] === 0 || want < 0) { await p.click('[data-a="back"]'); return null; }
  await p.click(`[data-tg="give:${give}:1"]`);
  await p.click(`[data-tg="get:${want}:1"]`);
  let seq = await tvSeq();
  await p.click('[data-a="offer"]:not([disabled])');
  await changed(seq);
  assert.match(await s.tv.text(), /is trading/);
  await checkTv();
  let accepted = false;
  for (const q of s.phones) {
    if (q === p) continue;
    await q.until(`!!document.querySelector('.ct-offer.in')`);
    seq = await tvSeq();
    if (await q.eval(`!!document.querySelector('[data-a="accept"]:not([disabled])')`)) {
      await q.click('[data-a="accept"]');
      accepted = true;
    } else {
      await q.click('[data-a="decline"]');
    }
    await changed(seq);
    if (accepted) break;
  }
  if (!accepted) {
    seq = await tvSeq();
    await p.click('[data-a="cancel-offer"]');
    await changed(seq);
  }
  await p.click('[data-a="back"]');
  return accepted;
}

// Hidden information: the main screen never names a resource or shows a hand.
async function checkTv() {
  const text = await s.tv.text();
  assert.doesNotMatch(text, /\b(wood|brick|sheep|wheat|ore)\b/i, 'TV names no resource cards');
  assert.equal(await s.tv.eval(`document.querySelectorAll('.ct-hand, .ct-card, .ct-dev').length`), 0, 'no hands on the main screen');
}

/** The current phone rolls; a 7 is played out (discards, robber, steal). */
let robbed = 0;
async function rollAndResolve(p, robberSpot = 0.5) {
  const seq = await tvSeq();
  await p.click('[data-a="roll"]');
  await changed(seq);
  await s.tv.until(`document.querySelector('.ct-sum b')?.textContent !== '—'`);
  for (let guard = 0; guard < 20 && ['discard', 'robber', 'steal'].includes(await tvPhase()); guard++) {
    const ph = await tvPhase();
    if (ph === 'discard') {
      for (const q of s.phones) {
        if (!(await q.eval(`!!document.querySelector('[data-a="discard"]')`))) continue;
        for (let k = 0; k < 20 && await q.eval(`!!document.querySelector('[data-d][data-n="1"]:not([disabled])')`); k++) {
          await q.click('[data-d][data-n="1"]:not([disabled])');
        }
        const sq = await tvSeq();
        await q.click('[data-a="discard"]:not([disabled])');
        await changed(sq);
      }
    } else if (ph === 'robber') {
      robbed++;
      await place(p, robberSpot);
    } else {
      const sq = await tvSeq();
      await p.click('[data-steal]');
      await changed(sq);
    }
  }
  await untilPhase('main');
  await checkTv();
}

async function endTurn(p) {
  const seq = await tvSeq();
  await p.click('[data-a="end"]');
  await changed(seq);
}

try {
  // ------------------------------------------------------------ opening
  const spots = [0.45, 0.2, 0.75, 0.3, 0.6, 0.9];
  for (const frac of spots) {
    await untilPhase('setup_settlement');
    const p = await current();
    await place(p, frac);
    await untilPhase('setup_road');
    await place(p, 0);
  }
  await untilPhase('roll');
  await checkTv();
  // Everyone holds the cards from their second settlement; the main screen only counts them.
  const counts = await s.tv.eval(`[...document.querySelectorAll('.ct-player .cards')].map((x) => +x.textContent)`);
  assert.equal(counts.length, 3);
  assert.ok(counts.every((c) => c >= 0 && c <= 3));

  // -------------------------------------------------------------- turns
  let built = 0, traded = null;
  for (let t = 0; t < TURNS; t++) {
    await untilPhase('roll');
    const p = await current();
    await rollAndResolve(p);
    if (t >= 2 && traded === null) traded = await playerTrade(p);
    // Build what the phone says is ready, trading with the bank when stuck.
    for (const kind of ['city', 'settlement', 'road', 'settlement', 'road']) {
      if (!(await p.eval(`!!document.querySelector('.ct-build.ok')`))) await bankTrade(p);
      if (await p.eval(`!!document.querySelector('.ct-build.ok[data-build="${kind}"]')`)) {
        await p.click(`.ct-build.ok[data-build="${kind}"]`);
        await place(p, 0.5);
        built++;
      }
    }
    await checkTv();
    await endTurn(p);
  }
  console.log(`catan e2e: ${TURNS} turns, ${built} builds, ${robbed} robber moves, player trade ${traded === null ? 'skipped' : traded ? 'accepted' : 'declined'}`);

  // ------------------------------------------- a mid-game moment to show
  // Roll until the current player can build, then aim it so the legal
  // spots light up on the main screen.
  let p, ready = '';
  for (let k = 0; k < 15 && !ready; k++) {
    await untilPhase('roll');
    p = await current();
    if (DOCS && k === 0) {
      await s.theme('night');
      await shot(p, `${DOCS}/phone-dice-night.png`);
      await s.theme('day');
    }
    await rollAndResolve(p, 0.3);
    ready = await p.eval(`[...document.querySelectorAll('.ct-build.ok')].map((b) => b.dataset.build).find((b) => b !== 'dev') || ''`);
    if (!ready) await endTurn(p);
  }
  if (DOCS) await shot(p, `${DOCS}/phone-hand.png`);
  if (ready) {
    await p.click(`.ct-build.ok[data-build="${ready}"]`);
    await p.click('.ct-spots > .ct-spot:nth-child(1)');
    await s.tv.until(`document.querySelectorAll('.ct-spot-v, .ct-spot-e').length > 0`);
  }
  // Headless Chrome only animates the focused tab: bring the main screen forward so
  // the dice and glowing hexes have settled before the screenshots.
  await s.tv.send('Page.bringToFront');
  await s.sleep(1500);
  await checkTv();
  if (DOCS) {
    await s.theme('night');
    await shot(s.tv, `${DOCS}/tv-night.png`);
    await s.theme('day');
    await shot(s.tv, `${DOCS}/tv-day.png`);
    if (ready) await shot(p, `${DOCS}/phone-build.png`);
  }
  // Another phone: its hand only, no controls during someone else's turn.
  const now = await current();
  const other = s.phones.find((q) => q !== now);
  assert.equal(await other.eval(`!!document.querySelector('[data-a="end"], [data-a="roll"], [data-build]')`), false);

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('catan e2e: ok');
} catch (e) {
  console.error(s.logs().split('\n').slice(-30).join('\n'));
  throw e;
} finally {
  await s.close();
}
