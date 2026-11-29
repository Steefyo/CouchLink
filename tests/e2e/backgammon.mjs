// Plays Backgammon through real TV and phone tabs, then one phone against a bot.
//   node tests/e2e/backgammon.mjs                # check
//   node tests/e2e/backgammon.mjs --screenshots  # also refresh docs/games/backgammon/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/backgammon' : null;
const log = (...a) => console.log('  ', ...a);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

// The board is SVG: dispatch the click instead of calling .click().
async function tap(tab, selector, ms = 8000) {
  const sel = JSON.stringify(selector);
  await tab.until(`document.querySelector(${sel})`, ms);
  await tab.eval(`document.querySelector(${sel}).dispatchEvent(new MouseEvent('click', { bubbles: true }))`);
  await new Promise((r) => setTimeout(r, 150));
}
async function shot(tab, file) {
  await tab.send('Page.bringToFront');
  await tab.shot(file);
}
const has = (tab, sel) => tab.eval(`!!document.querySelector(${JSON.stringify(sel)})`);

/** Rolls the opening on every phone that still has to, until someone starts. */
async function opening(s, phones) {
  for (let k = 0; k < 20; k++) {
    if (await s.tv.eval(`!/Opening roll/.test(document.querySelector('.bg-story .kick')?.textContent || '')`)) return;
    for (const p of phones) if (await has(p, '.bg-cup.live[data-a="roll"]')) await tap(p, '.bg-cup.live[data-a="roll"]');
    await s.sleep(400);
  }
  throw new Error('the opening roll never ended\n' + s.logs());
}

/** Plays one checker step on phone p: pick a lit checker, then a lit destination. */
async function step(p) {
  await p.until(`document.querySelector('.bg-row.src, .bg-barstrip.src')`, 8000);
  if (!(await has(p, '.bg-row.dst, .bg-offtray.dst'))) await tap(p, '.bg-row.src, .bg-barstrip.src');
  const used = `document.querySelectorAll('.bg-ph-head .bg-die.used').length`;
  const before = await p.eval(used);
  await tap(p, '.bg-row.dst, .bg-offtray.dst');
  await p.until(`${used} !== ${before}`, 8000);
}

/** The phone whose turn it is now (rolling or moving), or null. */
async function mover(phones) {
  for (const p of phones) {
    if (await has(p, '[data-a="roll"].btn, [data-a="confirm"]')) return p;
  }
  return null;
}

// ------------------------------------------------- 1. two phones, real taps

{
  const s = await startSession({ players: 2, game: 'backgammon' });
  try {
    const [ann, ben] = s.phones;
    // Only the host picks the match.
    await ann.until(`document.querySelector('.bg-seg')`);
    assert.equal(await ben.eval(`document.querySelectorAll('.bg-seg button:not([disabled])').length`), 0);
    await ann.click('[data-m="3"]');
    await ann.until(`document.querySelector('[data-m="3"].on')`);
    await s.tv.until(`/Match to 3/.test(document.body.innerText)`);
    await ann.click('[data-a="start"]');
    await opening(s, s.phones);
    log('opening roll done');

    let turns = 0, undone = false, doubled = false, captured = false, hits = 0;
    for (let k = 0; k < 60 && turns < 10; k++) {
      const p = await mover(s.phones);
      if (!p) { await s.sleep(250); continue; }
      const other = p === ann ? ben : ann;
      if (await has(p, '[data-a="roll"].btn')) {
        // Once in the game, offer the cube; the other phone takes it privately.
        if (!doubled && turns >= 3 && (await has(p, '[data-a="double"]'))) {
          await p.click('[data-a="double"]');
          await other.until(`document.querySelector('[data-a="take"]')`, 8000);
          assert.equal(await has(p, '[data-a="take"]'), false, 'only the other phone answers');
          await s.tv.until(`document.querySelector('.bg-card.offer')`);
          if (DOCS) await shot(other, `${DOCS}/phone-double.png`);
          await other.click('[data-a="take"]');
          await s.tv.until(`document.querySelector('.bg-cube.up text')?.textContent === '2'`);
          doubled = true;
          log('double offered and taken');
        }
        await p.click('[data-a="roll"].btn');
        await p.until(`document.querySelector('[data-a="confirm"]') || !document.querySelector('[data-a="roll"].btn')`, 8000);
        continue;
      }
      // Moving: step until the turn is complete, with one undo along the way.
      for (let n = 0; n < 6 && !(await has(p, '[data-a="confirm"]:not([disabled])')); n++) {
        if (!(await has(p, '.bg-row.src, .bg-barstrip.src'))) { await s.sleep(300); continue; }
        await step(p);
        if (!undone) {
          await p.click('[data-a="undo"]:not([disabled])');
          await p.until(`document.querySelector('[data-a="undo"][disabled]')`);
          undone = true;
          log('undo works');
        }
        if (DOCS && !captured && turns >= 4 && (await has(p, '.bg-row.src'))) {
          // Pick a checker so the shot shows its destinations.
          if (!(await has(p, '.bg-row.dst'))) await tap(p, '.bg-row.src');
          if (await has(p, '.bg-row.dst')) {
            captured = true;
            await s.sleep(600);
            await s.theme('night');
            await shot(s.tv, `${DOCS}/tv-night.png`);
            await shot(p, `${DOCS}/phone-move-night.png`);
            await s.theme('day');
            await shot(s.tv, `${DOCS}/tv-day.png`);
            await shot(p, `${DOCS}/phone-move.png`);
          }
        }
      }
      hits = await s.tv.eval(`document.querySelectorAll('.bg-log li').length`);
      await p.click('[data-a="confirm"]:not([disabled])');
      turns++;
      // The main screen never shows a phone's controls.
      assert.equal(await has(s.tv, '.bg-psvg, [data-a], .bg-offer-card'), false, 'TV shows phone-only controls');
    }
    log(`${turns} turns played`);
    assert.ok(turns >= 8, 'several real turns were played');
    assert.ok(doubled, 'the cube was offered and taken');
    const pips = await s.tv.eval(`[...document.querySelectorAll('.bg-pcard .stats div:first-child b')].map((x) => +x.textContent)`);
    log('pips on the main screen:', pips.join(', '), `· ${hits} log rows`);
    assert.ok(pips.some((x) => x !== 167), 'checkers moved');
    if (DOCS) {
      const p = await mover(s.phones);
      if (p && (await has(p, '[data-a="roll"].btn'))) await shot(p, `${DOCS}/phone-roll.png`);
    }
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}

// ------------------------------------------------- 2. one phone against a bot

{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
    await ann.click('[data-start="backgammon"]:not([disabled])');
    await ann.click('[data-m="0"]');
    await ann.until(`document.querySelector('[data-m="0"].on')`);
    await ann.click('[data-a="start"]');
    const bot = await s.tv.eval(`document.querySelectorAll('.bg-pcard')[0].querySelector('.nm b').textContent`);
    assert.ok(await has(s.tv, '.bg-bot'), 'the bot seat is marked');
    await opening(s, [ann]);
    // Ann plays her turns; the bot answers by itself.
    let mine = 0;
    const until = Date.now() + 150000;
    while (Date.now() < until && mine < 3) {
      if (await has(ann, '[data-a="roll"].btn')) {
        await ann.click('[data-a="roll"].btn');
        continue;
      }
      if (await has(ann, '[data-a="confirm"]')) {
        for (let n = 0; n < 6 && !(await has(ann, '[data-a="confirm"]:not([disabled])')); n++) {
          if (await has(ann, '.bg-row.src, .bg-barstrip.src')) await step(ann);
          else await s.sleep(300);
        }
        await ann.click('[data-a="confirm"]:not([disabled])');
        mine++;
        continue;
      }
      await s.sleep(400);
    }
    await s.tv.until(`[...document.querySelectorAll('.bg-log li')].some((li) => li.textContent.includes(${JSON.stringify(bot)}))`, 20000);
    log(`single player: Ann played ${mine} turns against ${bot}`);
    assert.ok(mine >= 3);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}

console.log('backgammon e2e: ok');
