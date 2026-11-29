// Screenshots the main screen lobby and the phone's join and lobby screens.
//   node tests/e2e/lobby.mjs [--screenshots]   (docs/lobby/ with the flag, else tests/e2e/out/)
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const OUT = process.argv.includes('--screenshots') ? 'docs/lobby' : 'tests/e2e/out/lobby';
const s = await startSession({ players: 3 });
try {
  // A fresh phone tab that has not joined yet shows the join form.
  const extra = await s.openPhone({ join: false });
  await extra.until(`document.querySelector('form [name=name]')`);
  for (const mode of ['night', 'day']) {
    await s.theme(mode);
    await s.tv.shot(`${OUT}/tv-${mode}.png`);
    await s.phones[0].shot(`${OUT}/phone-lead-${mode}.png`);
    await s.phones[1].shot(`${OUT}/phone-wait-${mode}.png`);
    await extra.shot(`${OUT}/phone-join-${mode}.png`);
  }
  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('lobby e2e: ok');
} finally {
  await s.close();
}
