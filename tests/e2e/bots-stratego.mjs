// One phone plays Stratego against a bot: the lead phone adds a bot in the
// lobby, starts the game, readies its army (the bot readies by itself),
// plays real moves, and the bot answers each one on the main screen.
//   node tests/e2e/bots-stratego.mjs
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const s = await startSession({ players: 1 });
const host = () => s.tv.eval(`JSON.parse(sessionStorage.getItem('couchlink-host'))`);
const game = (expr) => `JSON.parse(sessionStorage.getItem('couchlink-host')).game${expr}`;
const BOT_MS = 30000; // the machine may be busy; bots answer after about a second

// On the phone: try every movable piece and pick an attack, else the move
// that heads furthest towards the enemy.
const pickMove = (p) => p.eval(`(() => {
  const at = (i) => document.querySelector('.st-sq[data-i="' + i + '"]');
  const cans = [...document.querySelectorAll('.st-sq.can')].map((e) => +e.dataset.i);
  let best = null;
  for (const i of cans) {
    at(i).click();
    const r = +at(i).dataset.r;
    for (const d of document.querySelectorAll('.st-sq.dest')) {
      const hit = d.classList.contains('hit');
      const score = (hit ? 100 : 0) + (r - +d.dataset.r) + Math.random() * 2;
      if (!best || score > best.score) best = { from: i, to: +d.dataset.i, hit, score };
    }
    at(i).click();
  }
  return best;
})()`);

try {
  const [ann] = s.phones;
  await s.tv.send('Page.bringToFront');
  await ann.click('[data-addbot]');
  await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
  await ann.click('[data-start="stratego"]:not([disabled])');
  await s.tv.until(`document.getElementById('table')`);

  const S = await host();
  const me = S.players.find((p) => !p.bot).pid;
  const bot = S.players.find((p) => p.bot).pid;
  const seat = S.game.order.indexOf(me);
  assert.match(await s.tv.text(), /🤖/, 'the main screen marks the bot');

  // The bot locks in its army by itself; Ann readies and play begins.
  await s.tv.until(game(`.ready[${1 - seat}] === true`), BOT_MS);
  await ann.until(`document.body.innerText.includes('Deploy your army')`);
  await ann.click('[data-a="ready"]');
  await s.tv.until(game(`.phase === 'play'`));
  if (seat === 1) await s.tv.until(game('.plies === 1'), BOT_MS);

  let turns = 0;
  let battles = 0;
  while (turns < 8) {
    await ann.until(`document.body.innerText.includes('Your move')`, BOT_MS);
    const g = (await host()).game;
    const m = await pickMove(ann);
    assert.ok(m, 'a legal move exists');
    await ann.click(`.st-sq[data-i="${m.from}"]`);
    await ann.click(`.st-sq.dest[data-i="${m.to}"]`);
    await s.tv.until(game(`.plies === ${g.plies + 1}`));
    turns++;
    if ((await host()).game.phase !== 'play') break;
    // The bot answers by itself.
    await s.tv.until(game(`.plies === ${g.plies + 2}`), BOT_MS);
    const after = (await host()).game;
    assert.equal(after.last.by, bot);
    if (after.last.battle) battles++;
    if (after.phase !== 'play') break;
  }
  assert.ok(turns >= 4, `played ${turns} turns`);

  // The main screen stays blind: hidden pieces show no rank.
  const g = (await host()).game;
  if (g.phase === 'play') {
    const leaks = await s.tv.eval(`[...document.querySelectorAll('.st-board.tv .st-sq')].filter((q) => {
      const pc = q.querySelector('.st-pc:not(.ghost)');
      const p = ${JSON.stringify(g.board)}[+q.dataset.i];
      return pc && p && !p.revealed && pc.textContent.trim() !== '';
    }).length`);
    assert.equal(leaks, 0, 'no hidden rank on the main screen');
  }

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log(`bots-stratego e2e: ok (${turns} turns, ${battles} battles by the bot)`);
} finally {
  await s.close();
}
