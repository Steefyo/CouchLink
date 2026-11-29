// Plays Lingo through real TV and phone tabs: four phones in two teams type
// rows on the on-screen keyboard, a word that isn't on the list passes the
// turn with a bonus letter, the teams solve words with a solver that reads
// only the main screen's feedback, and the solver draws balls for the Lingo card.
// The main screen and the phones never show the secret before the round is over.
// Then one phone plays alone with two bots.
//   node tests/e2e/lingo.mjs                # check
//   node tests/e2e/lingo.mjs --screenshots  # also refresh docs/games/lingo/*.png
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/lingo' : null;
const log = (...a) => console.log('  ', ...a);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
const WORDS = readFileSync('rust/games/lingo/src/words/en5.txt', 'utf8').split(/\s+/).filter(Boolean).map((w) => w.toUpperCase());

async function shot(tab, file) {
  await tab.send('Page.bringToFront');
  await tab.shot(file);
}

/** The same feedback rule as the game: exact letters first, then leftovers. */
function score(g, s) {
  const m = Array(g.length).fill('a');
  const left = {};
  for (let i = 0; i < g.length; i++) if (g[i] === s[i]) m[i] = 'c'; else left[s[i]] = (left[s[i]] || 0) + 1;
  for (let i = 0; i < g.length; i++) if (m[i] !== 'c' && left[g[i]] > 0) { left[g[i]]--; m[i] = 'p'; }
  return m.join('');
}

/** What the main screen shows: counted rows with their marks, and the known letters. */
const BOARD = `(() => {
  const rows = [...document.querySelectorAll('.lg-main .lg-row')];
  const out = { rows: [], known: [] };
  for (const r of rows) {
    const cells = [...r.querySelectorAll('.lg-cell')];
    if (r.classList.contains('now')) out.known = cells.map((c) => c.classList.contains('hint') ? c.textContent : '');
    else if (!r.classList.contains('empty') && !r.classList.contains('failed')) {
      out.rows.push({ word: cells.map((c) => c.textContent).join(''), marks: cells.map((c) => c.className.match(/m-(\\w)/)?.[1] || '').join('') });
    }
  }
  return out;
})()`;

async function candidates(tv) {
  const b = await tv.eval(BOARD);
  return WORDS.filter((w) => b.known.every((k, i) => !k || w[i] === k)
    && b.rows.every((r) => r.word !== w && score(r.word, w) === r.marks));
}

/** Types a word on a phone's keyboard (the first letter is locked in). */
async function type(phone, word) {
  for (const l of word.slice(1)) await phone.click(`.lg-k[data-k="${l}"]:not([disabled])`, 8000);
  await phone.click('.lg-foot [data-a="enter"]:not([disabled])');
}

const ROWS_IN = `document.querySelectorAll('.lg-main .lg-row:not(.empty):not(.now)').length`;
const TV_TEXT = `document.getElementById('table').innerText`;

// 1. Four phones, two teams.
{
  const s = await startSession({ players: 4, game: 'lingo' });
  try {
    const [ann, ben, cas, dee] = s.phones;
    const byName = { Ann: ann, Ben: ben, Cas: cas, Dee: dee };
    await s.tv.until(`document.querySelector('.lg-logo')`);
    assert.equal(await ben.eval(`!!document.querySelector('[data-a="start"]')`), false, 'only the host sets up');
    await ann.click('[data-lang="nl"]');
    await s.tv.until(`document.querySelector('.lg-opt b')?.textContent === 'Nederlands'`);
    await ann.click('[data-lang="en"]');
    await ann.click('[data-teams="true"]');
    await ann.click('[data-laps="1"]');
    // Ann and Cas are team A, Ben and Dee team B (seat order); Dee checks the toggle.
    await dee.click('[data-team="0"]');
    await s.tv.until(`[...document.querySelectorAll('.lg-team')][0]?.textContent.includes('Dee')`);
    await dee.click('[data-team="1"]');
    await s.tv.until(`[...document.querySelectorAll('.lg-team')][1]?.textContent.includes('Dee')`);
    if (DOCS) await shot(ann, 'tests/e2e/out/lingo-phone-setup.png');
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelector('.lg-turn')`);

    const snaps = [];
    const snap = async () => {
      snaps.push(await s.tv.eval(TV_TEXT));
      for (const p of s.phones) snaps.push(await p.eval('document.body.innerText'));
    };
    const guesser = async () => byName[await s.tv.until(`document.querySelector('.lg-turn b')?.textContent`)];

    // Word 1: Ann types a list word, then Cas types one that isn't: the turn passes.
    let p = await guesser();
    assert.equal(p, ann, 'team A starts with Ann');
    assert.equal(await cas.eval(`document.querySelectorAll('.lg-k:not([disabled])').length`), 0, 'not Cas\'s row');
    let cands = await candidates(s.tv);
    const first = cands[0][0];
    log('first letter', first, '·', cands.length, 'candidates');
    await type(ann, cands[Math.floor(cands.length / 2)]);
    await s.tv.until(`document.querySelectorAll('.lg-main .lg-row:not(.empty):not(.now)').length === 1`);
    await snap();
    p = await guesser();
    assert.equal(p, cas, 'team mates take rows in turn');
    await type(cas, `${first}QXZJ`.slice(0, 5));
    await s.tv.until(`document.querySelector('.lg-main .lg-row.failed .lg-why')`);
    await s.tv.until(`document.querySelector('.lg-chip.bonus')`);
    await s.tv.until(`document.querySelector('.lg-cell.hint.bonus')`);
    p = await guesser();
    assert.ok(p === ben || p === dee, 'team B steals');
    await snap();
    if (DOCS) {
      await s.sleep(1500);
      await s.theme('night');
      await shot(s.tv, `${DOCS}/tv-night.png`);
      await shot(p, `${DOCS}/phone-guess-night.png`);
      await s.theme('day');
      await shot(s.tv, `${DOCS}/tv-day.png`);
      await shot(p, `${DOCS}/phone-guess.png`);
    }
    cands = await candidates(s.tv);
    await type(p, cands[0]);
    await s.tv.until(`document.querySelector('.lg-result, .lg-drawing')`);

    // Play on until a word is solved and its balls are drawn.
    let drew = false;
    for (let round = 0; round < 4 && !drew; round++) {
      while (await s.tv.eval(`!!document.querySelector('.lg-turn')`)) {
        await snap();
        p = await guesser();
        cands = await candidates(s.tv);
        const n = await s.tv.eval(ROWS_IN);
        await type(p, cands[0]);
        await s.tv.until(`!document.querySelector('.lg-turn') || ${ROWS_IN} > ${n}`);
        await s.sleep(300);
      }
      const word = await s.tv.until(`document.querySelector('.lg-reveal') ? [...document.querySelectorAll('.lg-reveal .lg-cell')].map((c) => c.textContent).join('') : document.querySelector('.lg-dhead b')?.textContent`);
      log('word', round + 1, 'was', word);
      // No view showed it before the solving row went in.
      for (const t of snaps) assert.ok(!t.includes(word), `${word} leaked before the end`);
      snaps.length = 0;
      if (await s.tv.eval(`!!document.querySelector('.lg-drawing')`)) {
        const solver = await s.tv.eval(`document.querySelector('.lg-dmsg.wait b')?.textContent`);
        const ph = byName[solver];
        assert.ok(ph, 'the solver draws');
        await ph.until(`document.querySelector('[data-a="ball"]')`);
        if (DOCS) await shot(ph, `${DOCS}/phone-draw.png`);
        for (let i = 0; i < 6 && await ph.eval(`!!document.querySelector('[data-a="ball"]')`); i++) {
          await ph.click('[data-a="ball"]:not([disabled])');
          await s.tv.until(`document.querySelectorAll('.lg-tray .lg-ball').length === ${i + 1}`);
          await s.sleep(500);
        }
        await s.sleep(1200);
        if (DOCS) await shot(s.tv, 'tests/e2e/out/lingo-tv-draw.png');
        const balls = await s.tv.eval(`document.querySelectorAll('.lg-tray .lg-ball').length`);
        log('drew', balls, 'balls');
        drew = true;
      }
      await ann.click('[data-a="next"]');
      await s.tv.until(`document.querySelector('.lg-turn, .lg-win')`);
    }
    assert.ok(drew, 'a word was solved and drawn for');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('four phones in teams: ok');
  } finally {
    await s.close();
  }
}

// 2. Single player: one phone plus two bots, individuals.
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="lingo"]:not([disabled])');
    await s.tv.until(`document.querySelector('.lg-logo')`);
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelector('.lg-turn')`);
    assert.ok(await s.tv.eval(`document.querySelectorAll('.lg-lb .lg-av.bot').length === 2`), 'bot seats are marked');
    // Ann's word: she plays it out with the solver.
    for (let i = 0; i < 6 && await ann.eval(`!!document.querySelector('.lg-foot')`); i++) {
      const cands = await candidates(s.tv);
      await type(ann, cands[0]);
      await s.sleep(600);
    }
    await s.tv.until(`!document.querySelector('.lg-turn') || !document.querySelector('.lg-turn b')?.textContent.includes('Ann')`, 15000);
    if (await ann.eval(`!!document.querySelector('[data-a="ball"]')`)) {
      while (await ann.eval(`!!document.querySelector('[data-a="ball"]')`)) { await ann.click('[data-a="ball"]:not([disabled])'); await s.sleep(800); }
    }
    await ann.click('[data-a="next"]', 30000);
    // Word 2 starts with a bot: it guesses by itself.
    await s.tv.until(`document.querySelectorAll('.lg-main .lg-row:not(.empty):not(.now)').length >= 1`, 30000);
    await s.tv.until(`document.querySelector('.lg-result, .lg-drawing')`, 120000);
    log('bot word:', await s.tv.eval(`document.querySelector('.lg-result b, .lg-dhead b')?.textContent`));
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('single player with bots: ok');
  } finally {
    await s.close();
  }
}
console.log('lingo e2e: ok');
