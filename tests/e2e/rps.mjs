// Plays a whole Rock Paper Scissors tournament through real TV and phone
// tabs: four phones, a tie, predictions, the champion and a new tournament;
// then one phone against three bots with the Lizard Spock twist.
//   node tests/e2e/rps.mjs                # check
//   node tests/e2e/rps.mjs --screenshots  # also refresh docs/games/rps/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/rps' : null;
const T = 20000;
const errorsOf = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

const canThrow = (p) => p.eval(`!!document.querySelector('[data-hand]:not([disabled])')`);
const canPredict = (p) => p.eval(`!!document.querySelector('[data-predict]:not([disabled])') && !document.querySelector('.rps-pred.on')`);

/** The main screen's live match shows only "locked in", never a hand, before both have thrown. */
async function tvHidesPicks(tv) {
  const r = await tv.eval(`(() => ({
    hands: document.querySelectorAll('.rps-stage .rps-hand, .rps-stage .rps-words').length,
    locked: document.querySelectorAll('.rps-duel .rps-side.locked').length,
  }))()`);
  assert.equal(r.hands, 0, 'no hand on the main screen before both have thrown');
  assert.equal(r.locked, 1, 'the main screen shows one player locked in');
}

/** Freezes the main screen's clock so a reveal can be photographed in both modes. */
const freeze = (tv) => tv.eval(`(() => { window.__now = Date.now; const t = Date.now(); Date.now = () => t; })()`);
const thaw = (tv) => tv.eval(`(() => { if (window.__now) Date.now = window.__now; })()`);

// 1. Four phones play a whole tournament.
{
  const s = await startSession({ players: 4, game: 'rps' });
  const { tv, phones, sleep } = s;
  try {
    await phones[1].click('[data-bestof="3"]');
    await phones[0].click('[data-a="start"]');
    await tv.until(`document.querySelector('.rps-bracket')`, T);
    assert.equal(await tv.eval(`document.querySelectorAll('.rps-col').length`), 3, 'semi-final, final, champion');

    let throws = 0, ties = 0, matchNo = 0, shots = false;
    const lastMatch = { a: null };
    for (let guard = 0; guard < 120; guard++) {
      if (await tv.eval(`!!document.querySelector('.rps-stage.champ')`)) break;
      const ready = [];
      for (const p of phones) if (await canThrow(p)) ready.push(p);
      if (ready.length < 2) { await sleep(250); continue; }
      const [x, y] = ready;
      const key = await x.eval(`document.querySelector('.rps-ph-top span').textContent.replace(/ · .*$/, '')`);
      const fresh = key !== lastMatch.a;
      if (fresh) { lastMatch.a = key; matchNo++; }

      // Watchers predict the match before it starts.
      if (fresh) {
        const xName = await x.eval(`document.querySelector('.ph-head b').textContent`);
        for (const p of phones) {
          if (p !== x && p !== y && await canPredict(p)) {
            await p.eval(`[...document.querySelectorAll('[data-predict]')].find((b) => b.textContent.includes(${JSON.stringify(xName)}))?.click()`);
            break;
          }
        }
      }
      const shootTie = throws === 0;
      if (DOCS && matchNo === 2 && fresh) {
        const watcher = phones.find((p) => p !== x && p !== y);
        await watcher.until(`document.querySelector('.rps-pred.on')`, T);
        await x.shot(`${DOCS}/phone-pick.png`);
        await watcher.shot(`${DOCS}/phone-predict.png`);
      }
      await x.click(`[data-hand="rock"]:not([disabled])`);
      await tv.until(`document.querySelector('.rps-duel .rps-side.locked')`, T);
      await tvHidesPicks(tv);
      assert.ok(!(await y.eval(`document.querySelector('.rps-btn.on')`)), 'the opponent sees no pick');
      if (DOCS && matchNo === 2 && fresh) {
        await s.theme('night');
        await x.shot(`${DOCS}/phone-locked-night.png`);
        await s.theme('day');
      }
      await y.click(`[data-hand="${shootTie ? 'rock' : 'scissors'}"]:not([disabled])`);
      throws++;
      if (shootTie) ties++;
      await tv.until(`document.querySelector('.rps-stage .rps-words')`, T);
      // The last throw of the second match: the big reveal, in both modes.
      if (DOCS && !shots && matchNo === 2 && await tv.eval(`!!document.querySelector('.rps-call.big')`)) {
        shots = true;
        await sleep(2300);
        await freeze(tv);
        await s.theme('night');
        await tv.shot(`${DOCS}/tv-night.png`);
        await s.theme('day');
        await tv.shot(`${DOCS}/tv-day.png`);
        await thaw(tv);
      }
      // Wait until the reveal has played on the throwing phones.
      await x.until(`!document.querySelector('.rps-ph-countdown')`, T);
    }
    await tv.until(`document.querySelector('.rps-stage.champ')`, T);
    assert.equal(matchNo, 3, 'two semi-finals and a final');
    assert.ok(ties >= 1 && throws >= 7, `${throws} throws, ${ties} tie`);

    const texts = await Promise.all(phones.map((p) => p.text()));
    assert.equal(texts.filter((t) => t.includes("You're the champion!")).length, 1, 'one champion phone');
    assert.equal(texts.filter((t) => t.includes('is the champion')).length, 3);
    assert.ok(await tv.eval(`/Prediction points/.test(document.body.innerText)`), 'a right prediction scored');

    await phones[2].click('[data-a="rematch"]');
    await tv.until(`document.querySelector('.rps-entrants')`, T);
    await phones[3].until(`document.querySelector('[data-a="start"]')`, T);
    assert.deepEqual(errorsOf(s), [], 'no page errors');
    console.log(`four phones, whole tournament (${throws} throws): ok`);
  } finally {
    await s.close();
  }
}

// 2. One phone and three bots, with Lizard and Spock.
{
  const s = await startSession({ players: 1 });
  const { tv, phones: [ann], sleep } = s;
  try {
    for (let i = 0; i < 3; i++) {
      await ann.click('[data-addbot]');
      await tv.until(`document.querySelectorAll('.lb-seat.bot').length === ${i + 1}`, T);
    }
    await ann.click('[data-start="rps"]:not([disabled])');
    await ann.click('[data-twist="1"]', T);
    await ann.until(`document.querySelector('[data-twist="1"].on')`, T);
    await ann.click('[data-bestof="1"]');
    await ann.until(`document.querySelector('[data-bestof="1"].on')`, T);
    await ann.click('[data-a="start"]');
    await tv.until(`document.querySelector('.rps-bracket')`, T);
    assert.ok(await tv.eval(`document.querySelectorAll('.rps-bot').length >= 3`), 'bot seats are marked');

    let mine = 0;
    const end = Date.now() + 150000;
    while (Date.now() < end) {
      if (await tv.eval(`!!document.querySelector('.rps-stage.champ')`)) break;
      if (await canThrow(ann)) {
        assert.equal(await ann.eval(`document.querySelectorAll('[data-hand]').length`), 5, 'five hands with the twist');
        await ann.click(`[data-hand="${['spock', 'lizard', 'paper'][mine++ % 3]}"]:not([disabled])`);
      } else if (await canPredict(ann)) {
        await ann.click('[data-predict]');
      }
      await sleep(400);
    }
    if (!(await tv.eval(`!!document.querySelector('.rps-stage.champ')`))) {
      throw new Error(`no champion yet. TV: ${await tv.eval(`document.querySelector('.rps-tv')?.innerText`)}
Ann: ${await ann.text()}`);
    }
    assert.ok(mine >= 1, 'Ann threw');
    assert.ok(await ann.eval(`!!document.querySelector('[data-a="rematch"]')`));
    assert.deepEqual(errorsOf(s), [], 'no page errors');
    console.log(`one phone and three bots (${mine} throws by Ann): ok`);
  } finally {
    await s.close();
  }
}
console.log('rps e2e: ok');
