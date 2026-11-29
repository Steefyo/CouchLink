// Plays Hangman through real TV and phone tabs: the host sets a word on
// their phone, two phones guess letters on the on-screen keyboard and solve
// it, the next setter takes a random word and the balloon floats away. The
// TV never shows the secret. Then one phone plays with two bots, and one
// phone with two bots on a pasted list of its own words.
//   node tests/e2e/hangman.mjs                # check
//   node tests/e2e/hangman.mjs --screenshots  # also refresh docs/games/hangman/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/hangman' : null;
const log = (...a) => console.log('  ', ...a);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

async function shot(tab, file) {
  await tab.send('Page.bringToFront');
  await tab.shot(file);
}

const TILES = `[...document.querySelectorAll('.hm-main .hm-tile')].map((t) => t.textContent).join('')`;
const STROKES = `document.querySelectorAll('.hm-art .hm-st').length`;

/** The main screen shows blanks and found letters only, never the secret. */
async function noLeak(s, secret, guessed) {
  // Wrong solves are public guesses, so they don't count.
  const strip = (root) => `(() => { const c = ${root}.cloneNode(true); c.querySelectorAll('.hm-tries, .hm-banner, .hm-ptries').forEach((x) => x.remove()); return c.textContent; })()`;
  const text = await s.tv.eval(strip(`document.getElementById('table')`));
  for (const w of secret.split(' ').filter((w) => w.length > 3)) assert.ok(!text.includes(w), `TV shows ${w}`);
  const tiles = await s.tv.eval(TILES);
  for (const c of tiles) assert.ok(guessed.includes(c), `TV tile ${c} was never guessed`);
  for (const p of s.phones) {
    if (await p.eval(`!!document.querySelector('.hm-secret')`)) continue; // the setter
    const t = await p.eval(strip('document.body'));
    for (const w of secret.split(' ').filter((w) => w.length > 3)) assert.ok(!t.includes(w), `${p.label} shows ${w}`);
  }
}

async function tapKey(phone, l) {
  await phone.click(`.hm-k[data-k="${l}"]:not([disabled])`, 8000);
}

/** Waits until it's this phone's turn. */
const myTurn = (p) => p.until(`document.querySelector('.hm-h.turn')`, 15000);

// 1. Three phones: a typed word, letters, a wrong and a right solve; then a
// random word that floats away.
{
  const s = await startSession({ players: 3, game: 'hangman' });
  try {
    const [ann, ben, cas] = s.phones;
    await s.tv.until(`document.querySelector('.hm-logo')`);
    assert.equal(await ben.eval(`!!document.querySelector('[data-a="start"]')`), false, 'only the host sets up');
    await ann.click('[data-laps="1"]');
    await ann.click('[data-a="start"]');

    // Round 1: Ann sets a word.
    await ann.until(`document.querySelector('.hm-input')`);
    await s.tv.until(`document.querySelector('.hm-wait')`);
    await ann.eval(`(() => { const i = document.querySelector('.hm-input'); i.value = 'ab1'; i.dispatchEvent(new Event('input')); })()`);
    assert.equal(await ann.eval(`document.querySelector('[data-a="set"]').disabled`), true, 'bad words are refused');
    const secret = 'HOT AIR BALLOON';
    await ann.eval(`(() => { const i = document.querySelector('.hm-input'); i.value = 'hot air balloon'; i.dispatchEvent(new Event('input')); })()`);
    await ann.click('[data-a="set"]:not([disabled])');
    await s.tv.until(`document.querySelectorAll('.hm-main .hm-tile.blank').length === 13`);
    await ann.until(`document.querySelector('.hm-secret')?.textContent.replace(/\\s/g, '') === 'HOTAIRBALLOON'`);
    const guessed = [];
    await noLeak(s, secret, guessed);

    // Ben finds the O in three places.
    await myTurn(ben);
    assert.equal(await cas.eval(`document.querySelectorAll('.hm-k:not([disabled])').length`), 0, 'not Cas\'s turn');
    await tapKey(ben, 'O'); guessed.push('O');
    await s.tv.until(`document.querySelectorAll('.hm-main .hm-tile.fresh').length === 3`);
    await s.tv.until(`document.querySelector('.hm-banner.many')`);
    // Cas misses twice around Ben's letters.
    await myTurn(cas);
    await tapKey(cas, 'Z'); guessed.push('Z');
    await s.tv.until(`${STROKES} === 1`);
    await myTurn(ben);
    await tapKey(ben, 'L'); guessed.push('L');
    await myTurn(cas);
    await tapKey(cas, 'E'); guessed.push('E');
    await s.tv.until(`${STROKES} === 2`);
    await myTurn(ben);
    await tapKey(ben, 'A'); guessed.push('A');
    await myTurn(cas);
    await tapKey(cas, 'U'); guessed.push('U');
    await s.tv.until(`${STROKES} === 3`);
    await noLeak(s, secret, guessed);

    // Ben tries a wrong solve on the keyboard: a life.
    await myTurn(ben);
    await ben.click('[data-a="solving"]');
    if (DOCS) await shot(ann, `${DOCS}/phone-setter.png`);
    for (const l of 'HTIRBN') await ben.click(`.hm-k[data-k="${l === 'T' ? 'P' : l}"]`);
    await ben.until(`document.querySelector('[data-a="solve"]:not([disabled])')`);
    if (DOCS) await shot(ben, 'tests/e2e/out/hangman-phone-solve.png');
    await ben.click('[data-a="solve"]');
    await s.tv.until(`document.querySelector('.hm-tries s')?.textContent === 'HOP AIR BALLOON'`);
    await s.tv.until(`${STROKES} === 4`);
    // Cas guesses a letter, then it's Ben's turn.
    await myTurn(cas);
    await tapKey(cas, 'R'); guessed.push('R');
    await s.tv.until(`document.querySelectorAll('.hm-main .hm-tile.fresh').length === 1`);
    await myTurn(ben);
    if (DOCS) {
      await s.theme('night');
      await shot(s.tv, `${DOCS}/tv-night.png`);
      await shot(cas, `${DOCS}/phone-guess-night.png`);
      await s.theme('day');
      await shot(s.tv, `${DOCS}/tv-day.png`);
      await shot(ben, `${DOCS}/phone-guess.png`);
    }
    await noLeak(s, secret, guessed);
    // A used letter can't be tapped again.
    assert.equal(await ben.eval(`document.querySelector('.hm-k[data-k="O"]').disabled`), true);
    // Ben solves it: 50 + 10 for each of the 5 hidden places (H, T, I, B, N).
    await ben.click('[data-a="solving"]');
    for (const l of 'HTIBN') await ben.click(`.hm-k[data-k="${l}"]`);
    await ben.click('[data-a="solve"]:not([disabled])');
    await s.tv.until(`document.querySelector('.hm-result.good')`);
    assert.equal(await s.tv.eval(TILES), 'HOTAIRBALLOON', 'the main screen shows the word after the round');
    await ben.until(`document.querySelector('.hm-result-ph.good')`);
    const benPts = await s.tv.eval(`[...document.querySelectorAll('.hm-lb li')].find((li) => li.textContent.includes('Ben')).querySelector('.hm-pts').textContent`);
    // O ×3, L ×2, A ×2 = 70, plus the solve 50 + 50.
    assert.equal(+benPts, 170, 'Ben\'s points');

    // Round 2: Ben sets a random word, and the guessers miss until it floats away.
    await cas.click('[data-a="next"]');
    await ben.click('[data-a="random"]');
    await s.tv.until(`document.querySelector('.hm-hint b')`);
    const hint = await s.tv.eval(`document.querySelector('.hm-hint b').textContent`);
    const word = await ben.until(`document.querySelector('.hm-secret')?.innerText.replace(/\\s+/g, '')`);
    log('random word in', hint, '·', word.length, 'letters');
    const misses = [...'QXZJVKWYFGPBMCDHUNTSRLAEIO'].filter((l) => !word.includes(l)).slice(0, 7);
    for (const l of misses) {
      const turn = await s.tv.eval(`document.querySelector('.hm-turn b').textContent`);
      const p = turn === 'Cas' ? cas : ann;
      await myTurn(p);
      await tapKey(p, l);
      await s.sleep(250);
    }
    await s.tv.until(`document.querySelector('.hm-result.away')`);
    await s.tv.until(`document.querySelector('.hm-ship.away')`);
    await ben.until(`document.querySelector('.hm-result-ph.good')`);
    await s.sleep(2500);
    if (DOCS) await shot(s.tv, 'tests/e2e/out/hangman-away.png');
    assert.equal(await s.tv.eval(TILES), word, 'the main screen shows the random word after the round');

    // Round 3 and the end.
    await ann.click('[data-a="next"]');
    await cas.click('[data-a="random"]');
    for (let i = 0; i < 40; i++) {
      if (await s.tv.eval(`!!document.querySelector('.hm-result')`)) break;
      const turn = await s.tv.eval(`document.querySelector('.hm-turn b')?.textContent`);
      const p = turn === 'Ann' ? ann : ben;
      const key = await p.until(`document.querySelector('.hm-k:not([disabled])')?.dataset.k`);
      await tapKey(p, key);
      await s.sleep(250);
    }
    await s.tv.until(`document.querySelector('.hm-result')`);
    await ann.click('[data-a="next"]');
    await s.tv.until(`document.querySelector('.hm-win')`);
    log('winner:', await s.tv.eval(`document.querySelector('.hm-win').textContent`));
    if (DOCS) await shot(s.tv, 'tests/e2e/out/hangman-over.png');
    await ben.click('[data-a="rematch"]');
    await s.tv.until(`document.querySelector('.hm-logo')`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('three phones: ok');
  } finally {
    await s.close();
  }
}

// 2. Single player: one phone plus two bots.
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="hangman"]:not([disabled])');
    await s.tv.until(`document.querySelector('.hm-logo')`);
    await ann.click('[data-a="start"]');
    // Ann sets first: a random word; the bots guess it.
    await ann.click('[data-a="random"]');
    await s.tv.until(`document.querySelector('.hm-turn')`);
    assert.ok(await s.tv.eval(`document.querySelectorAll('.hm-lb .hm-av.bot').length === 2`), 'bot seats are marked');
    await s.tv.until(`document.querySelector('.hm-abc .hit, .hm-abc .miss')`, 20000);
    await s.tv.until(`document.querySelector('.hm-result')`, 90000);
    log('bots:', await s.tv.eval(`document.querySelector('.hm-result b').textContent`));
    await ann.click('[data-a="next"]');
    // Round 2: a bot sets, Ann guesses on her turn.
    await myTurn(ann);
    assert.ok(await s.tv.eval(`!!document.querySelector('.hm-hint b')`), 'a bot setter takes a random word with its category');
    const key = await ann.eval(`document.querySelector('.hm-k:not([disabled])').dataset.k`);
    await tapKey(ann, key);
    await s.tv.until(`document.querySelector('.hm-abc .hit, .hm-abc .miss') && [...document.querySelectorAll('.hm-abc span')].some((x) => x.textContent === ${JSON.stringify(key)} && x.className)`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('single player with bots: ok');
  } finally {
    await s.close();
  }
}
// 3. Your own words: one phone pastes a list (Mine only); the setters' random
// words, the bots' included, come only from it.
const MY_WORDS = ['BISCUIT THE DOG', 'MISTER WHISKERS', 'GRANNY SMITH', 'AUNT MAYS GARDEN', 'THE OLD PIER', 'PIZZA FRIDAY'];
const MY_TEXT = `# our family words
Pets | Biscuit the dog
Pets | Mister Whiskers
granny smith
Places | Aunt Mays garden
Places | the old pier
pizza friday
r2d2
granny smith`;
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="hangman"]:not([disabled])');
    await s.tv.until(`document.querySelector('.hm-list')?.textContent.includes('Built-in')`);
    await ann.click('[data-a="list"]');
    await ann.until(`document.querySelector('.hm-words')`);
    const paste = (text) => ann.eval(`(() => { const t = document.querySelector('.hm-words'); t.value = ${JSON.stringify(text)}; t.dispatchEvent(new Event('input')); })()`);
    await paste('kite\nhot dog');
    assert.ok(await ann.eval(`document.querySelector('input[value="mine"]').disabled`), 'Mine only needs five words');
    await paste(MY_TEXT);
    await ann.until(`!document.querySelector('input[value="mine"]').disabled`);
    assert.match(await ann.eval(`document.querySelector('.hm-count').textContent`), /^6 words · 2 skipped/);
    assert.match(await ann.eval(`document.querySelector('.hm-count').textContent`), /Line 8: Letters A to Z/);
    await ann.eval(`(() => { const r = document.querySelector('input[value="mine"]'); r.checked = true; r.dispatchEvent(new Event('change')); })()`);
    await ann.until(`document.querySelector('input[value="mine"]').checked`);
    if (DOCS) {
      await shot(ann, `${DOCS}/phone-own.png`);
      await s.theme('night'); await shot(ann, `${DOCS}/phone-own-night.png`); await s.theme('day');
    }
    await ann.click('[data-a="use"]');
    await s.tv.until(`document.querySelector('.hm-list')?.textContent.includes("Ann's words · 6")`, 15000);
    const setupText = await s.tv.text();
    for (const w of MY_WORDS) assert.ok(!setupText.toUpperCase().includes(w), `the main screen does not show ${w}`);
    assert.ok((await ann.eval(`localStorage.getItem('couchlink.hangman.custom')`)).includes('Mister Whiskers'), 'the phone remembers the list');
    if (DOCS) await shot(s.tv, 'tests/e2e/out/hangman-own-setup.png');

    await ann.click('[data-a="start"]');
    // Round 1: Ann's random word is one of hers; the bots guess it.
    await ann.until(`document.querySelector('[data-a="random"]')?.textContent.includes("from Ann's words")`);
    await ann.click('[data-a="random"]');
    const mine = await ann.until(`document.querySelector('.hm-secret')?.innerText.replace(/\\s+/g, '')`);
    assert.ok(MY_WORDS.some((w) => w.replace(/ /g, '') === mine), `Ann's random word ${mine} is from her list`);
    await s.tv.until(`document.querySelector('.hm-result')`, 120000);
    assert.ok(MY_WORDS.some((w) => w.replace(/ /g, '') === mine));
    assert.equal(await s.tv.eval(TILES), mine);
    log('round 1:', mine);
    await ann.click('[data-a="next"]');
    // Round 2: a bot sets, so a word from the list again; Ann guesses on her turns.
    for (let i = 0; i < 60; i++) {
      if (await s.tv.eval(`!!document.querySelector('.hm-result')`)) break;
      const key = await ann.eval(`document.querySelector('.hm-h.turn') && document.querySelector('.hm-k:not([disabled])')?.dataset.k`);
      if (key) await tapKey(ann, key).catch(() => {});
      await s.sleep(600);
    }
    await s.tv.until(`document.querySelector('.hm-result')`, 120000);
    const second = await s.tv.eval(TILES);
    assert.ok(MY_WORDS.some((w) => w.replace(/ /g, '') === second), `the bot's word ${second} is from Ann's list`);
    log('round 2:', second);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('own words, Mine only, with bots: ok');
  } finally {
    await s.close();
  }
}
console.log('hangman e2e: ok');
