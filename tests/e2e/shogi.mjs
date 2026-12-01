// Plays the opening of a Shogi game through real TV and phone tabs: moves,
// a capture with a promotion prompt, drops, a check, the label setting,
// resignation and a rematch; then a single-player game against a bot.
//   node tests/e2e/shogi.mjs                # check
//   node tests/e2e/shogi.mjs --screenshots  # also refresh docs/games/shogi/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/shogi' : null;
// "7g" -> square index (row = rank letter, col = 9 - file).
const sq = (name) => (name.charCodeAt(1) - 97) * 9 + (9 - (name.charCodeAt(0) - 48));
const noErrors = (s) => {
  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
};

const s = await startSession({ players: 2, game: 'shogi' });
try {
  const [ann, ben] = s.phones; // Ann plays Sente, Ben plays Gote

  // Taps one board square on a phone (SVG elements have no .click()).
  const tap = async (p, name) => {
    const sel = JSON.stringify(`.sg-tap[data-s="${sq(name)}"]`);
    await p.until(`document.querySelector(${sel})`);
    await p.eval(`document.querySelector(${sel}).dispatchEvent(new MouseEvent('click', { bubbles: true }))`);
    await s.sleep(120);
  };
  const lit = (p) => p.eval(`document.querySelectorAll('.sg-dot, .sg-hit').length`);
  const myMove = (p) => p.until(`document.body.innerText.includes('Your move') || document.body.innerText.includes('Check!')`, 15000);
  const tvAt = (n) => s.tv.until(`document.querySelector('.sg-hint')?.innerText.includes('Move ${n + 1} ')`, 15000);
  const play = async (p, from, to, ply) => {
    await myMove(p);
    await tap(p, from);
    assert.ok((await lit(p)) > 0, `${from} shows its legal squares`);
    await tap(p, to);
    await tvAt(ply);
  };
  const dropOn2 = async (p, piece, to, ply) => {
    await p.click(`[data-h="${piece}"]`);
    await p.until(`document.querySelector('.sg-hp.on')`);
    await tap(p, to);
    await tvAt(ply);
  };
  const dropOn = async (p, piece, to, ply) => {
    await myMove(p);
    await p.click(`[data-h="${piece}"]`);
    await p.until(`document.querySelector('.sg-hp.on')`);
    assert.ok((await lit(p)) > 20, `a ${piece} in hand shows its drop squares`);
    await tap(p, to);
    await tvAt(ply);
  };

  // Out of turn: Gote's phone has no tap targets while Sente is to move.
  await ben.until(`document.body.innerText.includes('is thinking')`);
  assert.equal(await ben.eval(`document.querySelectorAll('.sg-tap').length`), 0);
  assert.ok(await s.tv.eval(`document.querySelectorAll('.sg-board .sg-pc').length === 40`), 'forty pieces on the main screen');

  // An illegal tap (a square that isn't lit) just puts the piece down.
  await tap(ann, '7g');
  assert.ok(await ann.eval(`document.querySelector('.sg-pc.sel') !== null`));
  assert.match(await ann.text(), /one step forward/);
  await tap(ann, '7d');
  await ann.until(`!document.querySelector('.sg-pc.sel')`);

  await play(ann, '7g', '7f', 1);
  await play(ben, '3c', '3d', 2);

  // The bishop takes the bishop: promotion is optional, so the phone asks.
  await myMove(ann);
  await tap(ann, '8h');
  await tap(ann, '2b');
  await ann.until(`document.querySelector('.sg-sheet')`);
  if (DOCS) {
    await s.sleep(400);
    await ann.shot(`${DOCS}/phone-promote.png`);
  }
  await ann.click('[data-p="1"]');
  await tvAt(3);
  await s.tv.until(`document.querySelector('.sg-stamp.promo')`);
  await s.tv.until(`document.querySelector('[data-hand="0"][data-k="B"]')`);
  assert.match(await s.tv.text(), /takes the Bishop and promotes/);

  await play(ben, '3a', '2b', 4); // the silver takes the horse back
  await s.tv.until(`document.querySelector('[data-hand="1"][data-k="B"]')`);

  // Ben switches every screen to kanji labels.
  await ben.click('[data-l="kanji"]');
  await s.tv.until(`document.querySelectorAll('.sg-board .sg-kanji').length === 38`);
  await ann.until(`document.querySelector('.sg-seg .on')?.dataset.l === 'kanji'`);

  // A pawn exchange on the 2 file: both hands fill up.
  await play(ann, '2g', '2f', 5);
  await play(ben, '8c', '8d', 6);
  await play(ann, '2f', '2e', 7);
  await play(ben, '8d', '8e', 8);
  await play(ann, '2e', '2d', 9);
  await play(ben, '2c', '2d', 10);
  await play(ann, '2h', '2d', 11);
  await s.tv.until(`document.querySelector('[data-hand="0"][data-k="P"]') && document.querySelector('[data-hand="1"][data-k="P"]')`);

  await dropOn(ben, 'B', '9e', 12); // Gote drops on the open diagonal: check

  // The big moment: check on the main screen, a red-alert phone for Sente.
  await s.tv.until(`document.querySelector('.sg-stamp.check')`);
  assert.ok(await s.tv.eval(`document.querySelector('.sg-pc.check') !== null`), 'the king glows on the main screen');
  await ann.until(`document.body.innerText.includes('Check!')`);

  // The main screen is the public table: no selections, hints or tap targets.
  assert.equal(await s.tv.eval(`document.querySelectorAll('.sg-tap, .sg-dot, .sg-hit, .sg-pc.sel, .sg-sheet').length`), 0);

  if (DOCS) {
    await s.sleep(3600); // let the check stamp fade so the shots show the board
    await ann.click('[data-h="B"]'); // a bishop drop can block
    await s.theme('night');
    await s.tv.shot(`${DOCS}/tv-night.png`);
    await ann.shot(`${DOCS}/phone-check-night.png`);
    await s.theme('day');
    await ben.click('[data-l="western"]');
    await s.tv.until(`document.querySelectorAll('.sg-board .sg-kanji').length === 0`);
    await ann.until(`document.querySelector('.sg-hp.on')`);
    await s.sleep(300);
    await s.tv.shot(`${DOCS}/tv-day.png`);
    await ann.shot(`${DOCS}/phone-check.png`);
    await ann.click('[data-h="B"]'); // put it down again
  }

  // Only the three squares between the bishop and the king are lit.
  await ann.click('[data-h="B"]');
  await ann.until(`document.querySelectorAll('.sg-dot').length === 3`);
  await ann.click('[data-h="B"]');
  await dropOn2(ann, 'B', '7g', 13);
  await s.tv.until(`!document.querySelector('.sg-checkbar')`);

  // Resign takes two taps and ends the game on the main screen.
  await ben.click('[data-a="resign"]');
  await ben.until(`document.body.innerText.includes('Tap again to resign')`);
  await ben.click('[data-a="resign"]');
  await s.tv.until(`document.querySelector('.sg-stamp.end')`);
  await ann.until(`document.body.innerText.includes('You win!')`);
  await ben.click('[data-a="rematch"]');
  await ben.until(`document.body.innerText.includes('Your move')`); // sides swap: Ben is Sente now
  await s.tv.until(`document.querySelectorAll('.sg-board .sg-pc').length === 40`);
  noErrors(s);
} finally {
  await s.close();
}

// Single player: one phone adds a bot and plays a few moves against it.
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
    await ann.click('[data-start="shogi"]:not([disabled])');
    await s.tv.until(`document.querySelector('.sg-tv')`, 15000);
    assert.ok(await s.tv.eval(`document.body.innerText.includes('🤖')`), 'the bot seat is marked');
    const tap = async (name) => {
      const sel = JSON.stringify(`.sg-tap[data-s="${sq(name)}"]`);
      await ann.until(`document.querySelector(${sel})`, 20000);
      await ann.eval(`document.querySelector(${sel}).dispatchEvent(new MouseEvent('click', { bubbles: true }))`);
      await s.sleep(150);
    };
    // Ann is Sente (the first seat): a few pawn pushes; the bot answers each.
    for (const [i, [from, to]] of [['7g', '7f'], ['2g', '2f'], ['6g', '6f']].entries()) {
      await ann.until(`document.body.innerText.includes('Your move') || document.body.innerText.includes('Check!')`, 20000);
      await tap(from);
      await tap(to);
      await s.tv.until(`document.querySelector('.sg-hint')?.innerText.includes('Move ${2 * i + 3} ') || document.querySelector('.sg-stamp.end')`, 20000);
    }
    noErrors(s);
  } finally {
    await s.close();
  }
}
console.log('shogi e2e: ok');
