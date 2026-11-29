// One phone against two Catan bots: the opening, several real turns from
// the phone, a trade offer the bots answer, and the bots' own turns on the main screen.
//   node tests/e2e/bots-catan.mjs
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const s = await startSession({ players: 1 });
const [ann] = s.phones;
const T0 = Date.now();
const log = (m) => console.log(`[${((Date.now() - T0) / 1000).toFixed(1)}s] ${m}`);
const has = (p, sel) => p.eval(`!!document.querySelector(${JSON.stringify(sel)})`);
const tvData = (k) => s.tv.eval(`document.querySelector('.ct-tv')?.dataset.${k} ?? ''`);
const tvSeq = async () => +(await tvData('seq'));
const mine = () => ann.eval(`(() => { const d = document.querySelector('.ct-phone')?.dataset; return !!d && d.me === d.turn; })()`);
const phonePhase = () => ann.eval(`document.querySelector('.ct-phone')?.dataset.phase || ''`);

async function changed(seq) {
  await s.tv.until(`+document.querySelector('.ct-tv')?.dataset.seq > ${seq}`, 15000);
  await s.sleep(250);
}

/** Taps a glowing spot on the phone's mini-map, then confirms. */
async function place(frac) {
  await ann.until(`document.querySelectorAll('.ct-spot').length > 0`);
  const n = await ann.eval(`document.querySelectorAll('.ct-spot').length`);
  const i = Math.min(n - 1, Math.floor(n * frac));
  const seq = await tvSeq();
  await ann.click(`.ct-spots > .ct-spot:nth-child(${i + 1})`);
  await ann.click('[data-a="confirm"]:not([disabled])');
  await changed(seq);
}

/** Offers one card of the biggest pile for a missing one; the bots answer on the main screen. */
async function offerTrade() {
  await ann.click('[data-a="trade"]');
  const res = await ann.eval(`[...document.querySelectorAll('.ct-hand .ct-card b')].map((b) => +b.textContent)`);
  const give = res.indexOf(Math.max(...res));
  const want = res.findIndex((n, i) => n === 0 && i !== give);
  if (res[give] === 0 || want < 0) { await ann.click('[data-a="back"]'); return null; }
  await ann.click(`[data-tg="give:${give}:1"]`);
  await ann.click(`[data-tg="get:${want}:1"]`);
  const seq = await tvSeq();
  await ann.click('[data-a="offer"]:not([disabled])');
  await changed(seq);
  // Both bots decline (the offer stays, "Declined by …") or one accepts (it closes).
  await ann.until(`(() => { const t = document.body.innerText; return !document.querySelector('.ct-offer') || /Declined by [^\\n]+, /.test(t); })()`, 20000);
  const accepted = !(await has(ann, '.ct-offer'));
  if (!accepted) {
    const sq = await tvSeq();
    await ann.click('[data-a="cancel-offer"]');
    await changed(sq);
  }
  await ann.click('[data-a="back"]');
  return accepted;
}

try {
  await ann.click('[data-addbot]');
  await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
  await ann.click('[data-addbot]');
  await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
  await ann.click('[data-start="catan"]:not([disabled])');
  await s.tv.until(`document.querySelector('.ct-tv')`, 15000);
  log('game started with two bots');

  let turns = 0, built = 0, trade = null, robbed = 0;
  const botTurns = new Set();
  const deadline = Date.now() + 600000;
  while (turns < 6 && Date.now() < deadline) {
    const tvPhase = await tvData('phase');
    if (tvPhase === 'over') break;
    const turn = await tvData('turn');
    if (turn && turn.startsWith('b') && ['roll', 'main'].includes(tvPhase)) botTurns.add(turn);
    if (await has(ann, '[data-a="discard"]')) {
      for (let k = 0; k < 20 && await has(ann, '[data-d][data-n="1"]:not([disabled])'); k++) await ann.click('[data-d][data-n="1"]:not([disabled])');
      const seq = await tvSeq();
      await ann.click('[data-a="discard"]:not([disabled])');
      await changed(seq);
      continue;
    }
    if (!(await mine())) { await s.sleep(300); continue; }
    const ph = await phonePhase();
    if (ph === 'setup_settlement') { await place(0.5); log('settlement placed'); continue; }
    if (ph === 'setup_road' || ph === 'road_building') { await place(0); continue; }
    if (ph === 'robber') { robbed++; await place(0.5); continue; }
    if (ph === 'steal') { const seq = await tvSeq(); await ann.click('[data-steal]'); await changed(seq); continue; }
    if (ph === 'roll') {
      const seq = await tvSeq();
      await ann.click('[data-a="roll"]');
      await changed(seq);
      continue;
    }
    if (ph === 'main') {
      if (trade === null) { trade = await offerTrade(); log(`trade offer ${trade === null ? 'skipped' : trade ? 'accepted' : 'declined'} by the bots`); }
      for (const kind of ['city', 'settlement', 'road']) {
        if (await has(ann, `.ct-build.ok[data-build="${kind}"]`)) {
          await ann.click(`.ct-build.ok[data-build="${kind}"]`);
          await place(0.5);
          built++;
        }
      }
      const seq = await tvSeq();
      await ann.click('[data-a="end"]');
      await changed(seq);
      turns++;
      log(`turn ${turns} done`);
      continue;
    }
    await s.sleep(300);
  }
  assert.ok(turns >= 6 || (await tvData('phase')) === 'over', `played ${turns} turns`);
  assert.ok(botTurns.size >= 2, `both bots took turns: ${[...botTurns]}`);

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log(`bots-catan e2e: ok (${turns} turns, ${built} builds, ${robbed} robber moves, trade ${trade === null ? 'skipped' : trade ? 'accepted' : 'declined'})`);
} catch (e) {
  console.error(s.logs().split('\n').slice(-30).join('\n'));
  for (const t of [s.tv, ann]) console.error(`--- ${t.label} screen\n${await t.text().catch(() => '?')}`);
  throw e;
} finally {
  await s.close();
}
