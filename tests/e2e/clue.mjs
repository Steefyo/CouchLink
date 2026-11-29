// Plays Clue through real TV and phone tabs.
//   node tests/e2e/clue.mjs                # check
//   node tests/e2e/clue.mjs --screenshots  # also refresh docs/games/clue/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/clue' : null;
const log = (...a) => console.log('  ', ...a);
const debug = (...a) => process.env.DEBUG && console.log('   .', ...a);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
const host = (s) => s.tv.eval(`JSON.parse(sessionStorage.getItem('couchlink-host'))`);

const SUSPECTS = ['Ada Thistlewood', 'Major Crane', 'Dr. Moreau', 'Rex Holloway', 'Odette Finch', 'Prof. Quill'];
const WEAPONS = ['Letter opener', 'Poisoned teacup', 'Bronze bust', 'Garden shears', 'Fire poker', 'Croquet mallet'];
const ROOMS = ['Observatory', 'Gallery', 'Greenhouse', 'Music Room', 'Trophy Room', 'Chapel', 'Wine Cellar', 'Nursery', 'Boathouse'];
const NAME = (c) => (c < 6 ? SUSPECTS[c] : c < 12 ? WEAPONS[c - 6] : ROOMS[c - 12]);

/** The main screen shows card faces only for cards named in public suggestions or accusations. */
async function assertTvBlind(s) {
  const { game: g } = await host(s);
  const named = new Set();
  for (const e of g.history) [e.suspect, e.weapon, e.room].forEach((c) => named.add(NAME(c)));
  if (g.pending) [g.pending.suspect, g.pending.weapon, g.pending.room].forEach((c) => named.add(NAME(c)));
  if (g.phase === 'over') g.envelope.forEach((c) => named.add(NAME(c)));
  const faces = await s.tv.eval(`[...document.querySelectorAll('#table .cl-card:not(.back) b')].map((b) => b.textContent)`);
  for (const f of faces) assert.ok(named.has(f), `TV shows a card face nobody named: ${f}`);
  const text = await s.tv.text();
  assert.ok(!/showed you|your cards/i.test(text), 'TV never speaks to one player');
  // The main screen says that a card was shown, never which. (Room and suspect names
  // are always on the map and the seat list; weapon names only on cards.)
  const weaponsOnTv = WEAPONS.filter((w) => text.includes(w));
  for (const w of weaponsOnTv) assert.ok(named.has(w), `weapon ${w} named on the main screen without a suggestion`);
  if (g.phase !== 'over') {
    const solution = await s.tv.eval(`!!document.querySelector('.cl-env.open')`);
    assert.ok(!solution || g.history.some((e) => e.type === 'accusation' && e.correct), 'the envelope stays shut');
  }
}

const race = (p, ms, what) => Promise.race([p, new Promise((_, no) => setTimeout(() => no(new Error(`${what}: no answer in ${ms} ms`)), ms))]);

/** One action by whichever phone must act now, with a watchdog that names a stuck tab. */
async function step(s, byPid, opts) {
  try {
    return await race(stepInner(s, byPid, opts), 90000, 'step');
  } catch (e) {
    for (const t of s.tabs) {
      try { await race(t.eval('1'), 5000, t.label); } catch (x) { console.log('   stuck tab:', x.message); }
    }
    throw e;
  }
}

async function stepInner(s, byPid, { suggest = true } = {}) {
  const { game: g } = await host(s);
  debug(g.phase, g.step, g.order[g.turn], g.pending?.asking || '');
  if (g.phase === 'over') return 'over';
  if (g.phase === 'disprove') {
    const p = byPid[g.pending.asking];
    await p.until(`document.querySelector('.cl-cardbtn')`);
    await p.click('.cl-cardbtn');
    await p.click('[data-a="show"]:not([disabled])');
    await s.tv.until(`JSON.parse(sessionStorage.getItem('couchlink-host')).game.phase !== 'disprove'`);
    return 'show';
  }
  const p = byPid[g.order[g.turn]];
  const before = JSON.stringify(g);
  const changed = () => s.tv.until(`sessionStorage.getItem('couchlink-host') && JSON.stringify(JSON.parse(sessionStorage.getItem('couchlink-host')).game) !== ${JSON.stringify(before)}`, 10000);
  if (g.step === 'roll' && !g.seats[g.order[g.turn]].summoned) {
    await p.click('[data-a="roll"]');
    await changed();
    return 'roll';
  }
  if (g.step === 'move') {
    await p.until(`document.querySelector('.cl-move')`);
    const sel = (await p.eval(`!!document.querySelector('.cl-move.enter')`)) ? '.cl-move.enter' : '.cl-move';
    await p.click(sel);
    await changed();
    return 'move';
  }
  if ((g.step === 'room' || g.step === 'roll') && suggest) {
    await p.until(`document.querySelector('[data-pick]')`);
    // Prefer cards this phone does not hold.
    await p.eval(`(() => {
      for (const grp of [0, 1]) {
        const chips = [...document.querySelectorAll('.cl-pick')][grp].querySelectorAll('[data-pick]');
        const pick = [...chips].find((c) => !c.classList.contains('known')) || chips[0];
        pick.click();
      }
    })()`);
    await p.click('[data-a="suggest"]:not([disabled])');
    await changed();
    return 'suggest';
  }
  await p.click('[data-a="end"]');
  await changed();
  return 'end';
}

// 1. Three phones play real turns.
{
  const s = await startSession({ players: 3, game: 'clue' });
  try {
    await s.tv.send('Page.bringToFront');
    const H = await host(s);
    const byPid = {};
    for (const [i, name] of ['Ann', 'Ben', 'Cas'].entries()) byPid[H.players.find((p) => p.name === name).pid] = s.phones[i];
    const nameOf = Object.fromEntries(H.players.map((p) => [p.pid, p.name]));
    await assertTvBlind(s);

    let shows = 0, suggestions = 0, shotTaken = false;
    for (let i = 0; i < 120 && shows < 3; i++) {
      const what = await step(s, byPid);
      if (what === 'over') break;
      if (what === 'suggest') suggestions++;
      if (what === 'show') {
        shows++;
        const { game: g } = await host(s);
        const by = g.pending.by;
        const seen = g.seats[by].seen.at(-1);
        // Only the suggester's phone sees the card.
        await byPid[by].until(`document.querySelector('.cl-reveal .cl-card b')?.textContent === ${JSON.stringify(NAME(seen.card))}`);
        for (const [pid, p] of Object.entries(byPid)) {
          if (pid === by) continue;
          assert.equal(await p.eval(`!!document.querySelector('.cl-reveal')`), false, `${nameOf[pid]} sees no reveal`);
        }
        await s.tv.until(`document.body.innerText.includes(${JSON.stringify(`${nameOf[g.pending.shown_by]} showed ${nameOf[by]} a card`)})`);
        // The suggester's notebook ticks the card off.
        await byPid[by].click('[data-tab="notes"]');
        await byPid[by].until(`[...document.querySelectorAll('.cl-tag.seen')].length >= 1`);
        if (DOCS && !shotTaken) {
          shotTaken = true;
          await byPid[by].shot(`${DOCS}/phone-notebook.png`);
        }
        await byPid[by].click('[data-tab="play"]');
      }
      await assertTvBlind(s);
    }
    log(`${suggestions} suggestions, ${shows} cards shown`);
    assert.ok(suggestions >= 2, 'played several suggestions');
    assert.ok(shows >= 1, 'at least one card was shown');

    // Manual notebook marks stay on the phone that made them.
    const [ann] = s.phones;
    await ann.click('[data-tab="notes"]');
    const free = await ann.eval(`document.querySelector('[data-mark]').dataset.mark`);
    await ann.click(`[data-mark="${free}"]`);
    await ann.until(`document.querySelector('[data-mark="${free}"]').classList.contains('m1')`);
    await ann.click('[data-tab="play"]');

    if (DOCS) {
      // A suggestion mid-ask on the main screen, and the phone asked to show a card.
      for (let i = 0; i < 60; i++) {
        const { game: g } = await host(s);
        if (g.phase === 'disprove') break;
        await step(s, byPid);
      }
      const { game: g } = await host(s);
      if (g.phase === 'disprove') {
        const asked = byPid[g.pending.asking];
        await asked.until(`document.querySelector('.cl-cardbtn')`);
        await asked.click('.cl-cardbtn');
        await s.sleep(500);
        await s.theme('night');
        await s.tv.shot(`${DOCS}/tv-night.png`);
        await asked.shot(`${DOCS}/phone-show-night.png`);
        await s.theme('day');
        await s.tv.shot(`${DOCS}/tv-day.png`);
        await asked.shot(`${DOCS}/phone-show.png`);
        await asked.click('[data-a="show"]:not([disabled])');
      }
      // The current player's suggestion picker.
      for (let i = 0; i < 40; i++) {
        const { game: h } = await host(s);
        if (h.phase === 'play' && h.step === 'room') {
          await byPid[h.order[h.turn]].shot(`${DOCS}/phone-suggest.png`);
          break;
        }
        await step(s, byPid);
      }
    }

    // A wrong accusation: the main screen says so without opening the envelope.
    debug('accusation');
    {
      const { game: g } = await host(s);
      if (g.phase === 'play') {
        const pid = g.order[g.turn];
        const p = byPid[pid];
        const wrongRoom = ROOMS.find((r, i) => 12 + i !== g.envelope[2]);
        await p.click('[data-a="accuse-open"]');
        await p.click(`[data-pick="${g.envelope[0]}"]`);
        await p.click(`[data-pick="${g.envelope[1]}"]`);
        await p.click(`[data-pick="${12 + ROOMS.indexOf(wrongRoom)}"]`);
        await p.click('[data-a="accuse"]:not([disabled])');
        await p.click('[data-a="accuse"].danger');
        await s.tv.until(`document.querySelector('.cl-moment.wrong')`);
        const h = await host(s);
        assert.equal(h.game.seats[pid].out, true);
        await p.until(`document.querySelector('.cl-outtag')`);
        await assertTvBlind(s);
      }
    }
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('three phones: ok');
  } finally {
    await s.close();
  }
}

// 2. Single player: one phone plus two bots.
debug('single player');
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="clue"]:not([disabled])');
    await s.tv.until(`document.querySelector('.cl-tv')`);
    assert.equal(await s.tv.eval(`[...document.querySelectorAll('.cl-seat .cl-av')].filter((a) => a.textContent.includes('🤖')).length`), 2, 'bot seats are marked');
    const H = await host(s);
    const me = H.players.find((p) => p.name === 'Ann').pid;
    // Ann plays her turns; the bots play theirs and answer her suggestions,
    // until a bot has made a suggestion of its own.
    let turns = 0;
    const deadline = Date.now() + 300000;
    const botSuggested = (g) => g.history.some((e) => e.type === 'suggestion' && e.by !== me);
    for (;;) {
      const { game: g } = await host(s);
      if (g.phase === 'over' || (turns >= 1 && botSuggested(g))) break;
      assert.ok(Date.now() < deadline, 'the bots keep playing');
      const mine = (g.phase === 'disprove' && g.pending.asking === me) || (g.phase === 'play' && g.order[g.turn] === me);
      if (mine) {
        if ((await step(s, { [me]: ann })) === 'end') turns++;
      } else await s.sleep(700);
    }
    const { game: g } = await host(s);
    log(`single player: Ann played ${turns} turns, ${g.history.length} events`);
    assert.ok(botSuggested(g) || g.phase === 'over', 'the bots made suggestions');
    await assertTvBlind(s);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('single player with bots: ok');
  } finally {
    await s.close();
  }
}
console.log('clue e2e: ok');
