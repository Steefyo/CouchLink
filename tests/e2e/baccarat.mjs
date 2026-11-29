// Plays coups of Baccarat through real TV and phone tabs, then a single
// phone against two bots.
//   node tests/e2e/baccarat.mjs                # check
//   node tests/e2e/baccarat.mjs --screenshots  # also refresh docs/games/baccarat/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/baccarat' : null;

const chipsOf = (p) => p.eval(`+document.querySelector('.bc-stats b').textContent.replace(/[^0-9]/g, '')`);
const coupOnTv = (s) => s.tv.eval(`+(document.querySelector('.bc-coup b')?.textContent || 0)`);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

/** Picks a chip and taps a spot `times` times; waits for the mat to show it. */
async function bet(p, chip, spot, times = 1) {
  await p.click(`[data-chip="${chip}"]:not([disabled])`);
  for (let i = 0; i < times; i++) {
    const before = await p.eval(`document.querySelector('[data-spot="${spot}"] .bc-spot-chip')?.textContent || ''`);
    await p.click(`[data-spot="${spot}"]:not([disabled])`);
    await p.until(`(document.querySelector('[data-spot="${spot}"] .bc-spot-chip')?.textContent || '') !== ${JSON.stringify(before)}`);
  }
}

/** Waits until a phone shows its verdict (the main screen has turned the cards by then). */
const verdict = (p, coup, ms = 20000) => p.until(`document.querySelector('.bc-phone[data-coup="${coup}"] .bc-ph-verdict')?.textContent.trim()`, ms);

// ------------------------------------------------------ three phones
{
  const s = await startSession({ players: 3, game: 'baccarat' });
  const shot = async (tab, file) => { if (DOCS) await tab.shot(`${DOCS}/${file}`); };
  try {
    const [ann, ben, cas] = s.phones;
    await s.tv.until(`document.querySelector('.bc-felt')`, 15000);
    for (const p of s.phones) await p.until(`document.querySelector('.bc-mat')`);
    assert.match(await s.tv.text(), /Place your bets/);

    for (let round = 1; round <= 3; round++) {
      const start = await Promise.all(s.phones.map(chipsOf));
      // Ann backs the Player, Ben the Banker with a Tie on the side, Cas sits
      // the first coup out and then plays the pairs.
      await bet(ann, 100, 'player', 2);
      await bet(ben, 25, 'banker', 3);
      await bet(ben, 5, 'tie');
      assert.equal(await chipsOf(ben), start[1] - 80, 'chips leave the rack as they are placed');
      await ben.click('[data-a="clear"]:not([disabled])');
      await ben.until(`!document.querySelector('[data-spot] .bc-spot-chip')`);
      assert.equal(await chipsOf(ben), start[1], 'clear gives them back');
      await bet(ben, 25, 'banker', 3);
      await bet(ben, 5, 'tie');
      if (round === 1) await cas.click('[data-a="pass"]:not([disabled])');
      else { await bet(cas, 25, 'bpair'); await bet(cas, 25, 'ppair'); await bet(cas, 100, 'banker'); }
      if (DOCS && round === 1) await shot(ben, 'phone-bet.png');

      // TV shows everyone's chips before the deal.
      await s.tv.until(`document.querySelectorAll('.bc-seat .bc-bet').length >= ${round === 1 ? 3 : 6}`, 15000);
      assert.equal(await coupOnTv(s), round - 1);
      await ann.click('[data-a="confirm"]:not([disabled])');
      await ann.until(`document.body.innerText.includes('Bets locked')`);
      await s.tv.until(`document.body.innerText.includes('No more bets in')`);
      if (round > 1) await cas.click('[data-a="confirm"]:not([disabled])');
      await s.tv.send('Page.bringToFront');
      await ben.click('[data-a="confirm"]:not([disabled])');

      // The coup is dealt: four to six cards on the main screen, squeezed open one by one.
      await s.tv.until(`+document.querySelector('.bc-coup b')?.textContent === ${round}`, 10000);
      const cards = await s.tv.eval(`document.querySelectorAll('.bc-hand .bc-card:not(.bc-slot)').length`);
      assert.ok(cards >= 4 && cards <= 6, `${cards} cards on the table`);
      await ann.until(`document.body.innerText.includes('Watch the squeeze')`);
      const texts = await Promise.all(s.phones.slice(0, round === 1 ? 2 : 3).map((p) => verdict(p, round)));
      const tv = await s.tv.text();
      assert.match(tv, /(Player|Banker) wins · \d over \d|Tie · \d all/);
      console.log(`coup ${round}: ${tv.match(/(Player wins[^\n]*|Banker wins[^\n]*|Tie · \d all)/)[1]} | ${texts.map((t) => t.split('\n')[0]).join(' | ')}`);

      // Chips add up: what each phone shows equals the main screen's seat stacks.
      const after = await Promise.all(s.phones.map(chipsOf));
      if (round === 1) assert.equal(after[2], start[2], 'Cas sat out');
      for (const [i, t] of texts.entries()) {
        const m = t.match(/You (win|lose) ([+−])([\d,]+)/);
        const net = m ? (m[2] === '+' ? 1 : -1) * +m[3].replace(/,/g, '') : 0;
        assert.equal(after[i], start[i] + net, `phone ${i + 1}: ${start[i]} ${t.split('\n')[0]} = ${after[i]}`);
      }
      if (DOCS && round === 3) {
        await s.sleep(1200);
        await shot(s.tv, 'tv-day.png');
        const winner = s.phones[Math.max(0, texts.findIndex((t) => t.includes('You win')))];
        await shot(winner, 'phone-result.png');
        await s.theme('night');
        await shot(s.tv, 'tv-night.png');
        await shot(ann, 'phone-result-night.png');
        await s.theme('day');
      }
    }

    // Nobody waits forever: Ann bets and confirms, Ben and Cas do nothing,
    // and when the countdown runs out the table deals without them.
    await ann.until(`!document.querySelector('[data-spot="player"]').disabled`, 15000);
    await bet(ann, 5, 'banker');
    await ann.click('[data-a="confirm"]:not([disabled])');
    await s.tv.until(`document.body.innerText.includes('No more bets in')`);
    await ben.until(`document.body.innerText.includes('No more bets in')`);
    await s.tv.until(`+document.querySelector('.bc-coup b')?.textContent === 4`, 40000);
    const last = await s.tv.eval(`[...document.querySelectorAll('.bc-seat')].map((x) => x.innerText.replace(/\\s+/g, ' '))`);
    console.log('countdown coup:', last.join(' | '));
    await verdict(ann, 4);

    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('baccarat e2e (3 phones): ok');
  } finally {
    await s.close();
  }
}

// ------------------------------------------------- one phone, two bots
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="baccarat"]:not([disabled])');
    await s.tv.until(`document.querySelector('.bc-felt')`, 15000);
    // The bots bet and lock in by themselves.
    await s.tv.until(`document.querySelectorAll('.bc-seat.locked').length === 2`, 15000);
    assert.match(await s.tv.text(), /🤖/, 'bots are marked on the main screen');
    // Logs when each coup reaches the main screen, to check that bots never deal the
    // next one while the last is still being squeezed open.
    await s.tv.eval(`window.__coups = []; setInterval(() => {
      const n = +(document.querySelector('.bc-coup b')?.textContent || 0);
      const L = window.__coups;
      if (n && (!L.length || L[L.length - 1].n !== n)) L.push({ n, at: performance.now() });
    }, 50)`);
    for (let coup = 1; coup <= 3; coup++) {
      await ann.until(`!document.querySelector('[data-spot="banker"]').disabled`, 20000);
      await bet(ann, 25, 'banker', 2);
      await s.tv.until(`document.querySelectorAll('.bc-seat.locked').length === 2`, 15000);
      await ann.click('[data-a="confirm"]:not([disabled])');
      await s.tv.until(`+document.querySelector('.bc-coup b')?.textContent === ${coup}`, 10000);
      const t = await verdict(ann, coup);
      console.log(`bots coup ${coup}: ${t.split('\n')[0]}`);
      const seats = await s.tv.eval(`document.querySelectorAll('.bc-seat .bc-bet').length`);
      assert.ok(seats >= 3, 'every seat played the coup');
    }
    // Ann sits a coup out: the bots deal it by themselves, still waiting
    // for the last coup to turn over first.
    await ann.until(`!document.querySelector('[data-a="pass"]').disabled`, 20000);
    await ann.click('[data-a="pass"]:not([disabled])');
    await s.tv.until(`+document.querySelector('.bc-coup b')?.textContent === 4`, 20000);
    // The quickest coup (two naturals) takes 6.5 s to turn over on the main screen.
    const coups = await s.tv.eval('window.__coups');
    for (let i = 1; i < coups.length; i++) {
      const gap = coups[i].at - coups[i - 1].at;
      assert.ok(gap >= 6500, `coup ${coups[i].n} waited for coup ${coups[i - 1].n} to turn over (${Math.round(gap)} ms)`);
    }
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('baccarat e2e (1 phone + 2 bots): ok');
  } finally {
    await s.close();
  }
}
