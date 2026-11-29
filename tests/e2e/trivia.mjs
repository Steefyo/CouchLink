// Plays Trivia through real TV and phone tabs: the host sets up a short
// quiz, three phones answer real questions by tapping, the reveal and the
// scoreboard follow, and the main screen never shows the answer early. Then one
// phone plays with two bots, picking categories.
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
console.log('trivia e2e: ok');
