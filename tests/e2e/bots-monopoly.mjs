// One phone against two Monopoly bots: real rolls from the phone, auctions
// on the phone's turn that the bots bid in, and the bots' own turns on the main screen.
//   node tests/e2e/bots-monopoly.mjs
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const s = await startSession({ players: 1 });
const [ann] = s.phones;
const T0 = Date.now();
const log = (m) => console.log(`[${((Date.now() - T0) / 1000).toFixed(1)}s] ${m}`);

// Taps whatever decision the phone faces, if any, and returns its name.
const decide = (skip = []) => `(() => {
  const order = ['pay', 'raise', 'askbust', 'bankrupt', 'accept', 'bid', 'pass', 'buy', 'decline', 'roll', 'end']
    .filter((a) => !${JSON.stringify(skip)}.includes(a));
  if (document.querySelector('.mo-sent')) return null; // waiting for the main screen to answer
  for (const a of order) {
    const b = document.querySelector('[data-a="' + a + '"]:not([disabled])');
    if (b) { b.click(); return a; }
  }
  return null;
})()`;
const tvLog = () => s.tv.eval(`document.querySelector('.mo-log')?.innerText || ''`);

try {
  await ann.click('[data-addbot]');
  await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
  await ann.click('[data-addbot]');
  await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
  await ann.click('[data-start="monopoly"]:not([disabled])');
  await s.tv.until(`document.querySelector('.mo-tv')`, 15000);
  log('game started with two bots');

  let rolls = 0, declined = 0, auctions = 0, botRolls = 0;
  const seen = new Set();
  const deadline = Date.now() + 600000;
  while ((rolls < 8 || auctions < 1) && Date.now() < deadline) {
    // What happened on the main screen since the last look.
    for (const line of (await tvLog()).split('\n')) {
      if (!line || seen.has(line)) continue;
      seen.add(line);
      if (/^(Robo|Beep) rolls/.test(line)) botRolls++;
      if (/at auction|No bids/.test(line)) { auctions++; log(`auction: ${line}`); }
    }
    if (/Ann is bankrupt|wins the game/.test([...seen].join('\n'))) break;
    // Ann sends her first deeds to auction, so the bots must bid on her turn.
    const did = await ann.eval(decide(declined < 2 ? ['buy'] : []));
    if (did === 'roll') { rolls++; log(`roll ${rolls}`); }
    if (did === 'decline') { declined++; log('Ann sends a deed to auction'); }
    if (did === 'bid' || did === 'pass') log(`Ann ${did === 'bid' ? 'bids' : 'passes'}`);
    if (did === 'accept') log('Ann accepts an offer from a bot');
    if (!did) await s.sleep(300);
    else await s.sleep(150);
  }
  assert.ok(rolls >= 8, `Ann rolled ${rolls} times`);
  assert.ok(auctions >= 1, 'an auction closed, so the bots bid');
  assert.ok(botRolls >= 4, `bots rolled ${botRolls} times`);

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log(`bots-monopoly e2e: ok (${rolls} rolls by Ann, ${botRolls} by bots, ${auctions} auctions)`);
} catch (e) {
  console.error(s.logs().split('\n').slice(-30).join('\n'));
  for (const t of [s.tv, ann]) console.error(`--- ${t.label} screen\n${await t.text().catch(() => '?')}`);
  throw e;
} finally {
  await s.close();
}
