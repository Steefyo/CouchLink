// Demo mode: the main screen runs bots-only games by itself, either a shuffle
// of all games or one game on a loop; a phone joining stops it.
//   node tests/e2e/demo.mjs [--screenshots]   (also writes docs/lobby/tv-demo-*.png)
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const SHOTS = process.argv.includes('--screenshots');
const s = await startSession({ players: 0 });
const state = () => s.tv.eval('window.couchlinkDemoState()');
const key = async (k, code = k, vk) => {
  await s.tv.send('Input.dispatchKeyEvent', { type: 'keyDown', key: k, code, text: k.length === 1 ? k : undefined, windowsVirtualKeyCode: vk });
  await s.tv.send('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code, windowsVirtualKeyCode: vk });
  await s.sleep(150);
};
const stop = async () => {
  await s.tv.click('[data-lobby]');
  await s.tv.until(`document.querySelector('.lb') && !document.querySelector('.demo-tag')`);
};
try {
  // 1. The shuffle from the header button, as before.
  await s.tv.click('[data-demo]');
  await s.tv.until(`document.querySelector('.demo-tag')`);
  assert.equal((await state()).mode, 'shuffle');
  const first = await s.tv.eval(`document.getElementById('table').innerText`);
  await s.tv.until(`document.getElementById('table').innerText !== ${JSON.stringify(first)}`, 15000);
  const game1 = (await state()).id;
  await s.tv.click('[data-demo-next]');
  await s.tv.until(`window.couchlinkDemoState().id !== ${JSON.stringify(game1)}`, 5000);
  console.log('shuffle demo:', game1, '→', (await state()).id);
  await stop();

  // 2. A demo of one game from its card on the main screen.
  await s.tv.click('[data-game="chess"] [data-demo-id]');
  await s.tv.until(`window.couchlinkDemoState()?.id === 'chess'`);
  assert.equal((await state()).mode, 'loop');
  assert.match(await s.tv.eval(`document.querySelector('.demo-tag').textContent`), /Loop this game/);
  assert.match(await s.tv.eval(`document.querySelector('.brand .muted').textContent`), /Chess/);
  console.log('card demo button: ok');
  await stop();

  // 3. The keyboard: arrows move through the cards, the preview follows, D demos.
  await s.tv.send('Page.bringToFront');
  await s.tv.eval(`document.querySelector('[data-pick="chess"]').focus()`);
  await s.tv.until(`document.querySelector('[data-hero="chess"]')`);
  await key('ArrowRight', 'ArrowRight', 39);
  const right = await s.tv.eval('document.activeElement.dataset.pick');
  assert.ok(right && right !== 'chess', 'ArrowRight moves on');
  await s.tv.until(`document.querySelector('[data-hero="${right}"]')`);
  await key('ArrowDown', 'ArrowDown', 40);
  const below = await s.tv.eval('document.activeElement.dataset.pick');
  assert.ok(below && below !== right, 'ArrowDown moves on');
  await s.tv.eval(`document.querySelector('[data-pick="uno"]').focus()`);
  await key('Enter', 'Enter', 13);
  await s.tv.until(`document.querySelector('[data-hero="uno"]') && document.querySelector('[data-game="uno"].sel')`);
  await key('d', 'KeyD', 68);
  await s.tv.until(`window.couchlinkDemoState()?.id === 'uno'`);
  console.log(`keyboard: chess → ${right} → ${below}, D on uno: ok`);
  if (SHOTS) {
    for (const mode of ['night', 'day']) {
      await s.theme(mode);
      await s.sleep(1200);
      await s.tv.shot(`docs/lobby/tv-demo-${mode}.png`);
    }
  }

  // 4. Loop mode replays the same game (with new bots) once a game is over;
  //    shuffle moves on. Shortened limits stand in for a finished game.
  await s.tv.eval('window.couchlinkDemoLimits(60000, 2500)');
  await s.tv.until(`window.couchlinkDemoState().round >= 2`, 10000);
  assert.equal((await state()).id, 'uno', 'loop replays the same game');
  await s.tv.click('[data-demo-replay]');
  await s.tv.until(`window.couchlinkDemoState().round >= 3 && window.couchlinkDemoState().id === 'uno'`);
  console.log('loop replays uno: ok');
  await s.tv.click('[data-demo-mode="shuffle"]');
  await s.tv.until(`window.couchlinkDemoState().id !== 'uno'`, 10000);
  assert.equal((await state()).mode, 'shuffle');
  console.log('shuffle moves on to', (await state()).id);
  // The "Pick a game" menu jumps straight to another game.
  const pick = (await state()).id === 'yahtzee' ? 'ludo' : 'yahtzee';
  await s.tv.eval(`(() => { const sel = document.querySelector('[data-demo-pick]'); sel.value = '${pick}'; sel.dispatchEvent(new Event('change', { bubbles: true })); })()`);
  await s.tv.until(`window.couchlinkDemoState().id === '${pick}'`);
  const offered = await s.tv.eval(`[...document.querySelectorAll('[data-demo-pick] option')].map((o) => o.value)`);
  const all = await s.tv.eval(`import('./js/games/index.js').then((m) => m.GAMES.map((g) => g.id))`);
  assert.ok(offered.length > 1 && offered.length <= all.length && offered.every((id) => all.includes(id)), 'only games with bots in the menu');
  await s.tv.eval('window.couchlinkDemoLimits()');
  await stop();
  console.log('pick a game menu: ok');

  // 5. host.html?demo=<id> loops that game straight away; ?demo=1 shuffles.
  await s.tv.send('Page.navigate', { url: `${s.base}/host.html?local=1&demo=codenames` });
  await s.tv.until(`window.couchlinkDemoState?.()?.id === 'codenames'`, 15000);
  assert.equal((await state()).mode, 'loop');
  await s.tv.send('Page.navigate', { url: `${s.base}/host.html?local=1&demo=1` });
  await s.tv.until(`window.couchlinkDemoState?.()?.mode === 'shuffle'`, 15000);
  console.log('?demo= links: ok');

  // 6. A person joining ends the demo.
  const room = await s.tv.eval(`JSON.parse(sessionStorage.getItem('couchlink-host')).room`);
  assert.equal(room, s.room, 'same room after the reload');
  const ann = await s.openPhone();
  await s.tv.until(`document.querySelector('.lb') && !document.querySelector('.demo-tag')`, 8000);
  assert.equal(await s.tv.eval(`document.querySelectorAll('.lb-seat:not(.empty)').length`), 1, 'only the phone is seated');
  console.log('joining ends the demo: ok');

  // 7. The lead phone: "Watch a demo" on a game's details loops that game,
  //    and the shuffle button runs all games. The phone can stop it again.
  await ann.click('[data-open="chess"]');
  await s.tv.until(`document.querySelector('[data-hero="chess"]')?.textContent.includes('Ann is looking at')`);
  await ann.click('.pl-sheet [data-demo-id="chess"]');
  await s.tv.until(`window.couchlinkDemoState()?.id === 'chess'`);
  assert.equal((await state()).mode, 'loop');
  await ann.until(`document.querySelector('.pl-demo')?.innerText.includes('Chess')`);
  if (SHOTS) await ann.shot('docs/lobby/phone-demo-day.png');
  await ann.click('[data-lobby]');
  await s.tv.until(`document.querySelector('.lb') && !document.querySelector('.demo-tag')`);
  await ann.until(`document.querySelector('.ph-lobby')`);
  await ann.click('[data-demo-all]');
  await s.tv.until(`window.couchlinkDemoState()?.mode === 'shuffle'`);
  await ann.click('[data-lobby]');
  await s.tv.until(`document.querySelector('.lb')`);
  console.log('lead phone demos: ok');

  const errors = s.logs().split('\n').filter((l) => /\[exception\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('demo e2e: ok');
} finally {
  await s.close();
}
