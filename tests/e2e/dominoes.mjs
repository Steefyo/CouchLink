// Plays the opening of Dominoes through real TV and phone tabs.
//   node tests/e2e/dominoes.mjs                # check
//   node tests/e2e/dominoes.mjs --screenshots  # also refresh docs/games/dominoes/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/dominoes' : null;
const N = 3;
const s = await startSession({ players: N, game: 'dominoes' });

// The phone whose turn it is, and what its view says.
const turnPhone = async () => {
  for (const p of s.phones) if (await p.eval(`!!document.querySelector('.dm-phone.turn')`)) return p;
  return null;
};

// Every tile in hidden hands, as "a-b" keys, read from the phones' racks.
// One whole move on a phone in a single round trip: draw, pass, or tap the
// first tile that fits and then its last legal end.
const AUTO = `(() => {
  const q = (s) => document.querySelector(s);
  if (!q('.dm-phone.turn')) return null;
  if (q('[data-a="draw"]')) { q('[data-a="draw"]').click(); return 'draw'; }
  if (q('[data-a="pass"]')) { q('[data-a="pass"]').click(); return 'pass'; }
  const t = q('.dm-rt:not(.dead)[data-t]');
  if (!t.classList.contains('sel')) t.click();
  const ends = [...document.querySelectorAll('[data-end]:not([disabled])')];
  ends[ends.length - 1].click();
  return 'play';
})()`;

// Brings a tab to the front before its screenshot: a headless background tab
// may not paint a fresh frame, and the capture then waits forever.
const shot = async (tab, file) => {
  await tab.send('Page.bringToFront');
  await s.sleep(250);
  return tab.shot(file);
};

const hands = () => Promise.all(s.phones.map((p) => p.eval(`[...document.querySelectorAll('.dm-rack [data-t]')].map((b) => b.dataset.t)`)));

try {
  await s.tv.until(`document.querySelector('.dm-line')`);
  await s.phones[0].until(`document.querySelector('.dm-phone.turn')`);

  let plays = 0, draws = 0;
  for (let move = 0; move < 40 && plays < 7; move++) {
    const p = await turnPhone();
    if (!p) {
      if (await s.tv.eval(`!!document.querySelector('.dm-over')`)) break;
      await s.sleep(150);
      continue;
    }
    const before = await s.tv.eval(`document.querySelectorAll('.dm-placed').length`);
    const opening = await p.eval(`!!document.querySelector('[data-end="0"].dm-go')`);
    const fit = await p.eval(`(() => { const b = [...document.querySelectorAll('.dm-rt:not(.dead)[data-t]')][0]; return b ? b.dataset.t : null; })()`);
    if (await p.eval(`!!document.querySelector('[data-a="draw"]')`)) {
      await p.click('[data-a="draw"]');
      draws++;
      await s.sleep(200);
      continue;
    }
    if (await p.eval(`!!document.querySelector('[data-a="pass"]')`)) { await p.click('[data-a="pass"]'); await s.sleep(200); continue; }
    assert.ok(fit, 'a playable tile is offered');
    await p.click(`.dm-rt[data-t="${fit}"]`);
    // only the legal ends are enabled
    const enabled = await p.eval(`[...document.querySelectorAll('[data-end]:not([disabled])')].map((b) => +b.dataset.end)`);
    assert.ok(enabled.length >= 1);
    if (!opening) assert.equal(await p.eval(`document.querySelectorAll('.dm-endbtn').length`), 2);
    await p.click(`[data-end="${enabled[enabled.length - 1]}"]:not([disabled])`);
    await s.tv.until(`document.querySelectorAll('.dm-placed').length === ${before + 1} || !!document.querySelector('.dm-over')`);
    plays++;

    // Hidden information: the main screen draws only the tiles in the line, never a hand.
    if (!(await s.tv.eval(`!!document.querySelector('.dm-over')`))) {
      assert.equal(await s.tv.eval(`document.querySelectorAll('.dm-tile, [data-t]').length`), 0);
      assert.equal(await s.tv.eval(`document.querySelectorAll('.dm-placed').length`), before + 1);
    }
  }
  assert.ok(plays >= 5, `played ${plays} tiles`);
  console.log(`played ${plays} tiles, drew ${draws}`);

  // Counts on the main screen add up with the hands on the phones.
  const counts = await s.tv.eval(`[...document.querySelectorAll('.dm-backs em')].map((e) => parseInt(e.textContent))`);
  const hs = await hands();
  if (!(await s.tv.eval(`!!document.querySelector('.dm-over')`))) assert.deepEqual(counts, hs.map((h) => h.length));

  if (DOCS) {
    const p = await turnPhone();
    if (p) {
      const fit = await p.eval(`(() => { const b = document.querySelector('.dm-rt:not(.dead)[data-t]'); return b && b.dataset.t; })()`);
      if (fit) await p.click(`.dm-rt[data-t="${fit}"]`);
    }
    const waiting = s.phones.find((x) => x !== p);
    const wt = await waiting.eval(`document.querySelector('.dm-rt[data-t]')?.dataset.t`);
    if (wt) await waiting.click(`.dm-rt[data-t="${wt}"]`);
    await s.sleep(900);
    await s.theme('night');
    await s.sleep(400);
    await shot(s.tv, `${DOCS}/tv-night.png`);
    await shot((p || s.phones[0]), `${DOCS}/phone-turn-night.png`);
    await s.theme('day');
    await s.sleep(400);
    await shot(s.tv, `${DOCS}/tv-day.png`);
    await shot((p || s.phones[0]), `${DOCS}/phone-turn.png`);
    await shot(waiting, `${DOCS}/phone-waiting.png`);
  }

  // Play the hand out and check the big moment and a new hand.
  for (let move = 0; move < 200; move++) {
    if (await s.tv.eval(`!!document.querySelector('.dm-over')`)) break;
    let moved = false;
    for (const p of s.phones) if (await p.eval(AUTO)) { moved = true; break; }
    await s.sleep(moved ? 250 : 100);
  }
  await s.tv.until(`!!document.querySelector('.dm-over')`);
  const title = await s.tv.eval(`document.querySelector('.dm-title').textContent`);
  assert.match(title, /Domino!|Blocked!/);
  await s.phones[0].until(`!!document.querySelector('[data-a="rematch"]')`);
  if (DOCS) {
    await s.sleep(1200);
    await shot(s.tv, 'tests/e2e/out/dominoes-tv-over.png');
    await shot(s.phones[0], 'tests/e2e/out/dominoes-phone-over.png');
  }
  await s.phones[1].click('[data-a="rematch"]');
  await s.tv.until(`!document.querySelector('.dm-over') && document.querySelectorAll('.dm-placed').length === 0`);
  await s.tv.until(`document.body.innerText.includes('hand 2')`);

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log(`dominoes e2e: ok (${title.trim()})`);
} finally {
  await s.close();
}
