// One phone against two Risk bots: the phone deploys, attacks (the bots
// defend on the main screen), defends against the bots, and the bots play their turns.
//   node tests/e2e/bots-risk.mjs
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const s = await startSession({ players: 1 });
const { tv } = s;
const [ann] = s.phones;
const T0 = Date.now();
const log = (m) => console.log(`[${((Date.now() - T0) / 1000).toFixed(1)}s] ${m}`);
const has = (p, sel) => p.eval(`!!document.querySelector(${JSON.stringify(sel)})`);
const phase = () => tv.eval(`document.querySelector('.rsk-tv')?.dataset.phase`);
const h2 = () => ann.eval(`document.querySelector('.rsk-phone h2')?.textContent || ''`);

/** Clicks the row with the most (or fewest) armies matching a selector. */
async function pickRow(sel, most = true) {
  const i = await ann.eval(`(() => {
    const rows = [...document.querySelectorAll(${JSON.stringify(sel)})];
    let best = 0;
    rows.forEach((r, i) => { const a = +r.dataset.armies, b = +rows[best].dataset.armies; if (${most} ? a > b : a < b) best = i; });
    return rows.length ? best : -1;
  })()`);
  if (i < 0) return false;
  await ann.eval(`document.querySelectorAll(${JSON.stringify(sel)})[${i}].click()`);
  await s.sleep(150);
  return true;
}

let defences = 0, botDefences = 0, battles = 0;

async function defendIfAttacked() {
  if (await has(ann, '[data-def]')) {
    await ann.click(await has(ann, '[data-def="2"]') ? '[data-def="2"]' : '[data-def]');
    defences++;
    log(`Ann defends against a bot (${defences})`);
    return true;
  }
  return false;
}

async function myTurn() {
  await ann.until(`document.querySelector('.rsk-phone h2')?.textContent.match(/Place|Trade|Reinforced/)`, 15000);
  if (await has(ann, '[data-a="best"]:not([disabled])')) {
    await ann.click('[data-a="best"]');
    await ann.click('[data-a="trade"]:not([disabled])');
  }
  while (await has(ann, '.rsk-row[data-t]') && !(await has(ann, '[data-a="next"]:not([disabled])'))) {
    await pickRow('.rsk-row[data-t]');
    await ann.click('[data-a="put-all"]');
  }
  await ann.click('[data-a="next"]:not([disabled])');
  // Two attacks with the biggest stack on the weakest neighbour; a bot defends.
  for (let r = 0; r < 2; r++) {
    if (await has(ann, '[data-a="untarget"]')) await ann.click('[data-a="untarget"]');
    if (await has(ann, '[data-a="unpick"]')) await ann.click('[data-a="unpick"]');
    await ann.until(`document.querySelector('.rsk-phone h2')?.textContent.startsWith('Attack')`);
    if (!(await pickRow('.rsk-row[data-t]'))) break;
    if (!(await pickRow('.rsk-row[data-to]', false))) break;
    const seqBefore = await tv.eval(`document.querySelector('.rsk-battle[data-seq]')?.dataset.seq || ''`);
    await ann.click('[data-a="roll"]');
    // Nobody taps on a phone: the bot's defence comes from the main screen. The
    // "waiting for the defender" state can be too short to see, so wait for the
    // new battle's result instead.
    await tv.until(`(document.querySelector('.rsk-battle[data-seq]')?.dataset.seq || '') !== ${JSON.stringify(seqBefore)}`, 10000);
    botDefences++;
    battles++;
    log(`a bot defended (${botDefences})`);
    await s.sleep(300);
    if (await has(ann, '[data-a="occupy"]')) {
      await ann.click('[data-step]:last-of-type');
      await ann.click('[data-a="occupy"]');
    }
    if ((await phase()) === 'over') return;
  }
  await ann.click('[data-a="next"]'); // end attacks
  await ann.until(`document.querySelector('.rsk-phone h2')?.textContent.match(/Fortify|Move/)`);
  await ann.click('[data-a="next"]'); // skip fortifying: the turn passes to the bots
}

try {
  await ann.click('[data-addbot]');
  await tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
  await ann.click('[data-addbot]');
  await tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
  await ann.click('[data-start="risk"]:not([disabled])');
  await tv.until(`document.querySelector('.rsk-tv')`, 15000);
  log('game started with two bots');
  await ann.click('[data-a="autoplace"]');
  // The bots deploy by themselves.
  await tv.until(`document.querySelector('.rsk-tv')?.dataset.phase !== 'setup'`, 60000);
  log('deployment done');

  let turns = 0;
  const deadline = Date.now() + 600000;
  while (turns < 3 && Date.now() < deadline) {
    if ((await phase()) === 'over') break;
    if (await defendIfAttacked()) { await s.sleep(300); continue; }
    if (await has(ann, '[data-a="next"]') && /Place|Trade|Reinforced/.test(await h2())) {
      await myTurn();
      turns++;
      log(`turn ${turns} done`);
      continue;
    }
    await s.sleep(300);
  }
  assert.ok(turns >= 3 || (await phase()) === 'over', `Ann played ${turns} turns`);
  assert.ok(botDefences >= 1, 'a bot defended on Ann\'s turn');
  // Ann's turn came back, so the bots played theirs.
  assert.ok(turns >= 2, 'bots finished their turns');

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log(`bots-risk e2e: ok (${turns} turns, ${battles} battles with bot defence, ${defences} defences against bots)`);
} catch (e) {
  console.error(s.logs().split('\n').slice(-30).join('\n'));
  for (const t of [tv, ann]) console.error(`--- ${t.label} screen\n${await t.text().catch(() => '?')}`);
  throw e;
} finally {
  await s.close();
}
