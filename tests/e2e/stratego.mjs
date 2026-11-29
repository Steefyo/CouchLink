// Plays the opening of Stratego through real TV and phone tabs.
//   node tests/e2e/stratego.mjs                # check
//   node tests/e2e/stratego.mjs --screenshots  # also refresh docs/games/stratego/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/stratego' : null;
const s = await startSession({ players: 2, game: 'stratego' });

const state = () => s.tv.eval(`JSON.parse(sessionStorage.getItem('couchlink-host')).game`);

// On the phone whose turn it is: try every movable piece and pick the move
// that attacks, else the one that heads furthest towards the enemy.
const pickMove = (p) => p.eval(`(() => {
  const at = (i) => document.querySelector('.st-sq[data-i="' + i + '"]');
  const cans = [...document.querySelectorAll('.st-sq.can')].map((e) => +e.dataset.i);
  let best = null;
  for (const i of cans) {
    at(i).click();
    const r = +at(i).dataset.r;
    for (const d of document.querySelectorAll('.st-sq.dest')) {
      const hit = d.classList.contains('hit');
      const score = (hit ? 100 : 0) + (r - +d.dataset.r) + Math.random() * 2;
      if (!best || score > best.score) best = { from: i, to: +d.dataset.i, hit, score };
    }
    at(i).click();
  }
  return best;
})()`);

/** The main screen must show a rank only on pieces that have fought. */
async function assertTvBlind() {
  const g = await state();
  const tv = await s.tv.eval(`[...document.querySelectorAll('.st-board.tv .st-sq')].map((q) => {
    const pc = q.querySelector('.st-pc:not(.ghost)');
    return { i: +q.dataset.i, pc: !!pc, back: !!pc?.classList.contains('back'), text: pc?.textContent.trim() || '' };
  })`);
  assert.equal(tv.length, 92);
  for (const c of tv) {
    const p = g.board[c.i];
    assert.equal(c.pc, !!p, `square ${c.i} occupancy`);
    if (!p) continue;
    // Once the game is over every rank is shown.
    if (p.revealed || g.phase === 'over') assert.ok(!c.back && c.text, `revealed piece at ${c.i} shows its rank`);
    else assert.ok(c.back && c.text === '', `hidden piece at ${c.i} stays blank on the main screen`);
  }
  // Each phone sees ranks only on its own pieces and on revealed enemies.
  for (const [seat, p] of s.phones.entries()) {
    const foes = await p.eval(`[...document.querySelectorAll('.st-board.phone .st-pc.foe')].map((e) => ({
      i: +e.parentNode.dataset.i, back: e.classList.contains('back') }))`);
    for (const f of foes) assert.equal(f.back, !g.board[f.i].revealed && g.phase !== 'over', `phone ${seat + 1} enemy at ${f.i}`);
  }
}

try {
  const [ann, ben] = s.phones;
  // Keep the main screen the foreground tab so its CSS animations run in real time.
  await s.tv.send('Page.bringToFront');

  // Setup: both phones arrange their army; swap two pieces, shuffle once.
  await ann.until(`document.body.innerText.includes('Deploy your army')`);
  await assertTvBlind();
  const before = await state();
  const [x, y] = [90, 61];
  await ann.click(`.st-sq[data-i="${x}"]`);
  await ann.click(`.st-sq[data-i="${y}"]`);
  await s.tv.until(`JSON.parse(sessionStorage.getItem('couchlink-host')).game.board[${x}].rank === ${before.board[y].rank}`);
  await ben.click('[data-a="shuffle"]');
  await ben.click(`.st-sq[data-i="3"]`);
  if (DOCS) await ben.shot(`${DOCS}/phone-setup.png`);
  await ann.click('[data-a="ready"]');
  await ben.click('[data-a="ready"]');
  await s.tv.until(`document.body.innerText.includes('to move')`);

  // Real turns through phone taps until a few battles have happened.
  let plies = 0, battles = 0, shotMoment = false;
  while (plies < 80) {
    const g = await state();
    if (g.phase !== 'play') break;
    const p = s.phones[g.turn];
    await p.until(`document.body.innerText.includes('Your move')`);
    const m = await pickMove(p);
    assert.ok(m, 'a legal move exists');
    if (DOCS && m.hit && battles >= 3 && !shotMoment) {
      await p.click(`.st-sq[data-i="${m.from}"]`);
      await p.shot(`${DOCS}/phone-move.png`);
    } else {
      await p.click(`.st-sq[data-i="${m.from}"]`);
    }
    await p.click(`.st-sq.dest[data-i="${m.to}"]`);
    await s.tv.until(`JSON.parse(sessionStorage.getItem('couchlink-host')).game.plies === ${g.plies + 1}`);
    plies++;
    if (m.hit) {
      battles++;
      await s.tv.until(`document.querySelector('.st-moment')`);
      if (DOCS && battles >= 4 && !shotMoment) {
        // The big moment, mid-flip, at night; the defender's phone too.
        shotMoment = true;
        await s.sleep(2000);
        await s.theme('night');
        await s.tv.shot(`${DOCS}/tv-night.png`);
        await s.phones[1 - g.turn].shot(`${DOCS}/phone-battle-night.png`);
        await s.theme('day');
      }
    }
    if (battles >= 6 && plies >= 24) break;
  }
  assert.ok(plies >= 10, `played ${plies} plies`);
  assert.ok(battles >= 2, `saw ${battles} battles`);
  await s.sleep(4000); // let the last battle moment fade
  await assertTvBlind();
  const g = await state();
  assert.ok(g.board.some((p) => p?.revealed), 'survivors of battles stay revealed');
  const tvText = await s.tv.text();
  assert.match(tvText, /battle reveal/i);
  assert.match(tvText, /wins|holds|fall|Bomb|Flag/, 'the last battle stays on the side panel');

  // Out-of-turn taps do nothing.
  const waiting = s.phones[1 - g.turn];
  assert.equal(await waiting.eval(`document.querySelectorAll('.st-sq.can').length`), 0);

  if (DOCS) await s.tv.shot(`${DOCS}/tv-day.png`);
  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log(`stratego e2e: ok (${plies} plies, ${battles} battles)`);
} finally {
  await s.close();
}
