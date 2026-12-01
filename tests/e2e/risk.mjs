// Plays the opening turns of Risk through real TV and phone tabs.
//   node tests/e2e/risk.mjs                # check
//   node tests/e2e/risk.mjs --screenshots  # also refresh docs/games/risk/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/risk' : null;
const s = await startSession({ players: 3, game: 'risk' });
const { tv, phones } = s;
const T0 = Date.now();
const step = (m) => process.env.RK_TRACE && console.log(`${((Date.now() - T0) / 1000).toFixed(1)}s ${m}`);
const has = (p, sel) => p.eval(`!!document.querySelector(${JSON.stringify(sel)})`);
const phase = () => tv.eval(`document.querySelector('.rsk-tv')?.dataset.phase`);

// The main screen is public: no card faces, no hands, ever.
async function tvIsClean() {
  const text = await tv.text();
  for (const bad of ['Infantry', 'Cavalry', 'Artillery', 'Wild', 'Your cards']) {
    assert.ok(!text.includes(bad), `TV shows "${bad}"`);
  }
  assert.equal(await tv.eval(`document.querySelectorAll('.rsk-card, .rsk-hand').length`), 0);
}

/** The phone whose turn it is (only it has the end-phase button). */
async function current() {
  for (let i = 0; i < 50; i++) {
    for (const p of phones) if (await has(p, '[data-a="next"]')) return p;
    await s.sleep(100);
  }
  throw new Error('nobody has the turn\n' + s.logs());
}

/** Whoever is being attacked rolls 2 dice if they may, else 1. */
async function defend() {
  for (let i = 0; i < 50; i++) {
    for (const p of phones) {
      if (await has(p, '[data-def="2"]')) { await p.click('[data-def="2"]'); return p; }
      if (await has(p, '[data-def]')) { await p.click('[data-def]'); return p; }
    }
    await s.sleep(100);
  }
  throw new Error('no defender phone\n' + s.logs());
}

/** Clicks the row with the most (or fewest) armies matching a selector. */
async function pickRow(p, sel, most = true) {
  const i = await p.eval(`(() => {
    const rows = [...document.querySelectorAll(${JSON.stringify(sel)})];
    let best = 0;
    rows.forEach((r, i) => { const a = +r.dataset.armies, b = +rows[best].dataset.armies; if (${most} ? a > b : a < b) best = i; });
    return rows.length ? best : -1;
  })()`);
  assert.ok(i >= 0, `no row for ${sel}`);
  await p.eval(`document.querySelectorAll(${JSON.stringify(sel)})[${i}].click()`);
  await s.sleep(150);
}

async function reinforce(p) {
  await p.until(`document.querySelector('.rsk-phone h2')?.textContent.match(/Place|Trade|Reinforced/)`);
  if (await has(p, '[data-a="best"]:not([disabled])')) {
    await p.click('[data-a="best"]');
    await p.click('[data-a="trade"]:not([disabled])');
  }
  while (await has(p, '.rsk-row[data-t]') && !(await has(p, '[data-a="next"]:not([disabled])'))) {
    await pickRow(p, '.rsk-row[data-t]');
    await p.click('[data-a="put-all"]');
  }
  await p.click('[data-a="next"]:not([disabled])');
}

let battles = 0, conquests = 0, shots = { tv: false, attack: false, defend: false };

async function attack(p, { rounds = 3, blitz = false } = {}) {
  for (let r = 0; r < rounds; r++) {
    // After a battle the phone stays on the same matchup; step back to the list.
    if (await has(p, '[data-a="untarget"]')) await p.click('[data-a="untarget"]');
    if (await has(p, '[data-a="unpick"]')) await p.click('[data-a="unpick"]');
    await p.until(`document.querySelector('.rsk-phone h2')?.textContent.startsWith('Attack')`);
    if (!(await has(p, '.rsk-row[data-t]'))) break;
    await pickRow(p, '.rsk-row[data-t]');
    await pickRow(p, '.rsk-row[data-to]', false);
    // The main screen highlights the chosen pair.
    await tv.until(`document.querySelector('.rsk-t.src') && document.querySelector('.rsk-t.tgt')`);
    await p.until(`document.querySelector('[data-a="roll"]')`);
    if (DOCS && !shots.attack) { await p.shot(`${DOCS}/phone-attack.png`); shots.attack = true; }
    const before = await tv.eval(`document.querySelector('.rsk-battle')?.dataset.seq || ''`);
    if (blitz) {
      await p.click('[data-a="blitz"]');
    } else {
      await p.click('[data-a="roll"]');
      await tv.until(`document.querySelector('.rsk-battle.pending')`);
      if (DOCS && !shots.defend) {
        const d = await (async () => { for (const q of phones) if (await has(q, '[data-def]')) return q; })();
        await d.shot(`${DOCS}/phone-defend.png`);
        shots.defend = true;
      }
      await defend();
    }
    await tv.until(`+(document.querySelector('.rsk-battle')?.dataset.seq || 0) > ${+before || 0} && document.querySelector('.rsk-battle .rsk-die')`);
    battles++;
    step(`battle ${battles}`);
    // Mid-game TV shots while the dice battle is up on the map.
    if (DOCS && (battles === 8 || battles === 10)) {
      await tv.until(`document.querySelector('.rsk-clash:not(.wait)')`);
      await s.sleep(1300);
      await tv.shot(`${DOCS}/tv-${battles === 8 ? 'night' : 'day'}.png`);
      await tv.eval('window.rkHoldBattle = false');
    }
    if (DOCS && (battles === 7 || battles === 9)) await tv.eval('window.rkHoldBattle = true');
    if (DOCS && battles === 7) await s.theme('night');
    if (DOCS && battles === 8) await s.theme('day');
    await s.sleep(200);
    if (await has(p, '[data-a="occupy"]')) {
      conquests++;
      await p.click('[data-step]:last-of-type');
      await p.click('[data-a="occupy"]');
    }
  }
  await p.click('[data-a="next"]'); // end attacks
}

try {
  // Everyone deploys at once.
  for (const p of phones) await p.click('[data-a="autoplace"]');
  await tv.until(`document.querySelector('.rsk-tv')?.dataset.phase === 'reinforce'`);
  await tvIsClean();

  for (let turn = 0; turn < 6; turn++) {
    step(`turn ${turn}`);
    const p = await current();
    await reinforce(p);
    step('reinforced');
    await attack(p, { rounds: turn < 3 ? 3 : 2, blitz: turn % 3 === 2 });
    if ((await phase()) === 'over') break;
    // Fortify: skip, which ends the turn.
    await p.until(`document.querySelector('.rsk-phone h2')?.textContent.match(/Fortify|Move/)`);
    await p.click('[data-a="next"]');
    await tvIsClean();
  }
  assert.ok(battles >= 6, `battles fought: ${battles}`);

  step('absent defender');
  // An absent defender: the defender's phone rolls by itself after a timeout.
  const p = await current();
  await reinforce(p);
  await pickRow(p, '.rsk-row[data-t]');
  await pickRow(p, '.rsk-row[data-to]', false);
  await p.click('[data-a="roll"]');
  await tv.until(`document.querySelector('.rsk-battle.pending')`);
  await tv.until(`!document.querySelector('.rsk-battle.pending')`, 15000);
  await s.sleep(1300); // let the dice land
  await tvIsClean();

  step('cards');
  if (DOCS) {
    // A phone holding cards, by day and by night.
    let cardPhone = phones[0];
    for (const q of phones) if (await has(q, '.rsk-card')) { cardPhone = q; break; }
    await cardPhone.eval(`document.querySelector('.rsk-hand')?.scrollIntoView({ block: 'center' })`);
    await cardPhone.send('Page.bringToFront');
    await cardPhone.shot(`${DOCS}/phone-cards.png`);
    await s.theme('night');
    await cardPhone.eval(`document.querySelector('.rsk-hand')?.scrollIntoView({ block: 'center' })`);
    await cardPhone.shot(`${DOCS}/phone-cards-night.png`);
    await s.theme('day');
  }

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log(`risk e2e: ok (${battles + 1} battles, ${conquests} with a choice of armies to move in)`);
} catch (e) {
  console.error(s.logs().split('\n').slice(-30).join('\n'));
  throw e;
} finally {
  await s.close();
}
