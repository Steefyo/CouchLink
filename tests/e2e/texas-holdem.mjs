// Plays hands of Texas Hold'em through real TV and phone tabs, then a single
// player against bots.
//   node tests/e2e/texas-holdem.mjs                # check
//   node tests/e2e/texas-holdem.mjs --screenshots  # also refresh docs/games/texas-holdem/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/texas-holdem' : null;
const t0 = Date.now();
const log = (m) => console.log(`[${((Date.now() - t0) / 1000).toFixed(1)}s] ${m}`);

// Background tabs pause their animations, so bring a tab forward (and let
// its animations settle) before a screenshot.
const shot = async (s, tab, file, wait = 900) => {
  await tab.send('Page.bringToFront');
  await s.sleep(wait);
  await tab.shot(`${DOCS}/${file}`);
};

const holeOf = (p) => p.eval(`[...document.querySelectorAll('.th-hand .th-card[data-card]')].map((c) => c.dataset.card)`);
const tvSeatCards = (s) => s.tv.eval(`[...document.querySelectorAll('.th-seat .th-card[data-card]')].map((c) => c.dataset.card)`);
const tvBetting = (s) => s.tv.eval(`!!document.querySelector('.th-turnline')`);
const errorsOf = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

/**
 * Taps one decision on this phone, chosen by `pick(options)`, where options
 * lists the enabled actions ('fold', 'check', 'call', 'raise', 'ready',
 * 'rematch'). Returns what was tapped, or null.
 */
async function decide(p, pick) {
  const opts = await p.eval(`[...document.querySelectorAll('[data-a]:not([disabled])')].map((b) => b.dataset.a)`);
  if (!opts.length) return null;
  const a = pick(opts);
  if (!a) return null;
  await p.click(`[data-a="${a}"]:not([disabled])`);
  return a;
}

// ------------------------------------------------- three people at a table
{
  const s = await startSession({ players: 3, game: 'texas-holdem' });
  try {
    const phones = s.phones;
    const names = ['Ann', 'Ben', 'Cas'];
    await s.tv.until(`document.querySelector('.th-table')`, 10000);
    for (const p of phones) await p.until(`document.querySelectorAll('.th-hand .th-card').length === 2`, 10000);
    const holes = await Promise.all(phones.map(holeOf));
    holes.forEach((h) => assert.equal(h.length, 2, 'each phone holds two cards'));
    assert.equal(new Set(holes.flat()).size, 6, 'six different cards');
    assert.deepEqual(await tvSeatCards(s), [], 'no hole card faces on the main screen');

    // Hold to peek: face down until pressed.
    const ann = phones[0];
    assert.ok(await ann.eval(`document.querySelector('.th-hand .th-card').classList.contains('down')`));
    await ann.eval(`document.querySelector('.th-hand').dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))`);
    assert.ok(await ann.eval(`!document.querySelector('.th-hand .th-card').classList.contains('down')`), 'peeking shows the cards');
    await ann.eval(`document.querySelector('.th-hand').dispatchEvent(new PointerEvent('pointerup', { bubbles: true }))`);
    assert.ok(await ann.eval(`document.querySelector('.th-hand .th-card').classList.contains('down')`));

    // Hand plans. Each phone's policy picks from the enabled buttons; a
    // raise first sets the slider through a quick button or the steppers.
    const plans = [
      // 1: everyone calls and checks it down to a showdown.
      { name: 'check down', act: () => (o) => (o.includes('check') ? 'check' : o.includes('call') ? 'call' : null) },
      // 2: the first to act raises a pot, one folds, the rest call; bets on the flop.
      { name: 'raise and fold', act: (i, st) => (o) => {
        if (o.includes('raise') && st.raised == null) { st.raised = i; return 'raise:Pot'; }
        if (i === (st.raised + 1) % 3 && !st.folded && o.includes('call')) { st.folded = true; return 'fold'; }
        if (o.includes('call')) return 'call';
        if (o.includes('raise') && st.street === 1 && !st.flopBet) { st.flopBet = true; return 'raise:½ pot'; }
        return o.includes('check') ? 'check' : null;
      } },
      // 3: an all-in and a call: the board runs out on the main screen.
      { name: 'all-in', act: (i, st) => (o) => {
        if (o.includes('raise') && st.allin == null) { st.allin = i; return 'raise:All-in'; }
        if (st.allin != null && o.includes('call') && !st.called) { st.called = true; return 'call'; }
        if (o.includes('fold') && st.allin != null) return 'fold';
        return o.includes('check') ? 'check' : o.includes('call') ? 'call' : null;
      } },
    ];

    let sawRaise = false, sawFold = false, sawShowdown = 0;
    const deadline = Date.now() + 400000;
    for (let h = 0; h < 6 && Date.now() < deadline; h++) {
      const plan = plans[h % plans.length];
      const st = {};
      log(`hand ${h + 1}: ${plan.name}`);
      await s.tv.until(`!!document.querySelector('.th-turnline')`, 20000);
      const holes = await Promise.all(phones.map(holeOf));
      const folded = new Set();
      let steps = 0;
      while (await tvBetting(s)) {
        // Hidden information: no hole card is ever face up on the main screen mid-hand.
        assert.deepEqual(await tvSeatCards(s), [], 'no hole cards on the main screen during betting');
        const tvText = await s.tv.text();
        st.street = ['Preflop', 'Flop', 'Turn', 'River'].findIndex((x) => tvText.includes(x.toUpperCase()) || tvText.includes(x));
        let acted = false;
        for (const [i, p] of phones.entries()) {
          if (!(await p.eval(`!!document.querySelector('.th-actions')`))) continue;
          const choice = plan.act(i, st)(await p.eval(`[...document.querySelectorAll('[data-a]:not([disabled])')].map((b) => b.dataset.a)`));
          if (!choice) continue;
          if (choice.startsWith('raise:')) {
            const label = choice.slice(6);
            const has = await p.eval(`[...document.querySelectorAll('.th-quick [data-to]')].some((b) => b.textContent.trim() === ${JSON.stringify(label)})`);
            if (has) await p.eval(`[...document.querySelectorAll('.th-quick [data-to]')].find((b) => b.textContent.trim() === ${JSON.stringify(label)}).click()`);
            else { await p.click('[data-step="1"]'); await p.click('[data-step="1"]'); await p.click('[data-step="-1"]'); }
            if (DOCS && h === 1 && !st.shot) { st.shot = true; await shot(s, p, 'phone-raise.png', 500); }
            await p.click('[data-a="raise"]');
            sawRaise = true;
            log(`  ${names[i]} raises (${label})`);
          } else {
            await p.click(`[data-a="${choice}"]`);
            if (choice === 'fold') { folded.add(i); sawFold = true; }
            log(`  ${names[i]} ${choice}s`);
          }
          acted = true;
          break;
        }
        if (!acted) await s.sleep(200);
        assert.ok(++steps < 80, 'the hand moves on');
      }

      // The hand is over: showdown or a fold.
      await s.tv.until(`document.querySelector('.th-banner.result')`, 20000);
      const showdown = await s.tv.eval(`document.body.innerText.includes('Showdown')`);
      if (showdown) {
        sawShowdown++;
        await s.tv.send('Page.bringToFront');
        await s.tv.until(`document.querySelectorAll('.th-seat .th-card[data-card]').length >= 4`, 15000);
        const faces = await tvSeatCards(s);
        for (const i of folded) for (const c of holes[i]) assert.ok(!faces.includes(c), `folded hand of ${names[i]} stays hidden`);
        for (const [i, h2] of holes.entries()) if (!folded.has(i)) for (const c of h2) assert.ok(faces.includes(c), 'live hands flip at the showdown');
        if (plan.name === 'all-in') {
          if (DOCS) {
            // Mid run-out, then the finished showdown, at night and by day.
            await s.sleep(2500);
            await s.theme('night');
            await shot(s, s.tv, 'tv-night.png', 5200);
            await s.theme('day');
            await shot(s, s.tv, 'tv-day.png', 200);
          }
        }
      }
      // Phones show the result once the main screen has played it, then Next hand.
      for (const p of phones) await p.until(`document.querySelector('[data-a="ready"], [data-a="rematch"]') || document.body.innerText.includes("You're out")`, 20000);
      if (DOCS && plan.name === 'all-in') {
        const texts = await Promise.all(phones.map((p) => p.text()));
        const w = texts.findIndex((t) => t.includes('You win'));
        await shot(s, phones[Math.max(0, w)], 'phone-result.png', 600);
        await s.theme('night');
        await shot(s, phones[w >= 0 ? (w + 1) % 3 : 1], 'phone-result-night.png', 600);
        await s.theme('day');
      }
      const over = await s.tv.eval(`!!document.querySelector('.th-gameover')`);
      if (over) { log('game over'); break; }
      for (const p of phones) await decide(p, (o) => (o.includes('ready') ? 'ready' : null));
    }
    assert.ok(sawRaise && sawFold, 'raises and folds were played');
    assert.ok(sawShowdown >= 1, 'at least one showdown');

    if (DOCS) {
      // A phone deciding, peeking at its cards, at the start of a new hand.
      const p = await (async () => {
        for (let k = 0; k < 60; k++) {
          for (const q of phones) if (await q.eval(`!!document.querySelector('.th-actions')`)) return q;
          await s.sleep(250);
        }
        return null;
      })();
      if (p) {
        await p.eval(`document.querySelector('.th-hand').dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))`);
        await p.send('Page.bringToFront');
        await s.sleep(600);
        await p.shot(`${DOCS}/phone-turn.png`);
        await p.eval(`document.querySelector('.th-hand').dispatchEvent(new PointerEvent('pointerup', { bubbles: true }))`);
      }
    }
    assert.deepEqual(errorsOf(s), [], 'no page errors');
    log('three players: ok');
  } finally {
    await s.close();
  }
}

// ------------------------------------------------- one phone against bots
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="texas-holdem"]:not([disabled])');
    await s.tv.until(`document.querySelector('.th-table')`, 10000);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.th-seat .th-bot').length`), 2, 'bot seats are marked');
    let hands = 0;
    const deadline = Date.now() + 240000;
    while (hands < 3 && Date.now() < deadline) {
      const did = await decide(ann, (o) => (o.includes('ready') ? 'ready' : o.includes('rematch') ? 'rematch' : o.includes('check') ? 'check' : o.includes('call') ? 'call' : null));
      if (did === 'ready' || did === 'rematch') { hands++; log(`single player: hand ${hands} done`); }
      if (await ann.eval(`document.body.innerText.includes("You're out")`)) break;
      assert.deepEqual(await (await tvBetting(s) ? tvSeatCards(s) : []), [], 'bots never show cards mid-hand');
      await s.sleep(300);
    }
    assert.ok(hands >= 2, `played hands against the bots (${hands})`);
    assert.match(await s.tv.text(), /Robo|Beep/);
    assert.deepEqual(errorsOf(s), [], 'no page errors');
    log('single player vs bots: ok');
  } finally {
    await s.close();
  }
}
console.log('texas-holdem e2e: ok');
