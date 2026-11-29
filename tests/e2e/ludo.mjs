// Plays Ludo through real TV and phone tabs, then one phone against bots.
//   node tests/e2e/ludo.mjs                # check
//   node tests/e2e/ludo.mjs --screenshots  # also refresh docs/games/ludo/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/ludo' : null;
const log = (...a) => console.log('  ', ...a);
const errorsOf = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

// Brings the tab to the front first: a headless background tab may never
// paint, and its screenshot would wait forever.
async function shot(tab, file) {
  await tab.send('Page.bringToFront');
  await tab.shot(file);
}

/** The phone that can act now: { p, what: 'roll' | 'move' }, or null when the game is over. */
async function waitActor(s, phones, ms = 25000) {
  const end = Date.now() + ms;
  for (;;) {
    for (const p of phones) {
      const what = await p.eval(`document.querySelector('.ld-choice') ? 'move' : document.querySelector('.ld-bigdie.live') ? 'roll' : ''`);
      if (what) return { p, what };
    }
    if (await s.tv.eval(`!!document.querySelector('.ld-winner')`)) return null;
    if (Date.now() > end) throw new Error('nobody can act\n' + s.logs());
    await s.sleep(150);
  }
}

const tvClean = async (s) => {
  // The main screen never shows a phone's private controls.
  const leak = await s.tv.eval(`!!document.querySelector('.ld-choice, .ld-bigdie, [data-a="roll"], .ld-stats')`);
  assert.equal(leak, false, 'TV shows phone-only controls');
};

// 1. Three phones play real turns by tapping.
{
  const s = await startSession({ players: 3, game: 'ludo' });
  try {
    await s.tv.until(`document.querySelector('.ld-svg')`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.ld-tv .ld-pawn').length`), 12, '12 pawns on the main screen');
    assert.equal(await s.tv.eval(`document.querySelectorAll('.ld-row').length`), 3);
    await tvClean(s);
    const [ann, ben] = s.phones;
    assert.ok(await ann.eval(`!!document.querySelector('.ld-bigdie.live')`), 'Ann starts');
    assert.ok(await ben.eval(`!document.querySelector('.ld-bigdie.live')`), 'Ben waits');

    let rolls = 0, moves = 0, captures = 0, shots = { tv: false, move: false };
    for (let step = 0; step < 160 && (moves < 8 || (DOCS && !shots.tv)); step++) {
      const a = await waitActor(s, s.phones);
      if (!a) break;
      if (a.what === 'roll') {
        const before = await s.tv.eval(`document.querySelector('.ld-story .title').textContent`);
        await a.p.click('.ld-bigdie.live');
        rolls++;
        await s.tv.until(`document.querySelector('.ld-story .title').textContent !== ${JSON.stringify(before)}`, 8000);
        await a.p.until(`!document.querySelector('.ld-bigdie.live')`, 4000);
        continue;
      }
      // A choice is on the phone: the main screen lights up the same targets.
      const n = await a.p.eval(`document.querySelectorAll('.ld-choice').length`);
      await s.tv.until(`document.querySelectorAll('.ld-target').length === ${n}`, 4000);
      if (DOCS && !shots.tv && ((n > 1 && moves >= 5) || moves >= 14)) {
        shots.tv = true;
        await s.tv.eval(`window.couchlinkTheme.set('night')`);
        await shot(s.tv, `${DOCS}/tv-night.png`);
        await s.tv.eval(`window.couchlinkTheme.set('day')`);
        await shot(s.tv, `${DOCS}/tv-day.png`);
        await shot(a.p, `${DOCS}/phone-move.png`);
        await a.p.eval(`window.couchlinkTheme.set('night')`);
        await shot(a.p, `${DOCS}/phone-move-night.png`);
        await a.p.eval(`window.couchlinkTheme.set('day')`);
        const other = s.phones.find((x) => x !== a.p);
        await shot(other, `${DOCS}/phone-wait.png`);
        log('screenshots taken');
      }
      // Prefer knocking someone out, like a real player would.
      const cap = await a.p.eval(`!!document.querySelector('.ld-choice.cap')`);
      const before = await s.tv.eval(`document.querySelector('.ld-story .sub').textContent`);
      await a.p.click(cap ? '.ld-choice.cap' : '.ld-choice');
      moves++;
      if (cap) {
        captures++;
        await s.tv.until(`!!document.querySelector('.ld-moment.knock:not([hidden])')`, 8000);
        log('knock-out shown on the main screen');
      }
      await s.tv.until(`document.querySelector('.ld-story .sub').textContent !== ${JSON.stringify(before)}`, 8000);
      await a.p.until(`!document.querySelector('.ld-choice')`, 4000);
      await tvClean(s);
    }
    log(`${rolls} rolls, ${moves} moves, ${captures} knock-outs`);
    assert.ok(rolls >= 8, 'several real rolls');
    assert.ok(moves >= 4, 'several real moves');
    // Pawns left their yards on the main screen.
    const out = await s.tv.eval(`[...document.querySelectorAll('.ld-pips i.run, .ld-pips i.home')].length`);
    assert.ok(out >= 1, 'pawns on the board');

    if (DOCS) {
      const a = await waitActor(s, s.phones);
      if (a?.what === 'roll') await shot(a.p, `${DOCS}/phone-roll.png`);
    }
    assert.deepEqual(errorsOf(s), [], 'no page errors');
    console.log('three phones: ok');
  } finally {
    await s.close();
  }
}

// 2. Single player: one phone adds two bots and plays against them.
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="ludo"]:not([disabled])');
    await s.tv.until(`document.querySelectorAll('.ld-bot').length === 2`, 10000);
    const bots = await s.tv.eval(`[...document.querySelectorAll('.ld-row b')].filter((b) => b.querySelector('.ld-bot')).map((b) => b.firstChild.textContent.trim())`);
    assert.equal(bots.length, 2);
    let mine = 0;
    const botSeen = new Set();
    for (let step = 0; step < 60 && (mine < 6 || botSeen.size < 2); step++) {
      const a = await waitActor(s, [ann], 40000);
      if (!a) break;
      await a.p.click(a.what === 'move' ? '.ld-choice' : '.ld-bigdie.live');
      mine++;
      await a.p.until(`!document.querySelector('.ld-bigdie.live, .ld-choice')`, 4000);
      // Watch the bots' turns go by on the main screen until Ann can act again.
      const end = Date.now() + 40000;
      while (Date.now() < end && !(await ann.eval(`!!document.querySelector('.ld-bigdie.live, .ld-choice')`))) {
        const t = await s.tv.eval(`document.querySelector('.ld-story .title')?.textContent || ''`);
        for (const b of bots) if (t.includes(b)) botSeen.add(b);
        if (await s.tv.eval(`!!document.querySelector('.ld-winner')`)) break;
        await s.sleep(120);
      }
    }
    log('bots seen playing:', [...botSeen].join(', '));
    assert.ok(mine >= 6, 'Ann played several turns');
    assert.equal(botSeen.size, 2, 'both bots took turns');
    assert.deepEqual(errorsOf(s), [], 'no page errors');
    console.log('single player vs bots: ok');
  } finally {
    await s.close();
  }
}
console.log('ludo e2e: ok');
