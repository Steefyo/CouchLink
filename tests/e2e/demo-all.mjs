// Every game with bots must keep moving at an all-bot table (demo mode).
//   node tests/e2e/demo-all.mjs [ids...]
import { startSession } from './harness.mjs';

const s = await startSession({ players: 0 });
const ids = process.argv.slice(2).length ? process.argv.slice(2)
  : await s.tv.eval(`import('./js/games/index.js').then((m) => m.GAMES.map((g) => g.id))`);
const stuck = [];
try {
  for (const id of ids) {
    await s.tv.eval(`window.couchlinkDemo(${JSON.stringify(id)})`);
    await s.sleep(800);
    if (!(await s.tv.eval(`!!document.querySelector('.demo-tag')`))) { console.log(`${id}: no bots`); continue; }
    const snap = () => s.tv.eval(`document.getElementById('table')?.innerText || ''`);
    let changes = 0, prev = await snap();
    for (let i = 0; i < 8; i++) {
      await s.sleep(1500);
      const now = await snap();
      if (now !== prev) changes++;
      prev = now;
    }
    console.log(`${id}: ${changes}/8 updates`);
    if (changes < 2) stuck.push(id);
  }
} finally {
  const errors = s.logs().split('\n').filter((l) => /\[exception\]/.test(l));
  await s.close();
  if (errors.length) console.log(errors.join('\n'));
}
console.log(stuck.length ? `stuck: ${stuck.join(', ')}` : 'demo-all: ok');
process.exit(stuck.length ? 1 : 0);
