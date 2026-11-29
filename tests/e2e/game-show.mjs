// Plays Game Show through real TV and phone tabs: picks, buzzes, a wrong
// answer and a re-buzz, passes, "Nobody knows", the Jackpot and the final
// round; then a single-player game against two bots on a board pasted under
// "Your own clues"; then two phones playing a pasted board to the end.
//   node tests/e2e/game-show.mjs                # check
//   node tests/e2e/game-show.mjs --screenshots  # also refresh docs/games/game-show/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/game-show' : null;
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
// The main screen's saved state: the test peeks at it to know the right option.
const stateOf = (s) => s.tv.eval(`JSON.parse(sessionStorage.getItem('couchlink-host')).game`);
const pidsOf = (s) => s.tv.eval(`Object.fromEntries(JSON.parse(sessionStorage.getItem('couchlink-host')).players.map((p) => [p.name, p.pid]))`);
const answerOnTV = (s) => s.tv.eval(`!!document.querySelector('.gs-opt.right, .gs-answer')`);

async function noLeak(s, what) {
  assert.equal(await answerOnTV(s), false, `the main screen shows no answer ${what}`);
}

/** A free cell, the Jackpot or not. */
function freeCell(g, jackpot = false) {
  for (let c = 0; c < g.board.used.length; c++) for (let r = 0; r < 5; r++) {
    if (!g.board.used[c][r] && (g.board.jackpot[0] === c && g.board.jackpot[1] === r) === jackpot) return `${c}:${r}`;
  }
  return null;
}

// "Your own clues": three categories (one with two wrong answers), a final,
// a comment and one bad line.
const OWN = `# Our quiz night
Colours | Mixing blue and yellow paint gives this colour. | Green | Purple | Orange | Brown
Colours | The colour of a ripe banana's skin. | Yellow | Blue | Red | Black
Colours | Mixing red and white paint gives this colour. | Pink | Grey | Teal | Navy
Colours | Chlorophyll makes most leaves look this colour. | Green | Red | Blue | White
Colours | The primary colours of light are red, green and this. | Blue | Yellow | White | Pink
Numbers | How many legs does a spider have? | 8 | 6 | 10
Numbers | How many days are in a leap year? | 366 | 365 | 364
Numbers | How many sides does a hexagon have? | 6 | 5 | 8
Numbers | How many minutes are in two hours? | 120 | 100 | 200
Numbers | What is 12 times 12? | 144 | 124 | 132
Music | How many strings does a standard guitar have? | 6 | 4 | 5 | 8
Music | Too few fields | only
Music | A piano's keys are black and this colour. | White | Red | Blue | Green
Music | This brass instrument has a slide. | Trombone | Trumpet | Tuba | Horn
Music | How many lines make up a musical staff? | 5 | 4 | 6 | 7
Music | The highest female singing voice. | Soprano | Alto | Tenor | Bass
Final | Planets | The planet closest to the Sun. | Mercury | Venus | Mars | Earth
`;
const OWN_QS = OWN.split('\n').filter((l) => l.includes('|') && l.split('|').length >= 5).map((l) => l.split('|')[l.startsWith('Final') ? 2 : 1].trim());
const OWN_CATS = ['Colours', 'Numbers', 'Music'];

/** Opens "Your own clues" on a phone, pastes OWN and uses it as Mine only. */
async function pasteOwn(s, ph, shot, opened = false) {
  if (!opened) await ph.click('[data-a="own"]');
  await ph.until(`document.querySelector('.gs-own-text')`);
  const paste = (text) => ph.eval(`(() => { const t = document.querySelector('.gs-own-text'); t.value = ${JSON.stringify(text)}; t.dispatchEvent(new Event('input')); })()`);
  await paste(OWN.split('\n').slice(0, 7).join('\n'));
  await ph.until(`document.querySelector('.gs-own-count').textContent.startsWith('1 category ready')`);
  assert.ok(await ph.eval(`document.querySelector('input[value="mine"]').disabled`), 'Mine only needs two full categories');
  await paste(OWN);
  await ph.until(`!document.querySelector('input[value="mine"]').disabled`);
  const count = await ph.eval(`document.querySelector('.gs-own-count').textContent`);
  assert.match(count, /^3 categories ready · 1 final clue/);
  assert.match(count, /Line 13: needs Category/);
  await ph.click('input[value="mine"]');
  if (shot) await ph.shot(shot);
  await ph.click('[data-a="use"]');
  assert.ok((await ph.eval(`localStorage.getItem('couchlink.game-show.custom')`)).includes('Trombone'), 'the phone remembers the clues');
}

async function waitState(s, fn, ms = 15000, what = 'state') {
  const end = Date.now() + ms;
  for (;;) {
    const g = await stateOf(s);
    if (fn(g)) return g;
    if (Date.now() > end) throw new Error(`timed out waiting for ${what}: phase ${g.phase}\n${s.logs().split('\n').slice(-15).join('\n')}`);
    await s.sleep(150);
  }
}

// ---------------------------------------------------------- three phones
{
  const s = await startSession({ players: 3, game: 'game-show' });
  const pid = await pidsOf(s);
  const phoneOf = {};
  ['Ann', 'Ben', 'Cas'].forEach((n, i) => { phoneOf[pid[n]] = s.phones[i]; });
  const [ann, ben, cas] = s.phones;
  try {
    await s.tv.until(`document.querySelectorAll('.gs-tile').length === 30 && document.querySelectorAll('.gs-pod').length === 3`);
    let g = await stateOf(s);
    const ctrlPhone = () => phoneOf[g.order[g.control]];

    // ---- clue 1: Ben buzzes first and is wrong, Cas buzzes again and is right
    let p = ctrlPhone();
    await p.until(`document.querySelectorAll('[data-pick]').length === 30`);
    if (DOCS) await p.shot(`${DOCS}/phone-pick.png`);
    await p.click(`[data-pick="${freeCell(g)}"]`);
    await s.tv.until(`document.querySelector('.gs-open')`);
    await noLeak(s, 'when the clue opens');
    await ben.until(`document.querySelector('.gs-buzz')`);
    if (DOCS) {
      await ben.shot(`${DOCS}/phone-buzz.png`);
      await s.theme('night');
      await ben.shot(`${DOCS}/phone-buzz-night.png`);
      await s.theme('day');
    }
    await ben.click('.gs-buzz');
    await s.tv.until(`document.querySelector('.gs-flash') && document.querySelector('.gs-line')?.innerText.includes('Ben')`);
    if (DOCS) {
      await s.theme('night');
      await s.tv.shot(`${DOCS}/tv-night.png`);
      await s.theme('day');
    }
    await cas.click('.gs-buzz.late');
    await s.tv.until(`[...document.querySelectorAll('.gs-tag')].some((t) => t.innerText === '2nd')`);
    await noLeak(s, 'while Ben answers');
    g = await stateOf(s);
    const right1 = g.open.correct;
    const wrong1 = [0, 1, 2, 3].find((i) => i !== right1);
    await ben.until(`document.querySelectorAll('[data-opt]').length === 4`);
    if (DOCS) await ben.shot(`${DOCS}/phone-answer.png`);
    await ben.click(`[data-opt="${wrong1}"]`);
    await s.tv.until(`document.querySelectorAll('.gs-opt.struck').length === 1 && document.querySelector('.gs-open')`);
    await noLeak(s, 'after a wrong answer');
    await ben.until(`document.body.innerText.includes('Locked out')`);
    assert.equal(await ben.eval(`!!document.querySelector('.gs-buzz')`), false, 'Ben is locked out');
    await cas.until(`document.querySelector('.gs-buzz:not(.late)')`);
    await cas.click('.gs-buzz');
    await cas.until(`document.querySelector('[data-opt="${wrong1}"]').disabled`);
    await cas.click(`[data-opt="${right1}"]`);
    await s.tv.until(`document.querySelector('.gs-verdict')?.innerText.includes('Cas got it')`);
    assert.ok(await s.tv.eval(`document.querySelector('.gs-opt.right .gs-ot').innerText`), 'the answer is shown once it is revealed');
    if (DOCS) {
      await s.sleep(1200);
      await s.tv.shot(`${DOCS}/tv-day.png`);
    }
    g = await waitState(s, (x) => x.played === 1 && x.phase === 'pick');
    const value1 = (g.last ? g.last.value : 0);
    assert.equal(g.seats[pid.Ben].score, -value1);
    assert.equal(g.seats[pid.Cas].score, value1);
    assert.equal(g.order[g.control], pid.Cas, 'Cas takes control');
    await cas.until(`document.querySelector('.gs-ph-last.good')`);

    // ---- clue 2: everyone passes
    p = ctrlPhone();
    await p.click(`[data-pick="${freeCell(g)}"]`);
    for (const ph of s.phones) await ph.click('[data-a="pass"]');
    g = await waitState(s, (x) => x.played === 2, 15000, 'everyone passed');
    assert.equal(g.last.how, 'nobody');
    await s.tv.until(`document.querySelector('.gs-verdict')?.innerText.includes('Nobody')`);

    // ---- clue 3: the controller says "Nobody knows"
    p = ctrlPhone();
    await p.click(`[data-pick="${freeCell(g)}"]`);
    await p.click('[data-a="reveal"]');
    g = await waitState(s, (x) => x.played === 3, 15000, 'nobody knows');

    // ---- clue 4: the Jackpot
    p = ctrlPhone();
    await p.click(`[data-pick="${freeCell(g, true)}"]`);
    await s.tv.until(`document.querySelector('.gs-jp')`);
    await p.click('[data-wset]');
    await p.click('[data-a="wager"]');
    await s.tv.until(`document.querySelector('.gs-card.jp .gs-q')`);
    await noLeak(s, 'on the Jackpot');
    g = await stateOf(s);
    const jpPid = g.order[g.control];
    const before = g.seats[jpPid].score;
    await p.click(`[data-opt="${g.open.correct}"]`);
    g = await waitState(s, (x) => x.played === 4, 15000, 'jackpot');
    assert.equal(g.seats[jpPid].score, before + g.last.wager);

    // ---- the rest of the board: picked and skipped quickly
    while (g.phase === 'pick') {
      p = ctrlPhone();
      const n = g.played;
      await p.click(`[data-pick="${freeCell(g)}"]`);
      await p.click('[data-a="reveal"]');
      g = await waitState(s, (x) => x.played === n + 1, 15000, `clue ${n + 1}`);
    }
    assert.equal(g.phase, 'final_wager');

    // ---- the final: secret wagers, secret answers
    await s.tv.until(`document.querySelector('.gs-fcat')`);
    for (const ph of s.phones) await ph.click('[data-a="wager"]');
    await s.tv.until(`document.querySelector('.gs-card.final .gs-q')`);
    g = await stateOf(s);
    const fr = g.fin.correct;
    await ann.click(`[data-opt="${fr}"]`);
    await ben.click(`[data-opt="${(fr + 1) % 4}"]`);
    await noLeak(s, 'before every final answer is in');
    assert.equal(await s.tv.eval(`document.body.innerText.includes('Locked in ✓')`), true);
    await cas.click(`[data-opt="${fr}"]`);
    await s.tv.until(`document.querySelector('.gs-answer') && document.querySelectorAll('.gs-frow').length === 3`);
    g = await stateOf(s);
    assert.equal(g.phase, 'over');
    for (const ph of s.phones) await ph.until(`document.querySelector('[data-a="rematch"]')`);
    await ann.click('[data-a="rematch"]');
    await s.tv.until(`document.querySelectorAll('.gs-tile:not(.used)').length === 30`);

    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('three phones: ok');
  } finally {
    await s.close();
  }
}

// ------------------------------------------------ one phone and two bots
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="game-show"]:not([disabled])');
    await s.tv.until(`document.querySelectorAll('.gs-pod').length === 3`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.gs-pod .gs-bot').length`), 2, 'bot seats are marked');

    // Ann opens "Your own clues": a bot in control waits for her.
    await ann.click('[data-a="own"]');
    await s.tv.until(`document.querySelector('.gs-listnote')?.innerText.includes('Ann is adding')`);
    await s.sleep(4000);
    let g0 = await stateOf(s);
    assert.ok(g0.played === 0 && !g0.open, 'nobody picks while Ann edits');
    await pasteOwn(s, ann, null, true);
    g0 = await waitState(s, (x) => x.mode === 'mine', 10000, 'own clues');
    assert.equal(g0.board.cats.length, 3);
    assert.ok(g0.board.cats.every((c) => typeof c === 'object' && 'own' in c), 'only the pasted categories');

    // Ann picks when in control and buzzes on every other clue; the bots
    // pick, buzz and answer on their own.
    const end = Date.now() + 120000;
    let g = await stateOf(s);
    let botAnswered = false;
    while (g.played < 4) {
      assert.ok(Date.now() < end, `the game moves on (played ${g.played}, phase ${g.phase})`);
      if (g.open && g.phase !== 'pick') assert.equal(await answerOnTV(s), false, 'no answer on the main screen while a clue is open');
      const q = await s.tv.eval(`document.querySelector('.gs-q')?.innerText || ''`);
      if (q) assert.ok(OWN_QS.includes(q), `only pasted clues: ${q}`);
      if (await ann.eval(`!!document.querySelector('[data-pick]')`)) {
        const c = freeCell(g);
        await ann.click(`[data-pick="${c}"]`);
      } else if (await ann.eval(`!!document.querySelector('[data-a="wager"]')`)) {
        await ann.click('[data-a="wager"]');
      } else if (await ann.eval(`!!document.querySelector('[data-opt]:not([disabled])')`)) {
        await ann.click('[data-opt]:not([disabled])');
      } else if (await ann.eval(`!!document.querySelector('[data-a="pass"]')`)) {
        // Give the bots a fair window on odd clues.
        if (g.played % 2 === 0) await ann.click('.gs-buzz');
        else { await s.sleep(5000); if (await ann.eval(`!!document.querySelector('[data-a="pass"]')`)) await ann.click('[data-a="pass"]'); }
      }
      await s.sleep(300);
      g = await stateOf(s);
      if (g.last && (g.last.by && g.last.by !== g.order[0] || g.last.struck.some((x) => x.pid !== g.order[0]))) botAnswered = true;
    }
    console.log(`bots answered a clue: ${botAnswered}`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('one phone with bots on own clues: ok');
  } finally {
    await s.close();
  }
}

// ------------------------------------------- two phones, a pasted board
{
  const s = await startSession({ players: 2, game: 'game-show' });
  const pid = await pidsOf(s);
  const [ann, ben] = s.phones;
  const phoneOf = { [pid.Ann]: ann, [pid.Ben]: ben };
  try {
    await s.tv.until(`document.querySelectorAll('.gs-tile').length === 30`);
    await pasteOwn(s, ann, DOCS && `${DOCS}/phone-own.png`);
    await s.tv.until(`document.querySelectorAll('.gs-tile').length === 15 && document.querySelectorAll('.gs-cat').length === 3`);
    const info = await s.tv.eval(`document.querySelector('.gs-listinfo').innerText`);
    assert.equal(info, "Ann's clues · 3 categories, 15 clues + final");
    assert.match(await ben.eval(`document.querySelector('.gs-ownrow').innerText`), /Ann's clues/);
    const tvText = await s.tv.eval('document.body.innerText');
    assert.ok(OWN_QS.every((q) => !tvText.includes(q)), 'no pasted clue on the main screen before it is played');
    assert.ok(!tvText.includes('Planets'), 'nor the final category');
    const heads = await s.tv.eval(`[...document.querySelectorAll('.gs-cat')].map((c) => c.innerText.toLowerCase()).sort().join()`);
    assert.equal(heads, OWN_CATS.map((c) => c.toLowerCase()).sort().join());
    if (DOCS) {
      await s.tv.shot(`${DOCS}/tv-own.png`);
      await s.theme('night');
      await s.tv.shot('tests/e2e/out/game-show-own-night.png');
      await s.theme('day');
    }

    // Every clue: the controller picks; the first one Ann answers right,
    // the rest are revealed.
    let g = await stateOf(s);
    let shot3 = false;
    while (g.phase === 'pick') {
      const p = phoneOf[g.order[g.control]];
      const n = g.played;
      const jp = g.board.used.flat().filter((u) => !u).length === 1;
      await p.click(`[data-pick="${freeCell(g, jp && !g.board.used[g.board.jackpot[0]][g.board.jackpot[1]])}"]`);
      g = await waitState(s, (x) => x.open, 10000, 'a clue opens');
      if (g.phase === 'wager') {
        await p.click('[data-a="wager"]');
        g = await waitState(s, (x) => x.phase === 'answer', 10000, 'jackpot wager');
      }
      const q = await s.tv.until(`document.querySelector('.gs-q')?.innerText`);
      assert.ok(OWN_QS.includes(q), `a pasted clue: ${q}`);
      await noLeak(s, 'on a pasted clue');
      const nOpts = await s.tv.eval(`document.querySelectorAll('.gs-opt').length`);
      if (DOCS && nOpts === 3 && !shot3) { shot3 = true; await s.tv.shot('tests/e2e/out/game-show-three.png'); }
      assert.equal(nOpts, OWN.split('\n').find((l) => l.includes(q)).startsWith('Numbers') ? 3 : 4);
      if (n === 0 && g.phase === 'buzz') {
        await ann.click('.gs-buzz');
        g = await waitState(s, (x) => x.phase === 'answer', 10000, 'Ann buzzes');
        await ann.click(`[data-opt="${g.open.correct}"]`);
      } else if (g.phase === 'answer') {
        await p.click(`[data-opt="${g.open.correct}"]`);
      } else {
        await p.click('[data-a="reveal"]');
      }
      g = await waitState(s, (x) => x.played === n + 1, 10000, `clue ${n + 1}`);
    }
    assert.equal(g.phase, 'final_wager');
    await s.tv.until(`document.querySelector('.gs-fcat')?.innerText === 'Planets'`);
    for (const ph of s.phones) await ph.click('[data-a="wager"]');
    await s.tv.until(`document.querySelector('.gs-card.final .gs-q')?.innerText === 'The planet closest to the Sun.'`);
    g = await stateOf(s);
    for (const ph of s.phones) await ph.click(`[data-opt="${g.fin.correct}"]`);
    await s.tv.until(`document.querySelector('.gs-answer')?.innerText === 'Mercury'`);
    await ann.click('[data-a="rematch"]');
    await s.tv.until(`document.querySelectorAll('.gs-tile:not(.used)').length === 15 && document.querySelector('.gs-listinfo')?.innerText.startsWith("Ann's clues")`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('two phones on a pasted board: ok');
  } finally {
    await s.close();
  }
}
console.log('game-show e2e: ok');
