// Plays Who Wants to Be a Millionaire through real main-screen and phone
// tabs: three phones take turns in the hot seat, use all three lifelines
// (50:50, Ask the Audience with the other phones voting, Phone a Friend),
// lock in, reach the first safe haven, walk away, answer wrong, and play
// along; the main screen never shows the right answer before the reveal.
// Then one phone plays with two bots, and a phone brings its own questions.
//   node tests/e2e/millionaire.mjs                # check
//   node tests/e2e/millionaire.mjs --screenshots  # also refresh docs/games/millionaire/*.png
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/millionaire' : null;
const log = (...a) => console.log('  ', ...a);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

// The test knows the bank, so it can find the right answer by itself.
const RIGHT = new Map();
for (const file of JSON.parse(readFileSync('content/millionaire/packs.json', 'utf8')).packs) {
  for (const q of JSON.parse(readFileSync(`content/millionaire/${file}`, 'utf8')).questions) RIGHT.set(q.question, q.answer);
}
assert.ok(RIGHT.size >= 300, `bank parsed: ${RIGHT.size}`);

async function shot(tab, file) {
  await tab.send('Page.bringToFront');
  await tab.shot(file);
}

const QTEXT = `document.querySelector('.mil-stage .mil-q')?.textContent.trim()`;
const ANSWERS = `[...document.querySelectorAll('.mil-stage .mil-ans .mil-atext')].map((e) => e.textContent.trim())`;

/** Nothing on the main screen or the phones marks the right answer before the reveal. */
async function noLeak(s) {
  for (const t of [s.tv, ...s.phones]) {
    const leak = await t.eval(`!!document.querySelector('.mil-ans.right, .mil-ans.wrong, .mil-ans.dim, .mil-banner, .mil-result, .mil-tag.good, .mil-tag.bad')`);
    assert.equal(leak, false, `${t.label} shows the answer before the reveal`);
  }
}

/** Waits for a new question on the main screen; returns its text and right answer index. */
async function nextQuestion(s, prev) {
  await s.tv.until(`document.querySelectorAll('.mil-stage .mil-ans').length === 4 && !document.querySelector('.mil-banner') && ${QTEXT} && ${QTEXT} !== ${JSON.stringify(prev ?? '')}`, 15000);
  const text = await s.tv.eval(QTEXT);
  const answers = await s.tv.eval(ANSWERS);
  const right = answers.indexOf(RIGHT.get(text));
  assert.ok(right >= 0, `right answer of ${text} is on screen`);
  return { text, right, answers };
}

/** The climber's phone picks an answer and locks it in. */
async function lockIn(tab, i) {
  await tab.click(`[data-ans="${i}"]:not([disabled])`);
  await tab.click('[data-a="final"]');
}

// 1. Three phones take turns in the hot seat.
{
  const s = await startSession({ players: 3, game: 'millionaire' });
  try {
    const [ann, ben, cas] = s.phones;
    await s.tv.until(`document.querySelector('.mil-logo')`);
    assert.equal(await ben.eval(`!!document.querySelector('[data-a="start"]')`), false, 'only the host sets up');
    await ann.click('[data-rounds="2"]');
    await s.tv.until(`document.querySelector('.mil-facts b')?.textContent === '2'`);
    await ann.click('[data-rounds="1"]');
    await s.tv.until(`document.querySelector('.mil-facts b')?.textContent === '1'`);
    if (DOCS) {
      await s.theme('night');
      await shot(s.tv, 'tests/e2e/out/millionaire-setup.png');
      await s.theme('day');
      await shot(ann, 'tests/e2e/out/millionaire-phone-setup.png');
    }
    await ann.click('[data-a="start"]');

    // Ann takes the hot seat.
    await s.tv.until(`document.querySelector('.mil-stage.seat')`);
    if (DOCS) {
      await s.theme('night');
      await shot(s.tv, 'tests/e2e/out/millionaire-seat.png');
      await shot(ann, 'tests/e2e/out/millionaire-phone-seat.png');
      await s.theme('day');
    }
    assert.equal(await ben.eval(`!!document.querySelector('[data-a="begin"]')`), false);
    await ann.click('[data-a="begin"]');

    // Q1: a straight answer; Ben plays along right, Cas wrong.
    let q = await nextQuestion(s);
    log('Q1:', q.text);
    await noLeak(s);
    assert.equal(await ann.eval(`document.querySelectorAll('.mil-pbtn').length`), 4);
    await ben.click(`[data-ans="${q.right}"]`);
    await cas.click(`[data-ans="${(q.right + 1) % 4}"]`);
    await s.tv.until(`document.querySelectorAll('.mil-strip li.in').length === 2`);
    await noLeak(s);
    await lockIn(ann, q.right);
    await s.tv.until(`document.querySelector('.mil-ans.locked')`);
    await noLeak(s);
    // The climber's phone reveals by itself.
    await s.tv.until(`document.querySelector('.mil-ans.right')`, 10000);
    await s.tv.until(`document.querySelector('.mil-banner.right')`);
    await ben.until(`document.querySelector('.mil-result.good')`);
    await cas.until(`document.querySelector('.mil-result.bad')`);
    assert.ok(await s.tv.eval(`document.querySelector('.mil-ladder li.won b')?.textContent === '100'`), 'the ladder shows 100');
    await ann.click('[data-a="next"]');

    // Q2: a plain right answer.
    q = await nextQuestion(s, q.text);
    log('Q2:', q.text);
    await lockIn(ann, q.right);
    await s.tv.until(`document.querySelector('.mil-ans.right')`, 10000);
    await ann.click('[data-a="next"]');

    // Q3: all three lifelines. First 50:50.
    q = await nextQuestion(s, q.text);
    log('Q3:', q.text);
    await ann.click('[data-a="fifty"]');
    await s.tv.until(`document.querySelectorAll('.mil-ans.gone').length === 2`);
    const gone = await s.tv.eval(`[...document.querySelectorAll('.mil-ans')].map((e) => e.classList.contains('gone'))`);
    assert.equal(gone[q.right], false, '50:50 keeps the right answer');
    await noLeak(s);
    assert.equal(await ann.eval(`document.querySelector('[data-a="fifty"]').disabled`), true, '50:50 is used up');

    // Then Ask the Audience (Ben and Cas vote), then Phone a Friend (Ben).
    await ann.click('[data-a="audience"]');
    await s.tv.until(`document.querySelector('.mil-chart.voting')`);
    await ben.until(`document.querySelector('.mil-h.vote')`);
    await ben.click(`[data-ans="${q.right}"]`);
    await cas.click(`[data-ans="${q.right}"]`);
    await s.tv.until(`document.querySelectorAll('.mil-chart .mil-bar').length === 4`);
    const pcts = await s.tv.eval(`[...document.querySelectorAll('.mil-chart .mil-pct')].map((e) => parseInt(e.textContent))`);
    assert.equal(pcts[q.right], 100, 'both votes on the right answer');
    await noLeak(s);
    await ann.click('[data-a="phone-menu"]');
    await ann.until(`[...document.querySelectorAll('.mil-friend')].some((b) => b.textContent.includes('Ben'))`);
    await ann.eval(`[...document.querySelectorAll('.mil-friend')].find((b) => b.textContent.includes('Ben')).click()`);
    await ben.until(`document.querySelector('.mil-card.call')`);
    await s.tv.until(`document.querySelector('.mil-call.live')`);
    if (DOCS) {
      await s.theme('night');
      await shot(ben, `${DOCS}/phone-call-night.png`);
      await s.theme('day');
    }
    await ben.click(`[data-advise="${q.right}"]`);
    await s.tv.until(`document.querySelector('.mil-says')?.textContent.startsWith('ABCD'[${q.right}])`);
    await noLeak(s);
    await ann.click(`[data-ans="${q.right}"]`);
    if (DOCS) {
      await s.theme('night');
      await shot(s.tv, `${DOCS}/tv-night.png`);
      await s.theme('day');
      await shot(s.tv, `${DOCS}/tv-day.png`);
      await shot(ann, `${DOCS}/phone-hotseat.png`);
    }
    await ann.click('[data-a="final"]');
    await s.tv.until(`document.querySelector('.mil-ans.right')`, 10000);
    await ann.click('[data-a="next"]');

    // Q4 and Q5: the first safe haven.
    for (const n of [4, 5]) {
      q = await nextQuestion(s, q.text);
      if (n === 5 && DOCS) {
        await cas.click(`[data-ans="${(q.right + 2) % 4}"]`);
        await shot(cas, `${DOCS}/phone-play.png`);
      }
      await lockIn(ann, q.right);
      await s.tv.until(`document.querySelector('.mil-ans.right')`, 10000);
      if (n < 5) await ann.click('[data-a="next"]');
    }
    await s.tv.until(`document.querySelector('.mil-banner.haven')`);
    if (DOCS) await shot(s.tv, 'tests/e2e/out/millionaire-haven.png');
    await ann.click('[data-a="next"]');

    // Q6: Ann walks away with 1,000.
    q = await nextQuestion(s, q.text);
    await ann.click('[data-a="walk-menu"]');
    await ann.click('[data-a="walk"]');
    await s.tv.until(`document.querySelector('.mil-banner.walked')`);
    assert.ok(await s.tv.eval(`document.querySelector('.mil-banner b').textContent === '1,000'`));
    await s.tv.until(`document.querySelector('.mil-ans.right')`);
    await ann.click('[data-a="next"]');

    // Ben's climb: a wrong first answer.
    await s.tv.until(`document.querySelector('.mil-stage.seat')`);
    await ben.click('[data-a="begin"]');
    q = await nextQuestion(s, q.text);
    await noLeak(s);
    await lockIn(ben, (q.right + 1) % 4);
    await s.tv.until(`document.querySelector('.mil-banner.wrong')`, 10000);
    await s.tv.until(`document.querySelector('.mil-ladder li.lost')`);
    await ben.click('[data-a="next"]');

    // Cas's climb, started by the host; one right answer, then walk.
    await s.tv.until(`document.querySelector('.mil-stage.seat')`);
    await ann.click('[data-a="begin"]');
    q = await nextQuestion(s, q.text);
    await lockIn(cas, q.right);
    await s.tv.until(`document.querySelector('.mil-ans.right')`, 10000);
    await cas.click('[data-a="next"]');
    q = await nextQuestion(s, q.text);
    await cas.click('[data-a="walk-menu"]');
    await cas.click('[data-a="walk"]');
    await cas.click('[data-a="next"]');

    await s.tv.until(`document.querySelector('.mil-final-list')`);
    log('winner:', await s.tv.eval(`document.querySelector('.mil-win').textContent`));
    assert.match(await s.tv.eval(`document.querySelector('.mil-win').textContent`), /Ann/);
    if (DOCS) await shot(s.tv, 'tests/e2e/out/millionaire-over.png');
    await ben.click('[data-a="rematch"]');
    await s.tv.until(`document.querySelector('.mil-logo')`);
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
    await ann.click('[data-start="millionaire"]:not([disabled])');
    await s.tv.until(`document.querySelector('.mil-logo')`);
    await ann.click('[data-a="start"]');
    await ann.click('[data-a="begin"]');
    let q = await nextQuestion(s);
    // The bots are the audience.
    await ann.click('[data-a="audience"]');
    await s.tv.until(`document.querySelectorAll('.mil-chart .mil-bar').length === 4`, 20000);
    assert.ok(await s.tv.eval(`document.querySelectorAll('.mil-strip .mil-av.bot').length === 2`), 'bot seats are marked');
    await noLeak(s);
    await lockIn(ann, q.right);
    await s.tv.until(`document.querySelector('.mil-ans.right')`, 10000);
    await ann.click('[data-a="next"]');
    q = await nextQuestion(s, q.text);
    await ann.click('[data-a="walk-menu"]');
    await ann.click('[data-a="walk"]');
    await ann.click('[data-a="next"]');
    // A bot climbs by itself; Ann plays along and the bot locks in after her.
    await s.tv.until(`document.querySelector('.mil-seat .mil-av.bot')`, 20000);
    q = await nextQuestion(s, q.text);
    await ann.until(`document.querySelectorAll('.mil-pbtn:not([disabled])').length >= 2`);
    if (DOCS) await shot(s.tv, 'tests/e2e/out/millionaire-bot.png');
    // Play along (or answer the bot's call, or vote) until the bot locks in.
    for (let i = 0; i < 60; i++) {
      if (await s.tv.eval(`!!document.querySelector('.mil-ans.locked, .mil-banner')`)) break;
      if (await ann.eval(`!!document.querySelector('[data-advise="${q.right}"]')`)) await ann.click(`[data-advise="${q.right}"]`);
      else if (await ann.eval(`!!document.querySelector('[data-ans="${q.right}"]:not([disabled])')`)) await ann.click(`[data-ans="${q.right}"]`);
      await s.sleep(500);
    }
    await s.tv.until(`document.querySelector('.mil-ans.locked, .mil-banner')`, 20000);
    await s.tv.until(`document.querySelector('.mil-ans.right')`, 20000);
    await ann.until(`document.querySelector('.mil-result.good')`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('single player with bots: ok');
  } finally {
    await s.close();
  }
}
// 3. Your own questions: Ben pastes fifteen (one with only three answers,
// one bad line), picks "Mine only", and the show asks only those.
{
  const OWN = [
    '# our family quiz',
    'What is our dog called? | Rex | Max | Bo | Fido',
    'Which street do we live on? | Elm Street | Oak Lane | Mill Road',
    ...Array.from({ length: 12 }, (_, i) => `Family question ${i + 3}? | Right ${i + 3} | Nope ${i + 3} | Nah ${i + 3} | No ${i + 3}`),
    '15 | Grandma\'s middle name? | Rose | Ann | May | June',
    'this line has no answers',
  ];
  const MINE = new Map(OWN.filter((l) => l.includes('|')).map((l) => {
    const f = l.split('|').map((x) => x.trim());
    if (/^\d+$/.test(f[0])) f.shift();
    return [f[0], f[1]];
  }));
  const s = await startSession({ players: 2, game: 'millionaire' });
  try {
    const [ann, ben] = s.phones;
    await s.tv.until(`document.querySelector('.mil-logo')`);
    await ben.click('[data-a="own"]');
    await ben.until(`document.querySelector('.mil-owntext')`);
    await ben.eval(`(() => { const t = document.querySelector('.mil-owntext'); t.value = ${JSON.stringify(OWN.join('\n'))}; t.dispatchEvent(new Event('input')); })()`);
    await ben.until(`document.querySelector('.mil-owncount')?.textContent.includes('15 questions')`);
    assert.match(await ben.eval(`document.querySelector('.mil-owncount').textContent`), /1 skipped/);
    await ben.click('input[value="mine"]:not([disabled])');
    if (DOCS) await shot(ben, `${DOCS}/phone-own.png`);
    await ben.click('[data-o="use"]');
    await s.tv.until(`document.querySelector('.mil-src')?.textContent.includes("Ben's questions · 15")`);
    assert.equal(await ann.eval(`document.querySelector('.mil-plist')?.textContent.includes("Ben's questions")`), true);
    // The main screen and the other phone never show the questions before they're asked.
    for (const t of [s.tv, ann]) {
      const txt = await t.eval('document.body.innerText');
      for (const q of MINE.keys()) assert.ok(!txt.includes(q), `${t.label} shows "${q}" during setup`);
    }
    // The phone remembers the list.
    await ben.click('[data-a="own"]');
    await ben.until(`document.querySelector('.mil-owntext')?.value.includes('What is our dog called?')`);
    await ben.click('[data-o="back"]');
    if (DOCS) { await s.theme('night'); await shot(s.tv, 'tests/e2e/out/millionaire-own-setup.png'); await s.theme('day'); }

    await ann.click('[data-a="start"]');
    await ann.click('[data-a="begin"]');
    let q = { text: null };
    let three = false;
    for (let i = 0; i < 4; i++) {
      await s.tv.until(`document.querySelector('.mil-stage .mil-ans') && !document.querySelector('.mil-banner') && ${QTEXT} !== ${JSON.stringify(q.text ?? '')}`, 15000);
      const text = await s.tv.eval(QTEXT);
      assert.ok(MINE.has(text), `asked one of Ben's questions: ${text}`);
      const answers = await s.tv.eval(ANSWERS);
      const phoneN = await ann.eval(`document.querySelectorAll('.mil-pbtn').length`);
      assert.equal(phoneN, answers.length, 'the phone has as many answers as the main screen');
      if (answers.length === 3) three = true;
      log(`own Q${i + 1}:`, text, `(${answers.length} answers)`);
      await noLeak(s);
      q = { text, right: answers.indexOf(MINE.get(text)) };
      await lockIn(ann, q.right);
      await s.tv.until(`document.querySelector('.mil-ans.right')`, 10000);
      await ann.click('[data-a="next"]');
    }
    assert.ok(three, 'the three-answer question (rung 2) came up');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('own questions: ok');
  } finally {
    await s.close();
  }
}
console.log('millionaire e2e: ok');
