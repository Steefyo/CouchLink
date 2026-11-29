// Plays Checkers through real TV and phone tabs: the first seat picks the
// rules, then an international opening with captures, a draw offer, a
// resignation and a rematch. Then a single-player game against a bot (English rules).
//   node tests/e2e/checkers.mjs                # check
//   node tests/e2e/checkers.mjs --screenshots  # also refresh docs/games/checkers/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/checkers' : null;
/** The board cell of a standard square number. */
const cellOf = (num, n) => {
  const half = n / 2, r = Math.floor((num - 1) / half), i = (num - 1) % half;
  return r * n + 2 * i + (r % 2 === 0 ? 1 : 0);
};
const has = (tab, sel) => tab.eval(`!!document.querySelector(${JSON.stringify(sel)})`);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

async function tvClean(s) {
  // Nothing phone-only ever shows on the main screen: no selection, targets or planned routes.
  assert.equal(await s.tv.eval(`document.querySelectorAll('.ck-board.tv .tgt, .ck-board.tv .sel, .ck-board.tv .can, .ck-board.tv .ck-route.pick').length`), 0);
  const t = await s.tv.text();
  assert.ok(!t.includes('Your move') && !t.includes('You must capture'));
}

const tvMoves = (s) => s.tv.eval(`[...document.querySelectorAll('.ck-row:not(.head) span')].filter((e) => e.textContent).length`);

/** Taps from -> to (square numbers) on a phone and confirms. */
async function play(s, phone, from, to, n, { before } = {}) {
  const k = await tvMoves(s);
  await phone.until(`document.querySelector('.ck-board.live')`);
  const f = cellOf(from, n), t = cellOf(to, n);
  if (!(await has(phone, `.ck-sq.sel[data-c="${f}"]`))) await phone.click(`.ck-board.live .ck-sq[data-c="${f}"]`);
  await phone.until(`document.querySelector('.ck-sq.tgt[data-c="${t}"]')`);
  await phone.click(`.ck-board.live .ck-sq[data-c="${t}"]`);
  await phone.until(`document.querySelector('.ck-route.pick')`);
  if (before) await before();
  await phone.click('[data-a="go"]:not([disabled])');
  await s.tv.until(`[...document.querySelectorAll('.ck-row:not(.head) span')].filter((e) => e.textContent).length === ${k + 1}`, 15000);
  await tvClean(s);
}

/** Plays whatever is lit first: a movable piece, then its first destination. */
async function anyMove(phone) {
  await phone.until(`document.querySelector('.ck-board.live')`, 20000);
  if (!(await has(phone, '.ck-sq.sel'))) await phone.click('.ck-board.live .ck-sq.can');
  await phone.click('.ck-board.live .ck-sq.tgt');
  await phone.click('[data-a="go"]:not([disabled])');
}

// ------------------------------------------------------------ two phones
{
  const s = await startSession({ players: 2, game: 'checkers' });
  try {
    const [ann, ben] = s.phones;
    // Ann sat first and picks the rules; Ben only watches the choice.
    await ann.until(`document.querySelector('.ck-rule.on[data-v="international"]')`);
    assert.ok(await ben.eval(`document.querySelector('.ck-rule[data-v="english"]').disabled`));
    assert.ok(!(await has(ben, '[data-a="start"]')));
    await ann.click('[data-v="english"]');
    await s.tv.until(`document.body.innerText.includes('English')`);
    await s.tv.until(`document.querySelectorAll('.ck-board.tv .ck-sq').length === 64`);
    await ben.until(`document.querySelector('.ck-rule.on[data-v="english"]')`);
    await ann.click('[data-v="international"]');
    await s.tv.until(`document.querySelectorAll('.ck-board.tv .ck-sq').length === 100`);
    if (DOCS) await ann.shot(`${DOCS}/phone-rules.png`);
    await ann.click('[data-a="start"]');

    await ann.until(`document.querySelector('.ck-board.phone')`);
    await ben.until(`document.querySelector('.ck-board.phone')`);
    await s.sleep(300);
    const annWhite = await ann.eval(`document.querySelector('.ck-head h2').textContent.includes('Your move')`);
    const [white, black] = annWhite ? [ann, ben] : [ben, ann];
    assert.ok(!(await has(black, '.ck-board.live')), 'Black cannot open');

    const n = 10;
    await play(s, white, 32, 28, n);
    await play(s, black, 19, 23, n);
    // White must take: the only piece that can is picked up already.
    await white.until(`document.querySelector('.ck-head h2').textContent.includes('must capture')`);
    assert.ok(await has(white, `.ck-sq.sel[data-c="${cellOf(28, n)}"]`), 'the capturing piece is preselected');
    await s.tv.until(`document.querySelector('.ck-tag.take')`);
    await play(s, white, 28, 19, n);
    await s.tv.until(`document.body.innerText.includes('28x19')`);
    await s.tv.until(`document.querySelectorAll('.ck-card .ck-tray .ck-disc').length === 1`);
    await play(s, black, 14, 23, n);
    await play(s, white, 33, 29, n);
    await play(s, black, 20, 24, n);
    await play(s, white, 29, 20, n);
    await play(s, black, 15, 24, n);
    await play(s, white, 34, 29, n);
    // Black must take now: the planned capture path shows on its phone.
    await black.until(`document.querySelector('.ck-board.live')`);
    const blackMust = await black.eval(`document.querySelector('.ck-head h2').textContent.includes('must capture')`);
    assert.ok(blackMust, 'Black has to take after 34-29');
    if (blackMust) {
      if (!(await has(black, '.ck-sq.sel'))) await black.click('.ck-board.live .ck-sq.can');
      await black.click('.ck-board.live .ck-sq.tgt');
      await black.until(`document.querySelector('.ck-route.pick .x')`);
      if (DOCS) await black.shot(`${DOCS}/phone-capture.png`);
      await black.click('[data-a="go"]:not([disabled])');
    } else {
      await anyMove(black);
    }
    await s.tv.until(`[...document.querySelectorAll('.ck-row:not(.head) span')].filter((e) => e.textContent).length === 10`);
    for (let i = 0; i < 4; i++) {
      await anyMove(i % 2 ? black : white);
      await s.tv.until(`[...document.querySelectorAll('.ck-row:not(.head) span')].filter((e) => e.textContent).length === ${11 + i}`);
      await tvClean(s);
    }
    assert.ok(await has(s.tv, '.ck-route'), 'the last move path shows on the main screen');

    if (DOCS) {
      // White picks a piece so its phone shows the lit squares.
      await white.until(`document.querySelector('.ck-board.live')`);
      if (!(await has(white, '.ck-sq.sel'))) await white.click('.ck-board.live .ck-sq.can');
      await white.click('.ck-board.live .ck-sq.tgt');
      await s.sleep(2200);
      await s.theme('night');
      await s.tv.shot(`${DOCS}/tv-night.png`);
      await white.shot(`${DOCS}/phone-move-night.png`);
      await s.theme('day');
      await s.tv.shot(`${DOCS}/tv-day.png`);
    }

    // A draw offer is declined, then Black resigns (two taps) and asks for a rematch.
    await white.click('[data-a="offer_draw"]');
    await black.until(`document.body.innerText.includes('offers a draw')`);
    await s.tv.until(`document.body.innerText.includes('Offers a draw')`);
    await black.click('[data-a="decline_draw"]');
    await s.tv.until(`!document.body.innerText.includes('Offers a draw')`);
    await black.click('[data-a="resign"]');
    assert.ok(!(await has(s.tv, '.ck-moment.over')), 'one tap does not resign');
    await black.click('[data-a="resign"]');
    await s.tv.until(`document.querySelector('.ck-moment.over')`);
    await white.until(`document.body.innerText.includes('You win')`);
    await black.click('[data-a="rematch"]');
    await ann.until(`document.querySelector('[data-a="start"]')`);
    await s.tv.until(`document.body.innerText.includes('Game 2')`);
    assert.ok(errorsIn(s).length === 0, errorsIn(s).join('\n'));
  } finally {
    await s.close();
  }
}

// ------------------------------------------------------- one phone + a bot
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
    await ann.click('[data-start="checkers"]:not([disabled])');
    await ann.click('[data-v="english"]');
    await ann.until(`document.querySelector('.ck-rule.on[data-v="english"]')`);
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.body.innerText.includes('🤖')`);
    // Ann plays three moves; the bot answers by itself.
    for (let i = 0; i < 3; i++) {
      const k = await tvMoves(s);
      await anyMove(ann);
      await s.tv.until(`[...document.querySelectorAll('.ck-row:not(.head) span')].filter((e) => e.textContent).length >= ${k + 2} || document.querySelector('.ck-moment.over')`, 30000);
      if (await has(s.tv, '.ck-moment.over')) break;
    }
    assert.ok((await tvMoves(s)) >= 5);
    await tvClean(s);
    assert.ok(errorsIn(s).length === 0, errorsIn(s).join('\n'));
  } finally {
    await s.close();
  }
}
console.log('checkers e2e: ok');
