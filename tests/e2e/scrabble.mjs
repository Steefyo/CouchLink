// Plays Scrabble through real TV and phone tabs: words laid with taps, an
// exchange, an unknown word voted down and one voted in; then one phone
// against a bot.
//   node tests/e2e/scrabble.mjs                # check
//   node tests/e2e/scrabble.mjs --screenshots  # also refresh docs/games/scrabble/*.png
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/scrabble' : null;
const WORDS = new Set(readFileSync(new URL('../../rust/games/scrabble/src/words.txt', import.meta.url), 'utf8').split(/\s+/).filter(Boolean));
const N = 15;

const readPhone = (p) => p.eval(`(() => ({
  rack: [...document.querySelectorAll('.sc-rt')].map((b) => ({ i: +b.dataset.i, l: b.getAttribute('aria-label') })),
  board: [...document.querySelectorAll('.sc-board.phone .sc-c')].map((c) => c.querySelector('.sc-t b')?.textContent || '.'),
}))()`);

const myTurn = (p) => p.until(`document.querySelector('.sc-head h2')?.textContent === 'Your turn'`, 30000);

/** Rack letters (no blanks) that spell `rest`, as rack indices, or null. */
function take(rack, rest) {
  const free = rack.filter((t) => t.l !== 'Blank');
  const out = [];
  for (const ch of rest.toUpperCase()) {
    const j = free.findIndex((t) => t.l === ch);
    if (j < 0) return null;
    out.push(free[j].i);
    free.splice(j, 1);
  }
  return out;
}

const empty = (board, r, c) => r < 0 || c < 0 || r >= N || c >= N || board[r * N + c] === '.';

/** Finds a placement: [{i, k}] for a known word, or for an unknown pair. */
function findPlay(board, rack, { unknown = false } = {}) {
  const none = board.every((b) => b === '.');
  if (none) {
    if (unknown) {
      for (const a of rack) for (const b of rack) {
        if (a === b || a.l === 'Blank' || b.l === 'Blank') continue;
        if (!WORDS.has((a.l + b.l).toLowerCase())) return [{ i: a.i, k: 7 * N + 7 }, { i: b.i, k: 7 * N + 8 }];
      }
      return null;
    }
    const words = [...WORDS].filter((w) => w.length >= 3 && w.length <= 6).sort((x, y) => y.length - x.length);
    for (const w of words) {
      const idx = take(rack, w);
      if (idx) return idx.map((i, j) => ({ i, k: 7 * N + 7 + j }));
    }
    return null;
  }
  // Hang a word off a board letter, down or across, touching nothing else.
  const tries = [];
  for (let r = 0; r < N; r++) for (let c = 0; c < N; c++) {
    const L = board[r * N + c];
    if (L === '.') continue;
    for (const [dr, dc] of [[1, 0], [0, 1]]) {
      if (!empty(board, r - dr, c - dc)) continue;
      tries.push({ r, c, dr, dc, L });
    }
  }
  const cands = unknown
    ? rack.filter((t) => t.l !== 'Blank').map((t) => t.l)
    : [...WORDS].filter((w) => w.length >= 3 && w.length <= 6);
  for (const t of tries) {
    for (const cand of cands) {
      const w = unknown ? (t.L + cand).toLowerCase() : cand;
      if (unknown && WORDS.has(w)) continue;
      if (!unknown && w[0] !== t.L.toLowerCase()) continue;
      const idx = take(rack, w.slice(1));
      if (!idx) continue;
      let ok = true;
      const cells = [];
      for (let j = 1; j < w.length && ok; j++) {
        const r = t.r + t.dr * j, c = t.c + t.dc * j;
        ok = r < N && c < N && empty(board, r, c) && empty(board, r + t.dc, c + t.dr) && empty(board, r - t.dc, c - t.dr);
        cells.push(r * N + c);
      }
      ok = ok && empty(board, t.r + t.dr * w.length, t.c + t.dc * w.length);
      if (ok) return idx.map((i, j) => ({ i, k: cells[j] }));
    }
  }
  return null;
}

/** Lays tiles by tapping a tile, then a square. */
async function lay(p, play) {
  for (const { i, k } of play) {
    await p.click(`.sc-rt[data-i="${i}"]`);
    await p.click(`.sc-c[data-k="${k}"]`);
  }
  await p.until(`document.querySelector('.sc-prev.ok, .sc-prev.bad')`, 10000);
}

async function playWord(p) {
  await myTurn(p);
  const { board, rack } = await readPhone(p);
  const play = findPlay(board, rack);
  if (!play) return false;
  await lay(p, play);
  await p.until(`document.querySelector('.sc-submit:not([disabled])') && !document.querySelector('.sc-unk')`, 10000);
  await p.click('.sc-submit:not([disabled])');
  return true;
}

const noErrors = (s) => {
  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
};
const tvHasNoRack = async (s) => {
  assert.equal(await s.tv.eval(`document.querySelectorAll('.sc-rt, .sc-rack').length`), 0, 'no rack on the main screen');
};

// --------------------------------------------------------- two phones

const s = await startSession({ players: 2, game: 'scrabble' });
try {
  const [ann, ben] = s.phones;
  await s.tv.until(`document.querySelector('.sc-board.tv')`);

  // 1. Ann opens with a made-up word; Ben votes it down.
  await myTurn(ann);
  let st = await readPhone(ann);
  const junk = findPlay(st.board, st.rack, { unknown: true });
  assert.ok(junk, 'an unknown pair');
  await lay(ann, junk);
  await ann.until(`document.querySelector('.sc-unk')`);
  await ann.click('.sc-submit:not([disabled])');
  await ben.until(`document.querySelector('.sc-votecard')`);
  await s.tv.until(`document.querySelector('.sc-now.vote')`);
  await ben.click('[data-v="0"]');
  await s.tv.until(`document.body.innerText.includes('voted down')`);
  assert.equal(await s.tv.eval(`document.querySelectorAll('.sc-board.tv .sc-t').length`), 0, 'tiles went back');

  // 2. Ben opens for real, then Ann swaps two tiles.
  assert.ok(await playWord(ben), 'Ben finds an opening word');
  await s.tv.until(`document.querySelectorAll('.sc-board.tv .sc-t').length >= 3`);
  await myTurn(ann);
  await ann.click('[data-a="exch"]');
  await ann.click('.sc-rt[data-i="0"]');
  await ann.click('.sc-rt[data-i="1"]');
  await ann.click('[data-a="exch-go"]:not([disabled])');
  await s.tv.until(`document.body.innerText.includes('swapped 2 tiles')`);

  // 3. A few real words each.
  for (let round = 0; round < 2; round++) {
    for (const p of [ben, ann]) {
      const before = await s.tv.eval(`document.querySelectorAll('.sc-board.tv .sc-t').length`);
      if (await playWord(p)) {
        await s.tv.until(`document.querySelectorAll('.sc-board.tv .sc-t').length > ${before}`);
      } else {
        await p.click('[data-a="pass"]');
      }
    }
  }

  // 4. Ben tries a made-up word; Ann lets it stand.
  await myTurn(ben);
  st = await readPhone(ben);
  const junk2 = findPlay(st.board, st.rack, { unknown: true });
  assert.ok(junk2, 'an unknown hook');
  await lay(ben, junk2);
  await ben.click('.sc-submit:not([disabled])');
  await ann.until(`document.querySelector('.sc-votecard')`);
  if (DOCS) {
    await s.sleep(500);
    await ann.shot(`${DOCS}/phone-vote.png`);
  }
  await ann.click('[data-v="1"]');
  await s.tv.until(`document.body.innerText.toLowerCase().includes('voted in')`);
  await tvHasNoRack(s);

  if (DOCS) {
    // Ann lays a word but does not submit yet: the live preview.
    await myTurn(ann);
    const { board, rack } = await readPhone(ann);
    const play = findPlay(board, rack);
    if (play) await lay(ann, play);
    await s.sleep(4500); // let the main screen's landing animation settle
    await s.theme('night');
    await s.tv.shot(`${DOCS}/tv-night.png`);
    await ann.shot(`${DOCS}/phone-place-night.png`);
    await s.theme('day');
    await s.tv.shot(`${DOCS}/tv-day.png`);
    await ann.shot(`${DOCS}/phone-place.png`);
  }
  await tvHasNoRack(s);
  noErrors(s);
  console.log('scrabble e2e (two phones): ok');
} finally {
  await s.close();
}

// ------------------------------------------------- one phone and a bot

const b = await startSession({ players: 1 });
try {
  const [ann] = b.phones;
  await ann.click('[data-addbot]');
  await b.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
  await ann.click('[data-start="scrabble"]:not([disabled])');
  await b.tv.until(`document.querySelector('.sc-board.tv')`);
  assert.ok((await b.tv.text()).includes('🤖'), 'the bot is marked on the main screen');
  let turns = 0;
  for (let i = 0; i < 3; i++) {
    const before = await b.tv.eval(`+document.querySelector('.sc-tv').dataset.seq`);
    if (!(await playWord(ann))) await ann.click('[data-a="pass"]');
    // The bot answers on the main screen.
    await b.tv.until(`+document.querySelector('.sc-tv').dataset.seq >= ${before + 2}`, 30000);
    turns++;
  }
  assert.equal(turns, 3);
  assert.ok(await b.tv.eval(`document.querySelectorAll('.sc-board.tv .sc-t').length`) >= 6, 'words on the board');
  await tvHasNoRack(b);
  noErrors(b);
  console.log('scrabble e2e (one phone + bot): ok');
} finally {
  await b.close();
}
