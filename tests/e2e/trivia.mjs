// Plays Trivia through real TV and phone tabs: the host sets up a short
// quiz, three phones answer real questions by tapping, the reveal and the
// scoreboard follow, and the main screen never shows the answer early. Then one
// phone plays with two bots, picking categories; and one phone with two bots
// on a pasted list of its own questions.
//   node tests/e2e/trivia.mjs                # check
//   node tests/e2e/trivia.mjs --screenshots  # also refresh docs/games/trivia/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/trivia' : null;
const log = (...a) => console.log('  ', ...a);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

async function shot(tab, file) {
  await tab.send('Page.bringToFront');
  await tab.shot(file);
}

const QTEXT = `document.querySelector('.tq-stage .tq-q')?.textContent.trim()`;

/** Nothing on the main screen or the phones marks the right answer before the reveal. */
async function noLeak(s) {
  for (const t of [s.tv, ...s.phones]) {
    const leak = await t.eval(`!!document.querySelector('.tq-ans.right, .tq-ans.dim, .tq-tick, .tq-pickers, .tq-result')`);
    assert.equal(leak, false, `${t.label} shows the answer before the reveal`);
  }
}

/** Waits for the next question on the main screen and returns its text. */
async function nextQuestion(s, prev) {
  await s.tv.until(`document.querySelectorAll('.tq-stage .tq-ans').length === 4 && !document.querySelector('.tq-ans.right') && ${QTEXT} !== ${JSON.stringify(prev ?? '')}`, 15000);
  return s.tv.eval(QTEXT);
}

// 1. Three phones answer real questions.
{
  const s = await startSession({ players: 3, game: 'trivia' });
  try {
    const [ann, ben, cas] = s.phones;
    await s.tv.until(`document.querySelector('.tq-logo')`);
    assert.equal(await ben.eval(`!!document.querySelector('[data-a="start"]')`), false, 'only the host sets up');
    await ann.click('[data-count="5"]');
    await s.tv.until(`document.querySelector('.tq-opt b')?.textContent === '5'`);
    await ann.click('[data-a="start"]');

    let q = null;
    const scores = [];
    for (let round = 0; round < 3; round++) {
      q = await nextQuestion(s, q);
      log(`Q${round + 1}:`, q);
      await noLeak(s);
      for (const p of s.phones) await p.until(`document.querySelectorAll('.tq-btn:not([disabled])').length === 4`);
      // Phone buttons carry the same answers as the main screen.
      const tvAnswers = await s.tv.eval(`[...document.querySelectorAll('.tq-ans .tq-atext')].map((e) => e.textContent)`);
      const phAnswers = await ben.eval(`[...document.querySelectorAll('.tq-btn .tq-atext')].map((e) => e.textContent)`);
      assert.deepEqual(phAnswers, tvAnswers);

      if (DOCS && round === 1) await shot(ann, `${DOCS}/phone-answer.png`);
      await ann.click(`[data-choice="${round % 4}"]`);
      await ann.until(`document.querySelector('.tq-btn.chosen')`);
      await s.tv.until(`document.querySelectorAll('.tq-dots .tq-av.in').length === 1`);
      await ben.click(`[data-choice="${(round + 1) % 4}"]`);
      await s.tv.until(`document.querySelectorAll('.tq-dots .tq-av.in').length === 2`);
      await noLeak(s);
      if (DOCS && round === 1) {
        await s.theme('night');
        await shot(cas, `${DOCS}/phone-answer-night.png`);
        await s.theme('day');
      }
      // A second tap changes nothing.
      await ann.eval(`document.querySelector('[data-choice="3"]').click()`);
      await cas.click(`[data-choice="2"]`);

      // Everyone answered: the reveal.
      await s.tv.until(`document.querySelectorAll('.tq-ans.right').length === 1`, 8000);
      const counts = await s.tv.eval(`[...document.querySelectorAll('.tq-ans .tq-count')].map((e) => +e.textContent)`);
      assert.equal(counts.reduce((a, b) => a + b, 0), 3, 'three answers counted');
      assert.equal(counts[round % 4] >= 1, true, 'Ann\'s first tap counted');
      for (const p of s.phones) await p.until(`document.querySelector('.tq-result')`);
      if (DOCS && round === 1) {
        await s.theme('night');
        await shot(s.tv, `${DOCS}/tv-night.png`);
        await s.theme('day');
        await shot(s.tv, `${DOCS}/tv-day.png`);
        await shot(ann, `${DOCS}/phone-result.png`);
      }
      scores.push(await s.tv.eval(`[...document.querySelectorAll('.tq-lb .tq-pts')].map((e) => +e.textContent).reduce((a, b) => a + b, 0)`));

      // Only the host moves on: reveal → scoreboard → next question.
      assert.equal(await ben.eval(`!!document.querySelector('[data-a="next"]')`), false);
      await ann.click('[data-a="next"]');
      await s.tv.until(`document.querySelectorAll('.tq-rows li').length === 3`);
      if (DOCS && round === 1) await shot(s.tv, 'tests/e2e/out/trivia-board.png');
      await ann.click('[data-a="next"]');
    }
    assert.ok(scores[2] >= scores[0], 'scores add up');

    // The host reveals without waiting for everyone.
    for (let round = 3; round < 5; round++) {
      q = await nextQuestion(s, q);
      await cas.click('[data-choice="0"]');
      await s.tv.until(`document.querySelectorAll('.tq-dots .tq-av.in').length === 1`);
      await noLeak(s);
      await ann.click('[data-a="reveal"]');
      await s.tv.until(`document.querySelector('.tq-ans.right')`);
      await ben.until(`document.querySelector('.tq-result.none')`);
      await ann.click('[data-a="next"]');
      if (round < 4) {
        await s.tv.until(`document.querySelector('.tq-rows')`);
        await ann.click('[data-a="next"]');
      }
    }
    await s.tv.until(`document.querySelector('.tq-podium')`);
    log('winner:', await s.tv.eval(`document.querySelector('.tq-win').textContent`));
    if (DOCS) await shot(s.tv, 'tests/e2e/out/trivia-over.png');
    await ben.click('[data-a="rematch"]');
    await s.tv.until(`document.querySelector('.tq-logo')`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('three phones: ok');
  } finally {
    await s.close();
  }
}

// 2. Single player: one phone plus two bots, picking categories.
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="trivia"]:not([disabled])');
    await s.tv.until(`document.querySelector('.tq-logo')`);
    await ann.click('[data-pick="1"]');
    await ann.until(`document.querySelector('[data-pick="1"].on')`);
    await ann.click('[data-a="start"]');
    // Ann picks the first category.
    await s.tv.until(`document.querySelectorAll('.tq-pcard').length === 3`);
    if (DOCS) await shot(s.tv, 'tests/e2e/out/trivia-pick.png');
    const cat = await ann.eval(`document.querySelector('[data-cat]').dataset.cat`);
    await ann.click('[data-cat]');
    let q = await nextQuestion(s);
    log('picked', cat, '→', q);
    assert.ok(await s.tv.eval(`document.querySelectorAll('.tq-dots .tq-av.bot').length === 2`), 'bot seats are marked');
    await ann.click('[data-choice="1"]');
    // Both bots answer by themselves, then the reveal.
    await s.tv.until(`document.querySelector('.tq-ans.right')`, 30000);
    await ann.until(`document.querySelector('.tq-result')`);
    await ann.click('[data-a="next"]');
    await ann.click('[data-a="next"]');
    // Question 2: a bot picks.
    q = await nextQuestion(s, q);
    log('a bot picked →', q);
    await ann.click('[data-choice="2"]');
    await s.tv.until(`document.querySelector('.tq-ans.right')`, 30000);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('single player with bots: ok');
  } finally {
    await s.close();
  }
}
// 3. Your own questions: one phone pastes a list (Mine only) and plays with
// two bots; the quiz asks only those, three-answer ones included.
const MY_TEXT = `# Our quiz night
What is the name of our dog? | Biscuit | Rex | Fluffy | Max
Family | Where did we go camping last summer? | The lake | The beach | The hills
Family | Who makes the best pancakes? | Grandad | Mum | Dad | Nobody
How many cousins do we have? | Seven | Five | Nine
What colour is the front door? | Green | Blue | Red | Yellow
Which street is the school on? | Elm Road | Oak Lane | Ash Way
only a question | and an answer`;
const MY_QS = MY_TEXT.split('\n').filter((l) => l.includes('?')).map((l) => {
  const f = l.split('|').map((x) => x.trim());
  return f[0].endsWith('?') ? f[0] : f[1];
});
const MY_ANSWERS = ['Biscuit', 'Fluffy', 'The lake', 'Grandad', 'Seven', 'Elm Road', 'Oak Lane'];
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="trivia"]:not([disabled])');
    await s.tv.until(`document.querySelector('.tq-list')?.textContent.includes('Built-in')`);
    await ann.click('[data-a="list"]');
    await ann.until(`document.querySelector('.tq-words')`);
    const paste = (text) => ann.eval(`(() => { const t = document.querySelector('.tq-words'); t.value = ${JSON.stringify(text)}; t.dispatchEvent(new Event('input')); })()`);
    await paste(MY_TEXT.split('\n').slice(0, 3).join('\n'));
    assert.ok(await ann.eval(`document.querySelector('input[value="mine"]').disabled`), 'Mine only needs five questions');
    await paste(MY_TEXT);
    await ann.until(`!document.querySelector('input[value="mine"]').disabled`);
    assert.match(await ann.eval(`document.querySelector('.tq-tally').textContent`), /^6 questions · 1 skipped/);
    assert.match(await ann.eval(`document.querySelector('.tq-tally').textContent`), /Line 8: Needs a question/);
    await ann.eval(`(() => { const r = document.querySelector('input[value="mine"]'); r.checked = true; r.dispatchEvent(new Event('change')); })()`);
    await ann.until(`document.querySelector('input[value="mine"]').checked`);
    if (DOCS) {
      await shot(ann, `${DOCS}/phone-own.png`);
      await s.theme('night'); await shot(ann, `${DOCS}/phone-own-night.png`); await s.theme('day');
    }
    await ann.click('[data-a="use"]');
    await s.tv.until(`document.querySelector('.tq-list')?.textContent.includes("Ann's questions · 6")`, 15000);
    const setupText = await s.tv.text();
    for (const x of [...MY_QS, ...MY_ANSWERS]) assert.ok(!setupText.includes(x), `the main screen does not show ${x}`);
    assert.ok((await ann.eval(`localStorage.getItem('couchlink.trivia.custom')`)).includes('front door'), 'the phone remembers the list');
    // Six questions: the quiz is five long, with no category pick.
    await ann.until(`document.querySelectorAll('[data-count]').length === 1 && !document.querySelector('[data-pick]')`);
    if (DOCS) await shot(s.tv, 'tests/e2e/out/trivia-own-setup.png');
    await ann.click('[data-a="start"]');

    let q = null;
    const asked = [];
    for (let i = 0; i < 5; i++) {
      await s.tv.until(`document.querySelector('.tq-stage .tq-ans') && !document.querySelector('.tq-ans.right') && ${QTEXT} !== ${JSON.stringify(q ?? '')}`, 20000);
      q = await s.tv.eval(QTEXT);
      assert.ok(MY_QS.includes(q), `${q} is one of Ann's`);
      asked.push(q);
      await noLeak(s);
      const n = await s.tv.eval(`document.querySelectorAll('.tq-stage .tq-ans').length`);
      assert.equal(await ann.eval(`document.querySelectorAll('.tq-btn').length`), n, 'the phone has as many buttons');
      assert.ok(await s.tv.eval(`document.querySelector('.tq-cat.own')?.textContent.includes('✍️')`), 'marked as our own');
      if (DOCS && n === 3 && !s.shotOwn) {
        s.shotOwn = true;
        await shot(s.tv, `${DOCS}/tv-own.png`);
        await shot(ann, 'tests/e2e/out/trivia-own-phone.png');
      }
      await ann.click('[data-choice="0"]');
      await s.tv.until(`document.querySelector('.tq-ans.right')`, 30000);
      await ann.until(`document.querySelector('.tq-result')`);
      await ann.click('[data-a="next"]');
      if (i < 4) {
        await s.tv.until(`document.querySelector('.tq-rows')`);
        await ann.click('[data-a="next"]');
      }
    }
    assert.equal(new Set(asked).size, 5, 'no repeats');
    await s.tv.until(`document.querySelector('.tq-podium')`);
    log('asked:', asked.length, 'of Ann\'s questions');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('own questions, Mine only, with bots: ok');
  } finally {
    await s.close();
  }
}
console.log('trivia e2e: ok');
