// Plays Yahtzee through real TV and phone tabs: phones roll, hold, roll
// again and score; then one phone plays against two bots.
//   node tests/e2e/yahtzee.mjs                # check
//   node tests/e2e/yahtzee.mjs --screenshots  # also refresh docs/games/yahtzee/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/yahtzee' : null;
const log = (...a) => console.log('  ', ...a);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

// Screenshots wait for a paint, which a background tab may never do.
async function shot(tab, file) {
  await tab.send('Page.bringToFront');
  await tab.shot(file);
}

/** The phone whose dice cup is live (its owner's turn, dice settled). */
async function roller(s, ms = 30000) {
  const end = Date.now() + ms;
  for (;;) {
    for (const p of s.phones) if (await p.eval(`!!document.querySelector('.yz-cup.live')`)) return p;
    if (Date.now() > end) throw new Error('nobody can roll\n' + s.logs());
    await s.sleep(120);
  }
}

// Boxes filled on the main screen's scorecard (not counting potential scores).
const FILLED = `[...document.querySelectorAll('.yz-card tbody tr:not(.sum):not(.total) td:not(.pot)')].filter((td) => td.textContent.trim() !== '').length`;
const filledOnTV = (s) => s.tv.eval(FILLED);
const tvClean = async (s) => {
  const leak = await s.tv.eval(`!!document.querySelector('.yz-cup, .yz-pdie, [data-a], .yz-pcard')`);
  assert.equal(leak, false, 'TV shows phone-only controls');
};

/** One full turn on phone p: roll, hold two dice, roll, score the best box. */
async function playTurn(s, p, { hold = [0, 1], screenshots = null } = {}) {
  const before = await filledOnTV(s);
  await p.click('.yz-cup.live');
  // The thrown dice tumble on the main screen and the phone at the same time.
  await s.tv.until(`document.querySelectorAll('.yz-stage .yz-die.tumble').length === 5`, 5000);
  await p.until(`document.querySelectorAll('.yz-pdie .yz-die.tumble').length === 5`, 3000);
  await p.until(`document.querySelector('.yz-pdie.live')`, 5000);
  for (const i of hold) await p.click(`.yz-pdie.live[data-i="${i}"]`);
  await p.until(`document.querySelectorAll('.yz-pdie .yz-die.held').length === ${hold.length}`, 3000);
  await s.tv.until(`document.querySelectorAll('.yz-stage .yz-die.held').length === ${hold.length}`, 5000);
  const kept = await p.eval(`[...document.querySelectorAll('.yz-pdie')].map((b) => b.getAttribute('aria-label'))`);
  await p.click('.yz-cup.live');
  await s.tv.until(`document.querySelectorAll('.yz-stage .yz-die.tumble').length === ${5 - hold.length}`, 5000);
  await p.until(`document.querySelector('.yz-pdie.live')`, 5000);
  const after = await p.eval(`[...document.querySelectorAll('.yz-pdie')].map((b) => b.getAttribute('aria-label'))`);
  for (const i of hold) assert.equal(after[i].replace(', held', ''), kept[i].replace(', held', ''), 'held die stayed put');
  // The main screen shows what each open box would score.
  await s.tv.until(`document.querySelectorAll('.yz-card td.pot').length > 0`, 3000);
  await p.click('.yz-box.pick.best');
  await p.until(`document.querySelector('.yz-box.sel')`, 3000);
  if (screenshots) await screenshots();
  await p.click('[data-a="score"]');
  await s.tv.until(`${FILLED} === ${before + 1}`, 5000);
  await tvClean(s);
}

// 1. Three phones take real turns.
{
  const s = await startSession({ players: 3, game: 'yahtzee' });
  try {
    await s.tv.until(`document.querySelector('.yz-card')`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.yz-card thead th').length`), 4, 'a column per player');
    const order = [];
    for (let turn = 0; turn < 7; turn++) {
      const p = await roller(s);
      order.push(p.label);
      const shoot = DOCS && turn === 6 ? async () => {
        const other = s.phones.find((x) => x !== p);
        await s.theme('night');
        await shot(s.tv, `${DOCS}/tv-night.png`);
        await shot(p, `${DOCS}/phone-score-night.png`);
        await s.theme('day');
        await shot(s.tv, `${DOCS}/tv-day.png`);
        await shot(p, `${DOCS}/phone-score.png`);
        await shot(other, `${DOCS}/phone-wait.png`);
      } : null;
      await playTurn(s, p, { hold: turn % 2 ? [2, 4] : [0, 1, 3], screenshots: shoot });
    }
    log('turns by', order.join(', '));
    assert.deepEqual(order.slice(0, 4), ['phone1', 'phone2', 'phone3', 'phone1'], 'turns go round');
    const round = await s.tv.eval(`document.querySelector('.yz-corner b').textContent`);
    assert.equal(round, '3');
    // Out of turn: a waiting phone has no live controls.
    const cur = await roller(s);
    for (const p of s.phones.filter((x) => x !== cur)) {
      assert.equal(await p.eval(`document.querySelectorAll('.yz-cup.live, .yz-pdie.live, .yz-box.pick').length`), 0);
    }
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('three phones: ok');
  } finally {
    await s.close();
  }
}

// 2. Single player: one phone plus two bots added in the lobby.
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="yahtzee"]:not([disabled])');
    await s.tv.until(`document.querySelector('.yz-card')`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.yz-who small').length`), 2, 'bot seats are marked');
    await playTurn(s, ann, { hold: [4] });
    // Both bots roll, hold and score by themselves, then it is Ann's turn again.
    await ann.until(`document.querySelector('.yz-cup.live')`, 90000);
    const filled = await filledOnTV(s);
    assert.equal(filled, 3, 'each bot scored one box');
    log('bots played their turns');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('single player with bots: ok');
  } finally {
    await s.close();
  }
}
console.log('yahtzee e2e: ok');
