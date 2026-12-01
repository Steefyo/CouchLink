// Plays Hitster through real TV and phone tabs. Three phones play several
// turns by tapping: placing right and wrong, naming the year, challenging,
// passing, skipping and revealing early; the main screen never shows the
// year of the card in play. Then one phone plays with two bots in a hard
// mode, and one phone with two bots on a pasted list of its own songs.
//   node tests/e2e/hitster.mjs                # check
//   node tests/e2e/hitster.mjs --screenshots  # also refresh docs/games/hitster/*.png
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/hitster' : null;
const log = (...a) => console.log('  ', ...a);
const errorsIn = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

// The test knows the built-in years (the phones don't), so it can play well.
const SONGS = new Map();
const dir = new URL('../../content/hitster/', import.meta.url);
for (const file of JSON.parse(readFileSync(new URL('packs.json', dir), 'utf8')).packs) {
  for (const s of JSON.parse(readFileSync(new URL(file, dir), 'utf8')).songs) SONGS.set(`${s.title}|${s.artist}`, s.year);
}

async function shot(tab, file) {
  await tab.send('Page.bringToFront');
  await tab.shot(file);
}

/** The gap a year belongs in. */
const rightSlot = (years, y) => { let i = 0; while (i < years.length && years[i] < y) i++; return i; };
/** A gap it surely does not belong in. */
const wrongSlot = (years, y) => {
  for (let i = 0; i <= years.length; i++) {
    const lo = i === 0 ? 1900 : years[i - 1], hi = i === years.length ? 2030 : years[i];
    if (y < lo || y > hi) return i;
  }
  return null;
};

const CARD = `(() => { const s = document.querySelector('.hs-sleeve'); return s && { title: s.querySelector('.hs-title').textContent, artist: s.querySelector('.hs-artist').textContent }; })()`;
const TURN = `document.querySelector('.hs-turn b')?.textContent`;
const PHONE_YEARS = `[...document.querySelectorAll('.hs-vline .hs-vcard b')].map((b) => +b.textContent)`;

/** Nothing shows the year of the card in play before the reveal. */
async function noLeak(s, year) {
  const tvLeak = await s.tv.eval(`!!document.querySelector('.hs-year .front, .hs-card.new, .hs-ghost.burn')`);
  assert.equal(tvLeak, false, 'the main screen flips the year early');
  const sleeve = await s.tv.eval(`document.querySelector('.hs-sleeve')?.textContent || ''`);
  assert.ok(!sleeve.includes(String(year)), 'the card shows its year');
  const status = await s.tv.eval(`document.querySelector('.hs-status')?.textContent || ''`);
  assert.ok(!status.includes(String(year)) || /says|between|before|after/.test(status), 'the status shows the year');
  for (const p of s.phones) {
    assert.equal(await p.eval(`!!document.querySelector('.hs-result, .hs-ryear')`), false, `${p.label} shows a result early`);
  }
}

// 1. Three phones play real turns.
{
  const s = await startSession({ players: 3, game: 'hitster' });
  try {
    const byName = { Ann: s.phones[0], Ben: s.phones[1], Cas: s.phones[2] };
    const [ann, ben, cas] = s.phones;
    await s.tv.until(`document.querySelector('.hs-logo')`);
    assert.equal(await ben.eval(`!!document.querySelector('[data-a="start"]')`), false, 'only the host sets up');
    await ann.click('[data-target="8"]');
    await s.tv.until(`document.querySelector('.hs-opt b')?.textContent === '8'`);
    await ann.click('[data-a="start"]');

    let outcomes = [];
    let shotTurn = null;
    for (let turn = 1; turn <= 16; turn++) {
      await s.tv.until(`document.querySelector('.hs-over') || (document.querySelector('.hs-sleeve') && !document.querySelector('.hs-year.flip'))`, 10000);
      if (await s.tv.eval(`!!document.querySelector('.hs-over')`)) break;
      const who = await s.tv.eval(TURN);
      const me = byName[who];
      const others = s.phones.filter((p) => p !== me);
      let c = await s.tv.eval(CARD);
      let year = SONGS.get(`${c.title}|${c.artist}`);
      assert.ok(year, `${c.title} by ${c.artist} is a built-in song`);
      await noLeak(s, year);
      await me.until(`document.querySelectorAll('.hs-vline [data-slot]').length > 1`);
      assert.equal(await others[0].eval(`!!document.querySelector('[data-slot]')`), false, 'only the active phone places');

      // Turn 3: skip the card first (a token for a fresh one).
      if (turn === 3) {
        await me.click('[data-a="skip"]');
        await s.tv.until(`(${CARD}).title !== ${JSON.stringify(c.title)}`);
        c = await s.tv.eval(CARD);
        year = SONGS.get(`${c.title}|${c.artist}`);
        log('skipped to', c.title);
      }
      const years = await me.eval(PHONE_YEARS);
      // Turns 2, 6, 10… go wrong on purpose (when a wrong gap exists).
      const bad = turn % 4 === 2 ? wrongSlot(years, year) : null;
      const slot = bad ?? rightSlot(years, year);
      await me.click(`[data-slot="${slot}"]`);
      await me.until(`document.querySelector('.hs-slot.on')`);
      if (turn % 2 === 1) {
        // Name the year: step it to the right one.
        await me.eval(`document.querySelector('input[data-a="guess"]').click()`);
        await me.until(`document.querySelector('.hs-step b')`);
        for (let k = 0; k < 40; k++) {
          const g = +(await me.eval(`document.querySelector('.hs-step b').textContent`));
          if (g === year || bad != null) break;
          const step = Math.abs(year - g) >= 10 ? 10 : 1;
          await me.click(`[data-y="${year > g ? step : -step}"]`);
        }
      }
      if (DOCS && turn === 7) {
        await shot(me, `${DOCS}/phone-place.png`);
      }
      await me.click('[data-a="place"]');
      await s.tv.until(`document.querySelector('.hs-ghost, .hs-year.flip')`);
      await noLeak(s, year).catch((e) => { if (!/flips/.test(e.message)) throw e; });

      if (await s.tv.eval(`!document.querySelector('.hs-year.flip')`)) {
        // Challenges: on wrong placements the next player challenges the right gap.
        const ay = years;
        const [first, second] = others;
        await first.until(`document.querySelector('[data-a="pass"]')`);
        if (bad != null) {
          const fix = rightSlot(ay, year);
          if (DOCS && shotTurn == null && turn >= 5) {
            shotTurn = turn;
            await first.click(`[data-slot="${fix}"]`);
            await s.theme('night');
            await shot(first, `${DOCS}/phone-challenge-night.png`);
            await s.theme('day');
          } else {
            await first.click(`[data-slot="${fix}"]`);
          }
          await first.click('[data-a="challenge"]');
          await s.tv.until(`document.querySelector('.hs-mark')`);
          if (DOCS && shotTurn === turn) await shot(s.tv, 'tests/e2e/out/hitster-challenge.png');
          // The challenged gap is taken for the next one.
          assert.equal(await second.eval(`!!document.querySelector('[data-slot="${fix}"]')`), false);
        } else {
          await first.click('[data-a="pass"]');
        }
        if (turn === 4) {
          // The host reveals without waiting for the last one.
          await ann.click('[data-a="reveal"]');
        } else if (await second.eval(`!!document.querySelector('[data-a="pass"]')`)) {
          await second.click('[data-a="pass"]');
        }
      }
      await s.tv.until(`document.querySelector('.hs-year.flip')`, 10000);
      const shown = +(await s.tv.eval(`document.querySelector('.hs-year .front').textContent`));
      assert.equal(shown, year, 'the reveal flips the right year');
      const cls = await s.tv.eval(`document.querySelector('.hs-status').className`);
      outcomes.push(cls.replace('hs-status', '').trim());
      log(`turn ${turn}: ${who} ${c.title} (${year}) → ${outcomes.at(-1)}`);
      if (bad == null) assert.match(cls, /good/);
      else assert.match(cls, /steal/);
      for (const p of s.phones) await p.until(`document.querySelector('.hs-result')`);
      if (DOCS && shotTurn === turn) {
        await s.tv.send('Page.bringToFront');
        await s.sleep(2500);
        await s.theme('night');
        await shot(s.tv, `${DOCS}/tv-night.png`);
        await s.theme('day');
        await shot(s.tv, `${DOCS}/tv-day.png`);
        await shot(others[0], `${DOCS}/phone-result.png`);
      }
      if (others[1] !== ann) assert.equal(await others[1].eval(`!!document.querySelector('[data-a="next"]')`), false, 'only the active player or the host moves on');
      await me.click('[data-a="next"]');
    }
    await s.tv.until(`document.querySelector('.hs-over')`, 10000);
    log('winner:', await s.tv.eval(`document.querySelector('.hs-win').textContent`));
    if (DOCS) await shot(s.tv, 'tests/e2e/out/hitster-over.png');
    await ben.click('[data-a="rematch"]');
    await s.tv.until(`document.querySelector('.hs-logo')`);
    assert.ok(outcomes.includes('good') && outcomes.includes('steal'));
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('three phones: ok');
  } finally {
    await s.close();
  }
}

// 2. Single player: one phone plus two bots, artist only.
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="hitster"]:not([disabled])');
    await s.tv.until(`document.querySelector('.hs-logo')`);
    await ann.click('[data-clue="artist"]');
    await s.tv.until(`document.querySelector('.hs-opts')?.textContent.includes('Artist only')`);
    await ann.click('[data-a="start"]');
    await s.tv.until(`document.querySelector('.hs-sleeve')`);
    assert.ok(await s.tv.eval(`document.querySelector('.hs-sleeve .hs-title .hs-hidden')?.textContent === 'Title hidden'`), 'the title is hidden');
    assert.ok(await s.tv.eval(`document.querySelectorAll('.hs-row .hs-av.bot').length === 2`), 'bot seats are marked');
    for (let k = 0; k < 2; k++) {
      // Ann places; the bots decide whether to challenge.
      await ann.until(`document.querySelector('[data-slot]')`, 30000);
      await ann.click('[data-slot="0"]');
      await ann.click('[data-a="place"]');
      await s.tv.until(`document.querySelector('.hs-year.flip')`, 30000);
      assert.ok(await s.tv.eval(`document.querySelector('.hs-sleeve .hs-title .hs-hidden') === null`), 'the reveal shows the title');
      await ann.click('[data-a="next"]');
      // Both bots take a turn by themselves; Ann lets their placements stand.
      await s.tv.until(`document.querySelector('.hs-turn b')?.textContent !== 'Ann'`, 15000);
      let shotDone = !DOCS || k > 0;
      for (let j = 0; j < 150; j++) {
        if (await s.tv.eval(`document.querySelector('.hs-turn b')?.textContent === 'Ann' && !document.querySelector('.hs-year.flip')`)) break;
        if (!shotDone && await s.tv.eval(`!!document.querySelector('.hs-ghost')`)) { shotDone = true; await shot(s.tv, 'tests/e2e/out/hitster-bot-place.png'); }
        if (await ann.eval(`!!document.querySelector('[data-a="pass"]')`)) await ann.click('[data-a="pass"]');
        await s.sleep(400);
      }
      assert.ok(await s.tv.eval(`document.querySelector('.hs-turn b')?.textContent === 'Ann'`), 'back to Ann after the bots');
    }
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('single player with bots: ok');
  } finally {
    await s.close();
  }
}

// 3. Your own songs: one phone pastes a list (Mine only) and plays with two
// bots; every card dealt is one of them, and no year shows early.
const MINE = Array.from({ length: 22 }, (_, i) => ({ title: `Kitchen Song ${i + 1}`, artist: `The Cousins ${String.fromCharCode(65 + i)}`, year: 1931 + i * 4 }));
const MY_TEXT = `# Family hits\n${MINE.map((m) => `${m.title} | ${m.artist} | ${m.year}`).join('\n')}\nNo year here | Somebody\nToo old | Band | 1850`;
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    await ann.click('[data-addbot]');
    await ann.click('[data-addbot]');
    await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === 2`);
    await ann.click('[data-start="hitster"]:not([disabled])');
    await s.tv.until(`document.querySelector('.hs-list')?.textContent.includes('Built-in')`);
    await ann.click('[data-a="list"]');
    await ann.until(`document.querySelector('.hs-words')`);
    const paste = (text) => ann.eval(`(() => { const t = document.querySelector('.hs-words'); t.value = ${JSON.stringify(text)}; t.dispatchEvent(new Event('input')); })()`);
    await paste(MY_TEXT.split('\n').slice(0, 8).join('\n'));
    assert.ok(await ann.eval(`document.querySelector('input[value="mine"]').disabled`), 'Mine only needs 20 cards');
    await paste(MY_TEXT);
    await ann.until(`!document.querySelector('input[value="mine"]').disabled`);
    assert.match(await ann.eval(`document.querySelector('.hs-tally').textContent`), /^22 cards · 2 skipped/);
    assert.match(await ann.eval(`document.querySelector('.hs-tally').textContent`), /Line 24: Needs Title/);
    assert.match(await ann.eval(`document.querySelector('.hs-tally').textContent`), /Line 25: Year outside/);
    await ann.eval(`(() => { const r = document.querySelector('input[value="mine"]'); r.checked = true; r.dispatchEvent(new Event('change')); })()`);
    await ann.until(`document.querySelector('input[value="mine"]').checked`);
    if (DOCS) {
      await shot(ann, `${DOCS}/phone-own.png`);
    }
    await ann.click('[data-a="use"]');
    await s.tv.until(`document.querySelector('.hs-list')?.textContent.includes("Ann's songs · 22")`, 15000);
    const setupText = await s.tv.text();
    for (const m of MINE) assert.ok(!setupText.includes(m.title), `the main screen does not show ${m.title}`);
    assert.ok((await ann.eval(`localStorage.getItem('couchlink.hitster.custom')`)).includes('Kitchen Song 7'), 'the phone remembers the list');
    await ann.click('[data-a="start"]');

    const seen = new Set();
    for (let k = 0; k < 6; k++) {
      await s.tv.until(`document.querySelector('.hs-sleeve') && !document.querySelector('.hs-year.flip') && !(${JSON.stringify([...seen])}).includes(document.querySelector('.hs-sleeve .hs-title').textContent)`, 40000);
      const c = await s.tv.eval(CARD);
      const m = MINE.find((x) => x.title === c.title && x.artist === c.artist);
      assert.ok(m, `${c.title} is one of Ann's`);
      seen.add(c.title);
      assert.ok(await s.tv.eval(`document.querySelector('.hs-own')?.textContent.includes('Own card')`), 'marked as our own');
      // Unique years: the whole main screen must not show this one yet.
      assert.ok(!(await s.tv.text()).includes(String(m.year)), `${m.year} shows before the reveal`);
      if (await s.tv.eval(TURN) === 'Ann') {
        const years = await ann.eval(PHONE_YEARS);
        await ann.click(`[data-slot="${rightSlot(years, m.year)}"]`);
        await ann.click('[data-a="place"]');
      } else {
        // A bot places; Ann passes (or has nothing to do).
        await s.tv.until(`document.querySelector('.hs-ghost, .hs-year.flip')`, 30000);
        if (await ann.eval(`!!document.querySelector('[data-a="pass"]')`)) await ann.click('[data-a="pass"]');
      }
      await s.tv.until(`document.querySelector('.hs-year.flip')`, 30000);
      assert.equal(+(await s.tv.eval(`document.querySelector('.hs-year .front').textContent`)), m.year);
      if (await ann.eval(`!!document.querySelector('[data-a="next"]')`)) await ann.click('[data-a="next"]');
    }
    log('dealt:', seen.size, 'of Ann\'s songs');
    assert.deepEqual(errorsIn(s), [], 'no page errors');
    console.log('own songs, Mine only, with bots: ok');
  } finally {
    await s.close();
  }
}
console.log('hitster e2e: ok');
