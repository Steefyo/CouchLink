// Plays Labyrinth through real TV and phone tabs, then one phone against bots.
//   node tests/e2e/labyrinth.mjs                # check
//   node tests/e2e/labyrinth.mjs --screenshots  # also refresh docs/games/labyrinth/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/labyrinth' : null;
const log = (...a) => console.log('  ', ...a);
const errorsOf = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

async function shot(tab, file) {
  await tab.send('Page.bringToFront');
  await tab.shot(file);
}

/** The phone that must act now: { p, what: 'push' | 'move' }, or null at game over. */
async function waitActor(s, phones, ms = 30000) {
  const end = Date.now() + ms;
  for (;;) {
    for (const p of phones) {
      const what = await p.eval(`document.querySelector('.lab-phone.pushing') ? 'push' : document.querySelector('.lab-phone.moving') ? 'move' : ''`);
      if (what) return { p, what };
    }
    if (await s.tv.eval(`!!document.querySelector('.lab-winner')`)) return null;
    if (Date.now() > end) throw new Error('nobody can act\n' + s.logs());
    await s.sleep(150);
  }
}

/** The main screen never shows a phone's secrets or controls. */
async function tvClean(s, phones) {
  const leak = await s.tv.eval(`!!document.querySelector('#table .lab-card, #table .goalt, #table .goalring, #table .lab-arrow, #table .reach')`);
  assert.equal(leak, false, 'main screen shows phone-only things');
  const tvText = await s.tv.eval(`document.getElementById('table').innerText`);
  for (const p of phones) {
    const target = await p.eval(`document.querySelector('.lab-card:not(.home) b')?.textContent || ''`);
    if (target) assert.ok(!tvText.includes(target), `main screen names a secret target (${target})`);
  }
}

/** Picks an arrow (one that brings the goal in reach if any of the first few does) and pushes. */
async function push(p) {
  await p.click('[data-a="cw"]');
  const n = await p.eval(`document.querySelectorAll('.lab-arrow:not([disabled])').length`);
  assert.equal(n >= 11, true, 'eleven or twelve arrows open');
  for (let i = 0; i < n; i++) {
    await p.eval(`document.querySelectorAll('.lab-arrow:not([disabled])')[${i}].click()`);
    await p.until(`document.querySelector('[data-a="push"]:not([disabled])')`, 3000);
    if (await p.eval(`!!document.querySelector('.lab-t.reach.goalt')`)) break;
  }
  const reach = await p.eval(`document.querySelectorAll('.lab-maze.phone .lab-t.reach').length`);
  assert.ok(reach >= 1, 'the preview shows where you could walk');
  await p.click('[data-a="push"]:not([disabled])');
}

/** Walks onto the goal when it is in reach, else somewhere else reachable, else stays. */
async function walk(p) {
  const target = await p.eval(`(() => {
    const goal = document.querySelector('.lab-t.reach.goalt')?.closest('.lab-t');
    const any = [...document.querySelectorAll('.lab-maze.phone .lab-t.reach')];
    const t = goal || any[any.length - 1];
    return t ? t.dataset.cell : null;
  })()`);
  if (target != null) {
    await p.click(`.lab-maze.phone .lab-t[data-cell="${target}"]`);
    if (await p.eval(`!!document.querySelector('[data-a="walk"]:not([disabled])')`)) {
      await p.click('[data-a="walk"]:not([disabled])');
      return;
    }
  }
  await p.click('[data-a="stay"]');
}

// 1. Three phones play real turns by tapping.
{
  const s = await startSession({ players: 3, game: 'labyrinth' });
  try {
    await s.tv.until(`document.querySelectorAll('.lab-tv .lab-t').length === 49`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.lab-tv .lab-tok').length`), 3, 'three tokens');
    assert.equal(await s.tv.eval(`document.querySelectorAll('.lab-tv .lab-mark').length`), 12, 'twelve entry points');
    await tvClean(s, s.phones);
    const [ann, ben] = s.phones;
    assert.ok(await ann.eval(`!!document.querySelector('.lab-phone.pushing')`), 'Ann pushes first');
    assert.ok(await ben.eval(`!document.querySelector('.lab-phone.pushing')`), 'Ben waits');
    // Every phone has its own secret treasure.
    for (const p of s.phones) assert.ok(await p.eval(`!!document.querySelector('.lab-card b')?.textContent`), 'a secret target');

    let pushes = 0, walks = 0, shots = false;
    for (let step = 0; step < 60 && (walks < 9 || (DOCS && !shots)); step++) {
      const a = await waitActor(s, s.phones);
      if (!a) break;
      if (a.what === 'push') {
        if (DOCS && !shots && walks >= 12) {
          // Mid-game: an arrow picked on the phone shows the preview.
          await a.p.eval(`document.querySelectorAll('.lab-arrow:not([disabled])')[3].click()`);
          await a.p.until(`document.querySelector('[data-a="push"]:not([disabled])')`, 3000);
          await shot(a.p, `${DOCS}/phone-push.png`);
          await s.tv.until(`!document.querySelector('.lab-moment')`, 6000);
          await s.theme('night');
          await shot(s.tv, `${DOCS}/tv-night.png`);
          const other = s.phones.find((x) => x !== a.p);
          await shot(other, `${DOCS}/phone-wait-night.png`);
          await s.theme('day');
          await shot(s.tv, `${DOCS}/tv-day.png`);
          shots = true;
          log('screenshots taken');
        }
        const before = await s.tv.eval(`document.querySelectorAll('.lab-log li').length + ':' + document.querySelector('.lab-story .sub').textContent`);
        await push(a.p);
        pushes++;
        await s.tv.until(`!!document.querySelector('.lab-t.slide') || document.querySelectorAll('.lab-log li').length + ':' + document.querySelector('.lab-story .sub').textContent !== ${JSON.stringify(before)}`, 8000);
        await a.p.until(`document.querySelector('.lab-phone.moving')`, 5000);
      } else {
        const reach = await a.p.eval(`document.querySelectorAll('.lab-maze.phone .lab-t.reach').length`);
        assert.ok(reach >= 1, 'reachable squares highlighted');
        if (DOCS && walks === 3) {
          await a.p.eval(`document.querySelectorAll('.lab-maze.phone .lab-t.reach')[0].click()`);
          await s.sleep(200);
          await shot(a.p, `${DOCS}/phone-walk.png`);
        }
        await walk(a.p);
        walks++;
        await a.p.until(`!document.querySelector('.lab-phone.moving')`, 5000);
      }
      await tvClean(s, s.phones);
    }
    log(`${pushes} pushes, ${walks} walks`);
    assert.ok(pushes >= 8 && walks >= 8, 'several real turns');
    const logRows = await s.tv.eval(`document.querySelectorAll('.lab-log li').length`);
    assert.ok(logRows >= 1, 'turns show up on the main screen');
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
    await ann.click('[data-start="labyrinth"]:not([disabled])');
    await s.tv.until(`document.querySelectorAll('.lab-row .lab-bot').length === 2`, 10000);
    const bots = await s.tv.eval(`[...document.querySelectorAll('.lab-row b')].filter((b) => b.querySelector('.lab-bot')).map((b) => b.firstChild.textContent.trim())`);
    assert.equal(bots.length, 2);
    let mine = 0;
    const botSeen = new Set();
    for (let step = 0; step < 30 && (mine < 6 || botSeen.size < 2); step++) {
      const a = await waitActor(s, [ann], 40000);
      if (!a) break;
      if (a.what === 'push') await push(ann); else await walk(ann);
      mine++;
      await ann.until(`!document.querySelector('.lab-phone.${a.what === 'push' ? 'pushing' : 'moving'}')`, 5000);
      // Watch the bots' turns go by on the main screen until Ann can act again.
      const end = Date.now() + 40000;
      while (Date.now() < end && !(await ann.eval(`!!document.querySelector('.lab-phone.pushing, .lab-phone.moving')`))) {
        const t = await s.tv.eval(`document.querySelector('.lab-story .title')?.textContent || ''`);
        for (const b of bots) if (t.includes(b)) botSeen.add(b);
        if (await s.tv.eval(`!!document.querySelector('.lab-winner')`)) break;
        await s.sleep(150);
      }
      await tvClean(s, [ann]);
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
console.log('labyrinth e2e: ok');
