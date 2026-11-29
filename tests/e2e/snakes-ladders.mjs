// Plays Snakes & Ladders through real TV and phone tabs.
//   node tests/e2e/snakes-ladders.mjs                # check
//   node tests/e2e/snakes-ladders.mjs --screenshots  # also refresh docs/games/snakes-ladders/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/snakes-ladders' : null;
const s = await startSession({ players: 3, game: 'snakes-ladders' });
const log = (...a) => console.log('  ', ...a);
// Brings the tab to the front first: a headless background tab may never
// paint, and its screenshot would wait forever.
async function shot(tab, file) {
  await tab.send('Page.bringToFront');
  await tab.shot(file);
}

// The phone whose die is live (its owner's turn, table idle).
async function roller() {
  for (const p of s.phones) {
    if (await p.eval(`!!document.querySelector('.sl-bigdie.live')`)) return p;
  }
  return null;
}
async function waitRoller(ms = 20000) {
  const end = Date.now() + ms;
  for (;;) {
    const p = await roller();
    if (p) return p;
    if (await s.tv.eval(`!!document.querySelector('.sl-winner')`)) return null;
    if (Date.now() > end) throw new Error('nobody can roll\n' + s.logs());
    await s.sleep(150);
  }
}
const tvClean = async () => {
  // The main screen never shows a phone's private controls.
  const leak = await s.tv.eval(`!!document.querySelector('.sl-chips, .sl-bigdie, [data-a="roll"], .sl-opts')`);
  assert.equal(leak, false, 'TV shows phone-only controls');
};

try {
  const [ann, ben] = s.phones;
  // Options: only the host (Ann) gets live controls.
  await ann.until(`document.querySelector('.sl-opts')`);
  assert.equal(await ben.eval(`document.querySelectorAll('.sl-seg button:not([disabled])').length`), 0);
  await ann.click('[data-k="tokens"][data-v="2"]');
  await ann.until(`document.querySelector('[data-k="tokens"][data-v="2"].on')`);
  await ann.click('[data-k="density"][data-v="8"]');
  await ann.until(`document.querySelector('[data-k="density"][data-v="8"].on')`);
  await s.tv.until(`document.querySelectorAll('.sl-tokens')[0].textContent.length >= 2`);
  await ann.click('[data-a="start"]');
  await tvClean();

  // Real turns: whoever's die is live taps it.
  let moments = 0, captured = false, rolls = 0, scrambled = false;
  for (let turn = 0; turn < 40 && rolls < 40; turn++) {
    const p = await waitRoller();
    if (!p) break;
    const before = await s.tv.eval(`document.querySelector('.sl-story .title').textContent`);
    if (!scrambled && turn === 3) {
      await p.click('[data-a="scramble"]:not([disabled])');
      scrambled = true;
      await s.tv.until(`document.querySelector('.sl-moment.scramble:not([hidden])')`, 5000);
      log('scramble shown on the main screen');
    } else {
      await p.click('.sl-bigdie.live');
    }
    rolls++;
    await s.tv.until(`document.querySelector('.sl-story .title').textContent !== ${JSON.stringify(before)}`);
    await p.until(`document.querySelector('.sl-die.tumble') || !document.querySelector('.sl-bigdie.live')`);
    // Watch this roll play out on the main screen, looking for a snake or ladder.
    const m = await s.tv.eval(`new Promise((done) => {
      const t0 = Date.now();
      const i = setInterval(() => {
        const el = document.querySelector('.sl-moment:not([hidden])');
        const k = el && /snake|ladder/.test(el.className) ? el.className : '';
        const idle = /turn|rolls again|wins/.test(document.querySelector('.sl-story .title')?.textContent || '');
        if (k || idle || Date.now() - t0 > 9000) { clearInterval(i); done(k); }
      }, 25);
    })`);
    if (m) {
      moments++;
      if (DOCS && !captured && rolls >= 5) {
        captured = true;
        await s.tv.eval(`window.couchlinkTheme.set('night')`);
        await shot(s.tv, `${DOCS}/tv-night.png`);
        await s.tv.eval(`window.couchlinkTheme.set('day')`);
        await shot(s.tv, `${DOCS}/tv-day.png`);
        log('captured a', m);
      }
    }
    await tvClean();
    if (captured && rolls >= 10) break;
  }
  log(`${rolls} rolls, ${moments} snake/ladder moments`);
  assert.ok(rolls >= 8, 'several real turns were played');

  // The table reflects the moves.
  const positions = await s.tv.eval(`[...document.querySelectorAll('.sl-pos')].map((x) => x.textContent)`);
  log('positions on the main screen:', positions.join(', '));
  assert.ok(positions.some((x) => x !== 'start'));

  if (DOCS) {
    const p = await waitRoller();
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
      await s.sleep(200);
      await shot(p, `${DOCS}/phone-roll-night.png`);
      await p.eval(`window.couchlinkTheme.set('day')`);
    }
  }

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('snakes-ladders e2e: ok');
} finally {
  await s.close();
}
