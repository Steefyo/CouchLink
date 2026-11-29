// Plays the opening of Triominos through real TV and phone tabs.
//   node tests/e2e/triominos.mjs                # check
//   node tests/e2e/triominos.mjs --screenshots  # also refresh docs/games/triominos/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/triominos' : null;
const s = await startSession({ players: 3, game: 'triominos' });
try {
  const phones = s.phones;
  await s.tv.until(`document.querySelector('.tr-board')`);

  const whoseTurn = async () => {
    for (const p of phones) if (await p.eval(`!!document.querySelector('.tr-foot [data-a]')`)) return p;
    return null;
  };
  const tvSeq = () => s.tv.eval(`+document.querySelector('.tr-tv').dataset.seq`);

  // Hidden information: the main screen shows the board and tile counts, never a rack.
  const checkTv = async () => {
    assert.equal(await s.tv.eval(`document.querySelectorAll('.tr-rt, .tr-rack, .tr-sp').length`), 0, 'no rack on the main screen');
    const counts = await s.tv.eval(`[...document.querySelectorAll('.tr-seat .ct')].map((e) => parseInt(e.textContent))`);
    const racks = [];
    for (const p of phones) racks.push(await p.eval(`document.querySelectorAll('.tr-rt').length`));
    assert.deepEqual([...counts].sort(), [...racks].sort(), 'the main screen shows how many tiles, matching the phones');
  };

  let placed = 0;
  for (let turn = 0; turn < 14; turn++) {
    let p = null;
    for (let i = 0; i < 40 && !p; i++) { p = await whoseTurn(); if (!p) await s.sleep(100); }
    assert.ok(p, 'someone has the turn');
    const before = await tvSeq();
    if (await p.eval(`!!document.querySelector('.tr-rt.fits')`)) {
      await p.click('.tr-rt.fits');
      await p.until(`document.querySelector('.tr-sp:not([disabled])')`);
      // Tap the spot that scores most (bonuses first), like a keen player.
      await p.eval(`(() => {
        const b = [...document.querySelectorAll('.tr-sp:not([disabled])')];
        const pts = (x) => +x.querySelector('.gain').textContent.replace(/[^0-9]/g, '');
        b.sort((x, y) => pts(y) - pts(x))[0].click();
      })()`);
      placed++;
      await s.tv.until(`document.querySelectorAll('.tr-board .tr-tile').length === ${placed}`);
    } else if (await p.eval(`!!document.querySelector('[data-a="draw"]')`)) {
      await p.click('[data-a="draw"]');
    } else {
      await p.click('[data-a="pass"]:not([disabled])');
    }
    await s.tv.until(`+document.querySelector('.tr-tv').dataset.seq > ${before}`);
    await s.sleep(150);
    await checkTv();
  }

  // Spots on the main screen are numbered, and a phone's spot buttons use those numbers.
  const tvSpots = await s.tv.eval(`[...document.querySelectorAll('.tr-spot text')].map((t) => +t.textContent)`);
  assert.ok(tvSpots.length > 0);
  assert.deepEqual(tvSpots, tvSpots.map((_, i) => i + 1));
  const cur = await whoseTurn();
  if (await cur.eval(`!!document.querySelector('.tr-rt.fits')`)) {
    await cur.click('.tr-rt.fits');
    const nums = await cur.eval(`[...document.querySelectorAll('.tr-sp .no')].map((e) => +e.textContent)`);
    assert.ok(nums.every((n) => tvSpots.includes(n)), 'phone spots exist on the main screen');
  }
  // A waiting phone can plan ahead, but its spot buttons are disabled.
  const waiting = phones.find((p) => p !== cur);
  await waiting.click('.tr-rt');
  assert.equal(await waiting.eval(`document.querySelectorAll('.tr-sp:not([disabled])').length`), 0);
  await checkTv();

  if (DOCS) {
    // Bring each tab to the front first: headless Chrome can stall when
    // capturing a background tab.
    const shot = async (tab, file) => { await tab.send('Page.bringToFront'); await s.sleep(300); return tab.shot(file); };
    await s.sleep(3200); // let the main screen's animations settle
    await s.theme('night');
    await shot(s.tv, `${DOCS}/tv-night.png`);
    await shot(cur, `${DOCS}/phone-turn-night.png`);
    await s.theme('day');
    await shot(s.tv, `${DOCS}/tv-day.png`);
    await shot(cur, `${DOCS}/phone-turn.png`);
    await shot(waiting, `${DOCS}/phone-waiting.png`);
  }
  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log(`triominos e2e: ok (${placed} tiles placed)`);
} finally {
  await s.close();
}
