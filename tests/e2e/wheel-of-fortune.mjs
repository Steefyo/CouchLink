// Plays Wheel of Fortune through real main-screen and phone tabs: three phones spin
// the wheel, call consonants on their keyboards, buy a vowel, try a wrong
// solve and a right one, play the rounds out and the bonus round. The main
// screen never shows a letter that wasn't called. Then one phone plays with
// two bots, and one phone sends its own puzzles.
//   node tests/e2e/wheel-of-fortune.mjs                # check
//   node tests/e2e/wheel-of-fortune.mjs --screenshots  # also refresh docs/games/wheel-of-fortune/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/wheel-of-fortune' : null;
const log = (...a) => console.log('  ', ...a);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
const LONG = 30000;

const hostState = (s) => s.tv.eval(`JSON.parse(sessionStorage.getItem('couchlink-host')).game`);
/** The answer, worked out on the main screen's own rules (never shown there). */
const secretOf = (s) => s.tv.eval(`import('./js/logic.js').then((m) => {
  const st = JSON.parse(sessionStorage.getItem('couchlink-host')).game;
  return m.logicFor('wheel-of-fortune').publicView({ ...st, phase: 'solved' }).solution;
})`);

async function shot(tab, file) {
  await tab.send('Page.bringToFront');
  await tab.shot(file);
}

/** Nothing on the main screen or any phone gives away an uncalled letter. */
async function noLeak(s) {
  const st = await hostState(s);
  if (st.phase !== 'turn' && st.phase !== 'call' && !st.phase.startsWith('bonus')) return;
  const secret = await secretOf(s);
  const called = st.called;
  const hiddenWords = secret.split(' ').filter((w) => w.length >= 4 && [...w].some((c) => /[A-Z]/.test(c) && !called.includes(c)));
  const strip = (root) => `(() => { const c = ${root}.cloneNode(true); c.querySelectorAll('.wf-tries, .wf-banner').forEach((x) => x.remove()); return c.textContent; })()`;
  const tvText = await s.tv.eval(strip(`document.getElementById('table')`));
  for (const w of hiddenWords) assert.ok(!tvText.includes(w), `the main screen shows ${w}`);
  const tiles = await s.tv.eval(`[...document.querySelectorAll('.wf-main .wf-cell.shown')].map((t) => t.textContent).join('')`);
  for (const c of tiles) assert.ok(called.includes(c), `main screen tile ${c} was never called`);
  for (const p of s.phones) {
    const t = await p.eval(strip('document.body'));
    for (const w of hiddenWords) assert.ok(!t.includes(w), `${p.label} shows ${w}`);
    const typed = await p.eval(`!!document.querySelector('.wf-cell.typed')`);
    if (!typed) {
      const pt = await p.eval(`[...document.querySelectorAll('.wf-cell.shown')].map((t) => t.textContent).join('')`);
      for (const c of pt) assert.ok(called.includes(c), `${p.label} tile ${c} was never called`);
    }
  }
}

/** The phone whose turn it is (its seat is the one on turn in the rules). */
async function onTurn(s, names) {
  const st = await hostState(s);
  const pid = st.phase.startsWith('bonus') ? st.bonus.pid : st.order[st.turn];
  return s.phones[names.indexOf(pid)];
}

/** Waits for the wheel to stop on the main screen and the phones to settle. */
async function settle(s) {
  await s.sleep(300);
  await s.tv.until(`!document.querySelector('.wf-wheel.spinning')`, LONG);
  await s.sleep(400);
}

/** Fills the blanks on a phone's solve screen with `answer`'s hidden letters and solves. */
async function typeSolve(s, phone, answer, called) {
  const letters = [...answer.replace(/[^A-Z]/g, '')].filter((c) => !called.includes(c));
  for (const l of letters) await phone.click(`.wf-k[data-k="${l}"]:not([disabled])`);
  await phone.until(`document.querySelector('[data-a="solve"]:not([disabled])')`);
  await phone.click('[data-a="solve"]');
}

// 1. Three phones.
{
  const s = await startSession({ players: 3, game: 'wheel-of-fortune' });
  try {
    const [ann, ben, cas] = s.phones;
    await s.tv.until(`document.querySelector('.wf-logo')`);
    assert.equal(await ben.eval(`!!document.querySelector('[data-a="start"]')`), false, 'only the host sets up');
    await ann.click('[data-rounds="3"]');
    await ann.click('[data-bonus="1"]');
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelector('.wf-board')`);
    const S0 = JSON.parse(await s.tv.eval(`sessionStorage.getItem('couchlink-host')`));
    const names = S0.game.order; // pids in seat order: Ann, Ben, Cas
    await noLeak(s);
    const secret = await secretOf(s);
    log('puzzle 1 has', secret.replace(/[^A-Z]/g, '').length, 'letters');

    // Round 1: spin and call letters of the puzzle for a while.
    let calls = 0, bought = false, wrongTried = false, shots = false;
    for (let step = 0; step < 24; step++) {
      const st = await hostState(s);
      if (st.phase !== 'turn' && st.phase !== 'call') break;
      const p = await onTurn(s, names);
      await p.until(`document.querySelector('.wf-h.turn')`, LONG);
      const hidden = [...new Set(secret.replace(/[^A-Z]/g, ''))].filter((c) => !st.called.includes(c));
      const consonants = hidden.filter((c) => !'AEIOU'.includes(c));
      const cash = st.scores[st.order[st.turn]].cash;
      log(`step ${step}: ${st.phase}, ${st.order[st.turn]} on turn, ${calls} calls`);
      if (st.phase === 'call') {
        // Mostly letters that are there; one miss to see the turn pass.
        const l = calls === 2 ? [...'QZXJVKWFB'].find((c) => !secret.includes(c) && !st.called.includes(c)) : consonants[0];
        await p.click(`.wf-k[data-k="${l}"]:not([disabled])`, LONG);
        calls++;
        await s.tv.until(`document.querySelector('.wf-abc .hit, .wf-abc .miss')`);
        await s.sleep(500);
        await noLeak(s);
        if (DOCS && !shots && calls >= 4 && consonants.length > 1) {
          shots = true;
          await s.sleep(2500);
          const turnP = await onTurn(s, names);
          const other = s.phones.find((x) => x !== turnP);
          await s.theme('night');
          await shot(s.tv, `${DOCS}/tv-night.png`);
          await shot(other, `${DOCS}/phone-watch-night.png`);
          await s.theme('day');
          await shot(s.tv, `${DOCS}/tv-day.png`);
          await turnP.until(`document.querySelector('[data-pad]')`, LONG);
          await shot(turnP, `${DOCS}/phone-spin.png`);
        }
        continue;
      }
      if (!bought && cash >= 250 && hidden.some((c) => 'AEIOU'.includes(c))) {
        bought = true;
        await p.click('[data-a="buy"]:not([disabled])');
        const v = hidden.find((c) => 'AEIOU'.includes(c));
        await p.click(`[data-v="${v}"]:not([disabled])`);
        await s.tv.until(`document.querySelector('.wf-banner.vowel')`);
        log('bought', v);
        await s.sleep(400);
        continue;
      }
      if (!wrongTried && calls >= 5) {
        wrongTried = true;
        await p.click('[data-a="solving"]');
        const n = await p.eval(`document.querySelectorAll('.wf-cell.blank').length`);
        for (let i = 0; i < n; i++) await p.click(`.wf-k[data-k="Q"]`);
        await p.click('[data-a="solve"]:not([disabled])');
        await s.tv.until(`document.querySelector('.wf-tries s')`);
        log('a wrong solve passes the turn');
        continue;
      }
      if (consonants.length <= 1 || calls >= 6) break;
      await p.click('[data-a="spin"]:not([disabled])', LONG);
      await s.tv.until(`document.querySelector('.wf-wheel.spinning')`);
      if (DOCS && calls === 1) await shot(s.tv, 'tests/e2e/out/wof-spinning.png');
      await settle(s);
    }
    assert.ok(calls >= 3, `only ${calls} letters called`);

    // Whoever is on turn solves it on their keyboard.
    {
      const st = await hostState(s);
      if (st.phase === 'call') {
        const p = await onTurn(s, names);
        const l = [...'QZXJVKWFB'].find((c) => !st.called.includes(c));
        await p.click(`.wf-k[data-k="${l}"]:not([disabled])`, LONG);
        await s.sleep(500);
      }
      const st2 = await hostState(s);
      const p = await onTurn(s, names);
      await p.until(`document.querySelector('[data-a="solving"]')`, LONG);
      if (DOCS) {
        await p.click('[data-a="solving"]');
        await p.click(`.wf-k[data-k="${[...secret.replace(/[^A-Z]/g, '')].find((c) => !st2.called.includes(c))}"]`);
        await shot(p, `${DOCS}/phone-solve.png`);
        await p.click('[data-a="cancel"]');
      }
      await p.click('[data-a="solving"]');
      await typeSolve(s, p, secret, st2.called);
      await s.tv.until(`document.querySelector('.wf-status.good')`);
      const st3 = await hostState(s);
      assert.equal(st3.phase, 'solved');
      const tiles = await s.tv.eval(`[...document.querySelectorAll('.wf-main .wf-cell.shown')].map((t) => t.textContent).join('')`);
      assert.equal(tiles, secret.replace(/[^A-Z]/g, ''), 'the main screen shows the solution once solved');
      log('round 1 solved by', st3.solver, 'banking', st3.results[0].banked);
      if (DOCS) { await s.sleep(2500); await shot(s.tv, 'tests/e2e/out/wof-solved.png'); }
    }

    // Rounds 2 and 3: the first player on turn solves straight away.
    for (let r = 1; r < 3; r++) {
      await cas.click('[data-a="next"]');
      await s.tv.until(`document.querySelector('.wf-round b')?.textContent === '${r + 1}'`);
      await noLeak(s);
      const ans = await secretOf(s);
      const st = await hostState(s);
      const p = await onTurn(s, names);
      await p.click('[data-a="solving"]');
      await typeSolve(s, p, ans, st.called);
      await s.tv.until(`document.querySelector('.wf-status.good')`);
    }

    // The bonus round.
    await ann.click('[data-a="next"]');
    await s.tv.until(`document.querySelector('.wf-env')`);
    let st = await hostState(s);
    assert.equal(st.phase, 'bonus_pick');
    await noLeak(s);
    const bp = await onTurn(s, names);
    const bans = await secretOf(s);
    assert.equal(await s.tv.eval(`document.querySelector('.wf-env b').textContent`), '?', 'the envelope stays sealed');
    const prizeText = String(st.bonus.prize).replace(/\B(?=(\d{3})+(?!\d))/g, ',');
    for (const p of s.phones) assert.ok(!(await p.text()).includes(prizeText), `${p.label} shows the prize`);
    const pool = [...'CDMGHPBYWFKV'].filter((c) => !st.called.includes(c));
    const prefer = pool.filter((c) => bans.includes(c)).concat(pool.filter((c) => !bans.includes(c)));
    for (const l of prefer.slice(0, 3)) await bp.click(`.wf-k[data-k="${l}"]:not([disabled])`);
    await bp.click(`.wf-k[data-k="${[...'OAIU'].find((c) => bans.includes(c)) || 'O'}"]:not([disabled])`);
    if (DOCS) await shot(bp, 'tests/e2e/out/wof-phone-bonus.png');
    await bp.click('[data-a="pick"]:not([disabled])');
    await s.tv.until(`JSON.parse(sessionStorage.getItem('couchlink-host')).game.phase === 'bonus_solve'`);
    await noLeak(s);
    st = await hostState(s);
    await typeSolve(s, bp, bans, st.called);
    await s.tv.until(`document.querySelector('.wf-win')`);
    st = await hostState(s);
    assert.equal(st.bonus.won, true);
    log('winner:', await s.tv.eval(`document.querySelector('.wf-win').textContent`), '· bonus', st.bonus.prize);
    if (DOCS) { await s.sleep(800); await shot(s.tv, 'tests/e2e/out/wof-over.png'); }
    await ben.click('[data-a="rematch"]');
    await s.tv.until(`document.querySelector('.wf-logo')`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('three phones: ok');
  } finally {
    await s.close();
  }
}

// 2. Single player: one phone plus two bots.
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="wheel-of-fortune"]:not([disabled])');
    await s.tv.until(`document.querySelector('.wf-logo')`);
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelector('.wf-board')`);
    assert.ok(await s.tv.eval(`document.querySelectorAll('.wf-seat .wf-av.bot').length === 2`), 'bot seats are marked');
    const me = JSON.parse(await s.tv.eval(`sessionStorage.getItem('couchlink-host')`)).players.find((p) => !p.bot).pid;
    // Ann starts: she spins; then the bots take their turns.
    for (let i = 0; i < 6; i++) {
      const st = await hostState(s);
      if (st.phase === 'solved') break;
      const mine = st.order[st.turn] === me;
      if (!mine) { await s.sleep(1500); continue; }
      await ann.until(`document.querySelector('.wf-h.turn')`, LONG);
      if (st.phase === 'call') {
        const l = await ann.eval(`[...document.querySelectorAll('.wf-k:not([disabled])')].map((b) => b.dataset.k).find((k) => 'TNSRLHDC'.includes(k))`);
        await ann.click(`.wf-k[data-k="${l}"]`);
      } else if (await ann.eval(`!!document.querySelector('[data-a="spin"]:not([disabled])')`)) {
        await ann.click('[data-a="spin"]');
        await settle(s);
      } else break;
      await s.sleep(600);
    }
    // The bots keep the game moving.
    const before = (await hostState(s)).seq;
    await s.tv.until(`JSON.parse(sessionStorage.getItem('couchlink-host')).game.seq > ${before} || JSON.parse(sessionStorage.getItem('couchlink-host')).game.phase === 'solved'`, 60000);
    await s.tv.until(`[...document.querySelectorAll('.wf-abc span')].some((x) => x.className.includes('hit') || x.className.includes('miss'))`, 90000);
    await noLeak(s);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('single player with bots: ok');
  } finally {
    await s.close();
  }
}

// 3. Own puzzles: Ben pastes a list on his phone, picks Mine only, and the
// game deals only from it. The main screen shows only whose list and how many.
{
  const s = await startSession({ players: 2, game: 'wheel-of-fortune' });
  try {
    const [ann, ben] = s.phones;
    const OURS = [
      ['Holiday', 'CAMPING IN THE RAIN'], ['Food & Drink', "GRANDMA'S APPLE PIE"], ['Puzzle', 'THE BIG RED BARN'],
      ['Pets', 'A DOG CALLED BISCUIT'], ['Phrase', 'SEE YOU LATER ALLIGATOR'], ['Thing', 'THE BLUE BICYCLE'], ['Sport', 'SUNDAY FOOTBALL'],
    ];
    const text = "# our family's puzzles\nHoliday | Camping in the rain\nFood & Drink | grandma's apple pie\nthe big red barn\n"
      + 'Pets | A dog called Biscuit\nPhrase | see you later alligator\nThing | the blue bicycle\nSport | Sunday football\nOops | a | b\n';
    await s.tv.until(`document.querySelector('.wf-logo')`);
    assert.match(await s.tv.text(), /Built-in · 3\d\d puzzles/);
    await ben.click('[data-a="list"]');
    await ben.until(`document.querySelector('.wf-text')`);
    assert.equal(await ben.eval(`document.querySelector('input[value="mine"]').disabled`), true, 'Mine needs enough puzzles');
    await ben.eval(`(() => { const t = document.querySelector('.wf-text'); t.value = ${JSON.stringify(text)}; t.dispatchEvent(new Event('input')); })()`);
    await ben.until(`document.querySelector('.wf-count')?.textContent.startsWith('7 puzzles · 1 skipped')`);
    await ben.until(`!document.querySelector('input[value="mine"]').disabled`);
    assert.match(await ben.text(), /more than one \|/, 'skipped lines say why');
    await ben.click('input[value="mine"]');
    if (DOCS) await shot(ben, `${DOCS}/phone-own-puzzles.png`);
    await ben.click('[data-a="use"]');
    await s.tv.until(`document.querySelector('.wf-listline')?.textContent.includes("Ben's puzzles · 7")`);
    await ann.until(`document.querySelector('.wf-plist')?.textContent.includes("Ben's puzzles · 7")`);
    // The phone remembers the list.
    assert.ok((await ben.eval(`localStorage.getItem('couchlink.wheel-of-fortune.custom')`)).includes('Biscuit'));
    const words = OURS.flatMap(([, t]) => t.split(' ')).filter((w) => w.length >= 5);
    const before = await s.tv.text();
    for (const w of words) assert.ok(!before.toUpperCase().includes(w) || w === 'PUZZLE', `the main screen shows ${w} before play`);
    for (const p of [ann]) {
      const t = (await p.text()).toUpperCase();
      for (const w of words) assert.ok(!t.includes(w) || w === 'PUZZLE', `${p.label} shows ${w}`);
    }
    if (DOCS) await shot(s.tv, 'tests/e2e/out/wof-own-setup.png');

    await ann.click('[data-a="start"]');
    for (let r = 0; r < 3; r++) {
      await s.tv.until(`document.querySelector('.wf-round b')?.textContent === '${r + 1}'`);
      const ans = await secretOf(s);
      const st = await hostState(s);
      const cat = await s.tv.eval(`document.querySelector('.wf-cat').textContent`);
      assert.ok(OURS.some(([c, t]) => t === ans && c === cat), `puzzle ${r + 1} (${cat}) is from Ben's list`);
      await noLeak(s);
      const p = await onTurn(s, st.order);
      await p.click('[data-a="solving"]');
      await typeSolve(s, p, ans, st.called);
      await s.tv.until(`document.querySelector('.wf-status.good')`);
      await ann.click('[data-a="next"]');
    }
    await s.tv.until(`document.querySelector('.wf-env')`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('own puzzles: ok');
  } finally {
    await s.close();
  }
}
console.log('wheel-of-fortune e2e: ok');
