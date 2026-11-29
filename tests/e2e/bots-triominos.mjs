// One phone plays Triominos against a bot: the bot places, draws or passes
// on the main screen every time the phone hands over the turn.
//   node tests/e2e/bots-triominos.mjs
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const s = await startSession({ players: 1 });
const tvSeq = () => s.tv.eval(`+document.querySelector('.tr-tv').dataset.seq`);
const myTurn = (p) => p.eval(`!!document.querySelector('.tr-foot [data-a]')`);

try {
  const [ann] = s.phones;
  await ann.click('[data-addbot]');
  await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
  await ann.click('[data-start="triominos"]:not([disabled])');
  await s.tv.until(`document.querySelector('.tr-board')`);

  let handed = 0;
  for (let step = 0; step < 30 && handed < 5; step++) {
    // Between rounds the person deals on; the bot does not.
    if (await ann.eval(`!!document.querySelector('[data-a="next"]')`)) {
      await ann.click('[data-a="next"]');
      await s.sleep(500);
      continue;
    }
    await ann.until(`document.querySelector('.tr-foot [data-a]') || document.querySelector('[data-a="next"]')`, 20000);
    if (!(await myTurn(ann))) continue;
    const before = await tvSeq();
    const mine = 1; // Ann's own event
    if (await ann.eval(`!!document.querySelector('.tr-rt.fits')`)) {
      await ann.click('.tr-rt.fits');
      await ann.until(`document.querySelector('.tr-sp:not([disabled])')`);
      await ann.eval(`(() => {
        const b = [...document.querySelectorAll('.tr-sp:not([disabled])')];
        const pts = (x) => +x.querySelector('.gain').textContent.replace(/[^0-9]/g, '');
        b.sort((x, y) => pts(y) - pts(x))[0].click();
      })()`);
    } else if (await ann.eval(`!!document.querySelector('[data-a="draw"]')`)) {
      await ann.click('[data-a="draw"]');
      await s.tv.until(`+document.querySelector('.tr-tv').dataset.seq > ${before}`, 10000);
      continue; // still Ann's turn
    } else {
      await ann.click('[data-a="pass"]:not([disabled])');
    }
    await s.tv.until(`+document.querySelector('.tr-tv').dataset.seq >= ${before + mine}`, 10000);
    // The turn went to the bot; it acts on the main screen until Ann's turn is back.
    await s.tv.until(`+document.querySelector('.tr-tv').dataset.seq > ${before + mine}`, 15000);
    await ann.until(`document.querySelector('.tr-foot [data-a]') || document.querySelector('[data-a="next"]')`, 20000);
    handed++;
    console.log(`  hand-over ${handed}: TV seq ${before} -> ${await tvSeq()}`);
  }
  assert.equal(handed, 5, 'five turns answered by the bot');
  assert.ok((await s.tv.text()).includes('Robo'), 'the bot shows on the main screen');

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('bots-triominos e2e: ok');
} finally {
  await s.close();
}
