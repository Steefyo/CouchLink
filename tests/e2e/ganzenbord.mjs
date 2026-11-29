// Plays Ganzenbord through real TV and phone tabs.
//   node tests/e2e/ganzenbord.mjs                # check
//   node tests/e2e/ganzenbord.mjs --screenshots  # also refresh docs/games/ganzenbord/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/ganzenbord' : null;
const log = (...a) => console.log('  ', ...a);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

async function shot(tab, file) {
  await tab.send('Page.bringToFront');
  await tab.shot(file);
}

// The phone whose dice are live (its owner's turn, table idle).
async function roller(s) {
  for (const p of s.phones) {
    if (await p.eval(`!!document.querySelector('.gz-bigdice.live')`)) return p;
  }
  return null;
}
async function waitRoller(s, ms = 30000) {
  const end = Date.now() + ms;
  for (;;) {
    const p = await roller(s);
    if (p) return p;
    if (await s.tv.eval(`!!document.querySelector('.gz-winner')`)) return null;
    if (Date.now() > end) throw new Error('nobody can roll\n' + s.logs());
    await s.sleep(150);
  }
}
async function tvClean(s) {
  // The TV never shows a phone's controls or previews.
  const leak = await s.tv.eval(`!!document.querySelector('.gz-chips, .gz-bigdice, [data-a="roll"], .gz-rules, [data-a="start"]')`);
  assert.equal(leak, false, 'TV shows phone-only controls');
}

// ---------------------------------------------------------- 1. three phones
{
  const s = await startSession({ players: 3, game: 'ganzenbord' });
  try {
    const [ann, ben] = s.phones;
    await ann.until(`document.querySelector('[data-a="start"]')`);
    assert.equal(await ben.eval(`!!document.querySelector('[data-a="start"]')`), false, 'only the host starts');
    assert.ok(await ann.eval(`document.querySelectorAll('.gz-rules li').length >= 8`), 'the phone lists the special squares');
    assert.ok(await s.tv.eval(`document.querySelectorAll('.gz-cell').length === 63`), '62 squares and the finish');
    await tvClean(s);
    await ann.click('[data-a="start"]');

    let rolls = 0, moments = 0, captured = false;
    for (let turn = 0; turn < 40 && rolls < 30; turn++) {
      const p = await waitRoller(s);
      if (!p) break;
      const chips = await p.eval(`document.querySelectorAll('.gz-chip').length`);
      assert.equal(chips, 11, 'a preview for every total 2..12');
      const before = await s.tv.eval(`document.querySelector('.gz-story .title').textContent`);
      await p.click('.gz-bigdice.live');
      rolls++;
      if (process.env.GZ_DEBUG) log('roll', rolls, new Date().toISOString().slice(11, 19));
      await s.tv.until(`document.querySelector('.gz-story .title').textContent !== ${JSON.stringify(before)}`, 10000);
      // Watch the throw play out, looking for a big moment.
      const m = await s.tv.eval(`new Promise((done) => {
        const t0 = Date.now();
        const i = setInterval(() => {
          const el = document.querySelector('.gz-moment:not([hidden])');
          const k = el ? el.className + ' ' + el.textContent : '';
          const idle = /turn|wins/.test(document.querySelector('.gz-story .title')?.textContent || '');
          if (k || idle || Date.now() - t0 > 15000) { clearInterval(i); done(k); }
        }, 25);
      })`);
      if (m) {
        moments++;
        log('moment:', m.replace(/\s+/g, ' ').trim());
        if (DOCS && !captured && rolls >= 4) {
          captured = true;
          await s.tv.eval(`window.couchlinkTheme.set('night')`);
          await shot(s.tv, `${DOCS}/tv-night.png`);
          await s.tv.eval(`window.couchlinkTheme.set('day')`);
          await shot(s.tv, `${DOCS}/tv-day.png`);
        }
      }
      await tvClean(s);
      if (rolls >= 12 && (captured || !DOCS)) break;
    }
    log(`${rolls} rolls, ${moments} big moments`);
    assert.ok(rolls >= 8, 'several real turns were played');
    const positions = await s.tv.eval(`[...document.querySelectorAll('.gz-pos')].map((x) => x.textContent)`);
    log('positions on the TV:', positions.join(', '));
    assert.ok(positions.some((x) => x !== 'start'));
    assert.ok(await s.tv.eval(`document.querySelectorAll('.gz-log li').length >= 1`), 'the TV logs the throws');

    if (DOCS) {
      const p = await waitRoller(s);
      if (!captured) {
        await s.theme('night');
        await shot(s.tv, `${DOCS}/tv-night.png`);
        await s.theme('day');
        await shot(s.tv, `${DOCS}/tv-day.png`);
      }
      if (p) {
        await shot(p, `${DOCS}/phone-roll.png`);
        const other = s.phones.find((x) => x !== p);
        await shot(other, `${DOCS}/phone-wait.png`);
        await p.eval(`window.couchlinkTheme.set('night')`);
        await s.sleep(250);
        await shot(p, `${DOCS}/phone-roll-night.png`);
        await p.eval(`window.couchlinkTheme.set('day')`);
      }
    }
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}

// ------------------------------------------------- 2. one phone and two bots
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="ganzenbord"]:not([disabled])');
    await s.tv.until(`document.getElementById('table')`);
    await ann.click('[data-a="start"]');
    assert.ok(await s.tv.eval(`document.querySelectorAll('.gz-row').length === 3`));
    assert.ok(await s.tv.eval(`[...document.querySelectorAll('.gz-row b')].filter((b) => b.textContent.includes('🤖')).length === 2`), 'bot seats are marked');
    let mine = 0;
    const until = Date.now() + 120000;
    while (Date.now() < until && mine < 2) {
      if (await s.tv.eval(`!!document.querySelector('.gz-winner')`)) break;
      if (await ann.eval(`!!document.querySelector('.gz-bigdice.live')`)) {
        await ann.click('.gz-bigdice.live');
        mine++;
        continue;
      }
      await s.sleep(300);
    }
    await s.tv.until(`[...document.querySelectorAll('.gz-log li')].some((li) => li.textContent.includes('🤖'))`, 30000);
    log(`single player: Ann rolled ${mine} times, the bots answered`);
    assert.ok(mine >= 2 || await s.tv.eval(`!!document.querySelector('.gz-winner')`));
    await tvClean(s);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}

console.log('ganzenbord e2e: ok');
