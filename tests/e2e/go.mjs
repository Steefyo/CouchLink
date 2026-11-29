// Plays a game of Go through real TV and phone tabs: setup, a capture,
// passing, counting, then a 19×19 rematch with the magnifier.
//   node tests/e2e/go.mjs                # check
//   node tests/e2e/go.mjs --screenshots  # also refresh docs/games/go/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/go' : null;
const s = await startSession({ players: 2, game: 'go' });

/** Taps the phone's board at grid point (x, y), like a finger would. */
async function aim(phone, x, y) {
  await phone.until(`document.querySelector('.go-pb.aim > svg')`);
  await phone.eval(`(() => {
    const svg = document.querySelector('.go-pb > svg');
    const r = svg.getBoundingClientRect(), vb = svg.viewBox.baseVal;
    const cx = r.left + ((${x} - vb.x) / vb.width) * r.width + 3;
    const cy = r.top + ((${y} - vb.y) / vb.height) * r.height - 2;
    svg.dispatchEvent(new MouseEvent('click', { bubbles: true, clientX: cx, clientY: cy }));
  })()`);
  await s.sleep(80);
}

const COLS = 'ABCDEFGHJKLMNOPQRST';
async function play(phone, x, y, n = 9) {
  await phone.until(`document.body.innerText.includes('Your move') || document.body.innerText.includes('passed. Your move') || document.body.innerText.includes('captured')`);
  await aim(phone, x, y);
  await phone.click(`[data-a="place"]:not([disabled])`);
  await s.tv.until(`document.querySelector('.go-head h2')?.textContent.includes('${COLS[x]}${n - y}')`);
}

try {
  const [ann, ben] = s.phones;
  for (const p of [ann, ben]) {
    await p.eval(`(() => { window.__vib = []; navigator.vibrate = (x) => { window.__vib.push(x); return true; }; })()`);
  }

  // Setup: 9×9 is the default; Ann plays Black.
  await ann.until(`document.body.innerText.includes('New game')`);
  await s.tv.until(`document.body.innerText.includes('New game · 9×9')`);
  await ben.click('[data-size="13"]');
  await s.tv.until(`document.body.innerText.includes('New game · 13×13')`);
  await ann.click('[data-size="9"]');
  await ann.until(`document.querySelector('.go-size.on')?.textContent.includes('9×9')`);
  await ann.click('[data-a="start"]');

  // Out-of-turn: White's phone has no board to aim at.
  await ben.until(`document.body.innerText.includes('is thinking')`);
  assert.equal(await ben.eval(`!!document.querySelector('.go-pb.aim')`), false);

  // Black A, White B, … ending with Black capturing two white stones.
  const moves = [
    [2, 2], [6, 6], [6, 2], [2, 6], [4, 4], [4, 3], [3, 3], [5, 3],
    [4, 2], [6, 4], [5, 2], [2, 4], [6, 3], [4, 6], [5, 4],
  ];
  for (const [i, [x, y]] of moves.entries()) await play(i % 2 ? ben : ann, x, y);
  await s.tv.until(`document.body.innerText.includes('captured 2 stones')`);
  assert.equal(await s.tv.eval(`document.querySelectorAll('.go-svg.tv .go-st:not(.gone)').length`), 13);
  await ben.until(`document.body.innerText.includes('captured 2 of yours')`);
  assert.ok((await ben.eval('window.__vib')).some((p) => Array.isArray(p) && p.length === 3 && p[2] === 180), 'white phone buzzed');

  // Illegal: tapping the occupied centre selects nothing there.
  await aim(ben, 4, 4);
  assert.notEqual(await ben.eval(`document.querySelector('[data-a="place"]').textContent.trim()`), 'Place at E5');
  await play(ben, 3, 5);

  // Ann aims but does not place yet: the main screen must not show her aim.
  await aim(ann, 7, 5);
  await ann.until(`document.querySelector('[data-a="place"]').textContent.includes('Place at H4')`);
  assert.equal(await s.tv.eval(`document.querySelectorAll('.go-tv .go-ghost, .go-tv .go-cross').length`), 0, 'TV hides the aim');

  if (DOCS) {
    // Background tabs pause CSS animations, so bring the main screen forward first.
    await s.tv.send('Page.bringToFront');
    await s.theme('night');
    await s.sleep(1500);
    await s.tv.shot(`${DOCS}/tv-night.png`);
    await ben.shot(`${DOCS}/phone-wait-night.png`);
    await s.theme('day');
    await s.sleep(300);
    await s.tv.shot(`${DOCS}/tv-day.png`);
    await ann.shot(`${DOCS}/phone-aim.png`);
  }

  // Two passes end play; both accept the count.
  await ann.click('[data-a="pass"]');
  await s.tv.until(`document.body.innerText.includes('passed')`);
  await ben.until(`document.body.innerText.includes('passed. Your move')`);
  await ben.click('[data-a="pass"]');
  for (const p of [ann, ben]) await p.until(`document.body.innerText.includes('Counting')`);
  await s.tv.until(`document.querySelector('.go-score') && document.querySelectorAll('.go-terr').length > 0`);
  if (DOCS) await ann.shot(`${DOCS}/phone-count.png`);
  await ann.click('[data-a="accept"]:not([disabled])');
  await ben.until(`document.body.innerText.includes('has accepted')`);
  await ben.click('[data-a="accept"]:not([disabled])');
  await s.tv.until(`document.querySelector('.go-head.over')?.textContent.includes('wins')`);
  await ann.until(`document.querySelector('[data-a="rematch"]')`);


  // Rematch on 19×19: colours swap, Ben is Black and uses the magnifier.
  await ann.click('[data-a="rematch"]');
  await ben.until(`document.body.innerText.includes('New game')`);
  await ben.click('[data-size="19"]');
  await ann.until(`document.querySelector('.go-size.on')?.textContent.includes('19×19')`);
  await ben.click('[data-a="start"]');
  await play(ben, 3, 3, 19);
  await play(ann, 15, 15, 19);
  await aim(ben, 15, 3);
  await ben.until(`document.querySelector('.go-loupe')?.textContent.includes('Q16')`);
  await ben.click('[data-nudge="r"]');
  await ben.until(`document.querySelector('[data-a="place"]').textContent.includes('Place at R16')`);
  if (DOCS) await ben.shot(`${DOCS}/phone-zoom.png`);
  await ben.click(`[data-a="place"]:not([disabled])`);
  await s.tv.until(`document.querySelector('.go-head h2')?.textContent.includes('R16')`);

  // Resign needs a second tap.
  await ann.until(`document.body.innerText.includes('Your move')`);
  await ann.click('[data-a="resign"]');
  await ann.until(`document.body.innerText.includes('Tap again to resign')`);
  await ann.click('[data-a="resign"]');
  await s.tv.until(`document.body.innerText.includes('resigned')`);

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('go e2e: ok');
} finally {
  await s.close();
}
