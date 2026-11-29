// Plays the opening of a Xiangqi game through real TV and phone tabs,
// including a capture and a check.
//   node tests/e2e/xiangqi.mjs                # check
//   node tests/e2e/xiangqi.mjs --screenshots  # also refresh docs/games/xiangqi/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/xiangqi' : null;
const sq = (name) => (name.charCodeAt(1) - 48) * 9 + (name.charCodeAt(0) - 97);

const s = await startSession({ players: 2, game: 'xiangqi' });
try {
  const [ann, ben] = s.phones; // Ann plays Red, Ben plays Black

  // Taps one board point on a phone (SVG elements have no .click()).
  const tap = async (p, name) => {
    const sel = JSON.stringify(`.xq-tap[data-s="${sq(name)}"]`);
    await p.until(`document.querySelector(${sel})`);
    await p.eval(`document.querySelector(${sel}).dispatchEvent(new MouseEvent('click', { bubbles: true }))`);
    await s.sleep(120);
  };
  const tvMoves = () => s.tv.eval(`document.querySelectorAll('.xq-row').length`);
  const play = async (p, from, to, plies) => {
    await p.until(`document.body.innerText.includes('Your move') || document.body.innerText.includes('Check!')`);
    await tap(p, from);
    const lit = await p.eval(`document.querySelectorAll('.xq-dot, .xq-hit').length`);
    assert.ok(lit > 0, `${from} shows its legal points`);
    await tap(p, to);
    await s.tv.until(`document.querySelector('.xq-list')?.innerText.split('–').length - 1 === ${plies}`);
  };

  // Out of turn: Black's phone has no tap targets while Red is to move.
  await ben.until(`document.body.innerText.includes('is thinking')`);
  assert.equal(await ben.eval(`document.querySelectorAll('.xq-tap').length`), 0);

  // An illegal tap (a point that isn't lit) just changes the selection.
  await tap(ann, 'h2');
  assert.ok(await ann.eval(`document.querySelector('.xq-pc.sel') !== null`));
  await tap(ann, 'a5'); // not a legal point: the cannon is put down again
  await ann.until(`!document.querySelector('.xq-pc.sel')`);

  await play(ann, 'h2', 'e2', 1); // central cannon
  await play(ben, 'g9', 'e7', 2); // elephant
  await play(ann, 'b0', 'c2', 3); // horse
  await play(ben, 'h9', 'g7', 4); // horse
  await play(ann, 'e2', 'e6', 5); // cannon takes the soldier, check over the elephant

  // The big moment: check on the main screen, a red-alert phone for Black.
  await s.tv.until(`document.querySelector('.xq-stamp.check')`);
  assert.ok(await s.tv.eval(`document.querySelector('.xq-pc.check') !== null`), 'general glows on the main screen');
  assert.match(await s.tv.text(), /takes the Soldier/);
  assert.equal(await s.tv.eval(`document.querySelector('.xq-card.red .xq-taken').innerText.trim()`), '卒');
  await ben.until(`document.body.innerText.includes('Check!')`);

  // The main screen is the public table: no selections, legal-move hints or tap targets.
  assert.equal(await s.tv.eval(`document.querySelectorAll('.xq-tap, .xq-dot, .xq-hit, .xq-pc.sel').length`), 0);
  assert.equal(await s.tv.eval(`document.querySelectorAll('.xq-board .xq-pc').length - document.querySelectorAll('.xq-gone .xq-pc').length`), 31);

  if (DOCS) {
    await tap(ben, 'g7'); // Black's horse can take the checking cannon
    await s.sleep(900);
    await s.theme('night');
    await s.tv.shot(`${DOCS}/tv-night.png`);
    await ben.shot(`${DOCS}/phone-check-night.png`);
    await s.theme('day');
    await ben.shot(`${DOCS}/phone-check.png`);
    await s.sleep(3600); // let the stamp fade so the day shot shows the board
    await s.tv.shot(`${DOCS}/tv-day.png`);
    await tap(ben, 'g7'); // deselect again before playing on
  }

  await play(ben, 'g7', 'e6', 6); // horse takes the cannon
  assert.equal(await s.tv.eval(`document.querySelector('.xq-card.black .xq-taken').innerText.trim()`), '炮');
  assert.equal(await s.tv.eval(`document.querySelectorAll('.xq-stamp').length`), 0, 'check is over');
  await play(ann, 'i0', 'i1', 7);
  await play(ben, 'i9', 'i8', 8);

  if (DOCS) {
    await ann.until(`document.body.innerText.includes('Your move')`);
    await tap(ann, 'c2');
    await ann.shot(`${DOCS}/phone-move.png`);
  }

  // Draw offer reaches the other phone; declining keeps the game going.
  await ann.click('[data-a="draw"]');
  await ben.until(`document.body.innerText.includes('offers a draw')`);
  await ben.click('[data-a="decline"]');
  await ben.until(`!document.body.innerText.includes('offers a draw')`);

  // Resign takes two taps and ends the game on the main screen.
  await ben.click('[data-a="resign"]');
  await ben.until(`document.body.innerText.includes('Tap again to resign')`);
  await ben.click('[data-a="resign"]');
  await s.tv.until(`document.querySelector('.xq-stamp.end')`);
  await ann.until(`document.body.innerText.includes('You win!')`);
  await ben.click('[data-a="rematch"]');
  await ben.until(`document.body.innerText.includes('Your move')`); // colours swap: Ben is Red now

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('xiangqi e2e: ok');
} finally {
  await s.close();
}
