// Plays Werewolf through real TV and phone tabs: roles, a night kill, a
// tied vote, a Doctor's save, a vote the host ends early, the village's win
// and a rematch; then one phone with four bots.
//   node tests/e2e/werewolf.mjs                # check
//   node tests/e2e/werewolf.mjs --screenshots  # also refresh docs/games/werewolf/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/werewolf' : null;
const T = 20000;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const errorsOf = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
const mockVibrate = (p) => p.eval(`(() => { window.__vib = []; Object.defineProperty(navigator, 'vibrate', { configurable: true, value: (x) => { window.__vib.push(x); return true; } }); })()`);
const ROLE_WORDS = ['Werewolf', 'Seer', 'Doctor', 'Villager'];

/** The main screen never shows a living player's role. */
async function tvKeepsSecrets(tv) {
  const r = await tv.eval(`[...document.querySelectorAll('.ww-seat[data-alive="1"]')].map((s) => s.innerText + (s.querySelector('[data-role]') ? ' HAS-ROLE' : ''))`);
  assert.ok(r.length > 0);
  for (const t of r) {
    assert.ok(!t.includes('HAS-ROLE'), `a living seat shows a role: ${t}`);
    for (const w of ROLE_WORDS) assert.ok(!t.includes(w), `a living seat says ${w}`);
  }
}

async function settledShot(tab, file) {
  await tab.send('Page.bringToFront');
  await sleep(1200);
  return tab.shot(file);
}

const peek = (p, on) => p.eval(`document.querySelector('.ww-card')?.dispatchEvent(new PointerEvent('${on ? 'pointerdown' : 'pointerup'}', { bubbles: true }))`);

// ------------------------------------------------------------ 5 phones
{
  const s = await startSession({ players: 5, game: 'werewolf' });
  try {
    const { tv, phones } = s;
    for (const p of phones) await p.until(`document.querySelector('.ww-card')`, T);
    await tv.until(`document.querySelectorAll('.ww-seat').length === 5`, T);
    const pidOf = Object.fromEntries(await tv.eval(`[...document.querySelectorAll('.ww-seat')].map((x) => [x.querySelector('.ww-seat-name').textContent, x.dataset.pid])`));
    const names = ['Ann', 'Ben', 'Cas', 'Dee', 'Eli'];
    const P = {};
    for (const [i, p] of phones.entries()) {
      const role = await p.eval(`document.querySelector('.ww-role-name').textContent`);
      P[names[i]] = { tab: p, role, pid: pidOf[names[i]], name: names[i] };
    }
    const all = Object.values(P);
    const by = (r) => all.filter((x) => x.role === r);
    assert.equal(by('Werewolf').length, 1);
    assert.equal(by('Seer').length, 1);
    assert.equal(by('Doctor').length, 1);
    assert.equal(by('Villager').length, 2);
    const [W] = by('Werewolf'), [S] = by('Seer'), [D] = by('Doctor'), [V1, V2] = by('Villager');
    console.log('roles:', all.map((x) => `${x.name}=${x.role}`).join(' '));
    await tvKeepsSecrets(tv);
    for (const x of all) await mockVibrate(x.tab);

    for (const x of all) await x.tab.click('[data-a="ready"]');
    for (const x of all) await x.tab.until(`document.body.innerText.includes('Tap a name')`, T);
    await tv.until(`document.querySelector('.ww-phase')?.textContent === 'Night 1'`, T);
    // Every night screen has the same shape whatever the role.
    const shapes = await Promise.all(all.map((x) => x.tab.eval(`[document.querySelectorAll('.ww-name').length, document.querySelector('.ww-prompt').textContent, !!document.querySelector('.ww-card-cover')].join('|')`)));
    assert.equal(new Set(shapes).size, 1, `night screens differ: ${shapes}`);

    const pick = (x, target) => x.tab.click(`[data-pick="${target.pid}"]:not([disabled])`);
    const vote = (x, target) => x.tab.click(`[data-vote="${target.pid}"]:not([disabled])`);

    // Night 1: the wolf kills V1, the doctor protects themself, the seer finds the wolf.
    await pick(S, W);
    await peek(S.tab, true);
    assert.ok((await S.tab.eval(`document.querySelector('.ww-card-extra').textContent`)).includes('is a werewolf'));
    await peek(S.tab, false);
    await pick(D, D);
    await pick(V1, W);
    await pick(V2, W);
    await tvKeepsSecrets(tv);
    await pick(W, V1);
    await tv.until(`document.querySelector('.ww-moment.dawn')`, T);
    await tv.until(`document.querySelector('.ww-seat[data-pid="${V1.pid}"][data-alive="0"] [data-role="villager"]')`, T);
    await V1.tab.until(`window.__vib.some((x) => Array.isArray(x) && x.length === 3)`, T);
    await V1.tab.until(`document.body.innerText.includes('You are a ghost')`, T);
    assert.equal(await V1.tab.eval(`document.querySelectorAll('.ww-roster li').length`), 5, 'ghost view shows every role');
    await tvKeepsSecrets(tv);
    console.log('night 1, kill, seer, ghost: ok');

    // Day 1: a 2-2 tie eliminates nobody.
    for (const x of [W, S, D, V2]) await x.tab.until(`document.querySelector('[data-vote]')`, T);
    await vote(W, S);
    await vote(V2, S);
    await vote(S, W);
    await tv.until(`document.querySelectorAll('.ww-tally li').length === 2`, T);
    await tvKeepsSecrets(tv);
    if (DOCS) {
      await sleep(6000); // let the dawn moment finish
      await settledShot(tv, `${DOCS}/tv-day.png`);
      await settledShot(V2.tab, `${DOCS}/phone-vote.png`);
    }
    await vote(D, W);
    await tv.until(`document.querySelector('.ww-moment.verdict.none')`, T);
    await tv.until(`document.querySelector('.ww-phase')?.textContent === 'Night 2'`, T);
    assert.equal(await tv.eval(`document.querySelectorAll('.ww-seat[data-alive="1"]').length`), 4);
    console.log('day 1, tie: ok');

    // Night 2: the doctor may not protect themself again, and saves V2.
    await D.tab.until(`document.body.innerText.includes('Tap a name')`, T);
    assert.ok(await D.tab.eval(`document.querySelector('[data-pick="${D.pid}"]').disabled`), 'doctor cannot repeat');
    if (DOCS) {
      await sleep(7000);
      await peek(S.tab, true);
      await settledShot(S.tab, `${DOCS}/phone-peek.png`);
      await s.theme('night');
      await settledShot(tv, `${DOCS}/tv-night.png`);
      await peek(S.tab, true);
      await settledShot(S.tab, `${DOCS}/phone-peek-night.png`);
      await peek(S.tab, false);
      await s.theme('day');
    }
    await pick(D, V2);
    await pick(S, D);
    await pick(V2, W);
    await pick(W, V2);
    await tv.until(`document.querySelector('.ww-moment.dawn.none')`, T);
    await tv.until(`document.body.innerText.includes('The Doctor saved someone')`, T);
    assert.equal(await tv.eval(`document.querySelectorAll('.ww-seat[data-alive="1"]').length`), 4);
    console.log('night 2, save: ok');

    // Day 2: three vote for the wolf and the host ends the vote.
    for (const x of [S, D, V2]) { await x.tab.until(`document.querySelector('[data-vote]')`, T); await vote(x, W); }
    const host = P.Ann;
    await host.tab.click('[data-a="close"]');
    await host.tab.click('[data-a="close"]'); // confirm
    await tv.until(`document.body.innerText.includes('The village wins')`, T);
    await tv.until(`document.querySelectorAll('.ww-seat [data-role]').length === 5`, T);
    for (const x of all) await x.tab.until(`document.body.innerText.includes('The village wins')`, T);
    console.log('day 2, host ends the vote, village wins: ok');

    await S.tab.click('[data-a="rematch"]');
    for (const x of all) await x.tab.until(`document.querySelector('[data-a="ready"]')`, T);
    await tvKeepsSecrets(tv);
    console.log('rematch: ok');
    assert.deepEqual(errorsOf(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}

// ------------------------------------------------------ 1 phone, 4 bots
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    for (let n = 1; n <= 4; n++) {
      await ann.click('[data-addbot]');
      await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === ${n}`);
    }
    await ann.click('[data-start="werewolf"]:not([disabled])');
    await ann.click('[data-a="ready"]', T);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.ww-tv .ww-bot').length`), 4, 'bots are marked');
    const end = Date.now() + 240000;
    let acted = 0;
    while (Date.now() < end) {
      const state = await ann.eval(`document.body.innerText.includes('wins') ? 'over'
        : document.querySelector('[data-pick]:not([disabled])') && !document.querySelector('.ww-names.done') ? 'night'
        : document.querySelector('[data-vote]') && !/You (vote|skip)/.test(document.querySelector('.ww-prompt')?.textContent || '') ? 'day' : 'wait'`);
      if (state === 'over') break;
      if (state === 'night') { await ann.click('[data-pick]:not([disabled])'); acted++; }
      else if (state === 'day') { await ann.click('[data-a="skip"]'); acted++; }
      else await sleep(400);
      if (state !== 'wait' && await s.tv.eval(`!!document.querySelector('.ww-seat')`)) await tvKeepsSecrets(s.tv).catch(async (e) => { if (!(await s.tv.text()).includes('wins')) throw e; });
    }
    await s.tv.until(`/The (village|werewolves) wins?/.test(document.body.innerText)`, 30000);
    assert.ok(acted >= 1);
    console.log('one phone with four bots, played to the end: ok');
    assert.deepEqual(errorsOf(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
console.log('werewolf e2e: ok');
