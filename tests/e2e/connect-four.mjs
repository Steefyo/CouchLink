// Plays Connect 4 through real TV and phone tabs: the options, a whole
// game to a win, a Pop Out game with a pop, and one phone against a bot.
//   node tests/e2e/connect-four.mjs                # check
//   node tests/e2e/connect-four.mjs --screenshots  # also refresh docs/games/connect-four/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/connect-four' : null;
// Ann starts; she wins with the 19th disc.
const GAME = [3, 3, 4, 2, 2, 4, 5, 6, 1, 5, 2, 2, 1, 1, 4, 0, 3, 1, 4];

const tvDiscs = (s) => s.tv.eval(`document.querySelectorAll('.c4-board.tv .c4-disc.cell:not(.out)').length`);
const noErrors = (s) => {
  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
};

/** The main screen never shows a phone's pick or its controls. */
async function assertTvClean(s) {
  assert.equal(await s.tv.eval(`document.querySelectorAll('.c4-tv .ghost, .c4-tv .popsel, .c4-tv .c4-hits, .c4-tv .c4-picker, .c4-tv .c4-pops, .c4-tv .sel').length`), 0,
    'TV shows nothing of a pending pick');
}

/** The phone whose turn it is. */
async function mover(s, ms = 10000) {
  const end = Date.now() + ms;
  for (;;) {
    for (const p of s.phones) if (await p.eval(`!!document.querySelector('.c4-pboard.mine')`)) return p;
    if (Date.now() > end) throw new Error('nobody to move\n' + s.logs());
    await s.sleep(100);
  }
}

/** Picks column c on phone p and checks the ghost; returns without dropping. */
async function pick(s, p, c, via = 'hit') {
  await p.click(via === 'hit' ? `.c4-hit[data-col="${c}"]` : `.c4-arrow[data-col="${c}"]`);
  await p.until(`document.querySelector('.c4-disc.ghost') && getComputedStyle(document.querySelector('.c4-disc.ghost')).getPropertyValue('--col').trim() === '${c}'`);
  await p.until(`document.querySelector('[data-a="go"]')?.textContent.includes('column ${c + 1}')`);
}

async function playMove(s, c, t) {
  const p = await mover(s);
  const before = await tvDiscs(s);
  await pick(s, p, c, t % 2 ? 'arrow' : 'hit');
  await s.sleep(120);
  assert.equal(await tvDiscs(s), before, 'picking does not drop');
  await assertTvClean(s);
  // Confirm alternately with the button and with a second tap on the column.
  if (t % 3 === 2) await p.click(`.c4-hit[data-col="${c}"]`);
  else await p.click('[data-a="go"]');
  await s.tv.until(`document.querySelectorAll('.c4-board.tv .c4-disc.cell:not(.out)').length === ${before + 1}`);
  return p;
}

// ------------------------------------------------- two phones, whole game

{
  const s = await startSession({ players: 2, game: 'connect-four' });
  try {
    const [ann, ben] = s.phones;
    // Options: only the host (Ann) has live controls; the main screen shows them.
    await ann.until(`document.querySelector('.c4-opts')`);
    assert.equal(await ben.eval(`document.querySelectorAll('.c4-seg button:not([disabled])').length`), 0, 'Ben cannot change options');
    await ann.click('[data-k="pop_out"][data-v="true"]');
    await s.tv.until(`document.querySelector('.c4-chip.on')`);
    await ann.click('[data-k="pop_out"][data-v="false"]');
    await s.tv.until(`!document.querySelector('.c4-chip.on')`);
    await ann.click('[data-k="starter"]:nth-child(2)'); // "You": Ann starts
    await ann.until(`document.querySelector('[data-k="starter"]:nth-child(2).on')`);
    await s.tv.until(`document.querySelector('.c4-veil')?.innerText.includes('Ann')`);
    if (DOCS) await ann.shot(`${DOCS}/phone-setup.png`);
    await ann.click('[data-a="start"]');
    await ann.until(`document.querySelector('.c4-pboard.mine')`);
    assert.equal(await ben.eval(`!!document.querySelector('.c4-pboard.mine, .c4-hits')`), false, 'only the mover gets the picker');
    assert.ok((await s.tv.text()).includes('Ann to move'));

    for (let t = 0; t < GAME.length - 1; t++) await playMove(s, GAME[t], t);
    assert.equal(await tvDiscs(s), GAME.length - 1);
    // A full column refuses the picker.
    assert.ok((await s.tv.text()).includes('Ann to move'));

    if (DOCS) {
      // Ann has the winner picked; Ben waits.
      await pick(s, ann, GAME.at(-1));
      await s.sleep(900); // let the last drop settle on every screen
      await ann.shot(`${DOCS}/phone-pick.png`);
      // A background tab holds its animations: bring it up and let the drop land.
      await ben.send('Page.bringToFront');
      await s.sleep(1200);
      await ben.shot(`${DOCS}/phone-wait.png`);
      await s.theme('night');
      await ann.shot(`${DOCS}/phone-pick-night.png`);
      await s.theme('day');
      await ann.click('[data-a="go"]');
    } else {
      await pick(s, ann, GAME.at(-1));
      await ann.click(`.c4-hit[data-col="${GAME.at(-1)}"]`);
    }

    // The big moment: the winning four light up and a line is drawn.
    await s.tv.until(`document.querySelectorAll('.c4-board.tv .c4-disc.win').length >= 4`);
    assert.ok(await s.tv.eval(`!!document.querySelector('.c4-board.tv .c4-line line')`), 'a line through the four');
    await s.tv.until(`document.body.innerText.includes('Ann wins')`);
    await ben.until(`document.body.innerText.includes('Ann wins')`);
    await ann.until(`document.body.innerText.includes('You win')`);
    await assertTvClean(s);
    if (DOCS) {
      await s.tv.eval(`document.getAnimations().forEach((a) => { if (a.effect?.getTiming().iterations !== Infinity) a.finish(); })`);
      await s.theme('night');
      await s.tv.shot(`${DOCS}/tv-night.png`);
      await s.theme('day');
      await s.tv.shot(`${DOCS}/tv-day.png`);
    }

    // Rematch: Ben starts; then the host goes back to the options for Pop Out.
    await ben.click('[data-a="rematch"]');
    await ben.until(`document.querySelector('.c4-pboard.mine')`);
    assert.equal(await tvDiscs(s), 0);
    await s.tv.until(`document.querySelectorAll('.c4-seat .n')[0].textContent.trim() === '1'`);
    await playMove(s, 0, 0); // Ben
    await playMove(s, 6, 1); // Ann
    await playMove(s, 3, 2); // Ben
    await playMove(s, 6, 0); // Ann
    await playMove(s, 3, 1); // Ben
    await playMove(s, 6, 2); // Ann
    await playMove(s, 3, 0); // Ben: three up the middle
    // Ann must block column 3.
    await playMove(s, 3, 1);
    await playMove(s, 1, 2); // Ben
    // Ann completes column 6.
    await playMove(s, 6, 0);
    await ann.until(`document.body.innerText.includes('You win')`);
    await ann.click('[data-a="settings"]');
    await ann.until(`document.querySelector('.c4-opts')`);
    await ann.click('[data-k="pop_out"][data-v="true"]');
    await ann.until(`document.querySelector('[data-k="pop_out"][data-v="true"].on')`);
    await ann.click('[data-a="start"]');
    await ann.until(`document.querySelector('.c4-pboard.mine')`);
    await playMove(s, 2, 0); // Ann
    await playMove(s, 4, 1); // Ben
    // Ann pops her own disc out of column 2.
    assert.equal(await ann.eval(`document.querySelectorAll('[data-pop]').length`), 1, 'one pop: column 3');
    await ann.click('[data-pop="2"]');
    await ann.until(`document.querySelector('.c4-disc.popsel') && document.querySelector('[data-a="go"]')?.textContent.includes('Pop out')`);
    await assertTvClean(s);
    await ann.click('[data-a="go"]');
    await s.tv.until(`document.querySelectorAll('.c4-board.tv .c4-disc.cell:not(.out)').length === 1`);
    await s.tv.until(`document.body.innerText.includes('popped column 3')`);
    await ben.until(`document.querySelector('.c4-pboard.mine')`);
    noErrors(s);
    console.log('connect-four e2e (two phones): ok');
  } finally {
    await s.close();
  }
}

// ----------------------------------------------- one phone against a bot

{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
    await ann.click('[data-start="connect-four"]:not([disabled])');
    await ann.until(`document.querySelector('.c4-opts')`);
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelector('.c4-board.tv')`);
    assert.ok(/🤖 (Easy|Normal)/.test(await s.tv.text()), 'the bot and its level on the main screen');
    for (let t = 0; t < 5; t++) {
      await ann.until(`document.querySelector('.c4-pboard.mine') || document.body.innerText.includes('wins')`, 20000);
      if (await ann.eval(`!document.querySelector('.c4-pboard.mine')`)) break;
      const before = await tvDiscs(s);
      const c = await ann.eval(`(() => { const open = [...document.querySelectorAll('.c4-hit.open')].map((b) => +b.dataset.col); return open.includes(3) ? 3 : open[0]; })()`);
      await pick(s, ann, c);
      await ann.click('[data-a="go"]');
      await s.tv.until(`document.querySelectorAll('.c4-board.tv .c4-disc.cell').length === ${before + 1}`, 10000);
      // The bot answers on the main screen by itself.
      await s.tv.until(`document.querySelectorAll('.c4-board.tv .c4-disc.cell').length >= ${before + 2} || document.body.innerText.includes('wins')`, 15000);
      console.log(`  turn ${t + 1}: ${await tvDiscs(s)} discs`);
    }
    noErrors(s);
    console.log('connect-four e2e (one phone and a bot): ok');
  } finally {
    await s.close();
  }
}
