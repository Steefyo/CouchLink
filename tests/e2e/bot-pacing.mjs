// Bot pacing: in each game's demo, bots should wait for the main screen to
// finish animating before the next move, and rarely hit the waiting limit
// (which means something animates for very long).
//   node tests/e2e/bot-pacing.mjs [ids...] [--secs=20]
import { startSession } from './harness.mjs';

const args = process.argv.slice(2);
const secs = +(args.find((a) => a.startsWith('--secs='))?.split('=')[1] || 20);
const s = await startSession({ players: 0 });
const ids = args.filter((a) => !a.startsWith('--'));
const games = ids.length ? ids : await s.tv.eval(`import('./js/games/index.js').then((m) => m.GAMES.map((g) => g.id))`);
const slow = [];
try {
  for (const id of games) {
    await s.tv.eval(`window.couchlinkDemo(${JSON.stringify(id)}, 'loop')`);
    await s.sleep(500);
    await s.tv.eval(`Object.assign(window.couchlinkBotStats, { moves: 0, waited: 0, capped: 0 })`);
    await s.sleep(secs * 1000);
    const st = await s.tv.eval(`({ ...window.couchlinkBotStats })`);
    // What still runs long: the animation names, for the report.
    const busy = await s.tv.eval(`[...new Set(document.getElementById('table')?.getAnimations({ subtree: true })
      .filter((a) => a.playState === 'running' && Number.isFinite(a.effect?.getComputedTiming?.().endTime ?? Infinity) && !a.effect?.target?.closest?.('[data-clock]'))
      .map((a) => (a.animationName || a.transitionProperty || 'js') + ':' + Math.round(a.effect.getComputedTiming().endTime)) || [])].slice(0, 5)`);
    console.log(`${id}: ${st.moves} moves, ${st.waited} waited, ${st.capped} capped${busy.length ? ' — running now: ' + busy.join(', ') : ''}`);
    if (st.moves < 2 || st.capped > st.moves / 3) slow.push(id);
  }
} finally {
  await s.close();
}
console.log(slow.length ? `check: ${slow.join(', ')}` : 'bot pacing: ok');
