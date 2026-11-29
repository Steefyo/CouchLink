// Plays Family Feud through real main-screen and phone tabs: switching
// families, the face-off buzz, typed answers, play, a miss the host rejects,
// one it accepts, three strikes and a steal; then a single-player game
// with three bots.
//   node tests/e2e/family-feud.mjs                # check
//   node tests/e2e/family-feud.mjs --screenshots  # also refresh docs/games/family-feud/*.png
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/family-feud' : null;
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
const stateOf = (s) => s.tv.eval(`JSON.parse(sessionStorage.getItem('couchlink-host')).game`);
const pidsOf = (s) => s.tv.eval(`Object.fromEntries(JSON.parse(sessionStorage.getItem('couchlink-host')).players.map((p) => [p.name, p.pid]))`);

// The survey bank, read the way the rules read it, so the test knows the answers.
const BANK = (() => {
  const out = [];
  for (const raw of readFileSync(new URL('../../rust/games/family-feud/src/survey.txt', import.meta.url), 'utf8').split('\n')) {
    const line = raw.split('#')[0].trim();
    if (!line) continue;
    const m = line.match(/^(\d+)\s+(.*)$/);
    if (m) out[out.length - 1].answers.push(m[2].split('|')[0].trim());
    else out.push({ q: line, answers: [] });
  }
  return out;
})();
const NONSENSE = 'zzqx wobble';

/** The answers the main screen must not show yet. */
function hiddenOf(g) {
  if (g.stage === 'fast' || !g.slots.length) return [];
  return BANK[g.q].answers.filter((_, i) => !g.slots[i]);
}

async function noLeak(s, what) {
  const g = await stateOf(s);
  const hidden = hiddenOf(g);
  if (!hidden.length) return;
  // Everything on the main screen but the question itself.
  const text = await s.tv.eval(`(() => { const c = document.querySelector('.ff-tv')?.cloneNode(true); if (!c) return ''; c.querySelectorAll('.ff-q').forEach((q) => q.remove()); return c.textContent.toLowerCase(); })()`);
  for (const h of hidden) {
    const re = new RegExp(`\\b${h.toLowerCase().replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\b`);
    assert.ok(!re.test(text), `the main screen shows the hidden answer "${h}" ${what}`);
  }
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

async function type(phone, text) {
  await phone.until(`document.querySelector('.ff-input') && !document.querySelector('.ff-input').disabled`);
  await phone.eval(`(() => { const i = document.querySelector('.ff-input'); i.value = ${JSON.stringify(text)}; i.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  await phone.click('[data-a="answer"]:not([disabled])');
}

// ----------------------------------------------------------- four phones
{
  const s = await startSession({ players: 4, game: 'family-feud' });
  const pid = await pidsOf(s);
  const phoneOf = {};
  ['Ann', 'Ben', 'Cas', 'Dee'].forEach((n, i) => { phoneOf[pid[n]] = s.phones[i]; });
  const [ann, ben, cas, dee] = s.phones;
  try {
    // ---- families: Dee hops over and back, the host starts
    await s.tv.until(`document.querySelectorAll('.ff-team-col').length === 2`);
    await dee.click('[data-team="0"]');
    await s.tv.until(`document.querySelectorAll('.ff-team-col.ff-f0 .ff-team-m').length === 3`);
    await dee.click('[data-team="1"]');
    await s.tv.until(`document.querySelectorAll('.ff-team-col.ff-f1 .ff-team-m').length === 2`);
    if (DOCS) await ann.shot(`${DOCS}/phone-teams.png`);
    await ann.click('[data-a="start"]:not([disabled])');
    let g = await waitState(s, (x) => x.phase === 'buzz', 8000, 'the face-off');
    await s.tv.until(`document.querySelectorAll('.ff-slot.hidden').length === ${g.slots.length}`);
    await noLeak(s, 'when the round opens');
    const [f0, f1] = g.face.map((p) => phoneOf[p]);
    const answers = BANK[g.q].answers;

    // ---- face-off: family 1 buzzes and gives the second answer, family 0 the top one
    await f1.until(`document.querySelector('.ff-buzz')`);
    if (DOCS) await f1.shot(`${DOCS}/phone-buzz.png`);
    await f1.click('.ff-buzz');
    await s.tv.until(`document.querySelector('.ff-flash')`);
    if (DOCS) await f1.shot(`${DOCS}/phone-answer.png`);
    await type(f1, answers[1].toUpperCase());
    g = await waitState(s, (x) => x.stage === 'face_second', 8000, 'the second face-off answer');
    await s.tv.until(`document.querySelectorAll('.ff-slot.shown').length === 1`);
    await noLeak(s, 'after one answer');
    await type(f0, answers[0]);
    g = await waitState(s, (x) => x.phase === 'choose');
    assert.equal(g.control, 0, 'the top answer wins the face-off');
    await f0.click('[data-a="play"]');
    g = await waitState(s, (x) => x.phase === 'answer' && x.stage === 'play');

    // ---- play: a hit, a rejected miss, an accepted miss
    let p = phoneOf[g.answerer];
    const hiddenIdx = () => g.slots.findIndex((x) => !x);
    await type(p, answers[hiddenIdx()]);
    g = await waitState(s, (x) => x.slots.filter(Boolean).length === 3, 8000, 'a third answer');
    p = phoneOf[g.answerer];
    await type(p, NONSENSE);
    g = await waitState(s, (x) => x.phase === 'judge');
    const mate = phoneOf[g.teams[0].members.find((m) => m !== g.answerer && m !== pid.Ann) || g.answerer];
    if (mate !== ann) await mate.click('[data-a="appeal"]');
    await ann.until(`document.querySelector('[data-a="reject"]')`);
    if (DOCS) await ann.shot(`${DOCS}/phone-judge.png`);
    await ann.click('[data-a="reject"]');
    g = await waitState(s, (x) => x.strikes === 1);
    await s.tv.until(`document.querySelector('.ff-bigx') && document.querySelectorAll('.ff-x.on').length === 1`);
    await noLeak(s, 'after a strike');
    if (g.slots.length >= 6) {
      // Room on the board for an accepted answer and a steal.
      p = phoneOf[g.answerer];
      await type(p, NONSENSE);
      g = await waitState(s, (x) => x.phase === 'judge');
      await ann.click('[data-a="accept"]');
      g = await waitState(s, (x) => x.phase === 'answer' && x.slots.filter(Boolean).length === 4, 8000, 'an accepted answer');
      assert.equal(g.last.outcome, 'accepted');
      assert.equal(g.strikes, 1);
      await s.tv.until(`document.querySelector('.ff-said')?.innerText.includes('Accepted')`);
    }
    if (DOCS) {
      await s.sleep(900);
      await s.theme('night');
      await s.tv.shot(`${DOCS}/tv-night.png`);
      await ann.shot(`${DOCS}/phone-answer-night.png`);
      await s.theme('day');
    }

    // ---- more strikes, then family 1 steals
    while (g.stage !== 'steal') {
      const n = g.strikes;
      const who = phoneOf[g.answerer];
      await type(who, NONSENSE);
      await waitState(s, (x) => x.phase === 'judge');
      await (who === ann ? ann.click('[data-a="reject"]') : who.click('[data-a="concede"]'));
      g = await waitState(s, (x) => x.strikes === n + 1 && x.phase !== 'judge');
    }
    assert.equal(g.stage, 'steal');
    assert.ok(g.teams[1].members.includes(g.answerer), 'the other family steals');
    await s.tv.until(`document.querySelectorAll('.ff-x.on').length === 3`);
    if (DOCS) {
      await s.sleep(1700);
      await s.tv.shot(`${DOCS}/tv-day.png`);
    }
    const bank = g.bank;
    const steal = g.slots.findIndex((x) => !x);
    await type(phoneOf[g.answerer], answers[steal]);
    g = await waitState(s, (x) => x.phase === 'round_end');
    assert.equal(g.result.how, 'stole');
    assert.ok(g.teams[1].score > bank);
    await s.tv.until(`document.querySelector('.ff-banner') && document.querySelectorAll('.ff-slot.hidden').length === 0`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.ff-slot.shown').length`), g.slots.length, 'the whole board shows after the round');
    await ben.until(`document.querySelector('[data-a="next"]')`);
    await cas.click('[data-a="next"]');
    g = await waitState(s, (x) => x.round === 1 && x.phase === 'buzz', 8000, 'round two');
    await s.tv.until(`document.querySelector('.ff-round')?.innerText.includes('Round 2')`);
    await noLeak(s, 'in round two');

    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('four phones: ok');
  } finally {
    await s.close();
  }
}

// ------------------------------------------------ one phone and three bots
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    for (let i = 0; i < 3; i++) await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 3`);
    await ann.click('[data-start="family-feud"]:not([disabled])');
    await ann.click('[data-a="start"]:not([disabled])');
    await s.tv.until(`document.querySelectorAll('.ff-fam').length === 2`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.ff-mem .ff-bot').length`), 3, 'bot seats are marked');

    const end = Date.now() + 180000;
    let g = await stateOf(s);
    let botHits = 0;
    let answered = 0;
    while (g.round < 1 || g.phase !== 'buzz') {
      assert.ok(Date.now() < end, `the game moves on (round ${g.round}, phase ${g.phase})`);
      await noLeak(s, `in ${g.phase}`);
      const can = (sel) => ann.eval(`!!document.querySelector(${JSON.stringify(sel)})`);
      if (await can('.ff-input:not([disabled])')) {
        const hidden = g.slots.map((x, i) => (x ? null : BANK[g.q].answers[i])).filter(Boolean);
        await type(ann, answered++ % 2 ? NONSENSE : hidden[hidden.length - 1] || NONSENSE);
      } else if (await can('[data-a="concede"]')) await ann.click('[data-a="concede"]');
      else if (await can('[data-a="reject"]')) await ann.click('[data-a="reject"]');
      else if (await can('[data-a="play"]')) await ann.click('[data-a="play"]');
      else if (await can('.ff-buzz')) { await s.sleep(2500); if (await can('.ff-buzz')) await ann.click('.ff-buzz'); }
      await s.sleep(300);
      g = await stateOf(s);
      if (g.last && g.last.pid !== g.order[0] && g.last.outcome === 'hit') botHits++;
    }
    console.log(`bots found answers: ${botHits > 0}`);
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('one phone with bots: ok');
  } finally {
    await s.close();
  }
}

// ------------------------------------------------- your own questions
{
  const s = await startSession({ players: 2, game: 'family-feud' });
  const [ann, ben] = s.phones;
  try {
    const mine = Array.from({ length: 4 }, (_, i) => `Name a gizmo in drawer ${i} | Zorbleflax${i} = 40 | Quintaroo${i} / blue gadget${i} = 30 | Vexelplum${i} = 20 | Mirtlewog${i}`);
    const text = `# our party\n${mine.join('\n')}\nOops | just one\n`;
    await ann.click('[data-a="list"]');
    await ann.until(`document.querySelector('.ff-list')`);
    await ann.eval(`(() => { const t = document.querySelector('.ff-list'); t.value = ${JSON.stringify(text)}; t.dispatchEvent(new Event('input', { bubbles: true })); })()`);
    await ann.until(`document.querySelector('.ff-count').innerText.includes('4 questions') && document.querySelector('.ff-count').innerText.includes('1 skipped')`);
    await ann.until(`!document.querySelector('input[value="mine"]').disabled`);
    await ann.click('input[value="mine"]');
    if (DOCS) await ann.shot(`${DOCS}/phone-questions.png`);
    await ann.click('[data-l="use"]');
    await s.tv.until(`document.querySelector('.ff-listline')?.innerText.includes("Ann's questions · 4")`);
    assert.ok(await ann.eval(`JSON.parse(localStorage.getItem('couchlink.family-feud.custom')).mode === 'mine'`), 'the phone remembers the list');
    for (const tab of [s.tv, ben]) {
      const t = await tab.eval('document.body.innerText');
      assert.ok(!/Zorbleflax|gizmo in drawer/i.test(t), 'pasted questions stay hidden before play');
    }
    await ben.until(`document.querySelector('.ff-plist')?.innerText.includes("Ann's questions")`);
    await ben.click('[data-a="start"]:not([disabled])');
    for (let r = 0; r < 2; r++) {
      let g = await waitState(s, (x) => x.round === r && x.phase === 'buzz', 15000, `round ${r + 1}`);
      await s.tv.until(`/gizmo in drawer/.test(document.querySelector('.ff-q')?.innerText || '')`);
      assert.ok(!/Zorbleflax|Quintaroo/i.test(await s.tv.eval(`document.querySelector('.ff-tv').innerText`)), 'answers hidden until said');
      const pid = await pidsOf(s);
      const phoneOf = { [pid.Ann]: ann, [pid.Ben]: ben };
      const face = phoneOf[g.face[0]];
      await face.click('.ff-buzz');
      await type(face, g.custom[g.q - BANK.length].answers[0].text.toLowerCase() + 's');
      g = await waitState(s, (x) => x.phase === 'choose');
      await face.click('[data-a="play"]');
      while (g.phase !== 'round_end') {
        g = await waitState(s, (x) => x.phase === 'answer' || x.phase === 'round_end');
        if (g.phase === 'round_end') break;
        const i = g.slots.findIndex((x) => !x);
        const a = g.custom[g.q - BANK.length].answers[i];
        await type(phoneOf[g.answerer], a.alts[a.alts.length - 1].toUpperCase());
        await waitState(s, (x) => x.slots.filter(Boolean).length > g.slots.filter(Boolean).length || x.phase === 'round_end');
        g = await stateOf(s);
      }
      await s.tv.until(`/Mirtlewog/i.test(document.querySelector('.ff-board').innerText)`);
      await ann.click('[data-a="next"]');
    }
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('your own questions: ok');
  } finally {
    await s.close();
  }
}
console.log('family-feud e2e: ok');
