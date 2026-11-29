// One phone plays Chess against a bot: the lead phone adds a bot in the
// lobby, starts the game, plays real moves, and the bot answers each one on
// the main screen. The bot also declines a draw offer.
//   node tests/e2e/bots-chess.mjs
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const s = await startSession({ players: 1 });
const host = () => s.tv.eval(`JSON.parse(sessionStorage.getItem('couchlink-host'))`);
const BOT_MS = 30000; // the machine may be busy; bots answer after about a second

try {
  const [ann] = s.phones;
  await ann.click('[data-addbot]');
  await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
  await ann.click('[data-start="chess"]:not([disabled])');
  await s.tv.until(`document.getElementById('table')`);
  await ann.until(`document.querySelector('.ch-board.phone')`);

  const S = await host();
  const me = S.players.find((p) => !p.bot).pid;
  const bot = S.players.find((p) => p.bot).pid;
  const white = S.game.order[0] === me;
  const plies = async () => (await host()).game.log.length;

  // The bot opens if it has White.
  if (!white) await s.tv.until(`JSON.parse(sessionStorage.getItem('couchlink-host')).game.log.length === 1`, BOT_MS);
  assert.match(await s.tv.text(), /🤖/, 'the main screen marks the bot');

  for (let turn = 0; turn < 6; turn++) {
    const n = await plies();
    await ann.until(`document.querySelector('.ch-board.live')`, BOT_MS);
    // Pick a random own piece with legal moves, then a random target.
    const to = await ann.eval(`(() => {
      const own = [...document.querySelectorAll('.ch-board.live .ch-sq')].filter((q) => q.querySelector('.ch-pc.${white ? 'w' : 'b'}'));
      own.sort(() => Math.random() - 0.5);
      for (const q of own) {
        q.click();
        const t = [...document.querySelectorAll('.ch-board.live .ch-sq.tgt')];
        if (t.length) return +t[Math.floor(Math.random() * t.length)].dataset.s;
      }
      return null;
    })()`);
    assert.ok(to !== null, 'the phone has a legal move');
    await ann.click(`.ch-board.live .ch-sq[data-s="${to}"]`);
    if (await ann.eval(`!!document.querySelector('[data-promo="q"]')`)) await ann.click('[data-promo="q"]');
    await s.tv.until(`JSON.parse(sessionStorage.getItem('couchlink-host')).game.log.length === ${n + 1}`);
    const g = (await host()).game;
    if (g.phase !== 'play') break;
    // The bot answers by itself, and the main screen shows its move.
    await s.tv.until(`JSON.parse(sessionStorage.getItem('couchlink-host')).game.log.length === ${n + 2}`, BOT_MS);
    const after = (await host()).game;
    assert.equal(after.log.at(-1).by, bot);
    await s.tv.until(`[...document.querySelectorAll('.ch-row span')].filter((e) => e.textContent).length === ${n + 2}`);
    await s.tv.until(`document.body.innerText.includes(${JSON.stringify(after.log.at(-1).san)})`);
    if (after.phase !== 'play') break;
  }
  assert.ok((await plies()) >= 6, 'several moves were played');

  // A draw offer to the bot is declined.
  const g = (await host()).game;
  if (g.phase === 'play') {
    await ann.click('[data-a="offer_draw"]');
    await s.tv.until(`JSON.parse(sessionStorage.getItem('couchlink-host')).game.draw_offer === ${JSON.stringify(me)}`);
    await s.tv.until(`JSON.parse(sessionStorage.getItem('couchlink-host')).game.draw_offer === null`, BOT_MS);
    assert.equal((await host()).game.phase, 'play', 'the bot declined');
  }

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log(`bots-chess e2e: ok (${await plies()} plies, phone played ${white ? 'White' : 'Black'})`);
} finally {
  await s.close();
}
