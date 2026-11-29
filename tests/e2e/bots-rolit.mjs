// One phone plays Rolit against two bots: both bots move on the main screen between
// each of the phone's turns.
//   node tests/e2e/bots-rolit.mjs
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const s = await startSession({ players: 1 });
const tvBalls = () => s.tv.eval(`document.querySelectorAll('.rl-tray.tv .rl-board .rl-ball').length`);

try {
  const [ann] = s.phones;
  await ann.click('[data-addbot]');
  await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
  await ann.click('[data-addbot]');
  await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
  await ann.click('[data-start="rolit"]:not([disabled])');
  await s.tv.until(`document.querySelector('.rl-tray.tv')`);

  let last = null;
  for (let t = 0; t < 6; t++) {
    // Whoever starts, the bots play until it is Ann's turn.
    await ann.until(`document.querySelector('.rl-tray.mine .rl-cell.legal')`, 20000);
    const before = await tvBalls();
    if (last !== null) assert.equal(before, last + 2, 'both bots moved since Ann did');
    const i = await ann.eval(`(() => {
      const cells = [...document.querySelectorAll('.rl-tray.mine .rl-cell.legal')];
      cells.sort((a, b) => (+b.textContent || 0) - (+a.textContent || 0));
      return +cells[0].dataset.i;
    })()`);
    await ann.click(`.rl-tray.mine .rl-cell.legal[data-i="${i}"]`);
    await ann.until(`document.querySelector('.rl-cell.sel[data-i="${i}"]')`);
    await ann.click('[data-a="place"]');
    await s.tv.until(`document.querySelectorAll('.rl-tray.tv .rl-board .rl-ball').length === ${before + 1}`, 10000);
    last = before + 1;
    // The bots answer on the main screen by themselves.
    await s.tv.until(`document.querySelectorAll('.rl-tray.tv .rl-board .rl-ball').length >= ${before + 3}`, 15000);
    console.log(`  turn ${t + 1}: ${await tvBalls()} balls`);
  }
  const text = await s.tv.text();
  assert.ok(/Robo|Beep/.test(text), 'bot names on the main screen');

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('bots-rolit e2e: ok');
} finally {
  await s.close();
}
