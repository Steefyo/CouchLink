// Plays Solitaire through real main-screen and phone tabs. Three phones get
// the same deal; Ann plays the solver's winning line for it move by move
// with taps (select a card, tap where it goes; tap the stock to draw),
// tries an illegal move and an undo, and finishes, which sets off the
// cascade. Ben gives up; the host ends the deal. The main screen and the
// phones never show a face-down card or the stock. Then one phone plays
// alone (the board big on the main screen) and one phone races two bots.
//   node tests/e2e/solitaire.mjs                # check
//   node tests/e2e/solitaire.mjs --screenshots  # also refresh docs/games/solitaire/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/solitaire' : null;
const log = (...a) => console.log('  ', ...a);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
const state = (s) => s.tv.eval(`JSON.parse(sessionStorage.getItem('couchlink-host'))`);
const pidOf = async (s, name) => (await state(s)).players.find((p) => p.name === name).pid;

const RANKS = 'A23456789TJQK';
const code = (c) => `${RANKS[c % 13]}${'CDHS'[Math.floor(c / 13)]}`;

/** Card codes anyone may see: face-up tableau cards, the visible waste and foundation tops. */
function visible(game) {
  const ok = new Set();
  const show = game.settings.draw === 3 ? 3 : 1;
  for (const b of Object.values(game.boards)) {
    b.tab.forEach((col, c) => col.slice(b.down[c]).forEach((x) => ok.add(code(x))));
    b.waste.slice(-show).forEach((x) => ok.add(code(x)));
    b.found.forEach((n, s) => { for (let r = 1; r <= n; r++) ok.add(code(s * 13 + r - 1)); });
  }
  return ok;
}

async function noLeak(s, tabs) {
  const st = await state(s);
  const ok = visible(st.game);
  const hidden = new Set();
  for (const b of Object.values(st.game.boards)) {
    b.stock.forEach((x) => hidden.add(code(x)));
    b.tab.forEach((col, c) => col.slice(0, b.down[c]).forEach((x) => hidden.add(code(x))));
  }
  for (const t of [s.tv, ...tabs]) {
    const shown = await t.eval(`[...document.querySelectorAll('[data-c]')].map((e) => e.dataset.c)`);
    for (const c of shown) assert.ok(ok.has(c), `${t.label} shows ${c}, which is not face up`);
  }
  assert.ok(hidden.size > 0);
}

const seqOf = async (s, pid) => (await state(s)).game.boards[pid].seq;

/** One step of the solver's line, by taps on the phone. */
async function tapStep(s, phone, pid, [from, n, to]) {
  const before = await seqOf(s, pid);
  if (from === 12) {
    await phone.click('[data-stock]');
  } else {
    await phone.click(`.so-board [data-from="${from}"][data-n="${n}"]`);
    await phone.until(`document.querySelector('.so-board .so-sel')`);
    await phone.click(`.so-board [data-to="${to}"]`);
  }
  await s.tv.until(`JSON.parse(sessionStorage.getItem('couchlink-host')).game.boards[${JSON.stringify(pid)}].seq > ${before}`, 8000);
  await phone.until(`!document.querySelector('.so-board .so-sel')`);
}

// 1. Three phones race the same deal.
{
  const s = await startSession({ players: 3, game: 'solitaire' });
  try {
    const [ann, ben, cas] = s.phones;
    await s.tv.until(`document.querySelector('.so-title')`);
    if (DOCS) await s.tv.shot('tests/e2e/out/solitaire-setup.png');
    assert.equal(await ben.eval(`!!document.querySelector('[data-a="start"]')`), false, 'only the host deals');
    await ann.click('[data-cfg="limit"][data-val="15"]');
    await s.tv.until(`document.querySelector('.so-opts')?.textContent.includes('15 min')`);
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelectorAll('.so-mini').length === 3`);
    const [A, B, C] = [await pidOf(s, 'Ann'), await pidOf(s, 'Ben'), await pidOf(s, 'Cas')];
    let st = await state(s);
    assert.deepEqual(st.game.boards[A].tab, st.game.boards[B].tab, 'the same deal for everyone');
    assert.ok(st.game.verified, 'a winnable deal');
    const proof = st.game.proof.filter((x) => !x[3]);
    log(`deal ${st.game.deal}: winning line of ${proof.length} taps-steps`);
    await noLeak(s, [ann, ben, cas]);
    assert.equal(await ann.eval(`document.querySelectorAll('.so-board .so-col').length`), 7);
    // All seven columns fit on a 390 px phone.
    const right = await ann.eval(`Math.max(...[...document.querySelectorAll('.so-board .so-col, .so-board .so-slot')].map((e) => e.getBoundingClientRect().right))`);
    assert.ok(right <= 390, `board fits (${right})`);

    // An illegal tap: a face-up card with nowhere to go shakes and is not selected.
    const refused = await ann.eval(`(() => {
      for (const e of document.querySelectorAll('.so-tab .so-card[data-from]')) {
        e.click();
        if (!document.querySelector('.so-board .so-sel')) return e.dataset.c;
        document.querySelector('.so-tab').click();
      }
      return null;
    })()`);
    if (refused) assert.ok(await ann.eval(`!!document.querySelector('.so-no')`), 'the refused card shakes');
    assert.equal(await ann.eval(`!!document.querySelector('.so-board .so-sel')`), false);
    const key = (b) => JSON.stringify([b.tab, b.down, b.waste.length, b.stock.length, b.found]);

    // Ann's first steps, then an undo, then the step again.
    let i = 0;
    for (; i < 6; i++) await tapStep(s, ann, A, proof[i]);
    st = await state(s);
    const movesBefore = st.game.boards[A].moves;
    const before = key(st.game.boards[A]);
    await ann.click('[data-a="undo"]:not([disabled])');
    await s.tv.until(`JSON.parse(sessionStorage.getItem('couchlink-host')).game.boards[${JSON.stringify(A)}].moves === ${movesBefore + 1}`);
    st = await state(s);
    assert.notEqual(key(st.game.boards[A]), before, 'undo took the move back');
    await tapStep(s, ann, A, proof[i - 1]);
    st = await state(s);
    assert.equal(key(st.game.boards[A]), before, 'undo, then the same move again');
    assert.equal(st.game.boards[A].moves, movesBefore + 2, 'undo counts as a move');

    // Ben draws a few and Cas plays a little.
    for (let k = 0; k < 3; k++) await tapStep(s, ben, B, [12, 0, 7]);
    for (let k = 0; k < 2; k++) await tapStep(s, cas, C, proof[k]);
    await noLeak(s, [ann, ben, cas]);
    // Ann gets well into the deal before the screenshots.
    for (; i < Math.min(proof.length - 12, 40); i++) await tapStep(s, ann, A, proof[i]);
    await s.tv.until(`document.querySelectorAll('.so-mini')[0].querySelector('.so-mstats').textContent.includes('moves')`);
    await noLeak(s, [ann, ben, cas]);
    if (DOCS) {
      await s.sleep(600);
      await s.theme('night');
      await s.tv.shot(`${DOCS}/tv-night.png`);
      await ben.shot(`${DOCS}/phone-board-night.png`);
      await s.theme('day');
      await s.tv.shot(`${DOCS}/tv-day.png`);
      await ann.shot(`${DOCS}/phone-board.png`);
      // A selection with its legal places lit.
      const sel = await ann.eval(`(() => { for (const e of document.querySelectorAll('.so-board .so-card[data-from]')) { e.click(); if (document.querySelector('.so-target')) return true; } return false; })()`);
      if (sel) { await s.sleep(300); await ann.shot(`${DOCS}/phone-select.png`); }
      await ann.eval(`document.querySelector('.so-board .so-sel')?.click()`);
      await ann.until(`!document.querySelector('.so-board .so-sel')`, 3000).catch(() => {});
    }

    // Ben gives up (two taps).
    await ben.click('[data-a="giveup"]');
    await ben.until(`document.querySelector('[data-a="giveup"]')?.textContent.includes('Sure')`);
    await ben.click('[data-a="giveup"]');
    await s.tv.until(`document.querySelectorAll('.so-mini.out').length === 1`);

    // Ann finishes: the main screen and her phone celebrate.
    for (; i < proof.length; i++) await tapStep(s, ann, A, proof[i]);
    st = await state(s);
    assert.equal(st.game.boards[A].status, 'won', 'Ann solved it');
    assert.equal(st.game.boards[A].found.join(','), '13,13,13,13', 'everything home (auto-finish)');
    await s.tv.until(`document.querySelector('.so-cascade') && document.querySelector('.so-mini.won')`);
    await ann.until(`document.querySelector('.so-cascade') && document.querySelector('.so-result.good')`);
    if (DOCS) { await s.sleep(2500); await s.tv.shot('tests/e2e/out/solitaire-cascade.png'); }
    log(`Ann solved it in ${Math.round(st.game.boards[A].end_ms / 1000)} s`);

    // The host ends the deal for Cas; the results.
    await ann.click('[data-a="end"]');
    await ann.click('[data-a="end"]');
    await s.tv.until(`document.querySelector('.so-final')`, 10000);
    const first = await s.tv.eval(`document.querySelector('.so-final li b').textContent`);
    assert.equal(first, 'Ann');
    if (DOCS) { await s.sleep(800); await s.tv.shot('tests/e2e/out/solitaire-over.png'); }
    // Next deal from any phone.
    await cas.click('[data-a="next"]');
    await s.tv.until(`document.querySelectorAll('.so-mini.playing').length === 3`);
    assert.equal((await state(s)).game.deal, 2);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    log('race: ok');
  } finally {
    await s.close();
  }
}

// 2. One phone alone: the whole board big on the main screen.
{
  const s = await startSession({ players: 1, game: 'solitaire' });
  try {
    const [ann] = s.phones;
    await ann.click('[data-cfg="draw"][data-val="3"]');
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelector('.so-solo .so-board')`);
    const A = await pidOf(s, 'Ann');
    const proof = (await state(s)).game.proof.filter((x) => !x[3]);
    for (let i = 0; i < Math.min(8, proof.length); i++) await tapStep(s, ann, A, proof[i]);
    // The main screen mirrors the phone's face-up cards.
    const tvCards = await s.tv.eval(`[...document.querySelectorAll('.so-tab [data-c]')].map((e) => e.dataset.c).join(' ')`);
    const phCards = await ann.eval(`[...document.querySelectorAll('.so-tab [data-c]')].map((e) => e.dataset.c).join(' ')`);
    assert.equal(tvCards, phCards);
    await noLeak(s, [ann]);
    if (DOCS) {
      await s.theme('night');
      await s.tv.shot('tests/e2e/out/solitaire-solo-night.png');
      await s.theme('day');
      await s.tv.shot('tests/e2e/out/solitaire-solo-day.png');
    }
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    log('alone: ok');
  } finally {
    await s.close();
  }
}

// 3. One phone against two bots.
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="solitaire"]:not([disabled])');
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelectorAll('.so-mini').length === 3`);
    // The bots play their own copies.
    await s.tv.until(`(() => { const g = JSON.parse(sessionStorage.getItem('couchlink-host')).game; return Object.values(g.boards).filter((b) => b.moves >= 3).length >= 2; })()`, 30000);
    assert.ok(await s.tv.eval(`document.querySelectorAll('.so-mini .so-av.bot').length === 2`), 'bot seats marked');
    await noLeak(s, [ann]);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    log('with bots: ok');
  } finally {
    await s.close();
  }
}
console.log('solitaire e2e: ok');
