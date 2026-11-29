// Plays Punchline through real main-screen and phone tabs: the host picks
// packs and options, players answer from their hands (Pick 1 and Pick 2),
// the judge picks a winner, a hand swap, a whole game and a rematch; then
// one phone with two bots, dealing only from cards pasted on the phone.
//   node tests/e2e/punchline.mjs                # check
//   node tests/e2e/punchline.mjs --screenshots  # also refresh docs/games/punchline/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/punchline' : null;
const T = 20000;

const errorsOf = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));
const mockVibrate = (p) => p.eval(`(() => { window.__vib = []; Object.defineProperty(navigator, 'vibrate', { configurable: true, value: (x) => { window.__vib.push(x); return true; } }); })()`);
const settledShot = async (tab, file, ms = 1600) => { await tab.send('Page.bringToFront'); await new Promise((r) => setTimeout(r, ms)); return tab.shot(file); };
const lower = (t) => String(t).toLowerCase();

/** The cards in a phone's hand, as shown. */
const handOf = (p) => p.eval(`[...document.querySelectorAll('.pn-hand .pn-card')].map((c) => c.textContent.replace(/^\\d/, '').trim())`);
const isJudge = (p) => p.eval(`!!document.querySelector('.pn-role')`);
const phaseOf = (tv) => tv.eval(`document.querySelector('.pn-final') ? 'over' : document.querySelector('.pn-result') ? 'result' : document.querySelector('.pn-fan') ? 'judge' : document.querySelector('.pn-submit') ? 'submit' : document.querySelector('.pn-setup') ? 'setup' : '?'`);

/** The main screen never shows a card that is still in a hand. */
async function tvHidesHands(tv, phones) {
  const text = lower(await tv.text());
  for (const p of phones) {
    for (const c of await handOf(p)) assert.ok(!text.includes(lower(c)), `hand card "${c}" on the main screen`);
  }
}

/** Every non-judge phone answers with its first card(s). Returns the judge. */
async function answerAll(tv, phones, { check = true, keep = null } = {}) {
  await tv.until(`document.querySelector('.pn-submit')`, T);
  let judge = null;
  for (const p of phones) {
    await p.until(`document.querySelector('.pn-role') || document.querySelector('.pn-hand .pn-card[data-i]') || document.querySelector('.pn-pprompt.done')`, T);
    if (await isJudge(p)) { judge = p; continue; }
    if (p === keep) continue;
    if (await p.eval(`!!document.querySelector('.pn-pprompt.done')`)) continue;
    const two = await p.eval(`!!document.querySelector('.pn-pprompt .pn-pick2')`);
    const hand = await handOf(p);
    await p.click('.pn-hand .pn-card[data-i="2"]');
    if (two) await p.click('.pn-hand .pn-card[data-i="0"]');
    if (two) assert.equal(await p.eval(`document.querySelector('.pn-card[data-i="0"] em')?.textContent`), '2', 'Pick 2 numbers the cards in order');
    const played = two ? [hand[2], hand[0]] : [hand[2]];
    await p.click('[data-a="submit"]:not([disabled])');
    await p.until(`document.querySelector('.pn-pprompt.done') || document.querySelector('.pn-fan, .pn-entries') || !document.querySelector('[data-a="submit"]')`, T);
    if (check && (await phaseOf(tv)) === 'submit') {
      const text = lower(await tv.text());
      for (const c of played) assert.ok(!text.includes(lower(c)), 'an answer stays hidden until all are in');
    }
  }
  assert.ok(judge, 'one phone judges');
  return judge;
}

// ------------------------------------------------------------ 4 phones
{
  const s = await startSession({ players: 4, game: 'punchline' });
  try {
    const { tv, phones } = s;
    const [ann, ben] = phones;
    await tv.until(`document.querySelector('.pn-setup')`, T);
    await ann.until(`document.querySelectorAll('[data-pack]').length >= 4`, T);
    await ben.until(`document.body.innerText.includes('Ann is setting up the game')`, T);
    assert.equal(await ben.eval(`document.querySelectorAll('[data-pack]').length`), 0, 'only the host sees the pack toggles');
    // The last pack can't be switched off.
    assert.ok(await ann.eval(`document.querySelector('[data-pack="base"]').disabled`));
    await ann.click('[data-pack="family"]');
    await tv.until(`document.querySelectorAll('.pn-pack.on').length === 2`, T);
    await ann.click('[data-pack="first"]');
    await tv.until(`document.querySelectorAll('.pn-pack.on').length === 3`, T);
    await ann.click('[data-pack="first"]');
    await ann.click('[data-target="5"]');
    await ann.click('[data-a="swaprule"]');
    await tv.until(`document.querySelectorAll('.pn-pack.on').length === 2 && document.body.innerText.includes('5 points') && document.body.innerText.includes('costs a point')`, T);
    const deck = await tv.eval(`[...document.querySelectorAll('.pn-deck b')].map((b) => +b.textContent)`);
    assert.ok(deck[0] >= 130 && deck[1] >= 400, `deck counts ${deck}`);
    if (DOCS) {
      await settledShot(ann, `${DOCS}/phone-setup.png`, 600);
      await s.theme('night');
      await settledShot(tv, 'tests/e2e/out/punchline-setup-night.png', 600);
      await s.theme('day');
    }
    console.log('setup: packs, target, house rule: ok');

    for (const p of phones) await mockVibrate(p);
    await ann.click('[data-a="start"]:not([disabled])');
    await tv.until(`document.querySelector('.pn-submit .pn-prompt')`, T);
    for (const p of phones) await p.until(`document.querySelector('.pn-hand')`, T);
    for (const p of phones) assert.equal((await handOf(p)).length, 10, 'ten cards each');
    await tvHidesHands(tv, phones);

    // A few rounds by hand, checking the main screen as we go.
    let rounds = 0;
    let shots = false;
    let swapped = false;
    while ((await phaseOf(tv)) !== 'over') {
      const first = rounds === 0;
      // In the first round one player holds back, for a mid-round screenshot.
      const judgeIdx = await (async () => { for (const [i, p] of phones.entries()) if (await isJudge(p)) return i; return -1; })();
      const keep = first && DOCS ? phones[(judgeIdx + 1) % 4] : null;
      // House rule: someone with a point swaps their hand once.
      if (!swapped) {
        for (const p of phones) {
          if (await p.eval(`!!document.querySelector('[data-a="askswap"]')`)) {
            const before = await handOf(p);
            await p.click('[data-a="askswap"]');
            await p.click('[data-a="redraw"]');
            await p.until(`!document.querySelector('[data-a="askswap"]')`, T);
            const after = await handOf(p);
            assert.equal(after.length, 10);
            assert.ok(after.every((c) => !before.includes(c)), 'a whole new hand');
            await tv.until(`document.querySelector('.pn-toast')?.textContent.includes('spent a point')`, T);
            swapped = true;
            console.log('swap hand: ok');
            break;
          }
        }
      }
      const judge = await answerAll(tv, phones, { keep });
      if (keep) {
        await tv.until(`document.querySelectorAll('.pn-who.done').length === 2`, T);
        const two = await keep.eval(`!!document.querySelector('.pn-pprompt .pn-pick2')`);
        await keep.click('.pn-hand .pn-card[data-i="1"]');
        if (two) await keep.click('.pn-hand .pn-card[data-i="4"]');
        if (DOCS) {
          await settledShot(keep, `${DOCS}/phone-hand.png`);
          await s.theme('night');
          await settledShot(keep, `${DOCS}/phone-hand-night.png`);
          await settledShot(tv, 'tests/e2e/out/punchline-submit-night.png');
          await s.theme('day');
          await settledShot(tv, 'tests/e2e/out/punchline-submit-day.png');
        }
        await keep.click('[data-a="submit"]:not([disabled])');
      }
      await tv.until(`document.querySelectorAll('.pn-fan .pn-answer').length === 3`, T);
      await judge.until(`document.querySelectorAll('.pn-entry').length === 3`, T);
      await judge.until(`window.__vib.length > 0`, T);
      await tvHidesHands(tv, phones);
      await judge.click('.pn-entry[data-e="1"]');
      if (DOCS && !shots) {
        shots = true;
        await settledShot(judge, `${DOCS}/phone-judge.png`);
        await s.theme('night');
        await settledShot(tv, `${DOCS}/tv-night.png`, 2400);
        await s.theme('day');
        await settledShot(tv, `${DOCS}/tv-day.png`, 1200);
      }
      const winnerText = await tv.eval(`document.querySelectorAll('.pn-fan .pn-answer')[1].querySelector('.pn-ans-text').lastChild.textContent`);
      await judge.click('[data-a="choose"]:not([disabled])');
      await tv.until(`document.querySelector('.pn-result')`, T);
      assert.ok(lower(await tv.eval(`document.querySelector('.pn-prompt.win').textContent`)).includes(lower(winnerText.trim())), 'the picked answer fills the prompt');
      const winnerName = await tv.eval(`document.querySelector('.pn-win-head h2 b').textContent`);
      const wp = phones[['Ann', 'Ben', 'Cas', 'Dee'].indexOf(winnerName)];
      await wp.until(`document.querySelector('.pn-verdict.win')`, T);
      assert.ok(await wp.eval(`window.__vib.some((x) => Array.isArray(x) && x.length === 5)`), 'the winner\'s phone buzzes');
      if (DOCS && rounds === 0) {
        await settledShot(tv, 'tests/e2e/out/punchline-result-day.png', 1800);
        await settledShot(wp, `${DOCS}/phone-win.png`, 600);
      }
      rounds++;
      if ((await phaseOf(tv)) === 'over') break;
      await phones[rounds % 4].click('[data-a="next"]');
      await tv.until(`document.querySelector('.pn-submit')`, T);
      assert.ok(rounds < 25, 'the game ends');
    }
    assert.ok(swapped, 'someone swapped a hand');
    await tv.until(`document.querySelector('.pn-final')`, T);
    assert.ok((await tv.text()).includes('wins Punchline!'));
    if (DOCS) { await s.theme('night'); await settledShot(tv, 'tests/e2e/out/punchline-over-night.png', 1800); await s.theme('day'); }
    console.log(`a whole game in ${rounds} rounds: ok`);
    await ben.click('[data-a="rematch"]');
    await tv.until(`document.querySelector('.pn-submit')`, T);
    assert.equal(await tv.eval(`[...document.querySelectorAll('.pn-seat-score b')].map((b) => +b.textContent).reduce((a, b) => a + b, 0)`), 0, 'scores reset');
    for (const p of phones) await p.until(`document.querySelector('.pn-hand')`, T);
    console.log('rematch: ok');
    assert.deepEqual(errorsOf(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}

// ------------------------------------ 1 phone, 2 bots, own cards only
const PROMPTS = ['? Our test robot dreams of ___.', '? The lab smells of ___.', '? Never trust ___.', '? I swapped ___ for ___.', '? My hovercraft is full of ___.', '? Tea time means ___.'];
const ANSWERS = Array.from({ length: 38 }, (_, i) => `test card ${i + 1}`);
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    for (let n = 1; n <= 2; n++) {
      await ann.click('[data-addbot]');
      await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === ${n}`);
    }
    await ann.click('[data-start="punchline"]:not([disabled])');
    await s.tv.until(`document.querySelector('.pn-setup')`, T);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.pn-players .pn-bot').length`), 2, 'bots are marked');
    await ann.click('[data-a="sheet"]');
    await ann.until(`document.querySelector('.pn-text')`);
    const paste = (text) => ann.eval(`(() => { const t = document.querySelector('.pn-text'); t.value = ${JSON.stringify(text)}; t.dispatchEvent(new Event('input')); })()`);
    await paste([...PROMPTS, ...ANSWERS.slice(0, 20)].join('\n'));
    await ann.until(`document.querySelector('input[value="mine"]').disabled`);
    await paste(['# my test cards', ...PROMPTS, ...ANSWERS, 'TEST CARD 3', 'a ___ answer'].join('\n'));
    await ann.until(`!document.querySelector('input[value="mine"]').disabled`);
    assert.match(await ann.eval(`document.querySelector('.pn-countline').textContent`), /^6 prompts · 38 answers · 2 skipped/);
    await ann.eval(`(() => { const r = document.querySelector('input[value="mine"]'); r.checked = true; r.dispatchEvent(new Event('change')); })()`);
    await ann.until(`document.querySelector('input[value="mine"]').checked`);
    if (DOCS) await settledShot(ann, `${DOCS}/phone-cards.png`, 600);
    await ann.click('[data-a="use"]');
    await s.tv.until(`document.querySelector('.pn-pack.own')?.textContent.includes("Ann's cards")`, T);
    const tvText = lower(await s.tv.text());
    assert.ok(tvText.includes('6 prompts') && tvText.includes('38 answers'));
    for (const c of [...ANSWERS, ...PROMPTS]) assert.ok(!tvText.includes(lower(c.replace(/^\? /, ''))), 'own cards stay hidden before play');
    assert.ok((await ann.eval(`localStorage.getItem('couchlink.punchline.custom')`)).includes('hovercraft'), 'the phone remembers the cards');
    await ann.click('[data-a="start"]:not([disabled])');
    await s.tv.until(`document.querySelector('.pn-submit .pn-prompt')`, T);
    const prompt = await s.tv.eval(`document.querySelector('.pn-prompt-text').textContent`);
    assert.ok(PROMPTS.some((p) => prompt.startsWith(p.slice(2).split('___')[0].trim())), `own prompt: ${prompt}`);
    await ann.until(`document.querySelector('.pn-hand')`, T);
    const hand = await handOf(ann);
    assert.equal(hand.length, 10);
    assert.ok(hand.every((c) => /^Test card \d+$/.test(c)), `only own answers: ${hand}`);
    // Play two rounds with the bots.
    for (let r = 0; r < 2; r++) {
      await s.tv.until(`document.querySelector('.pn-submit')`, T);
      await ann.until(`document.querySelector('.pn-role') || document.querySelector('.pn-hand .pn-card[data-i]')`, T);
      if (await isJudge(ann)) {
        await ann.until(`document.querySelectorAll('.pn-entry').length === 2`, 30000);
        await ann.click('.pn-entry[data-e="0"]');
        await ann.click('[data-a="choose"]:not([disabled])');
      } else {
        const two = await ann.eval(`!!document.querySelector('.pn-pprompt .pn-pick2')`);
        await ann.click('.pn-hand .pn-card[data-i="0"]');
        if (two) await ann.click('.pn-hand .pn-card[data-i="1"]');
        await ann.click('[data-a="submit"]:not([disabled])');
      }
      await s.tv.until(`document.querySelector('.pn-result, .pn-final')`, 40000);
      if (await s.tv.eval(`!!document.querySelector('.pn-final')`)) break;
      // The next judge starts the next round: Ann taps it, a bot does it by itself.
      await ann.until(`document.querySelector('[data-a="next"]')`, T);
      if (await ann.eval(`document.body.innerText.includes('You judge the next round')`)) await ann.click('[data-a="next"]');
      await s.tv.until(`document.querySelector('.pn-submit')`, 30000);
    }
    console.log('one phone, two bots, own cards only: ok');
    assert.deepEqual(errorsOf(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
console.log('punchline e2e: ok');
