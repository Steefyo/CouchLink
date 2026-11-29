// Plays an Italian opening of Chess through real TV and phone tabs, up to a
// check, then a draw offer, a resignation and a rematch.
//   node tests/e2e/chess.mjs                # check
//   node tests/e2e/chess.mjs --screenshots  # also refresh docs/games/chess/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/chess' : null;
const sq = (n) => (n.charCodeAt(1) - 49) * 8 + (n.charCodeAt(0) - 97);

const s = await startSession({ players: 2, game: 'chess' });
try {
  // A coin toss picks White: find out which phone it is.
  const [p1, p2] = s.phones;
  await p1.until(`document.querySelector('.ch-board.phone')`);
  await p2.until(`document.querySelector('.ch-board.phone')`);
  const p1White = await p1.eval(`document.querySelector('.ch-head h2').textContent.includes('Your move')`);
  const [white, black] = p1White ? [p1, p2] : [p2, p1];

  const tvMoves = () => s.tv.eval(`[...document.querySelectorAll('.ch-row span')].filter((e) => e.textContent).length`);
  const tvClean = async () => {
    // Nothing phone-only ever shows on the main screen: no selection, no targets.
    assert.equal(await s.tv.eval(`document.querySelectorAll('.ch-board.tv .tgt, .ch-board.tv .sel').length`), 0);
    assert.ok(!(await s.tv.text()).includes('Your move'));
  };

  const play = async (phone, from, to, { shot } = {}) => {
    const n = await tvMoves();
    await phone.until(`document.querySelector('.ch-board.live')`);
    await phone.click(`.ch-board.live .ch-sq[data-s="${sq(from)}"]`);
    await phone.until(`document.querySelector('.ch-sq.tgt[data-s="${sq(to)}"]')`);
    if (shot) await shot();
    await phone.click(`.ch-board.live .ch-sq[data-s="${sq(to)}"]`);
    await s.tv.until(`[...document.querySelectorAll('.ch-row span')].filter((e) => e.textContent).length === ${n + 1}`);
    await tvClean();
  };

  // Black cannot move first: its board is not live.
  assert.equal(await black.eval(`!!document.querySelector('.ch-board.live')`), false);

  const opening = [
    ['e2', 'e4'], ['e7', 'e5'], ['g1', 'f3'], ['b8', 'c6'], ['f1', 'c4'], ['f8', 'c5'],
    ['e1', 'g1'], ['g8', 'f6'], ['d2', 'd4'], ['c5', 'd4'], ['f3', 'd4'], ['c6', 'd4'],
  ];
  for (const [i, [f, t]] of opening.entries()) await play(i % 2 ? black : white, f, t);
  const tvText = await s.tv.text();
  assert.ok(tvText.includes('O-O'), 'castling shows in the move list');
  assert.ok(tvText.includes('Nxd4'), 'captures show in the move list');

  // 7.Bxf7+ : the bishop's targets light up on White's phone, then check.
  await play(white, 'c4', 'f7', {
    shot: async () => {
      assert.ok(await white.eval(`document.querySelector('.ch-sq.tgt.take[data-s="${sq('f7')}"]') !== null`));
      if (DOCS) await white.shot(`${DOCS}/phone-move.png`);
    },
  });
  await s.tv.until(`document.querySelector('.ch-board.tv .ch-sq.check')`);
  await s.tv.until(`document.body.innerText.includes('Bxf7+')`);
  await black.until(`document.querySelector('.ch-head h2').textContent.includes('Check')`);
  assert.ok(await s.tv.eval(`document.querySelector('.ch-tag.check') !== null`));

  if (DOCS) {
    await black.click(`.ch-board.live .ch-sq[data-s="${sq('e8')}"]`);
    await s.sleep(1200);
    await s.theme('night');
    await s.tv.shot(`${DOCS}/tv-night.png`);
    await black.shot(`${DOCS}/phone-check-night.png`);
    await s.theme('day');
    await s.tv.shot(`${DOCS}/tv-day.png`);
    await black.shot(`${DOCS}/phone-check.png`);
    await black.click(`.ch-board.live .ch-sq[data-s="${sq('e8')}"]`); // deselect
  }

  // The king takes back, then a draw offer is declined.
  await play(black, 'e8', 'f7');
  await white.click('[data-a="offer_draw"]');
  await black.until(`document.body.innerText.includes('offers a draw')`);
  await s.tv.until(`document.body.innerText.includes('Offers a draw')`);
  await black.click('[data-a="decline_draw"]');
  await s.tv.until(`!document.body.innerText.includes('Offers a draw')`);

  // Black resigns (two taps), White wins, then a rematch swaps colours.
  await black.click('[data-a="resign"]');
  assert.ok((await s.tv.text()).includes('Bxf7+'), 'one tap does not resign');
  await black.click('[data-a="resign"]');
  await s.tv.until(`document.querySelector('.ch-moment.over')`);
  assert.ok((await s.tv.text()).includes('by resignation'));
  await white.until(`document.body.innerText.includes('You win')`);
  await black.click('[data-a="rematch"]');
  await black.until(`document.querySelector('.ch-head h2').textContent.includes('Your move')`);
  await white.until(`document.querySelector('.ch-head h2').textContent.includes('thinking')`);
  assert.ok((await s.tv.text()).includes('Game 2'));

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('chess e2e: ok');
} finally {
  await s.close();
}
