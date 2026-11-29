// Plays Horse Race through real main-screen and phone tabs: the host picks
// three races, three phones roll by tapping their dice through the
// scratching and into the race, and the main screen never shows anyone's
// tickets, only counts. Then the saved table is fast-forwarded so the next
// roll wins: photo finish, payouts per ticket, Next race. Finally one phone
// plays a few turns with two bots.
//   node tests/e2e/horse-race.mjs                # check
//   node tests/e2e/horse-race.mjs --screenshots  # also refresh docs/games/horse-race/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/horse-race' : null;
const log = (...a) => console.log('  ', ...a);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
const state = (s) => s.tv.eval(`JSON.parse(sessionStorage.getItem('couchlink-host'))`);

async function shot(tab, file) {
  await tab.send('Page.bringToFront');
  await tab.shot(file);
}

// Headless browsers on a busy machine can freeze inside Web Audio, so the
// play-through runs muted (sound is a per-device setting).
const mute = (s) => s.tv.eval(`localStorage.setItem('couchlink-sound', 'off')`);

async function roller(phones) {
  for (const p of phones) if (await p.eval(`!!document.querySelector('.hr-bigdice.live')`)) return p;
  return null;
}

/** The main screen shows ticket counts, never the cards themselves. */
async function noLeak(s) {
  const leak = await s.tv.eval(`!!document.querySelector('.hr-card, .hr-tickets, .hr-bigdice, [data-a]')`);
  assert.equal(leak, false, 'the main screen shows phone-only things');
  const st = await state(s);
  const g = st.game;
  if (!g?.seats) return;
  const counts = await s.tv.eval(`[...document.querySelectorAll('.hr-row')].map((r) => [r.dataset.pid, +r.querySelector('.tk').textContent.replace(/\\D/g, '')])`);
  // When the table is idle, counts match the real hands.
  const idle = await s.tv.eval(`/roll$/.test(document.querySelector('.hr-story .title')?.textContent || '')`);
  if (idle) for (const [pid, n] of counts) assert.equal(n, g.seats[pid].tickets.length, 'ticket count on the main screen');
}

// 1. Three phones roll by hand.
{
  const s = await startSession({ players: 3 });
  try {
    await mute(s);
    await s.phones[0].click('[data-start="horse-race"]:not([disabled])');
    const [ann, ben] = s.phones;
    await ann.until(`document.querySelector('.hr-seg')`);
    assert.equal(await ben.eval(`!!document.querySelector('[data-a="start"]')`), false, 'only the host starts');
    await ann.click('[data-races="3"]');
    await ann.until(`document.querySelector('[data-races="3"].on')`);
    await s.tv.until(`document.querySelector('.hr-foot')?.textContent.startsWith('3 races')`);
    if (DOCS) await shot(ann, `${DOCS}/phone-setup.png`);
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelectorAll('.hr-lane').length === 11`);
    await ann.until(`document.querySelectorAll('.hr-tick').length > 0`);
    await noLeak(s);

    const rollOnce = async () => {
      let p = null;
      const end = Date.now() + 20000;
      while (!(p = await roller(s.phones))) {
        if (Date.now() > end) throw new Error('nobody can roll\n' + s.logs());
        await s.sleep(150);
      }
      const before = (await state(s)).game.seq;
      await p.click('.hr-bigdice.live');
      // Right after the main screen reloads, a phone may tap before its link is back.
      if (!(await s.tv.until(`/rolling|wins|won/.test(document.querySelector('.hr-story .title').textContent)`, 5000).catch(() => false))) return rollOnce();
      await p.until(`document.querySelector('.hr-die.tumble') || !document.querySelector('.hr-bigdice.live')`);
      assert.ok((await state(s)).game.seq > before, 'the roll reached the main screen');
      await noLeak(s);
      return (await state(s)).game;
    };

    // Scratching, then the first steps of the race.
    let rolls = 0, g;
    do { g = await rollOnce(); rolls++; } while (rolls < 30 && !(g.phase === 'race' && rolls >= 11));
    log(`${rolls} rolls, scratched ${g.scratched.join(',')}, pot ${g.pot}`);
    assert.equal(g.scratched.length, 4, 'four horses were scratched by real rolls');
    if (DOCS) {
      await s.tv.until(`document.querySelector('.hr-horse.run')`, 4000).catch(() => {});
      await s.theme('night');
      await shot(s.tv, `${DOCS}/tv-night.png`);
      await s.theme('day');
      await shot(s.tv, `${DOCS}/tv-day.png`);
    }
    await s.tv.until(`/roll$/.test(document.querySelector('.hr-story .title').textContent)`, 10000);
    assert.equal(+(await s.tv.eval(`document.querySelector('.hr-pot b').textContent`)), (await state(s)).game.pot, 'pot on the main screen');
    if (DOCS) {
      const p = await roller(s.phones) || ann;
      await shot(p, `${DOCS}/phone-roll.png`);
      const other = s.phones.find((x) => x !== p);
      await shot(other, `${DOCS}/phone-tickets.png`);
      await other.eval(`window.couchlinkTheme.set('night')`);
      await s.sleep(200);
      await shot(other, `${DOCS}/phone-tickets-night.png`);
      await other.eval(`window.couchlinkTheme.set('day')`);
    }

    // Skip ahead: every running horse one step from home (the main screen reloads
    // its saved table), so the next running roll wins the race.
    await s.tv.eval(`(() => {
      const S = JSON.parse(sessionStorage.getItem('couchlink-host'));
      const g = S.game, LEN = [3, 6, 8, 11, 14, 17, 14, 11, 8, 6, 3];
      g.pos = g.pos.map((p, i) => (g.scratched.includes(i + 2) ? p : LEN[i] - 1));
      g.pot = Math.max(g.pot, 23);
      sessionStorage.setItem('couchlink-host', JSON.stringify(S));
      setTimeout(() => location.reload(), 50);
      return true;
    })()`);
    await s.sleep(1500);
    await s.tv.until(`document.querySelectorAll('.hr-lane').length === 11`, 15000);
    await mute(s);
    for (let k = 0; k < 12; k++) {
      g = await rollOnce();
      if (g.phase === 'result') break;
    }
    assert.equal(g.phase, 'result', 'a horse won');
    const win = g.history[0];
    log(`No. ${win.horse} wins a pot of ${win.pot}:`, win.payouts.map((p) => `${p.pid} +${p.amount}`).join(', '));
    assert.equal(win.payouts.reduce((a, p) => a + p.tickets, 0), 4, 'four winning tickets');
    await s.tv.until(`document.querySelector('.hr-photo.live .stamp')`, 10000);
    if (DOCS) {
      await s.sleep(1800);
      await shot(s.tv, 'tests/e2e/out/horse-race-photo-day.png');
      await s.theme('night');
      await shot(s.tv, 'tests/e2e/out/horse-race-photo-night.png');
      await s.theme('day');
    }
    await ann.until(`document.querySelector('[data-a="next"]:not([disabled])')`, 15000);
    if (DOCS) await shot(ann, 'tests/e2e/out/horse-race-phone-result.png');
    await ann.click('[data-a="next"]');
    await s.tv.until(`document.querySelector('.hr-foot').textContent.startsWith('Race 2')`, 10000);
    await noLeak(s);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('three phones: ok');
  } finally {
    await s.close();
  }
}

// 2. One phone and two bots, until a horse wins.
{
  const s = await startSession({ players: 1 });
  try {
    await mute(s);
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="horse-race"]:not([disabled])');
    await ann.click('[data-races="3"]');
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelectorAll('.hr-lane').length === 11`);
    assert.ok(await s.tv.eval(`[...document.querySelectorAll('.hr-row b')].filter((b) => b.textContent.includes('🤖')).length === 2`), 'bot seats are marked');
    // The bots roll on their own; Ann rolls when her dice light up.
    const end = Date.now() + 90000;
    let mine = 0, botRolls = 0;
    while (Date.now() < end && (mine < 2 || botRolls < 3)) {
      if (await ann.eval(`!!document.querySelector('.hr-bigdice.live')`)) { await ann.click('.hr-bigdice.live'); mine++; }
      const g = (await state(s)).game;
      const me = g.order[0];
      botRolls = g.log.filter((e) => e.type === 'roll' && e.by !== me).length;
      await s.sleep(300);
    }
    log(`Ann rolled ${mine} times, the bots ${botRolls}`);
    assert.ok(mine >= 2 && botRolls >= 3, 'bots and the phone take turns');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('single player with bots: ok');
  } finally {
    await s.close();
  }
}
console.log('horse-race e2e: ok');
