// Plays the opening of Battleship through real TV and phone tabs.
//   node tests/e2e/battleship.mjs                # check
//   node tests/e2e/battleship.mjs --screenshots  # also refresh docs/games/battleship/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/battleship' : null;
const s = await startSession({ players: 2, game: 'battleship' });
try {
  const [ann, ben] = s.phones;
  await ann.click('[data-a="ready"]');
  await ben.click('[data-a="ready"]');

  // A few volleys so the screenshots show a game in progress.
  const volleys = [[0, 0], [4, 4], [2, 7], [6, 2], [8, 8]];
  for (const [i, [r, c]] of volleys.entries()) {
    for (const p of [ann, ben]) {
      await p.until(`document.body.innerText.includes('Your turn')`);
      await p.click(`.bs-grid.aim .bs-c[data-r="${r}"][data-c="${(c + i) % 10}"]`);
      await p.click('[data-a="fire"]:not([disabled])');
    }
  }
  await s.tv.until(`document.body.innerText.includes('fires at')`);
  await ann.until(`document.body.innerText.includes('Your turn')`);

  // Hidden information: unsunk ships never show on the main screen.
  const sunkCells = await s.tv.eval(`document.querySelectorAll('.bs-grid.tv .sunk').length`);
  assert.equal(await s.tv.eval(`document.querySelectorAll('.bs-grid.tv .ship').length`), 0);
  assert.ok(sunkCells >= 0);

  if (DOCS) {
    await ann.click('.bs-grid.aim .bs-c[data-r="5"][data-c="5"]');
    // TV in both modes; phones in day mode, plus one at night.
    await s.theme('night');
    await s.tv.shot(`${DOCS}/tv-night.png`);
    await ben.shot(`${DOCS}/phone-fleet-night.png`);
    await s.theme('day');
    await s.tv.shot(`${DOCS}/tv-day.png`);
    await ann.shot(`${DOCS}/phone-aim.png`);
    await ben.shot(`${DOCS}/phone-fleet.png`);
  }
  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('battleship e2e: ok');
} finally {
  await s.close();
}
