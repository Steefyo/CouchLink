// Plays Mastermind through real TV and phone tabs: a three-phone race
// (guesses tapped in peg by peg, the main screen showing pins only until the
// reveal), a two-phone duel with codes set on the phones, then one phone
// racing two bots added in the lobby.
//   node tests/e2e/mastermind.mjs                # check
//   node tests/e2e/mastermind.mjs --screenshots  # also refresh docs/games/mastermind/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/mastermind' : null;
const log = (...a) => console.log('  ', ...a);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
const state = (s) => s.tv.eval(`JSON.parse(sessionStorage.getItem('couchlink-host')).game`);

async function shot(tab, file) {
  await tab.send('Page.bringToFront');
  await tab.shot(file);
}

/** Taps a code into the phone's row, peg by peg, then Guess (or Lock in). */
async function enter(p, code, button = 'guess') {
  for (const c of code) await p.click(`.mm-pick[data-c="${c}"]:not([disabled])`);
  await p.click(`[data-a="${button === 'guess' ? 'guess' : 'setcode'}"]:not([disabled])`);
}

// Coloured pegs on the main screen's boards or shield: only allowed after a round.
const TV_COLOURS = `document.querySelectorAll('.mm-tv .mm-boards .mm-peg:not(.hide):not(.empty), .mm-tv .mm-shield .mm-peg:not(.hide)').length`;
const tvRows = (s, i) => s.tv.eval(`document.querySelectorAll('.mm-board')[${i}].querySelectorAll('.mm-row.used').length`);
async function tvHidesCodes(s) {
  assert.equal(await s.tv.eval(TV_COLOURS), 0, 'TV shows coloured pegs mid-round');
  assert.equal(await s.tv.eval(`!!document.querySelector('.mm-tv [data-c], .mm-tv [data-a], .mm-tv .mm-palette')`), false, 'TV shows phone controls');
}
/** A wrong code for a secret: every peg a colour it does not have. */
const wrong = (secret, colours = 6) => {
  const miss = [...Array(colours).keys()].filter((c) => !secret.includes(c));
  return miss.length ? secret.map((_, i) => miss[i % miss.length]) : secret.map((c) => (c + 1) % colours);
};

// 1. A three-phone race.
{
  const s = await startSession({ players: 3, game: 'mastermind' });
  try {
    const [ann, ben, cas] = s.phones;
    await s.tv.until(`document.querySelector('.mm-setup')`);
    await ann.until(`document.querySelector('[data-cfg]')`);
    assert.equal(await ben.eval(`!!document.querySelector('[data-cfg]')`), false, 'only the host configures');
    await ann.click('[data-cfg="rounds"][data-val="1"]');
    await s.tv.until(`document.querySelector('.mm-chips').innerText.includes('ROUNDS\\n1') || document.querySelector('.mm-chips').innerText.includes('Rounds\\n1')`);
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelectorAll('.mm-board').length === 3`);
    await tvHidesCodes(s);
    const secret = (await state(s)).secret;
    assert.equal(secret.length, 4);
    log('secret', secret.join(''));

    // Everyone guesses at the same time.
    await enter(ann, [0, 0, 1, 1]);
    await enter(ben, [2, 2, 3, 3]);
    await enter(cas, [4, 4, 5, 5]);
    await s.tv.until(`document.querySelectorAll('.mm-row.used').length === 3`);
    await tvHidesCodes(s);
    // The phone shows its own guess in colour, with pins.
    await ann.until(`document.querySelectorAll('.mm-mine .mm-prow .mm-peg.c0').length === 2`);
    assert.equal(await ann.eval(`document.body.innerText.includes('Guess 2 of 10')`), true);
    // Pins on the main screen match the rules' feedback.
    const st = await state(s);
    const pinsTV = await s.tv.eval(`document.querySelector('.mm-board .mm-row.used .mm-pins').getAttribute('aria-label')`);
    const r = st.boards[st.order[0]].rows[0];
    assert.equal(pinsTV, `${r.black} black, ${r.white} white`);

    await enter(ben, wrong(secret));
    await enter(cas, [1, 2, 3, 4]);
    await enter(ann, [5, 4, 3, 2]);
    await s.tv.until(`document.querySelectorAll('.mm-row.used').length === 6`);
    await tvHidesCodes(s);
    // Clearing a slot by tapping it twice.
    await ben.click('.mm-pick[data-c="3"]');
    await ben.click('[data-slot="0"]');
    await ben.click('[data-slot="0"]');
    assert.equal(await ben.eval(`document.querySelectorAll('.mm-slot .mm-peg.empty').length`), 4, 'slot cleared');

    // Ben cracks it: a toast on the main screen; the main screen still hides colours.
    await enter(ben, secret);
    await s.tv.until(`document.querySelector('.mm-toast')`, 5000);
    await ben.until(`document.body.innerText.includes('Cracked it')`);
    await tvHidesCodes(s);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.mm-board.solved').length`), 1);
    await enter(cas, wrong(secret));
    if (DOCS) {
      await ann.click('.mm-pick[data-c="2"]');
      await ann.click('.mm-pick[data-c="5"]');
      await ann.click('.mm-pick[data-c="1"]');
      await s.sleep(400);
      await s.theme('night');
      await shot(s.tv, `${DOCS}/tv-night.png`);
      await shot(ben, `${DOCS}/phone-cracked-night.png`);
      await s.theme('day');
      await shot(s.tv, `${DOCS}/tv-day.png`);
      await shot(ann, `${DOCS}/phone-guess.png`);
      await ann.click('[data-a="clear"]');
    }
    // The host may end the round now that someone cracked it.
    await ann.click('[data-a="end"]');
    await s.tv.until(`document.querySelector('.mm-play.reveal')`);
    assert.ok(await s.tv.eval(TV_COLOURS) > 0, 'the reveal shows the code and guesses');
    assert.equal(await s.tv.eval(`document.querySelector('.mm-banner').innerText.includes('Ben')`), true, 'Ben wins the round');
    await ben.until(`document.body.innerText.includes('You win the round')`);
    await ann.click('[data-a="next"]');
    await s.tv.until(`document.querySelector('.mm-over')`);
    await ann.until(`document.querySelector('[data-a="rematch"]')`);
    await ben.click('[data-a="rematch"]');
    await s.tv.until(`document.querySelector('.mm-setup')`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('three-phone race: ok');
  } finally {
    await s.close();
  }
}

// 2. A two-phone duel.
{
  const s = await startSession({ players: 2, game: 'mastermind' });
  try {
    const [ann, ben] = s.phones;
    await ann.until(`document.querySelector('[data-cfg="mode"][data-val="duel"].on')`);
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelector('.mm-play.duel')`);
    await enter(ann, [0, 1, 2, 3], 'set');
    await ann.until(`document.body.innerText.includes('Code set')`);
    await s.tv.until(`document.body.innerText.includes('Code set')`);
    await ben.click('[data-a="random"]');
    await ben.click('[data-a="setcode"]:not([disabled])');
    await s.tv.until(`document.querySelectorAll('.mm-board.cur').length === 1`);
    await tvHidesCodes(s);
    const st = await state(s);
    const benCode = st.codes[st.order[1]];
    // Ann guesses first, at Ben's code; Ben's phone has no live palette.
    assert.equal(await ben.eval(`document.querySelectorAll('.mm-pick:not([disabled])').length`), 0, 'not Ben\'s turn');
    await enter(ann, wrong(benCode));
    await ben.until(`document.querySelectorAll('.mm-pick:not([disabled])').length === 6`);
    await enter(ben, [3, 2, 1, 0]);
    await s.tv.until(`document.querySelectorAll('.mm-row.used').length === 2`);
    await tvHidesCodes(s);
    // Ben sees Ann's guess at his code.
    assert.equal(await ben.eval(`document.querySelectorAll('.mm-theirs .mm-prow').length`), 1);
    if (DOCS) {
      await ben.eval(`document.querySelector('.mm-theirs').open = true`);
      await s.sleep(300);
      await shot(ben, `${DOCS}/phone-duel.png`);
    }
    await enter(ann, benCode);
    await ann.until(`document.body.innerText.includes('Cracked it')`);
    // Ben still gets his second guess.
    await ben.until(`document.querySelectorAll('.mm-pick:not([disabled])').length === 6`);
    await enter(ben, [0, 1, 2, 3]);
    await s.tv.until(`document.querySelector('.mm-play.reveal')`);
    assert.ok((await s.tv.eval(`document.querySelector('.mm-banner').innerText`)).includes('draw'), 'both in two: a draw');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('two-phone duel: ok');
  } finally {
    await s.close();
  }
}

// 3. Single player: one phone races two bots.
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="mastermind"]:not([disabled])');
    await ann.click('[data-cfg="rounds"][data-val="1"]');
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelectorAll('.mm-board').length === 3`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.mm-bhead .mm-bot').length`), 2, 'bot seats are marked');
    // Bots keep pace: at most one guess ahead of Ann.
    await s.tv.until(`document.querySelectorAll('.mm-row.used').length === 2`, 20000);
    await s.sleep(3000);
    assert.equal(await tvRows(s, 1), 1);
    assert.equal(await tvRows(s, 2), 1);
    await tvHidesCodes(s);
    const secret = (await state(s)).secret;
    await enter(ann, wrong(secret));
    await s.tv.until(`document.querySelectorAll('.mm-row.used').length >= 4`, 20000);
    await enter(ann, secret);
    await ann.until(`document.body.innerText.includes('Cracked it')`);
    log('Ann cracked it in 2; the bots play on');
    await s.tv.until(`document.querySelector('.mm-play.reveal')`, 90000);
    await ann.until(`document.querySelector('[data-a="next"]')`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('single player with bots: ok');
  } finally {
    await s.close();
  }
}
console.log('mastermind e2e: ok');
