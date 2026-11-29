// Dominoes with one phone and two bots: the phone plays real turns, the bots
// answer on the main screen, and the phone deals the next hand.
//   node tests/e2e/bots-dominoes.mjs
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const s = await startSession({ players: 1 });

// One whole move on the phone: draw, pass, or the first tile that fits on its last legal end.
const AUTO = `(() => {
  const q = (s) => document.querySelector(s);
  if (!q('.dm-phone.turn')) return null;
  if (q('[data-a="draw"]')) { q('[data-a="draw"]').click(); return 'draw'; }
  if (q('[data-a="pass"]')) { q('[data-a="pass"]').click(); return 'pass'; }
  const t = q('.dm-rt:not(.dead)[data-t]');
  if (!t.classList.contains('sel')) t.click();
  const ends = [...document.querySelectorAll('[data-end]:not([disabled])')];
  ends[ends.length - 1].click();
  return 'play';
})()`;

try {
  const [ann] = s.phones;
  await ann.click('[data-addbot]');
  await ann.click('[data-addbot]');
  await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
  await ann.click('[data-start="dominoes"]:not([disabled])');
  await s.tv.until(`document.querySelector('.dm-line')`, 15000);
  assert.ok(await s.tv.eval(`document.body.innerText.includes('🤖')`), 'bots are marked on the main screen');

  let mine = 0, hands = 1;
  const botMoves = new Set();
  for (let i = 0; i < 400 && (mine < 6 || botMoves.size < 4); i++) {
    if (await s.tv.eval(`!!document.querySelector('.dm-over')`)) {
      // The bots leave the next hand to the person at the table.
      await ann.click('[data-a="rematch"]', 10000);
      hands++;
      await s.tv.until(`!document.querySelector('.dm-over')`, 10000);
      continue;
    }
    const last = await s.tv.eval(`(() => { const t = document.body.innerText; const m = t.match(/(Robo|Beep) 🤖 (played|drew|passed)[^\\n]*/); return m ? m[0] : null; })()`);
    if (last) botMoves.add(`${hands}:${await s.tv.eval(`document.querySelectorAll('.dm-placed').length`)}:${last}`);
    const moved = await ann.eval(AUTO);
    if (moved) mine++;
    await s.sleep(moved ? 400 : 250);
  }
  assert.ok(mine >= 6, `the phone moved ${mine} times`);
  assert.ok(botMoves.size >= 4, `saw ${botMoves.size} bot moves`);

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log(`bots dominoes e2e: ok (${mine} phone moves, ${botMoves.size} bot moves seen, ${hands} hand(s))`);
} finally {
  await s.close();
}
