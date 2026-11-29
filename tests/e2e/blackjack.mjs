// Plays rounds of Blackjack through real TV and phone tabs.
//   node tests/e2e/blackjack.mjs                # check
//   node tests/e2e/blackjack.mjs --screenshots  # also refresh docs/games/blackjack/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/blackjack' : null;

const shot = async (s, tab, file) => {
  if (!DOCS) return;
  await tab.send('Page.bringToFront');
  await s.sleep(900);
  await tab.shot(`${DOCS}/${file}`);
};

/** What a phone shows right now. */
const phoneState = (p) => p.eval(`(() => {
  const q = (s) => document.querySelector(s);
  if (q('[data-a="hit"]')) return { turn: true, hint: q('.bj-hint b')?.textContent || '',
    can: Object.fromEntries(['hit', 'stand', 'double', 'split', 'surrender'].map((a) => [a, !q('[data-a="' + a + '"]').disabled])) };
  if (q('[data-a="noinsure"]')) return { insurance: true };
  if (q('[data-a="newgame"]')) return { broke: true };
  if (q('[data-a="deal"]')) return { bet: true, verdict: q('.bj-verdict')?.textContent || null, canDeal: !q('[data-a="deal"]').disabled };
  if (q('.bj-betbox.ready')) return { ready: true };
  return { other: document.body.innerText.slice(0, 80) };
})()`);

/** The main screen never shows more than the up card while players act. */
async function checkHole(s) {
  const d = await s.tv.eval(`({ faces: document.querySelectorAll('.bj-dealer-cards .bj-card[aria-label]').length,
    down: document.querySelectorAll('.bj-dealer-cards > .bj-card.down').length })`);
  assert.equal(d.faces, 1, 'only the up card is face up');
  assert.equal(d.down, 1, 'the hole card is face down');
}

async function betAll(s, phones, chip = 50) {
  for (const p of phones) {
    const st = await phoneState(p);
    if (st.broke) await p.click('[data-a="newgame"]');
    if (!(await phoneState(p)).canDeal) await p.click(`[data-chip="${chip}"]:not([disabled])`);
    await p.click('[data-a="deal"]:not([disabled])');
  }
}

/**
 * Plays one round from the phones until every phone is back to betting.
 * Follows the basic-strategy hint, but takes a double or a split the first
 * time one is on offer. Returns what was tried.
 */
async function playRound(s, phones, tried, { shots } = {}) {
  const end = Date.now() + 90000;
  for (;;) {
    assert.ok(Date.now() < end, 'round finishes');
    let busy = false, done = 0;
    for (const [i, p] of phones.entries()) {
      const st = await phoneState(p);
      if (st.insurance) {
        await checkHole(s);
        busy = true;
        await p.click(i === 0 && (await p.eval(`!document.querySelector('[data-a="insure"]').disabled`)) ? '[data-a="insure"]' : '[data-a="noinsure"]');
        tried.insurance = true;
      } else if (st.turn) {
        await checkHole(s);
        busy = true;
        if (shots && !tried.shot) {
          tried.shot = true;
          await shots(p);
        }
        let a = { Hit: 'hit', Stand: 'stand', Double: 'double', Split: 'split', Surrender: 'surrender' }[st.hint] || 'stand';
        if (st.can.split && !tried.split) a = 'split';
        else if (st.can.double && !tried.double) a = 'double';
        tried[a] = true;
        await p.click(`[data-a="${a}"]:not([disabled])`);
      } else if (st.bet || st.broke) {
        done++;
      }
    }
    if (done === phones.length) return;
    if (!busy) await s.sleep(250);
  }
}

// 1. Three phones play several rounds.
{
  const s = await startSession({ players: 3, game: 'blackjack' });
  try {
    const phones = s.phones;
    await s.tv.until(`document.body.innerText.includes('Place your bets')`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.bj-seat').length`), 3);
    if (DOCS) {
      await phones[0].click('[data-chip="100"]');
      await phones[0].click('[data-chip="50"]');
      await phones[0].until(`document.querySelector('.bj-betbox b').textContent === '$150'`);
      await shot(s, phones[0], 'phone-bet.png');
      await phones[0].click('[data-a="clear"]');
    }
    const tried = {};
    let rounds = 0;
    let verdicts = 0;
    for (; rounds < 10 && (rounds < 4 || !(tried.double || tried.split)); rounds++) {
      await betAll(s, phones, rounds % 2 ? 100 : 50);
      // The cards go out; the main screen shows the up card and a face-down hole card.
      await s.tv.until(`document.querySelectorAll('.bj-seat .bj-card[aria-label]').length >= 6`, 10000);
      const shots = DOCS && rounds >= 1 && !tried.shot ? async (p) => {
        await shot(s, p, 'phone-play.png');
        await s.theme('night');
        await shot(s, s.tv, 'tv-night.png');
        await s.theme('day');
        await shot(s, s.tv, 'tv-day.png');
      } : null;
      await playRound(s, phones, tried, { shots });
      // Every phone shows its result at once, and the main screen the dealer's hand.
      const d = await s.tv.eval(`({ faces: document.querySelectorAll('.bj-dealer-cards .bj-card[aria-label]').length,
        down: document.querySelectorAll('.bj-dealer-cards > .bj-card.down').length })`);
      assert.ok(d.faces >= 2 && d.down === 0, 'the hole card is turned over at the end');
      for (const p of phones) {
        const st = await phoneState(p);
        if (st.verdict) verdicts++;
      }
      const banner = await s.tv.eval(`document.querySelector('.bj-banner b').textContent`);
      console.log(`round ${rounds + 1}: ${banner}`);
      if (DOCS && tried.shot && !tried.resultShot) {
        const texts = await Promise.all(phones.map((p) => p.text()));
        const k = texts.findIndex((t) => /You win|Blackjack/.test(t));
        if (k >= 0 || rounds >= 3) {
          tried.resultShot = true;
          await s.theme('night');
          await shot(s, phones[Math.max(k, 0)], 'phone-result-night.png');
          await s.theme('day');
        }
      }
    }
    console.log('tried:', Object.keys(tried).filter((k) => !/shot/i.test(k)).join(', '));
    assert.ok(rounds >= 4, 'several rounds');
    assert.ok(tried.double || tried.split, 'a double or a split came up');
    assert.ok(verdicts > 0, 'phones show their results');
    const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
    assert.deepEqual(errors, [], 'no page errors');
    console.log('three phones: ok');
  } finally {
    await s.close();
  }
}

// 2. Single player: one phone and a bot from the lobby.
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 1`);
    await ann.click('[data-start="blackjack"]:not([disabled])');
    await s.tv.until(`document.querySelector('.bj-tv')`);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.bj-bot').length`), 1, 'the bot seat is marked');
    const tried = {};
    for (let r = 0; r < 3; r++) {
      await betAll(s, [ann], 10);
      // The bot bets and plays by itself.
      await s.tv.until(`document.querySelectorAll('.bj-seat .bj-card[aria-label]').length >= 4`, 15000);
      await playRound(s, [ann], tried);
      await s.tv.until(`document.querySelectorAll('.bj-seat .bj-res').length >= 2`, 15000);
      console.log(`solo round ${r + 1}: ${await s.tv.eval(`document.querySelector('.bj-banner b').textContent`)}`);
    }
    const errors = s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
    assert.deepEqual(errors, [], 'no page errors');
    console.log('single player with a bot: ok');
  } finally {
    await s.close();
  }
}
console.log('blackjack e2e: ok');
