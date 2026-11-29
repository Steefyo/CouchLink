// Picture Poker with one phone and two bots: the bots deal in, swap and draw
// by themselves, and every hand reaches the showdown.
//   node tests/e2e/bots-picture-poker.mjs
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const s = await startSession({ players: 1 });

try {
  const [ann] = s.phones;
  await ann.click('[data-addbot]');
  await ann.click('[data-addbot]');
  await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
  await ann.click('[data-start="picture-poker"]:not([disabled])');
  await s.tv.until(`document.querySelector('.pp-felt')`, 15000);

  for (let hand = 1; hand <= 3; hand++) {
    // The bots deal in on their own; the hand starts once Ann does.
    await ann.click('[data-a="deal"]:not([disabled]), [data-a="newgame"]', 10000);
    await s.tv.until(`document.body.innerText.includes('Pick your swaps')`, 15000);
    await ann.until(`document.querySelectorAll('.pp-row.live .pp-card').length === 5`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.pp-felt .pp-face').length`), 0, 'nothing revealed before the showdown');

    // Ann swaps every card outside a match and draws.
    const loners = await ann.eval(`[...document.querySelectorAll('.pp-row.live .pp-card:not(.combo)')].map((c) => c.dataset.i)`);
    for (const i of loners) await ann.click(`.pp-row.live .pp-card[data-i="${i}"]:not(.marked)`);
    await ann.until(`document.querySelectorAll('.pp-row.live .pp-card.marked').length === ${loners.length}`);
    if (hand === 2) await ann.click('[data-a="raise"]:not([disabled])');
    await ann.click('[data-a="draw"]');

    // The bots draw too, then everything flips: dealer + three hands.
    await s.tv.send('Page.bringToFront');
    await s.tv.until(`document.querySelectorAll('.pp-felt .pp-face').length === 20`, 20000);
    await s.tv.until(`document.querySelectorAll('.pp-result').length === 3`, 15000);
    await ann.until(`document.querySelector('.pp-verdict')`, 15000);
    const text = await s.tv.text();
    assert.match(text, /🤖/, 'bots are marked on the main screen');
    console.log(`hand ${hand}: ${await ann.eval(`document.querySelector('.pp-verdict').textContent`)}`);
  }

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('bots picture-poker e2e: ok');
} finally {
  await s.close();
}
