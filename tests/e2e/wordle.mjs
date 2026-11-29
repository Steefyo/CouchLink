// Plays Wordle through real TV and phone tabs: the host picks three rounds,
// three phones type real guesses on their on-screen keyboards (one that
// isn't a word gets refused), the main screen only ever shows colours until the
// reveal, then the word and everyone's letters. Then one phone plays with
// two bots.
//   node tests/e2e/wordle.mjs                # check
//   node tests/e2e/wordle.mjs --screenshots  # also refresh docs/games/wordle/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/wordle' : null;
const log = (...a) => console.log('  ', ...a);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
const state = (s) => s.tv.eval(`JSON.parse(sessionStorage.getItem('couchlink-host'))`);
const WRONG = ['slate', 'crony', 'plumb', 'fight', 'dwarf', 'gecko', 'humid'];

async function shot(tab, file) {
  await tab.send('Page.bringToFront');
  await tab.shot(file);
}

/** Types a word on a phone's keyboard and presses Enter. */
async function type(p, word) {
  await p.until(`document.querySelector('.wd-kb')`);
  for (const c of word) await p.eval(`document.querySelector('[data-key="${c}"]').click()`);
  await p.until(`document.querySelector('.wd-row.cur')?.textContent === ${JSON.stringify(word.toUpperCase())}`);
  await p.click('[data-key="enter"]');
}

const pidOf = async (s, name) => (await state(s)).players.find((p) => p.name === name).pid;
const guessesOf = async (s, pid) => (await state(s)).game.boards[pid]?.guesses.length ?? 0;

/** During a round the main screen holds no letters at all, only colours. */
async function noLeak(s, secrets) {
  const tvLetters = await s.tv.eval(`[...document.querySelectorAll('.wd-cards .wd-t')].map((t) => t.textContent).join('')`);
  assert.equal(tvLetters, '', 'the main screen shows no letters during the round');
  // Tiles hold upper-case letters; the rest of the main screen is mixed case.
  const text = await s.tv.eval(`document.getElementById('table').textContent`);
  for (const w of secrets) assert.ok(!text.includes(w.toUpperCase()), `the main screen shows "${w}" during the round`);
}

// 1. Three phones.
{
  const s = await startSession({ players: 3, game: 'wordle' });
  try {
    const [ann, ben, cas] = s.phones;
    await s.tv.until(`document.querySelector('.wd-logo')`);
    assert.equal(await ben.eval(`!!document.querySelector('[data-a="start"]')`), false, 'only the host sets up');
    await ann.click('[data-rounds="3"]');
    await s.tv.until(`document.querySelector('.wd-opt b')?.textContent === '3'`);
    if (DOCS) await shot(ann, 'tests/e2e/out/wordle-setup.png');
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelectorAll('.wd-card').length === 3`);
    const [A, B, C] = [await pidOf(s, 'Ann'), await pidOf(s, 'Ben'), await pidOf(s, 'Cas')];

    // Round 1.
    let word = (await state(s)).game.word;
    log('round 1 word:', word);
    const wrong = WRONG.filter((w) => w !== word);

    // Not a word: refused, the row shakes, no guess used.
    await type(ann, 'qzxvj');
    await ann.until(`document.querySelector('.wd-msg.show')?.textContent.includes('QZXVJ')`);
    assert.equal(await guessesOf(s, A), 0, 'a non-word does not count');
    // Too short: the phone says so and sends nothing.
    await ann.click('[data-key="back"]');
    await ann.click('[data-key="enter"]');
    await ann.until(`document.querySelector('.wd-msg.show')?.textContent.includes('Five letters')`);
    for (let i = 0; i < 4; i++) await ann.click('[data-key="back"]');

    await type(ann, wrong[0]);
    await s.tv.until(`document.querySelectorAll('.wd-card')[0].querySelectorAll('.wd-t.yes, .wd-t.near, .wd-t.no').length === 5`);
    await ann.until(`document.querySelectorAll('.wd-board .wd-t.yes, .wd-board .wd-t.near, .wd-board .wd-t.no').length === 5`);
    assert.equal(await ann.eval(`document.querySelector('.wd-board .wd-row').textContent`), wrong[0].toUpperCase(), 'the phone keeps its letters');
    assert.ok(await ann.eval(`document.querySelectorAll('.wd-kb .wd-k.yes, .wd-kb .wd-k.near, .wd-kb .wd-k.no').length >= 1`), 'keyboard is coloured');
    await type(ben, wrong[1]);
    await type(ben, wrong[2]);
    await type(cas, wrong[3]);
    await s.tv.until(`document.querySelectorAll('.wd-cards .wd-row:not(.unused) .wd-t.yes, .wd-cards .wd-t.near, .wd-cards .wd-t.no').length >= 20`);
    // Ben's phone shows only Ben's letters.
    const benText = await ben.text();
    assert.ok(!benText.toUpperCase().includes(wrong[0].toUpperCase()), 'Ben does not see Ann\'s guess');
    await noLeak(s, [word, ...wrong.slice(0, 4)]);
    if (DOCS) {
      await type(ann, wrong[4]);
      await ann.until(`document.querySelectorAll('.wd-board .wd-row')[1].querySelectorAll('.wd-t.yes, .wd-t.near, .wd-t.no').length === 5`);
      await s.sleep(900);
      await shot(ann, `${DOCS}/phone-guess.png`);
      await s.theme('night');
      await shot(ben, `${DOCS}/phone-guess-night.png`);
      await s.theme('day');
    }

    // Cas solves it: the badge on the main screen, the phone celebrates.
    await type(cas, word);
    await s.tv.until(`document.querySelectorAll('.wd-card.solved').length === 1`);
    await cas.until(`document.querySelector('.wd-result.good')`);
    if (DOCS) {
      await s.tv.send('Page.bringToFront');
      await s.sleep(1500);
      await s.theme('night');
      await shot(s.tv, `${DOCS}/tv-night.png`);
      await s.theme('day');
      await shot(s.tv, `${DOCS}/tv-day.png`);
    }
    assert.equal(await cas.eval(`!!document.querySelector('.wd-kb')`), false, 'no keyboard once solved');
    await noLeak(s, [word]);
    // Ann solves too; Ben gives up when the host ends the round.
    await type(ann, word);
    await ann.until(`document.querySelector('.wd-result.good')`);
    assert.equal(await ben.eval(`!!document.querySelector('[data-a="end"]')`), false, 'only the host ends a round');
    await ann.click('[data-a="end"]');

    // The reveal: the word and everyone's letters.
    await s.tv.until(`document.querySelector('.wd-top.reveal .wd-word')?.textContent === ${JSON.stringify(word.toUpperCase())}`);
    const shown = await s.tv.eval(`[...document.querySelectorAll('.wd-card')].map((c) => c.querySelector('.wd-row').textContent)`);
    assert.equal(shown[0], wrong[0].toUpperCase());
    assert.equal(shown[1], wrong[1].toUpperCase());
    const pts = await s.tv.eval(`[...document.querySelectorAll('.wd-lb .wd-pts')].map((e) => +e.textContent)`);
    log('scores after round 1:', pts.join(' '));
    const st = await state(s);
    assert.equal(st.game.scores[C].points, 700 - 2 * 100 + 50, 'Cas: solved with guess 2, first');
    assert.equal(st.game.scores[B].points, 0);
    await ben.until(`document.querySelector('.wd-result.bad')`);
    if (DOCS) {
      await s.tv.send('Page.bringToFront');
      await s.sleep(2500);
      await shot(s.tv, 'tests/e2e/out/wordle-reveal.png');
      await cas.send('Page.bringToFront');
      await s.sleep(1500);
      await shot(cas, `${DOCS}/phone-reveal.png`);
    }
    assert.equal(await ben.eval(`!!document.querySelector('[data-a="next"]')`), false, 'only the host moves on');
    await ann.click('[data-a="next"]');

    // Round 2: everyone solves; the reveal comes by itself.
    await s.tv.until(`document.querySelector('.wd-rnum b')?.textContent === '2' && !document.querySelector('.wd-top.reveal')`);
    word = (await state(s)).game.word;
    log('round 2 word:', word);
    for (const p of [ben, cas, ann]) await type(p, word);
    await s.tv.until(`document.querySelector('.wd-top.reveal .wd-word')?.textContent === ${JSON.stringify(word.toUpperCase())}`);
    await ann.click('[data-a="next"]');

    // Round 3, then the final scores.
    await s.tv.until(`document.querySelector('.wd-rnum b')?.textContent === '3' && !document.querySelector('.wd-top.reveal')`);
    word = (await state(s)).game.word;
    await type(ben, word);
    await ann.click('[data-a="end"]');
    await s.tv.until(`document.querySelector('.wd-top.reveal')`);
    await ann.click('[data-a="next"]');
    await s.tv.until(`document.querySelector('.wd-final')`);
    log('winner:', await s.tv.eval(`document.querySelector('.wd-win').textContent`));
    assert.equal(await s.tv.eval(`document.querySelectorAll('.wd-final li').length`), 3);
    if (DOCS) await shot(s.tv, 'tests/e2e/out/wordle-over.png');
    await ben.click('[data-a="rematch"]');
    await s.tv.until(`document.querySelector('.wd-title .wd-logo')`);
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
    await ann.click('[data-start="wordle"]:not([disabled])');
    await s.tv.until(`document.querySelector('.wd-logo')`);
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelectorAll('.wd-card').length === 3`);
    assert.ok(await s.tv.eval(`document.querySelectorAll('.wd-card .wd-av.bot').length === 2`), 'bot seats are marked');
    const word = (await state(s)).game.word;
    await type(ann, WRONG.find((w) => w !== word));
    // The bots guess by themselves, at a human-ish pace.
    await s.tv.until(`[...document.querySelectorAll('.wd-card')].slice(1).every((c) => c.querySelector('.wd-row .wd-t.yes, .wd-row .wd-t.near, .wd-row .wd-t.no'))`, 60000);
    await noLeak(s, [word]);
    await type(ann, word);
    await ann.until(`document.querySelector('.wd-result.good')`);
    // Either the bots finish, or Ann ends the round.
    await ann.until(`document.querySelector('[data-a="end"], .wd-result p b')`, 10000);
    if (await ann.eval(`!!document.querySelector('[data-a="end"]')`)) await ann.click('[data-a="end"]');
    await s.tv.until(`document.querySelector('.wd-top.reveal')`, 15000);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('single player with bots: ok');
  } finally {
    await s.close();
  }
}
console.log('wordle e2e: ok');
