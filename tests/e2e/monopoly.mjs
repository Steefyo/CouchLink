// Plays the opening of Monopoly through real TV and phone tabs.
//   node tests/e2e/monopoly.mjs                # check
//   node tests/e2e/monopoly.mjs --screenshots  # also refresh docs/games/monopoly/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/monopoly' : null;
const s = await startSession({ players: 3, game: 'monopoly' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const t0 = Date.now();
const log = (m) => console.log(`[${((Date.now() - t0) / 1000).toFixed(1)}s] ${m}`);

// Taps whatever decision this phone faces, if any, and returns its name.
// `skip` leaves some decisions out.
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
const has = (p, sel) => p.eval(`!!document.querySelector(${JSON.stringify(sel)})`);

try {
  const phones = s.phones;
  const [ann] = phones;
  await ann.until(`document.querySelector('[data-a="roll"]')`);
  assert.ok((await s.tv.text()).includes('MONOPOLY'));

  let rolls = 0, buyShot = false, bids = 0;
  const deadline = Date.now() + 240000;
  while ((rolls < 12 || bids < 1) && Date.now() < deadline) {
    let acted = false;
    for (const [i, p] of phones.entries()) {
      // Sealed bids: Ann bids $20, and the main screen must not learn it.
      if (i === 0 && await has(p, '[data-a="bid"]')) {
        await p.eval(`(() => { for (let k = 0; k < 40; k++) document.querySelector('[data-bid="-10"]')?.click(); })()`);
        await p.click('[data-bid="10"]');
        await p.click('[data-bid="10"]');
        await p.click('[data-a="bid"]');
        // If Ann bid last the auction closes at once (and the main screen reveals every
        // bid, as it should); otherwise her bid stays sealed.
        const open = await p.until(`document.body.innerText.includes('Your sealed bid: $20') ? 'open'
          : !document.querySelector('[data-a="bid"]') ? 'closed' : ''`);
        if (open === 'open') {
          const tv = await s.tv.eval(`document.querySelector('.mo-status')?.innerText || ''`);
          assert.ok(!tv.includes('$'), `the main screen never shows a sealed bid: ${tv}`);
        }
        bids++;
        log('sealed bid placed');
        acted = true;
        continue;
      }
      if (DOCS && !buyShot && i !== 1 && await has(p, '[data-a="buy"]:not([disabled])')) {
        await p.send('Page.bringToFront');
        await p.shot(`${DOCS}/phone-buy.png`);
        buyShot = true;
      }
      // Ben sends everything he lands on to auction.
      const did = await p.eval(decide(i === 1 ? ['buy'] : []));
      if (did) {
        acted = true;
        if (did === 'roll') { rolls++; log(`roll ${rolls}`); }
      }
    }
    if (!acted) await sleep(250);
  }
  assert.ok(rolls >= 12, `played ${rolls} rolls`);
  assert.ok(bids >= 1, 'held an auction');

  const owned = await s.tv.eval(`document.querySelectorAll('.mo-sq.owned').length`);
  assert.ok(owned > 0, 'deeds were bought');

  // A private trade offer: the main screen only says who is negotiating.
  let offered = false;
  for (let k = 0; k < 80 && !offered; k++) {
    for (const p of phones) {
      if (await has(p, '[data-a="end"]') && await has(p, '[data-a="trade"]')) {
        await p.click('[data-a="trade"]');
        if (!(await has(p, '[data-tg]'))) { await p.click('[data-a="untrade"]'); await p.click('[data-a="end"]'); continue; }
        for (let c = 0; c < 5; c++) await p.click('[data-tc="give"][data-d="50"]');
        await p.click('[data-tg]');
        log('proposing a trade');
        await p.click('[data-a="propose"]:not([disabled])');
        await s.tv.until(`document.body.innerText.includes('negotiating')`);
        assert.ok(!(await s.tv.text()).includes('$250'), 'trade terms stay on the phones');
        let target = null;
        for (const x of phones) if (await has(x, '[data-a="accept"]')) target = x;
        assert.ok(target, 'the other side sees the offer');
        if (DOCS) {
          await target.send('Page.bringToFront'); // a background tab may never paint a screenshot
          await target.shot(`${DOCS}/phone-offer.png`);
        }
        await target.click('[data-a="reject"]');
        offered = true;
        break;
      }
      await p.eval(decide(['end']));
    }
    if (!offered) await sleep(300);
  }
  assert.ok(offered, 'made a trade offer');
  log('trade offer done');

  if (DOCS) {
    // TV mid-roll at night, the calm board by day.
    let roller = null;
    for (let k = 0; k < 120 && !roller; k++) {
      for (const p of phones) if (!roller && await has(p, '[data-a="roll"]')) roller = p;
      if (!roller) {
        for (const p of phones) await p.eval(decide(['roll']));
        await sleep(300);
      }
    }
    assert.ok(roller, 'someone gets to roll');
    log('screenshots');
    await s.theme('night');
    await roller.send('Page.bringToFront');
    await roller.shot(`${DOCS}/phone-roll-night.png`);
    await s.tv.send('Page.bringToFront');
    await roller.click('[data-a="roll"]');
    await sleep(1300);
    await s.tv.shot(`${DOCS}/tv-night.png`);
    await s.theme('day');
    await sleep(9000);
    await s.tv.shot(`${DOCS}/tv-day.png`);
  }

  const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
  assert.deepEqual(errors, [], 'no page errors');
  console.log('monopoly e2e: ok');
} catch (e) {
  console.error(s.logs().split('\n').slice(-30).join('\n'));
  for (const t of [s.tv, ...s.phones]) console.error(`--- ${t.label} screen\n${await t.text().catch(() => '?')}`);
  throw e;
} finally {
  await s.close();
}
