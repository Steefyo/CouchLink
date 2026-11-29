// Demo mode: the main screen runs bots-only games by itself; a phone joining stops it.
//   node tests/e2e/demo.mjs
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const s = await startSession({ players: 0 });
try {
  await s.tv.click('[data-demo]');
  await s.tv.until(`document.querySelector('.demo-tag')`);
  const html = () => s.tv.eval(`document.getElementById('table').innerHTML.length + ':' + document.getElementById('table').innerText`);
  const first = await html();
  await s.tv.until(`document.getElementById('table').innerText !== ${JSON.stringify(first.split(':').slice(1).join(':'))}`, 15000);
  const game1 = await s.tv.eval(`document.querySelector('.brand .muted').textContent`);
  console.log('demo running:', game1.trim());
  await s.tv.click('[data-demo]'); // Next game
  await s.tv.until(`document.querySelector('.brand .muted').textContent !== ${JSON.stringify(game1)}`, 5000);
  console.log('next demo game:', (await s.tv.eval(`document.querySelector('.brand .muted').textContent`)).trim());
  await s.openPhone();
  await s.tv.until(`document.querySelector('.lb') && !document.querySelector('.demo-tag')`, 5000);
  assert.equal(await s.tv.eval(`document.querySelectorAll('.lb-seat:not(.empty)').length`), 1, 'only the phone is seated');
  const errors = s.logs().split('\n').filter((l) => /\[exception\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('demo e2e: ok');
} finally {
  await s.close();
}
