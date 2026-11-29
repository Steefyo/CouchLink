// Plays Guess Who through real TV and phone tabs: questions, flips, a
// final guess and a rematch; then one phone against a bot.
//   node tests/e2e/guess-who.mjs                # check
//   node tests/e2e/guess-who.mjs --screenshots  # also refresh docs/games/guess-who/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/guess-who' : null;
const T = 15000;
const log = (...a) => console.log('[guess-who]', ...a);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
const has = (p, sel) => p.eval(`!!document.querySelector(${JSON.stringify(sel)})`);
const text = (p) => p.eval('document.body.innerText');
const secretOf = (p) => p.eval(`document.querySelector('.gw-mine-text b').textContent`);

/** The main screen never shows a secret person or a phone's board before the end. */
async function tvKeepsSecrets(tv, secrets) {
  assert.equal(await has(tv, '.gw-mine, .gw-board, .gw-pc, [data-a]'), false, 'TV shows phone-only parts');
  assert.equal(await has(tv, '.gw-was'), false, 'TV reveals a person mid-game');
  const t = await text(tv);
  for (const s of secrets) assert.ok(!t.includes(`was ${s}`), 'TV names a secret');
}

/** The phone whose turn it is, or null. */
async function mover(phones) {
  for (const p of phones) if (await has(p, '[data-a="ask"], [data-a="askmode"], [data-a="done"]')) return p;
  return null;
}

const QS = ['glasses', 'hat', 'beard', 'curly', 'top-red', 'earrings', 'long', 'black'];

{
  const s = await startSession({ players: 2, game: 'guess-who' });
  try {
    const phones = s.phones;
    await s.tv.until(`document.querySelectorAll('.gw-gallery .gw-card').length === 24`, T);
    const secrets = [await secretOf(phones[0]), await secretOf(phones[1])];
    log('secrets', secrets.join(' / '));
    await tvKeepsSecrets(s.tv, secrets);

    // Six real turns: pick a question, ask, flip what doesn't fit, end the turn.
    for (let turn = 0; turn < 6; turn++) {
      let p = null;
      for (let n = 0; n < 40 && !p; n++) { p = await mover(phones); if (!p) await s.sleep(200); }
      assert.ok(p, 'someone is on turn');
      const q = QS[turn];
      await p.click(`[data-q="${q}"]:not([disabled])`, T);
      await p.click('[data-a="ask"]:not([disabled])', T);
      await p.until(`document.querySelector('.gw-answer')`, T);
      await s.tv.until(`document.querySelector('.gw-stamp')`, T);
      if (turn === 1) {
        // The other phone sees the answer too; a manual flip on it stays private.
        const other = phones.find((x) => x !== p);
        await other.click('.gw-pc[data-i="0"]', T);
        await other.until(`document.querySelector('.gw-pc[data-i="0"].down')`, T);
        await other.click('.gw-pc[data-i="0"]', T);
        await other.until(`document.querySelector('.gw-pc[data-i="0"].up')`, T);
      }
      if (await has(p, '[data-a="match"]')) {
        await p.click('[data-a="match"]', T);
        await p.until(`!document.querySelector('[data-a="match"]') && document.querySelector('.gw-pc.down')`, T);
      }
      if (DOCS && turn === 4) {
        await s.sleep(400);
        await s.theme('night');
        await s.tv.shot(`${DOCS}/tv-night.png`);
        await p.shot(`${DOCS}/phone-board-night.png`);
        await s.theme('day');
        await s.tv.shot(`${DOCS}/tv-day.png`);
        await p.shot(`${DOCS}/phone-board.png`);
      }
      await tvKeepsSecrets(s.tv, secrets);
      await p.click('[data-a="done"]', T);
    }
    const rows = await s.tv.eval(`document.querySelectorAll('.gw-log li:not(.gw-empty)').length`);
    assert.equal(rows, 6, 'six questions in the main screen log');
    const left = await s.tv.eval(`[...document.querySelectorAll('.gw-left b')].map((b) => +b.textContent)`);
    log('faces left on the main screen:', left.join(', '));
    assert.ok(left.some((n) => n < 24), 'board counts went down');

    // The player on turn names the other's person: the reveal.
    const p = await mover(phones);
    const other = phones.find((x) => x !== p);
    const target = await secretOf(other);
    if (DOCS) await p.shot(`${DOCS}/phone-ask.png`);
    await p.click('[data-a="guessmode"]', T);
    const idx = await p.eval(`[...document.querySelectorAll('.gw-pc')].findIndex((b) => b.getAttribute('aria-label') === ${JSON.stringify(target)})`);
    await p.click(`.gw-pc[data-i="${idx}"]`, T);
    await p.click('[data-a="guess"]:not([disabled])', T);
    await s.tv.until(`document.querySelector('.gw-reveal')`, T);
    await p.until(`document.body.innerText.includes('You win!')`, T);
    await other.until(`document.querySelector('.gw-result.lost')`, T);
    await s.tv.until(`document.querySelector('.gw-banner.win')`, T);
    assert.ok((await text(s.tv)).includes(`was ${target}`) || (await has(s.tv, '.gw-was')), 'TV reveals at the end');
    await s.tv.until(`!document.querySelector('.gw-reveal')`, 10000);

    await other.click('[data-a="rematch"]', T);
    await s.tv.until(`document.querySelectorAll('.gw-log li:not(.gw-empty)').length === 0`, T);
    assert.equal(await has(s.tv, '.gw-banner.win'), false, 'rematch starts a new round');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    log('two players: ok');
  } finally {
    await s.close();
  }
}

// ------------------------------------------------- one phone against a bot

{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`, T);
    await ann.click('[data-start="guess-who"]:not([disabled])');
    await s.tv.until(`document.querySelector('.gw-gallery')`, T);
    assert.ok(await has(s.tv, '.gw-bot'), 'the bot seat is marked');
    let mine = 0;
    const until = Date.now() + 90000;
    while (Date.now() < until && mine < 3 && !(await has(ann, '.gw-result'))) {
      if (await has(ann, '[data-q]')) {
        const q = await ann.eval(`document.querySelector('[data-q]:not([disabled])').dataset.q`);
        await ann.click(`[data-q="${q}"]`);
        await ann.click('[data-a="ask"]:not([disabled])', T);
        await ann.until(`document.querySelector('[data-a="done"]')`, T);
        await ann.click('[data-a="done"]');
        mine++;
        continue;
      }
      await s.sleep(400);
    }
    const botAsked = await s.tv.eval(`document.querySelectorAll('.gw-log li:not(.gw-empty)').length`);
    log(`single player: Ann asked ${mine}, ${botAsked} log rows`);
    assert.ok(mine >= 2 || (await has(ann, '.gw-result')));
    assert.ok(botAsked > mine, 'the bot asked questions too');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
console.log('guess-who e2e: ok');
