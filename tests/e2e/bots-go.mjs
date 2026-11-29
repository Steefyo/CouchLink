// One phone plays Go against a bot: the bot answers every move on the main screen,
// passes back once it is ahead, and accepts the count.
//   node tests/e2e/bots-go.mjs
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const COLS = 'ABCDEFGHJKLMNOPQRST';
const s = await startSession({ players: 1 });
const tvHead = () => s.tv.eval(`document.querySelector('.go-head h2')?.textContent || ''`);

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

try {
  const [ann] = s.phones;
  await ann.click('[data-addbot]');
  await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
  await ann.click('[data-start="go"]:not([disabled])');
  await s.tv.until(`document.getElementById('table')`);

  // Setup waits for the person: the bot neither starts nor changes the size.
  await ann.until(`document.body.innerText.includes('New game')`);
  await s.sleep(2500);
  assert.ok((await tvHead()).includes('New game · 9×9'), 'the bot leaves setup to the person');
  await ann.click('[data-a="start"]');

  // Ann (Black) plays; Robo (White) answers each move by itself.
  const wanted = [[2, 2], [6, 6], [6, 2], [2, 6], [4, 4], [4, 2], [2, 4], [6, 4], [4, 6], [3, 3], [5, 5], [3, 5], [5, 3]];
  let turns = 0;
  for (const [x, y] of wanted) {
    if (turns === 6) break;
    await ann.until(`document.querySelector('.go-pb.aim')`, 15000);
    const name = `${COLS[x]}${9 - y}`;
    await aim(ann, x, y);
    const ok = await ann.eval(`document.querySelector('[data-a="place"]')?.textContent.includes('Place at ${name}')`);
    if (!ok) continue; // Robo took that point
    await ann.click(`[data-a="place"]:not([disabled])`);
    await s.tv.until(`document.querySelector('.go-head h2')?.textContent.includes('Ann played ${name}')`, 10000);
    await s.tv.until(`/Robo (played|passed)/.test(document.querySelector('.go-head h2')?.textContent)`, 15000);
    console.log(`  Ann ${name}, ${await tvHead()}`);
    turns++;
  }
  assert.equal(turns, 6, 'six moves each');
  const stones = await s.tv.eval(`document.querySelectorAll('.go-svg.tv .go-st:not(.gone)').length`);
  assert.ok(stones >= 10, `stones on the board: ${stones}`);

  // Ann passes until the game goes to counting; Robo accepts the count.
  for (let i = 0; i < 20; i++) {
    await ann.until(`document.querySelector('.go-pb.aim') || document.body.innerText.includes('Counting')`, 15000);
    if (await ann.eval(`document.body.innerText.includes('Counting')`)) break;
    await ann.click('[data-a="pass"]');
    await s.tv.until(`/Ann passed|Counting/.test(document.querySelector('.go-head h2')?.textContent)`, 10000);
  }
  await ann.until(`document.body.innerText.includes('Counting')`, 15000);
  await ann.until(`document.body.innerText.includes('Robo has accepted')`, 15000);
  await ann.click('[data-a="accept"]:not([disabled])');
  await s.tv.until(`document.querySelector('.go-head.over')?.textContent.includes('wins')`, 10000);
  // Game over: the rematch is the person's call, the bot does nothing.
  await ann.until(`document.querySelector('[data-a="rematch"]')`);
  await s.sleep(2500);
  assert.ok(await s.tv.eval(`!!document.querySelector('.go-head.over')`), 'still over');

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('bots-go e2e: ok');
} finally {
  await s.close();
}
