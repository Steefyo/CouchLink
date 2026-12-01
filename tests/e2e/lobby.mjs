// Screenshots the main screen lobby and the phone's join and lobby screens,
// and checks that the main screen lobby fits without scrolling.
//   node tests/e2e/lobby.mjs [--screenshots]   (docs/lobby/ with the flag, else tests/e2e/out/)
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const OUT = process.argv.includes('--screenshots') ? 'docs/lobby' : 'tests/e2e/out/lobby';
const fits = (tab) => tab.eval(`(() => {
  const r = document.documentElement;
  const out = [...document.querySelectorAll('.lb-tile, .lb-seat, .lb-hero, .lb-join')].filter((e) => e.getBoundingClientRect().bottom > innerHeight + 1);
  return r.scrollHeight <= innerHeight + 1 && r.scrollWidth <= innerWidth + 1 && !out.length;
})()`);
const size = (tab, width, height) => tab.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });

// An empty table: the big join card.
{
  const s = await startSession({ players: 0 });
  try {
    for (const mode of ['night', 'day']) {
      await s.theme(mode);
      await s.sleep(600);
      await s.tv.shot(`${OUT}/tv-empty-${mode}.png`);
    }
    assert.ok(await fits(s.tv), 'empty lobby fits 1280×720');
  } finally {
    await s.close();
  }
}

const s = await startSession({ players: 3 });
try {
  // A fresh phone tab that has not joined yet shows the join form.
  const extra = await s.openPhone({ join: false });
  await extra.until(`document.querySelector('form [name=name]')`);
  await s.phones[0].click('[data-addbot]');
  await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
  // Every game, ten seats, no scrolling.
  assert.equal(await s.tv.eval(`document.querySelectorAll('.lb-seat').length`), 10);
  assert.ok(await s.tv.eval(`document.querySelectorAll('.lb-tile').length >= 50`), 'every game shows');
  assert.ok(await fits(s.tv), 'lobby fits 1280×720');
  await s.phones[0].click('[data-open="catan"]');
  await s.tv.until(`document.querySelector('[data-hero="catan"]')`);
  for (const mode of ['night', 'day']) {
    await s.theme(mode);
    await s.sleep(1600); // the seat pop and the preview screenshot settle
    await s.tv.shot(`${OUT}/tv-${mode}.png`);
    await s.phones[0].shot(`${OUT}/phone-detail-${mode}.png`);
    await s.phones[1].shot(`${OUT}/phone-wait-${mode}.png`);
    await extra.shot(`${OUT}/phone-join-${mode}.png`);
  }
  await s.phones[0].click('.pl-sheet [data-close]');
  for (const mode of ['night', 'day']) {
    await s.theme(mode);
    await s.phones[0].eval(`window.scrollTo(0, 0)`);
    await s.phones[0].shot(`${OUT}/phone-lead-${mode}.png`);
    await s.phones[0].eval(`window.scrollTo(0, document.querySelector('.pl-picker').offsetTop - 64)`);
    await s.phones[0].shot(`${OUT}/phone-pick-${mode}.png`);
  }
  // Big screens: the lobby scales with the screen.
  await size(s.tv, 1920, 1080);
  await s.sleep(500);
  assert.ok(await fits(s.tv), 'lobby fits 1920×1080');
  await s.tv.shot(`${OUT}/tv-1080-day.png`);
  // A category on its own gets bigger cards.
  await size(s.tv, 1280, 720);
  await s.tv.click('[data-tab="party"]');
  await s.tv.until(`document.querySelector('.lb-grid.roomy, .lb-grid.mid')`);
  assert.ok(await fits(s.tv), 'one category fits');
  await s.tv.shot(`${OUT}/tv-category-day.png`);
  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('lobby e2e: ok');
} finally {
  await s.close();
}
