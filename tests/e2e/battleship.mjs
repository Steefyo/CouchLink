// Plays the opening of Battleship through real TV and phone tabs.
//   node tests/e2e/battleship.mjs
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const s = await startSession({ players: 2, game: 'battleship' });
try {
  const [ann, ben] = s.phones;
  await ann.click('[data-a="ready"]');
  await ben.click('[data-a="ready"]');
  await ann.until(`document.body.innerText.includes('Your turn')`);
  await ann.click('.bs-grid.aim .bs-c[data-r="0"][data-c="0"]');
  await ann.click('[data-a="fire"]:not([disabled])');
  await s.tv.until(`document.body.innerText.includes('fires at A1')`);
  await ben.until(`document.body.innerText.includes('Your turn')`);
  // Hidden information: Ben's fleet must not be on the TV.
  assert.equal(await s.tv.eval(`document.querySelectorAll('.bs-grid.tv .ship').length`), 0);
  await s.tv.shot('tests/e2e/out/battleship-after-shot.png');
  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('battleship e2e: ok');
} finally {
  await s.close();
}
