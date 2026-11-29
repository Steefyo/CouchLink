// Plays a few hands of Picture Poker through real TV and phone tabs.
//   node tests/e2e/picture-poker.mjs                # check
//   node tests/e2e/picture-poker.mjs --screenshots  # also refresh docs/games/picture-poker/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/picture-poker' : null;
const s = await startSession({ players: 3, game: 'picture-poker' });

// Background tabs pause their animations, so bring a tab forward (and let
// its animations settle) before a screenshot.
const shot = async (tab, file) => {
  await tab.send('Page.bringToFront');
  await s.sleep(800);
  await tab.shot(`${DOCS}/${file}`);
};
const facesOnTable = () => s.tv.eval(`document.querySelectorAll('.pp-felt .pp-face').length`);
const handOf = (p) => p.eval(`[...document.querySelectorAll('.pp-row.live .pp-card')].map((c) => c.querySelector('svg')?.getAttribute('aria-label'))`);

/** Taps every card that isn't part of a match, so the phone swaps it. */
async function swapLoners(p) {
  const loners = await p.eval(`[...document.querySelectorAll('.pp-row.live .pp-card:not(.combo)')].map((c) => c.dataset.i)`);
  for (const i of loners) await p.click(`.pp-row.live .pp-card[data-i="${i}"]:not(.marked)`);
  await p.until(`document.querySelectorAll('.pp-row.live .pp-card.marked').length === ${loners.length}`);
  return loners.length;
}

try {
  const [ann, ben, cas] = s.phones;
  let won = false;
  for (let hand = 1; hand <= 8 && !(won && hand > 2); hand++) {
    // Everyone antes; the main screen deals face down.
    for (const p of s.phones) await p.click('[data-a="deal"]:not([disabled]), [data-a="newgame"]');
    await s.tv.until(`document.body.innerText.includes('Pick your swaps')`);
    for (const p of s.phones) await p.until(`document.querySelectorAll('.pp-row.live .pp-card').length === 5`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.pp-felt .pp-card.down').length`), 20, 'dealer + 3 hands face down');
    assert.equal(await facesOnTable(), 0, 'no card faces on the main screen before the showdown');
    const hands = await Promise.all(s.phones.map(handOf));
    hands.forEach((h) => assert.equal(h.filter(Boolean).length, 5, 'each phone sees its own five cards'));

    // Ann swaps her loners and raises; Ben keeps everything; Cas swaps too.
    const n = await swapLoners(ann);
    await ann.click('[data-a="raise"]:not([disabled])');
    await ann.click('[data-a="raise"]:not([disabled])');
    await ann.until(`document.querySelectorAll('.pp-pips i.on').length >= 3`);
    if (DOCS && hand === 1) await shot(ann, 'phone-choose.png');
    await ann.click('[data-a="draw"]');
    await ben.click('[data-a="draw"]');
    await s.tv.until(`document.body.innerText.includes('Drew ${n === 0 ? 'none' : n}')`);
    assert.ok((await s.tv.text()).includes('Waiting for Cas'));
    assert.equal(await facesOnTable(), 0, 'still nothing revealed while Cas decides');
    await swapLoners(cas);

    // Showdown: every hand flips on the main screen with rank and payout.
    await s.tv.send('Page.bringToFront');
    await cas.click('[data-a="draw"]');
    await s.tv.until(`document.querySelectorAll('.pp-felt .pp-face').length === 20`);
    await s.tv.until(`document.querySelectorAll('.pp-result').length === 3`);
    for (const p of s.phones) await p.until(`document.querySelector('.pp-verdict')`, 12000);
    const text = await s.tv.text();
    assert.match(text, /beat|takes it/);
    won = /beats? the dealer/.test(text);
    console.log(`hand ${hand}: ${text.match(/(.*(beats?|takes it).*)/)?.[1]}`);
  }

  if (DOCS) {
    await shot(s.tv, 'tv-day.png');
    const texts = await Promise.all(s.phones.map((p) => p.text()));
    const winner = s.phones[Math.max(0, texts.findIndex((t) => t.includes('You win')))];
    await shot(winner, 'phone-result.png');
    await s.theme('night');
    await shot(s.tv, 'tv-night.png');
    await shot(ben, 'phone-result-night.png');
    await s.theme('day');
  }

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('picture-poker e2e: ok');
} finally {
  await s.close();
}
