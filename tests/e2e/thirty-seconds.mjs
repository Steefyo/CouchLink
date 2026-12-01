// Plays 30 Seconds through real main-screen and phone tabs: picking teams,
// rolling, starting the clock, ticking words, a real time-up, a challenge,
// the pawn moving and explainers rotating; then one phone with three bots,
// dealing only from words pasted on the phone.
//   node tests/e2e/thirty-seconds.mjs                # check
//   node tests/e2e/thirty-seconds.mjs --screenshots  # also refresh docs/games/thirty-seconds/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/thirty-seconds' : null;
const T = 15000;

const errorsOf = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

async function settledShot(tab, file) {
  await tab.send('Page.bringToFront');
  await new Promise((r) => setTimeout(r, 1200));
  return tab.shot(file);
}

/** The phone whose turn it is to roll. */
async function explainerPhone(phones, ms = T) {
  const end = Date.now() + ms;
  for (;;) {
    for (const p of phones) if (await p.eval(`!!document.querySelector('[data-a="roll"]')`)) return p;
    if (Date.now() > end) throw new Error('nobody can roll');
    await new Promise((r) => setTimeout(r, 150));
  }
}

const nameOf = (p) => p.eval(`document.querySelector('.ts-me > span:not(.av)').textContent`);
const tvPositions = (tv) => tv.eval(`[...document.querySelectorAll('.ts-strip .ts-steam-pos')].map((e) => parseInt(e.textContent, 10))`);
const cardOf = (p) => p.eval(`[...document.querySelectorAll('.ts-card .ts-word span')].map((e) => e.textContent)`);

async function tvHides(tv, words) {
  const text = await tv.text();
  for (const w of words) {
    const re = new RegExp(`(^|[^\\p{L}])${w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}($|[^\\p{L}])`, 'iu');
    assert.ok(!re.test(text), `the main screen does not show "${w}" before time is up`);
  }
}

/** Rolls and starts the clock on the explainer's phone; returns { die, words }. */
async function rollAndGo(tv, ex) {
  await ex.click('[data-a="roll"]');
  await tv.until(`document.querySelector('.ts-bigdie .ts-die.landed')`, T);
  await ex.until(`document.querySelector('.ts-pdie .ts-die.landed')`, T);
  const die = await ex.eval(`+[...document.querySelector('.ts-pdie .ts-die').classList].find((c) => /^n\\d$/.test(c)).slice(1)`);
  await ex.click('[data-a="go"]:not([disabled])');
  await ex.until(`document.querySelectorAll('.ts-card .ts-word').length === 5`, T);
  await tv.until(`document.querySelector('.ts-clock.big')`, T);
  return { die, words: await cardOf(ex) };
}

async function tick(tv, ex, i, n) {
  await ex.click(`.ts-word[data-i="${i}"]`);
  await ex.until(`document.querySelector('.ts-word[data-i="${i}"]')?.classList.contains('got') || !document.querySelector('.ts-card')`, T);
  if (n != null) await tv.until(`document.querySelector('.ts-count b')?.textContent === '${n}' || document.querySelector('.ts-reveal')`, T);
}

// ------------------------------------------------------------ 4 phones
{
  const s = await startSession({ players: 4, game: 'thirty-seconds' });
  try {
    const { tv, phones } = s;
    const [ann, ben, cas, dee] = phones;
    for (const p of phones) await p.until(`document.querySelector('.ts-pteams')`, T);
    await tv.until(`document.querySelector('.ts-setup')`);

    // Teams: Ann deals random teams, then everyone picks: Ann + Ben red, Cas + Dee blue.
    await ann.click('[data-a="shuffle"]');
    const want = [0, 0, 1, 1];
    for (const [i, p] of phones.entries()) {
      if (!(await p.eval(`!!document.querySelector('.ts-pteam.mine.ts-t-${want[i] ? 'blue' : 'red'}')`))) {
        await p.click(`[data-team="${want[i]}"]`);
        await p.until(`!!document.querySelector('.ts-pteam.mine.ts-t-${want[i] ? 'blue' : 'red'}')`, T);
      }
    }
    // The host's options.
    await ann.click('[data-timer="45"]');
    await tv.until(`document.querySelector('.ts-opts').textContent.includes('45 seconds')`, T);
    await ann.click('[data-timer="30"]');
    await tv.until(`document.querySelector('.ts-opts').textContent.includes('30 seconds')`, T);
    await ann.click('[data-pack="kids"]');
    await tv.until(`document.querySelector('.ts-opts').textContent.includes('Kids')`, T);
    await ann.click('[data-pack="kids"]');
    await tv.until(`!document.querySelector('.ts-opts').textContent.includes('Kids')`, T);
    assert.equal(await ben.eval(`document.querySelectorAll('[data-pack]').length`), 0, 'only the host sets packs');
    if (DOCS) await settledShot(ann, `${DOCS}/phone-setup.png`);
    await ann.click('[data-a="start"]:not([disabled])');
    await tv.until(`document.querySelector('.ts-board')`, T);
    console.log('teams and setup: ok');

    const byName = { Ann: ann, Ben: ben, Cas: cas, Dee: dee };
    const teamOf = { Ann: 0, Ben: 0, Cas: 1, Dee: 1 };
    const explainers = [];

    // Turn 1: two words, then the real clock runs out; Cas or Ann challenges one.
    let ex = await explainerPhone(phones);
    let exName = await nameOf(ex);
    explainers.push(exName);
    const opp = phones.find((p, i) => want[i] !== teamOf[exName]);
    const mate = phones.find((p, i) => want[i] === teamOf[exName] && p !== ex);
    let { die, words } = await rollAndGo(tv, ex);
    await tvHides(tv, words);
    await mate.until(`document.body.innerText.includes('Guess out loud!')`, T);
    await opp.until(`document.body.innerText.includes('Listen closely')`, T);
    for (const p of [mate, opp]) assert.equal(await p.eval(`document.querySelectorAll('.ts-card').length`), 0, 'only the explainer sees the card');
    await tick(tv, ex, 1, 1);
    await tick(tv, ex, 3, 2);
    await ex.click('.ts-word[data-i="3"]'); // undo…
    await tv.until(`document.querySelector('.ts-count b')?.textContent === '1'`, T);
    await tick(tv, ex, 3, 2); // …and again
    await tvHides(tv, words);
    if (DOCS) {
      await settledShot(ex, `${DOCS}/phone-card.png`);
      await s.theme('night');
      await settledShot(ex, `${DOCS}/phone-card-night.png`);
      await s.theme('day');
    }
    // No more taps: the 30-second clock runs out on its own.
    await tv.until(`document.querySelectorAll('.ts-reveal .ts-rw').length === 5`, 40000);
    const shown = await tv.eval(`[...document.querySelectorAll('.ts-reveal .ts-rw-word')].map((e) => e.firstChild.textContent)`);
    assert.deepEqual(shown, words, 'all five words revealed on the main screen');
    assert.equal(await tv.eval(`document.querySelectorAll('.ts-reveal .ts-rw.got').length`), 2);
    console.log('roll, start, ticks, time-up and reveal: ok');

    // A challenge on a guessed word: the explainer agrees, it drops off.
    await opp.until(`document.querySelectorAll('[data-flag]').length === 2`, T);
    assert.equal(await mate.eval(`document.querySelectorAll('[data-flag]').length`), 0, 'teammates cannot challenge');
    await opp.click('[data-flag="3"]');
    await tv.until(`document.querySelector('.ts-flagged')`, T);
    if (DOCS) {
      await settledShot(opp, `${DOCS}/phone-challenge.png`);
    }
    await ex.click('[data-accept="3"]');
    await tv.until(`document.querySelectorAll('.ts-reveal .ts-rw.struck').length === 1`, T);
    const score = Math.max(0, 1 - die);
    assert.ok((await ex.text()).includes(`Move ${score} square`), `move ${score}`);
    await ex.click('[data-a="done"]');
    await tv.until(`!document.querySelector('.ts-reveal')`, T);
    const pos1 = await tvPositions(tv);
    assert.equal(pos1[teamOf[exName]], score, 'the pawn moved by guessed minus the die');
    console.log(`challenge and move (die ${die}, ${score} squares): ok`);

    // Turns 2–4: all five guessed ends the clock early; teams alternate and explainers rotate.
    let expect = [...pos1];
    for (let turn = 2; turn <= 4; turn++) {
      ex = await explainerPhone(phones);
      exName = await nameOf(ex);
      explainers.push(exName);
      ({ die, words } = await rollAndGo(tv, ex));
      await tvHides(tv, words);
      for (let i = 0; i < 5; i++) await tick(tv, ex, i, i < 4 ? i + 1 : null);
      await tv.until(`document.querySelectorAll('.ts-reveal .ts-rw.got').length === 5`, T);
      if (DOCS && turn === 4) {
        await settledShot(tv, `${DOCS}/tv-day.png`);
        await s.theme('night');
        await settledShot(tv, `${DOCS}/tv-night.png`);
        await s.theme('day');
      }
      await ex.click('[data-a="done"]');
      expect[teamOf[exName]] += 5 - die;
      await tv.until(`JSON.stringify([...document.querySelectorAll('.ts-strip .ts-steam-pos')].map((e) => parseInt(e.textContent, 10))) === ${JSON.stringify(JSON.stringify(expect))}`, T);
    }
    assert.deepEqual(explainers.map((n) => teamOf[n]), [teamOf[explainers[0]], 1 - teamOf[explainers[0]], teamOf[explainers[0]], 1 - teamOf[explainers[0]]], 'teams alternate');
    assert.notEqual(explainers[0], explainers[2], 'explainers rotate within a team');
    assert.notEqual(explainers[1], explainers[3], 'explainers rotate within a team');
    console.log(`four turns (${explainers.join(', ')}), positions ${expect}: ok`);
    assert.deepEqual(errorsOf(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}

// ------------------------------------- 1 phone, 3 bots, my own words
const MY_WORDS = Array.from({ length: 64 }, (_, i) => `Gizmo ${String.fromCharCode(65 + (i % 26))}${Math.floor(i / 26) + 1}`);
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    for (let n = 1; n <= 3; n++) {
      await ann.click('[data-addbot]');
      await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === ${n}`);
    }
    await ann.click('[data-start="thirty-seconds"]:not([disabled])');
    await ann.until(`document.querySelector('.ts-pteams')`, T);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.ts-setup .ts-bot').length`), 3, 'bots are marked');

    await ann.click('[data-a="sheet"]');
    await ann.until(`document.querySelector('.ts-text')`);
    const paste = (text) => ann.eval(`(() => { const t = document.querySelector('.ts-text'); t.value = ${JSON.stringify(text)}; t.dispatchEvent(new Event('input')); })()`);
    await paste(MY_WORDS.slice(0, 30).join('\n'));
    assert.ok(await ann.eval(`document.querySelector('input[value="mine"]').disabled`), 'Mine only needs 60 words');
    await paste(`# my words\n${MY_WORDS.map((w, i) => (i % 4 ? w : `Gadgets | ${w}`)).join('\n')}\n${MY_WORDS[0].toUpperCase()}\n!!!`);
    await ann.until(`!document.querySelector('input[value="mine"]').disabled`);
    assert.match(await ann.eval(`document.querySelector('.ts-countline').textContent`), /^64 words · 2 skipped/);
    await ann.eval(`(() => { const r = document.querySelector('input[value="mine"]'); r.checked = true; r.dispatchEvent(new Event('change')); })()`);
    await ann.until(`document.querySelector('input[value="mine"]').checked`);
    if (DOCS) await settledShot(ann, `${DOCS}/phone-words.png`);
    await ann.click('[data-a="use"]');
    await ann.until(`document.querySelector('.ts-pteams')`, T);
    await s.tv.until(`document.querySelector('.ts-opts')?.textContent.includes("Ann's words · 64")`, T);
    await tvHides(s.tv, MY_WORDS);
    assert.ok((await ann.eval(`localStorage.getItem('couchlink.thirty-seconds.custom')`)).includes('Gizmo'), 'the phone remembers the list');
    await ann.click('[data-a="start"]:not([disabled])');
    await s.tv.until(`document.querySelector('.ts-board')`, T);

    // Bots explain in fast-forward; Ann explains with taps when it is her turn.
    let reveals = 0, mine = 0, seenTurn = null;
    const end = Date.now() + 150000;
    while ((reveals < 2 || mine < 1) && Date.now() < end) {
      if (await ann.eval(`!!document.querySelector('[data-a="roll"]')`)) {
        const { words } = await rollAndGo(s.tv, ann);
        assert.ok(words.every((w) => MY_WORDS.includes(w)), `Ann's card is from her list: ${words}`);
        await tvHides(s.tv, words);
        for (let i = 0; i < 5; i++) await tick(s.tv, ann, i, i < 4 ? i + 1 : null);
        await ann.click('[data-a="done"]');
        mine++;
        continue;
      }
      const r = await s.tv.eval(`(() => { const w = [...document.querySelectorAll('.ts-reveal .ts-rw-word')]; return w.length === 5 ? { words: w.map((e) => e.firstChild.textContent), who: document.querySelector('.ts-turn-who b')?.textContent } : null; })()`);
      if (r && r.who !== 'Ann' && JSON.stringify(r) !== seenTurn) {
        seenTurn = JSON.stringify(r);
        assert.ok(r.words.every((w) => MY_WORDS.includes(w)), `only my words: ${r.words}`);
        reveals++;
      }
      await s.sleep(250);
    }
    assert.ok(reveals >= 2 && mine >= 1, `bot turns revealed ${reveals}, Ann explained ${mine}`);
    console.log('one phone with three bots on my own words: ok');
    assert.deepEqual(errorsOf(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
console.log('thirty-seconds e2e: ok');
