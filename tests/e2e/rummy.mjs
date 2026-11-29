// Plays Rummy and Gin Rummy through real TV and phone tabs, then a single
// player against bots.
//   node tests/e2e/rummy.mjs                # check
//   node tests/e2e/rummy.mjs --screenshots  # also refresh docs/games/rummy/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const ONLY = process.env.ONLY; // rummy | gin | solo: run one part
const DOCS = process.argv.includes('--screenshots') ? 'docs/games/rummy' : null;
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

const handIds = (p) => p.eval(`[...document.querySelectorAll('.rm-hand [data-card]')].map((c) => +c.dataset.card)`);

/** During play, no card of any hand is drawn on the main screen. After a Gin knock
 *  the knocker's cards are public, so that moment is skipped. A card that
 *  just moved may be seen mid-update once, so a hit is checked again. */
async function assertNoHandsOnTV(s, retry = true) {
  if (!(await s.tv.eval(`!!document.querySelector('.rm-piles') && !document.querySelector('.rm-knock')`))) return;
  const tv = new Set(await s.tv.eval(`[...document.querySelectorAll('.rm-felt .rm-card[data-id]')].map((c) => +c.dataset.id)`));
  for (const p of s.phones) {
    for (const id of await handIds(p)) {
      if (!tv.has(id)) continue;
      if (retry) { await s.sleep(700); return assertNoHandsOnTV(s, false); }
      assert.fail(`card ${id} of ${p.label} is on the main screen`);
    }
  }
}

// ---- a small deadwood counter, so the test players discard sensibly
const RANKS = ['A', '2', '3', '4', '5', '6', '7', '8', '9', '10', 'J', 'Q', 'K'];
const SUITS = ['spades', 'hearts', 'clubs', 'diamonds'];
const val = (c) => Math.min(10, c.r);
function melds(h) {
  const out = [];
  for (let r = 1; r <= 13; r++) {
    const g = h.filter((c) => c.r === r);
    const sub = (k, from, acc) => { if (acc.length === k) { if (new Set(acc.map((c) => c.s)).size === k) out.push(acc); return; } for (let i = from; i < g.length; i++) sub(k, i + 1, [...acc, g[i]]); };
    sub(3, 0, []); sub(4, 0, []);
  }
  for (let s = 0; s < 4; s++) {
    const at = (r) => h.find((c) => c.s === s && c.r === (r === 14 ? 1 : r));
    for (let a = 1; a <= 12; a++) {
      const run = [];
      for (let r = a; r <= 14 && at(r); r++) { run.push(at(r)); if (run.length >= 3) out.push([...run]); }
    }
  }
  return out;
}
function deadwood(h) {
  const ms = melds(h);
  const go = (left) => {
    if (!left.length) return 0;
    const [c, ...rest] = left;
    let best = val(c) + go(rest);
    for (const m of ms) {
      if (m.includes(c) && m.every((x) => left.includes(x))) best = Math.min(best, go(left.filter((x) => !m.includes(x))));
    }
    return best;
  };
  return go(h);
}
async function readHand(p) {
  const raw = await p.eval(`[...document.querySelectorAll('.rm-hand [data-card]')].map((c) => [+c.dataset.card, c.getAttribute('aria-label')])`);
  return raw.map(([id, l]) => { const [r, , s] = l.split(' '); return { id, r: RANKS.indexOf(r) + 1, s: SUITS.indexOf(s) }; });
}

/**
 * One whole turn for the phone whose move it is, by taps: draw, meld what
 * the phone suggests, then discard (or knock) the highest loose card.
 * Returns what it did, or null when it isn't this phone's move.
 */
async function move(p, { knock = true, take = false, shot = null } = {}) {
  if (!(await p.eval(`!!document.querySelector('.rm-phone.turn')`))) return null;
  if (await p.eval(`!!document.querySelector('[data-a="done"]')`)) {
    await p.click('[data-a="done"]');
    return 'done';
  }
  if (await p.eval(`!!document.querySelector('[data-a="draw"]')`)) {
    if (take === 'smart') {
      const hand = await readHand(p);
      const lab = await p.eval(`document.querySelector('.rm-ph-pile .rm-card')?.getAttribute('aria-label') || ''`);
      const [r, , su] = lab.split(' ');
      const top = { id: -1, r: RANKS.indexOf(r) + 1, s: SUITS.indexOf(su) };
      const now = deadwood(hand);
      const after = Math.min(...hand.map((c) => deadwood([...hand.filter((x) => x !== c), top])));
      take = lab && after < now;
    }
    const sel = take && await p.eval(`!!document.querySelector('[data-a="take"]:not([disabled])')`) ? '[data-a="take"]' : '[data-a="draw"]';
    await p.click(sel);
    await p.until(`document.querySelector('.rm-hand.live') || !document.querySelector('.rm-phone.turn')`);
  }
  if (shot && await p.eval(`!!document.querySelector('.rm-quick')`)) {
    await p.eval(`[...document.querySelectorAll('.rm-hand.live [data-card]:not(.g):not(.took)')].pop()?.click()`);
    await shot(p);
    await p.eval(`document.querySelector('.rm-hand.live .sel')?.click()`);
  }
  let melded = 0;
  for (let k = 0; k < 4 && await p.eval(`!!document.querySelector('.rm-quick')`); k++) {
    const before = (await handIds(p)).length;
    await p.click('.rm-quick');
    await p.until(`document.querySelectorAll('.rm-hand [data-card]').length < ${before} || !document.querySelector('.rm-hand')`);
    melded++;
    if (!(await p.eval(`!!document.querySelector('.rm-hand.live')`))) return 'meld';
  }
  const hand = await readHand(p);
  const order = hand.map((c) => ({ id: c.id, d: deadwood(hand.filter((x) => x !== c)), v: val(c) }))
    .sort((a, b) => a.d - b.d || b.v - a.v).map((x) => x.id);
  const did = await p.eval(`(() => {
    const order = ${JSON.stringify(order)};
    if (${knock}) {
      for (const id of order) {
        document.querySelector('.rm-hand.live [data-card="' + id + '"]').click();
        const k = document.querySelector('[data-a="knock"]:not([disabled])');
        if (k) { k.click(); return 'knock'; }
        document.querySelector('.rm-hand.live [data-card="' + id + '"]').click();
      }
    }
    for (const id of order) {
      document.querySelector('.rm-hand.live [data-card="' + id + '"]').click();
      const d = document.querySelector('[data-a="discard"]:not([disabled])');
      if (d) { d.click(); return 'discard'; }
      document.querySelector('.rm-hand.live [data-card="' + id + '"]').click();
    }
    return null;
  })()`);
  return did ? (melded ? `meld+${did}` : did) : (melded ? 'meld' : null);
}

/** Waits for some phone to have the move, then makes it. */
async function turn(s, opts = {}) {
  const end = Date.now() + 20000;
  for (;;) {
    for (const [i, p] of s.phones.entries()) {
      const did = await move(p, typeof opts === 'function' ? opts(i) : opts);
      if (did) { await s.sleep(300); return { i, did }; }
    }
    if (await s.tv.eval(`!!document.querySelector('.rm-result')`)) {
      if (!(await s.phones[0].eval(`!!document.querySelector('[data-a="next"]')`))) return null;
      for (const p of s.phones) if (await p.eval(`!!document.querySelector('[data-a="next"]')`)) await p.click('[data-a="next"]');
      await s.tv.until(`document.querySelector('.rm-piles')`);
      return { i: -1, did: 'next' };
    }
    if (Date.now() > end) throw new Error('nobody could move');
    await s.sleep(150);
  }
}

// ------------------------------------------------ 1. Rummy, three phones
if (!ONLY || ONLY === 'rummy') {
  const s = await startSession({ players: 3, game: 'rummy' });
  try {
    const [ann, ben] = s.phones;
    await ben.until(`document.body.innerText.includes('is choosing')`);
    assert.ok(!(await ann.eval(`!!document.querySelector('[data-start="gin"]')`)), 'no Gin for three');
    await ann.click('[data-start="rummy"][data-target="100"]');
    await s.tv.until(`document.querySelector('.rm-piles')`);
    for (const p of s.phones) await p.until(`document.querySelectorAll('.rm-hand [data-card]').length === 7`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.rm-seat').length`), 3);
    await assertNoHandsOnTV(s);

    // Sorting is a phone-only view change.
    await ann.click('[data-sort="rank"]');
    await ann.until(`document.querySelector('[data-sort="rank"].on')`);

    let melds = 0, shotPhone = false;
    for (let k = 0; k < 60 && melds < 2; k++) {
      const shot = DOCS && !shotPhone ? async (p) => { await p.shot(`${DOCS}/phone-hand.png`); shotPhone = true; } : null;
      const t = await turn(s, { take: k % 3 === 0, shot });
      if (!t) break;
      if (t.did === 'next') { console.log(`hand over after ${k} turns`); continue; }
      if (t.did.startsWith('meld')) melds = await s.tv.eval(`document.querySelectorAll('.rm-melds .rm-meld').length`);
      await assertNoHandsOnTV(s);
    }
    console.log(`rummy: ${melds} melds on the table`);
    assert.ok(melds >= 1 || await s.tv.eval(`!!document.querySelector('.rm-result')`), 'someone melded');
    if (DOCS) {
      await s.sleep(2800);
      await s.tv.shot(`${DOCS}/tv-day.png`);
    }
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('rummy table e2e: ok');
  } finally {
    await s.close();
  }
}

// ------------------------------------------------ 2. Gin Rummy, two phones
if (!ONLY || ONLY === 'gin') {
  const s = await startSession({ players: 2, game: 'rummy' });
  try {
    const [ann, ben] = s.phones;
    await ann.click('[data-start="gin"][data-target="100"]');
    await s.tv.until(`document.querySelector('.rm-piles')`);
    for (const p of s.phones) await p.until(`document.querySelectorAll('.rm-hand [data-card]').length === 10`);
    assert.match(await s.tv.text(), /Gin Rummy/);
    let knocked = false;
    for (let k = 0; k < 150 && !knocked; k++) {
      const t = await turn(s, { take: 'smart' });
      if (!t) break;
      if (t.did === 'next') { console.log(`gin: hand over at turn ${k}`); continue; }
      await assertNoHandsOnTV(s);
      if (t.did.endsWith('knock')) {
        knocked = true;
        const defender = s.phones[1 - t.i];
        await s.tv.until(`document.querySelector('.rm-knock') || document.querySelector('.rm-result')`);
        if (await s.tv.eval(`!!document.querySelector('.rm-knock')`)) {
          // The knocker's melds and deadwood are public now; the defender lays off.
          await defender.until(`document.querySelector('[data-a="done"]')`);
          if (DOCS) {
            await s.theme('night');
            await s.sleep(900);
            await s.tv.shot(`${DOCS}/tv-night.png`);
            await defender.shot(`${DOCS}/phone-layoff-night.png`);
            await s.theme('day');
          }
          // Lay off whatever fits, by taps.
          for (let j = 0; j < 6; j++) {
            const laid = await defender.eval(`(() => {
              for (const c of document.querySelectorAll('.rm-hand.live [data-card]')) {
                c.click();
                const b = document.querySelector('[data-a="layoff"]:not([disabled])');
                if (b) { b.click(); return true; }
                document.querySelector('.rm-hand.live [data-card="' + c.dataset.card + '"]').click();
              }
              return false;
            })()`);
            if (!laid) break;
            console.log('gin: the defender laid off a card');
            await s.sleep(400);
          }
          await defender.click('[data-a="done"]');
        }
        await s.tv.until(`document.querySelector('.rm-result')`);
        const txt = await s.tv.text();
        assert.match(txt, /wins the knock|undercuts|goes gin|wins the game/);
        console.log(`gin: ${txt.match(/\S+ (wins the knock|undercuts|goes gin|wins the game)/)?.[0]}`);
        await ann.until(`document.querySelector('.rm-verdict')`);
        await ben.until(`document.querySelector('.rm-verdict')`);
        if (DOCS) await ann.shot(`${DOCS}/phone-result.png`);
        await s.sleep(1500);
        await s.tv.shot('tests/e2e/out/rummy/tv-result.png').catch((e) => console.log(`(no result shot: ${e.message})`));
      }
    }
    assert.ok(knocked, 'someone knocked');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('gin e2e: ok');
  } finally {
    await s.close();
  }
}

// -------------------------------------------- 3. one phone against two bots
if (!ONLY || ONLY === 'solo') {
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="rummy"]:not([disabled])');
    await ann.click('[data-start="rummy"][data-target="0"]');
    await s.tv.until(`document.querySelector('.rm-piles')`);
    assert.equal(await s.tv.eval(`[...document.querySelectorAll('.rm-seat .rm-av')].filter((a) => a.textContent === '🤖').length`), 2, 'bots are marked');
    // Ann plays her turns between the bots' (a whole hand takes long; the
    // bots finishing games on their own is covered by the cargo tests).
    let mine = 0;
    for (let k = 0; k < 60 && mine < 6; k++) {
      await ann.until(`document.querySelector('.rm-phone.turn') || document.querySelector('.rm-verdict')`, 40000);
      if (await ann.eval(`!!document.querySelector('.rm-verdict')`)) break;
      if (await move(ann)) mine++;
      await s.sleep(300);
      await assertNoHandsOnTV(s);
    }
    assert.ok(mine >= 4, `Ann moved ${mine} times between the bots`);
    console.log(`single player vs two bots, ${mine} turns: ok`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
console.log('rummy e2e: ok');
