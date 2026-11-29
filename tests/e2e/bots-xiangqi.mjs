// One phone plays Xiangqi against a bot: the lead phone adds a bot in the
// lobby, starts the game, plays real moves, and the bot answers each one on
// the main screen. The bot also declines a draw offer.
//   node tests/e2e/bots-xiangqi.mjs
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const s = await startSession({ players: 1 });
const host = () => s.tv.eval(`JSON.parse(sessionStorage.getItem('couchlink-host'))`);
const game = (expr) => `JSON.parse(sessionStorage.getItem('couchlink-host')).game${expr}`;
const BOT_MS = 30000; // the machine may be busy; bots answer after about a second

try {
  const [ann] = s.phones;
  await ann.click('[data-addbot]');
  await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
  await ann.click('[data-start="xiangqi"]:not([disabled])');
  await s.tv.until(`document.getElementById('table')`);

  const S = await host();
  const me = S.players.find((p) => !p.bot).pid;
  const bot = S.players.find((p) => p.bot).pid;
  const seat = S.game.order.indexOf(me);
  if (seat === 1) await s.tv.until(game('.moves.length === 1'), BOT_MS);
  assert.match(await s.tv.text(), /🤖/, 'the main screen marks the bot');

  // On Ann's phone: tap a random own piece that lights up legal points, then
  // tap one of them (SVG elements have no .click(), so dispatch the event).
  const pickAndPlay = (own) => ann.eval(`(() => {
    const tap = (el) => el.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    const taps = [...document.querySelectorAll('.xq-tap')];
    const centre = (t) => [+t.getAttribute('x') + +t.getAttribute('width') / 2, +t.getAttribute('y') + +t.getAttribute('height') / 2];
    const own = ${JSON.stringify(own)}.sort(() => Math.random() - 0.5);
    for (const s of own) {
      const t = document.querySelector('.xq-tap[data-s="' + s + '"]');
      if (!t) continue;
      tap(t);
      const lit = [...document.querySelectorAll('.xq-dot, .xq-hit')];
      if (!lit.length) continue;
      const d = lit[Math.floor(Math.random() * lit.length)];
      const [cx, cy] = [+d.getAttribute('cx'), +d.getAttribute('cy')];
      const target = taps.find((x) => { const [x0, y0] = centre(x); return Math.abs(x0 - cx) < 2 && Math.abs(y0 - cy) < 2; });
      tap(document.querySelector('.xq-tap[data-s="' + target.dataset.s + '"]'));
      return [s, +target.dataset.s];
    }
    return null;
  })()`);

  let played = 0;
  for (let turn = 0; turn < 6; turn++) {
    await ann.until(`document.body.innerText.includes('Your move') || document.body.innerText.includes('Check!')`, BOT_MS);
    const g = (await host()).game;
    const n = g.moves.length;
    const own = [...g.board].map((c, i) => (c !== '.' && (c === c.toUpperCase()) === (seat === 0) ? i : -1)).filter((i) => i >= 0);
    const m = await pickAndPlay(own);
    assert.ok(m, 'the phone has a legal move');
    await s.tv.until(game(`.moves.length === ${n + 1}`));
    played++;
    if ((await host()).game.phase !== 'play') break;
    // The bot answers by itself, and the main screen's move list shows it.
    await s.tv.until(game(`.moves.length === ${n + 2}`), BOT_MS);
    const after = (await host()).game;
    assert.equal(after.last.by, bot);
    await s.tv.until(`document.querySelector('.xq-list')?.innerText.split('–').length - 1 >= ${Math.min(n + 2, 10)}`);
    if (after.phase !== 'play') break;
  }
  assert.ok(played >= 3, `played ${played} moves`);

  // A draw offer to the bot is declined (the game is far from dead).
  if ((await host()).game.phase === 'play') {
    await ann.click('[data-a="draw"]');
    await s.tv.until(game(`.draw_offer === ${JSON.stringify(me)}`));
    await s.tv.until(game('.draw_offer === null'), BOT_MS);
    assert.equal((await host()).game.phase, 'play', 'the bot declined');
  }

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log(`bots-xiangqi e2e: ok (${(await host()).game.moves.length} plies)`);
} finally {
  await s.close();
}
