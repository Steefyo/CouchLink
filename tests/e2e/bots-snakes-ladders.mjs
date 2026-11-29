// Snakes & Ladders with one phone and two bots: the phone rolls on its
// turns, the bots roll by themselves on the main screen.
//   node tests/e2e/bots-snakes-ladders.mjs
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const s = await startSession({ players: 1 });

try {
  const [ann] = s.phones;
  await ann.click('[data-addbot]');
  await ann.click('[data-addbot]');
  await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
  await ann.click('[data-start="snakes-ladders"]:not([disabled])');
  // Ann holds the host seat: the bots wait for her to start.
  await ann.until(`document.querySelector('.sl-opts')`, 15000);
  await s.sleep(2500);
  assert.ok(await ann.eval(`!!document.querySelector('.sl-opts')`), 'bots do not start for the host');
  await ann.click('[data-a="start"]');

  let rolls = 0;
  const titles = new Set();
  const end = Date.now() + 120000;
  while (rolls < 5 && Date.now() < end) {
    const t = await s.tv.eval(`document.querySelector('.sl-story .title')?.textContent || ''`);
    if (/Robo|Beep/.test(t)) titles.add(t);
    if (await s.tv.eval(`!!document.querySelector('.sl-winner')`)) break;
    if (await ann.eval(`!!document.querySelector('.sl-bigdie.live')`)) {
      await ann.click('.sl-bigdie.live');
      rolls++;
      await ann.until(`!document.querySelector('.sl-bigdie.live')`, 10000);
    }
    await s.sleep(200);
  }
  assert.ok(rolls >= 5, `Ann rolled ${rolls} times`);
  assert.ok(titles.size >= 2, `saw the bots move: ${[...titles].join(' | ')}`);
  assert.ok((await s.tv.text()).includes('🤖'), 'bots are marked on the main screen');
  const positions = await s.tv.eval(`[...document.querySelectorAll('.sl-pos')].map((x) => x.textContent)`);
  console.log('positions on the main screen:', positions.join(', '));
  assert.ok(positions.filter((x) => x !== 'start').length >= 2, 'the bots moved too');

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log(`bots snakes-ladders e2e: ok (${rolls} phone rolls)`);
} finally {
  await s.close();
}
