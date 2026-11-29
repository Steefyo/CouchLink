// Plays the opening of Rolit through real TV and phone tabs.
//   node tests/e2e/rolit.mjs                # check
//   node tests/e2e/rolit.mjs --screenshots  # also refresh docs/games/rolit/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/rolit' : null;
const TURNS = 14;
const s = await startSession({ players: 3, game: 'rolit' });

const tvBalls = () => s.tv.eval(`document.querySelectorAll('.rl-tray.tv .rl-board .rl-ball').length`);

/** The phone whose turn it is (its tray has tappable squares). */
async function mover() {
  const end = Date.now() + 8000;
  for (;;) {
    for (const p of s.phones) if (await p.eval(`!!document.querySelector('.rl-tray.mine .rl-cell.legal')`)) return p;
    if (Date.now() > end) throw new Error('nobody to move\n' + s.logs());
    await s.sleep(100);
  }
}

/** Picks the legal square that rolls the most balls; returns its index. */
async function pickBest(p) {
  const i = await p.eval(`(() => {
    const cells = [...document.querySelectorAll('.rl-tray.mine .rl-cell.legal')];
    cells.sort((a, b) => (+b.textContent || 0) - (+a.textContent || 0));
    return +cells[0].dataset.i;
  })()`);
  await p.click(`.rl-tray.mine .rl-cell.legal[data-i="${i}"]`);
  await p.until(`document.querySelector('.rl-cell.sel[data-i="${i}"]')`);
  return i;
}

/** The main screen never shows a phone's pending pick or the phone-only flip counts. */
async function assertTvClean() {
  assert.equal(await s.tv.eval(`document.querySelectorAll('.rl-tray.tv .sel, .rl-tray.tv .ghost, .rl-tray.tv .rl-n, .rl-tray.tv .will-roll').length`), 0,
    'TV shows nothing of a pending pick');
}

try {
  assert.equal(await tvBalls(), 4, 'four balls to start');
  // Every phone sees the same board; only the mover has legal squares.
  for (const p of s.phones) assert.equal(await p.eval(`document.querySelectorAll('.rl-tray .rl-ball').length`), 4);

  let big = null;
  for (let t = 0; t < TURNS; t++) {
    const p = await mover();
    const others = s.phones.filter((x) => x !== p);
    for (const o of others) {
      assert.equal(await o.eval(`document.querySelectorAll('.rl-cell.legal').length`), 0, 'only the mover gets legal squares');
    }
    const before = await tvBalls();
    const i = await pickBest(p);
    const rolls = await p.eval(`document.querySelectorAll('.rl-cell.will-roll').length`);
    // A pick is private until confirmed.
    await s.sleep(150);
    assert.equal(await tvBalls(), before, 'tapping once does not place');
    await assertTvClean();
    // Confirm alternately with a second tap and with the button.
    if (t % 2) await p.click(`.rl-cell.sel[data-i="${i}"]`);
    else await p.click('[data-a="place"]');
    await s.tv.until(`document.querySelectorAll('.rl-tray.tv .rl-board .rl-ball').length === ${before + 1}`);
    await s.tv.until(`document.querySelector('.rl-tray.tv .rl-cell.last[data-i="${i}"]')`);
    if (rolls >= 3 && t >= 8 && !big) big = { t, rolls };
    await assertTvClean();
  }
  assert.ok((await s.tv.text()).includes('Last move'));
  assert.ok((await s.tv.text()).includes('squares left'));

  if (DOCS) {
    // Greedy moves until one rolls a crowd, then freeze the main screen's cascade
    // just after it settles so the "+N" callout and score deltas show.
    for (let k = 0; k < 8; k++) {
      const p = await mover();
      await pickBest(p);
      const rolls = await p.eval(`document.querySelectorAll('.rl-cell.will-roll').length`);
      const before = await tvBalls();
      await p.click('[data-a="place"]');
      await s.tv.until(`document.querySelectorAll('.rl-tray.tv .rl-board .rl-ball').length === ${before + 1}`);
      if (rolls >= 3) break;
    }
    await s.tv.eval(`(() => {
      const delays = [...document.querySelectorAll('.rl-tray.tv .rl-ball.roll')].map((b) => parseFloat(b.style.animationDelay) || 0);
      const t = Math.max(0, ...delays) + 520 + 380;
      for (const a of document.getAnimations()) { a.pause(); a.currentTime = t; }
    })()`);
    await s.theme('night');
    await s.tv.shot(`${DOCS}/tv-night.png`);
    await s.theme('day');
    await s.tv.shot(`${DOCS}/tv-day.png`);
    await s.tv.eval(`document.getAnimations().forEach((a) => a.finish())`);

    const q = await mover();
    await pickBest(q);
    const waiting = s.phones.find((x) => x !== q);
    await q.shot(`${DOCS}/phone-pick.png`);
    await waiting.shot(`${DOCS}/phone-wait.png`);
    await s.theme('night');
    await q.shot(`${DOCS}/phone-pick-night.png`);
    await s.theme('day');
  }
  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log(`rolit e2e: ok (${TURNS} turns${big ? `, a ${big.rolls}-ball roll on turn ${big.t + 1}` : ''})`);
} finally {
  await s.close();
}
