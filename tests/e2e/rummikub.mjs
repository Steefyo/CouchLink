// Plays Rummikub through real main-screen and phone tabs, then one phone
// against two bots.
//   node tests/e2e/rummikub.mjs                # check
//   node tests/e2e/rummikub.mjs --screenshots  # also refresh docs/games/rummikub/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const ONLY = process.env.ONLY; // table | solo: run one part
const DOCS = process.argv.includes('--screenshots') ? 'docs/games/rummikub' : null;
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

// ---- a small planner, so the test players lay real melds
const isJ = (t) => t >= 104;
const col = (t) => Math.floor((t % 52) / 13);
const num = (t) => (t % 13) + 1;

/** Every set and run (no jokers) the rack can make on its own. */
function rackGroups(rack) {
  const reals = rack.filter((t) => !isJ(t));
  const out = [];
  for (let n = 1; n <= 13; n++) {
    const byCol = new Map();
    for (const t of reals) if (num(t) === n && !byCol.has(col(t))) byCol.set(col(t), t);
    const ts = [...byCol.values()];
    if (ts.length >= 3) out.push(ts);
    if (ts.length === 4) for (let i = 0; i < 4; i++) out.push(ts.filter((_, j) => j !== i));
  }
  for (let c = 0; c < 4; c++) {
    const at = new Map();
    for (const t of reals) if (col(t) === c && !at.has(num(t))) at.set(num(t), t);
    for (let a = 1; a <= 11; a++) {
      const run = [];
      for (let k = a; k <= 13 && at.has(k); k++) { run.push(at.get(k)); if (run.length >= 3) out.push([...run]); }
    }
  }
  return out;
}

/** Disjoint groups from the rack worth the most, if that reaches `need`. */
function bestMeld(rack, need) {
  const cands = rackGroups(rack);
  const val = (g) => g.reduce((a, t) => a + num(t), 0);
  let best = null, bestV = 0;
  const go = (from, used, pick, v) => {
    if (v > bestV) { bestV = v; best = [...pick]; }
    for (let i = from; i < cands.length; i++) {
      if (cands[i].some((t) => used.has(t))) continue;
      cands[i].forEach((t) => used.add(t));
      pick.push(cands[i]);
      go(i + 1, used, pick, v + val(cands[i]));
      pick.pop();
      cands[i].forEach((t) => used.delete(t));
    }
  };
  go(0, new Set(), [], 0);
  return bestV >= need ? best : null;
}

const rackOf = (p) => p.eval(`[...document.querySelectorAll('.rk-rack [data-id]')].map((b) => +b.dataset.id)`);

/** During play, no rack tile is on the main screen, and the counts match. */
async function assertNoRacksOnTV(s, phones, retry = true) {
  if (await s.tv.eval(`!!document.querySelector('.rk-result')`)) return;
  const onTv = new Set(await s.tv.eval(`[...document.querySelectorAll('.rk-felt [data-t]')].map((e) => +e.dataset.t)`));
  const counts = await s.tv.eval(`[...document.querySelectorAll('.rk-seat .rk-count b')].map((b) => +b.textContent)`);
  for (const p of phones) {
    if (!(await p.eval(`!!document.querySelector('.rk-rack')`))) continue;
    // A phone mid-draft has tiles out of its rack: read the rack it was dealt.
    const rack = await p.eval(`(() => { const u = document.querySelector('[data-a="undo"]'); if (u) u.click(); return [...document.querySelectorAll('.rk-rack [data-id]')].map((b) => +b.dataset.id); })()`);
    const hit = rack.find((t) => onTv.has(t));
    if (hit !== undefined) {
      if (retry) { await s.sleep(700); return assertNoRacksOnTV(s, phones, false); }
      assert.fail(`tile ${hit} of ${p.label} is on the main screen`);
    }
    if (!counts.includes(rack.length) && retry) { await s.sleep(700); return assertNoRacksOnTV(s, phones, false); }
    assert.ok(counts.includes(rack.length), `${p.label}: the main screen shows ${counts}, the phone holds ${rack.length}`);
  }
  assert.equal(await s.tv.eval(`document.querySelectorAll('.rk-rack, .rk-draft').length`), 0, 'no rack or draft on the main screen');
}

/** Lays groups from the rack by taps: tile, tile, tile, New group. */
async function layNewGroups(p, groups) {
  for (const g of groups) {
    await p.eval(`(() => {
      for (const id of ${JSON.stringify(g)}) document.querySelector('.rk-rack [data-id="' + id + '"]').click();
      document.querySelector('[data-drop="new"]').click();
    })()`);
  }
}

/** Tries every rack tile on every table group, by taps; Done on the first fit. */
const tryExtend = (p) => p.eval(`(() => {
  const ids = [...document.querySelectorAll('.rk-rack [data-id]')].map((b) => +b.dataset.id);
  const n = document.querySelectorAll('.rk-draft .rk-dg:not(.rk-new)').length;
  for (const id of ids) for (let g = 0; g < n; g++) {
    document.querySelector('.rk-rack [data-id="' + id + '"]').click();
    const drop = document.querySelector('[data-drop="' + g + '"]');
    if (!drop) { document.querySelector('.rk-rack [data-id="' + id + '"]').click(); continue; }
    drop.click();
    const done = document.querySelector('[data-a="done"]:not([disabled])');
    if (done) { done.click(); return id; }
    document.querySelector('[data-a="undo"]').click();
  }
  return null;
})()`);

/** One whole turn by taps: a meld or an extension if there is one, else draw. */
async function move(p) {
  if (!(await p.eval(`!!document.querySelector('[data-a="draw"]') || !!document.querySelector('[data-a="undo"]')`))) return null;
  if (!(await p.eval(`document.querySelector('.rk-head h2')?.textContent === 'Your turn'`))) return null;
  await p.eval(`document.querySelector('[data-a="undo"]')?.click()`);
  const opened = await p.eval(`!document.querySelector('.rk-head p').textContent.startsWith('First meld')`);
  const rack = await rackOf(p);
  const meld = bestMeld(rack, opened ? 1 : 30);
  if (meld) {
    await layNewGroups(p, meld);
    if (await p.eval(`!!document.querySelector('[data-a="done"]:not([disabled])')`)) {
      await p.click('[data-a="done"]');
      return opened ? 'groups' : 'meld';
    }
    await p.eval(`document.querySelector('[data-a="undo"]')?.click()`);
  }
  if (opened && await tryExtend(p) !== null) return 'extend';
  await p.click('[data-a="draw"]');
  return 'draw';
}

/** After opening, table tiles can be picked up: take one off a group into a
 *  new group, see it marked invalid with Done off, then undo. */
async function moveTableTile(phones) {
  for (const p of phones) {
    if (!(await p.eval(`document.querySelector('.rk-head h2')?.textContent === 'Your turn' && !document.querySelector('.rk-head p').textContent.startsWith('First meld')`))) continue;
    if (!(await p.eval(`!!document.querySelector('.rk-draft .rk-dg:not(.locked) .rk-t:not(.mine)')`))) return false;
    const before = await p.eval(`document.querySelectorAll('.rk-draft .rk-t').length`);
    await p.eval(`document.querySelector('.rk-draft .rk-dg:not(.locked) .rk-t:not(.mine)').click()`);
    await p.click('[data-drop="new"]');
    await p.until(`document.querySelector('.rk-dg.bad')`);
    assert.ok(await p.eval(`document.querySelector('[data-a="done"]').disabled`), 'Done is off');
    assert.equal(await p.eval(`document.querySelectorAll('.rk-draft .rk-t').length`), before, 'the tile stays on the table');
    await p.click('[data-a="undo"]');
    assert.equal(await p.eval(`document.querySelectorAll('.rk-dg.bad').length`), 0);
    console.log('table: moved a table tile in the draft and undid it');
    return true;
  }
  return false;
}

async function turn(s, phones) {
  const end = Date.now() + 30000;
  for (;;) {
    for (const p of phones) {
      const did = await move(p);
      if (did) { await s.sleep(250); return did; }
    }
    if (await s.tv.eval(`!!document.querySelector('.rk-result')`)) return 'over';
    if (Date.now() > end) throw new Error('nobody could move');
    await s.sleep(150);
  }
}

// ------------------------------------------------ 1. three phones
if (!ONLY || ONLY === 'table') {
  const s = await startSession({ players: 3, game: 'rummikub' });
  try {
    const phones = s.phones;
    await s.tv.until(`document.querySelector('.rk-tv')`);
    for (const p of phones) await p.until(`document.querySelectorAll('.rk-rack [data-id]').length === 14`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.rk-seat').length`), 3);
    await assertNoRacksOnTV(s, phones);

    // The draft: a lone tile makes a group marked invalid; Undo all puts it back.
    const [ann] = phones;
    await ann.click('.rk-rack [data-id]');
    await ann.until(`document.querySelector('.rk-rack .rk-t.sel') && document.querySelector('[data-drop="new"]')`);
    await ann.click('[data-drop="new"]');
    await ann.until(`document.querySelector('.rk-dg.bad')`);
    assert.match(await ann.text(), /needs 3\+/);
    assert.ok(await ann.eval(`document.querySelector('[data-a="done"]').disabled`), 'Done is off for an invalid table');
    assert.equal((await rackOf(ann)).length, 13);
    // The main screen does not see the draft.
    assert.equal(await s.tv.eval(`document.querySelectorAll('.rk-felt [data-t]').length`), 0);
    await ann.click('[data-a="undo"]');
    assert.equal((await rackOf(ann)).length, 14);
    // Sorting is a phone-only view change.
    await ann.click('[data-sort="set"]');
    await ann.until(`document.querySelector('[data-sort="set"].on')`);

    const did = { meld: 0, groups: 0, extend: 0, draw: 0 };
    let moved = false;
    for (let k = 0; k < 60; k++) {
      if (!moved) moved = await moveTableTile(phones);
      const d = await turn(s, phones);
      if (d === 'over') break;
      did[d]++;
      await assertNoRacksOnTV(s, phones);
      if (did.meld >= 2 && moved) break;
    }
    console.log('table:', JSON.stringify(did));
    assert.ok(did.meld >= 1, 'someone laid a first meld through the phone');
    const groups = await s.tv.eval(`document.querySelectorAll('.rk-felt .rk-g').length`);
    assert.ok(groups >= 1, 'groups on the main screen');

    assert.ok(moved, 'a table tile was picked up in a draft');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('rummikub table e2e: ok');
  } finally {
    await s.close();
  }
}

// -------------------------------------------- 2. one phone against two bots
if (!ONLY || ONLY === 'solo') {
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="rummikub"]:not([disabled])');
    await s.tv.until(`document.querySelector('.rk-tv')`);
    assert.equal(await s.tv.eval(`[...document.querySelectorAll('.rk-seat .nm')].filter((n) => n.textContent.includes('🤖')).length`), 2, 'bots are marked');
    let mine = 0, shotDone = false;
    const shot = async (tab, file) => { await tab.send('Page.bringToFront'); await s.sleep(300); return tab.shot(file); };
    for (let k = 0; k < 80 && mine < 14; k++) {
      await ann.until(`document.querySelector('.rk-head h2')?.textContent === 'Your turn' || document.querySelector('.rk-end')`, 60000);
      if (await ann.eval(`!!document.querySelector('.rk-end')`)) break;
      const groups = await s.tv.eval(`document.querySelectorAll('.rk-felt .rk-g').length`);
      // Screenshots once the table is busy: the main screen, and Ann's draft
      // half-way through a rearrangement.
      if (DOCS && !shotDone && groups >= 5) {
        shotDone = true;
        await s.sleep(3500);
        await s.theme('night');
        await shot(s.tv, `${DOCS}/tv-night.png`);
        await s.theme('day');
        await shot(s.tv, `${DOCS}/tv-day.png`);
        await shot(ann, `${DOCS}/phone-turn.png`);
        const opened = await ann.eval(`!document.querySelector('.rk-head p').textContent.startsWith('First meld')`);
        // Pick up a rack tile and a table tile, drop them in a new group: a
        // draft with one invalid group.
        await ann.eval(`(() => {
          document.querySelector('.rk-rack [data-id]')?.click();
          ${opened ? `document.querySelector('.rk-draft .rk-t:not(.mine):not(.locked)')?.click();` : ''}
          document.querySelector('[data-drop="new"]')?.click();
          document.querySelector('.rk-rack [data-id]')?.click();
        })()`);
        await shot(ann, `${DOCS}/phone-draft.png`);
        await s.theme('night');
        await shot(ann, `${DOCS}/phone-draft-night.png`);
        await s.theme('day');
        await ann.eval(`document.querySelector('[data-a="undo"]')?.click()`);
      }
      const d = await move(ann);
      if (d) mine++;
      await s.sleep(300);
      await assertNoRacksOnTV(s, [ann]);
    }
    assert.ok(mine >= 5, `Ann moved ${mine} times between the bots`);
    const log = await s.tv.eval(`document.querySelector('.rk-log').innerText`);
    assert.match(log, /drew a tile|opened with|laid/);
    console.log(`single player vs two bots, ${mine} turns: ok`);
    if (DOCS && !shotDone) console.log('(no screenshots: the table stayed small)');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
console.log('rummikub e2e: ok');
