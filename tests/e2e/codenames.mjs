// Plays Codenames through real TV and phone tabs: team setup, clues,
// votes, a miss, the end of a turn, the assassin and a rematch; then one
// phone with three bots, dealing from a 30-word list pasted on the phone.
//   node tests/e2e/codenames.mjs                # check
//   node tests/e2e/codenames.mjs --screenshots  # also refresh docs/games/codenames/*.png
import assert from 'node:assert/strict';
import { startSession } from './harness.mjs';

const DOCS = process.argv.includes('--screenshots') ? 'docs/games/codenames' : null;
const T = 15000;
const CLUES = ['ocean', 'summer', 'music', 'travel', 'winter', 'kitchen', 'quilt', 'zipper', 'yonder', 'jigsaw', 'velvet', 'tango', 'mellow', 'pixie'];
let clueNo = 0;

const errorsOf = (s) => s.logs().split('\n').filter((l) => /\[(exception|error)\]/.test(l));

/** Who each phone is: { team: 'Blue'|'Orange', role: 'spymaster'|'guesser' }. */
const roleOf = async (p) => p.eval(`(() => {
  const m = document.querySelector('.ws-me');
  return m ? { team: m.querySelector('.ws-chip').textContent, role: /spymaster/.test(m.textContent) ? 'spymaster' : 'guesser' } : null;
})()`);

/** The key as a spymaster phone shows it: [{ word, kind, done }]. */
const keyOf = (p) => p.eval(`[...document.querySelectorAll('.ws-pgrid.key .ws-card')].map((c) => ({
  word: c.querySelector('.ws-word').textContent.toLowerCase(),
  kind: [...c.classList].find((x) => x.startsWith('k-')).slice(2),
  done: c.classList.contains('done'),
}))`);

/** The main screen shows colours only for flipped cards, and no key, until the end. */
async function tvKeepsTheKey(tv) {
  const r = await tv.eval(`(() => {
    const cards = [...document.querySelectorAll('.ws-tv .ws-card')];
    return {
      n: cards.length,
      coloured: cards.filter((c) => !c.classList.contains('k-hidden')).length,
      up: cards.filter((c) => c.classList.contains('up')).length,
      key: document.querySelectorAll('.ws-tv .ws-card.key').length,
    };
  })()`);
  assert.equal(r.n, 25);
  assert.equal(r.coloured, r.up, 'only flipped cards have a colour on the main screen');
  assert.equal(r.key, 0);
}

/** Types a legal clue and sets the number; with send: false it stays a draft. */
async function giveClue(p, number, { send = true } = {}) {
  const words = [...CLUES.slice(clueNo++ % 6), ...CLUES];
  for (const w of words) {
    await p.eval(`(() => { const i = document.querySelector('.ws-input'); i.value = ${JSON.stringify(w)}; i.dispatchEvent(new Event('input')); })()`);
    if (await p.eval(`!document.querySelector('[data-a="clue"]').disabled`)) {
      for (let n = 1; n < number; n++) await p.click('[data-a="plus"]:not([disabled])');
      if (send) await p.click('[data-a="clue"]:not([disabled])');
      return w;
    }
  }
  throw new Error('no legal clue');
}

/** Screenshots after giving animations time to finish in the front tab. */
async function settledShot(tab, file) {
  await tab.send('Page.bringToFront');
  await new Promise((r) => setTimeout(r, 1200));
  return tab.shot(file);
}

const mockVibrate = (p) => p.eval(`(() => { window.__vib = []; Object.defineProperty(navigator, 'vibrate', { configurable: true, value: (x) => { window.__vib.push(x); return true; } }); })()`);

// ------------------------------------------------------------ 4 phones
{
  const s = await startSession({ players: 4, game: 'codenames' });
  try {
    const { tv, phones } = s;
    for (const p of phones) await p.until(`document.body.innerText.includes('Pick teams')`, T);
    await tv.until(`document.querySelector('.ws-setup')`);

    // Team setup: Cas (blue) leaves for Orange, which blocks the start; back again; Dee takes Orange's key.
    const [ann, ben, cas, dee] = phones;
    await cas.click('[data-team="1"]');
    await ann.until(`document.querySelector('[data-a="start"]').disabled`);
    await cas.click('[data-team="0"]');
    await ann.until(`!document.querySelector('[data-a="start"]').disabled`);
    await dee.click('[data-a="spy"]');
    await dee.until(`document.body.innerText.includes('You are the spymaster')`);
    await ann.click('[data-a="start"]:not([disabled])');
    for (const p of phones) await p.until(`document.querySelector('.ws-pgrid')`, T);
    await tvKeepsTheKey(tv);

    const roles = await Promise.all(phones.map(roleOf));
    assert.deepEqual(roles.map((r) => `${r.team} ${r.role}`), ['Blue spymaster', 'Orange guesser', 'Blue guesser', 'Orange spymaster']);
    const spyOf = { Blue: ann, Orange: dee };
    const guesserOf = { Blue: cas, Orange: ben };
    for (const p of [ben, cas]) assert.equal(await p.eval(`document.querySelectorAll('.ws-pgrid.key').length`), 0, 'guessers never get the key');
    for (const p of phones) await mockVibrate(p);

    const turnTeam = () => tv.eval(`document.querySelector('.ws-team.active .ws-team-name').textContent`);
    const cardIndex = async (g, word) => g.eval(`[...document.querySelectorAll('.ws-pgrid .ws-card')].findIndex((c) => c.querySelector('.ws-word').textContent.toLowerCase() === ${JSON.stringify(word)})`);
    const guess = async (g, word) => {
      const i = await cardIndex(g, word);
      await g.click(`.ws-pgrid.live .ws-card[data-i="${i}"]`);
      await tv.until(`[...document.querySelectorAll('.ws-tv .ws-card.up .ws-word')].some((w) => w.textContent.toLowerCase() === ${JSON.stringify(word)})`, T);
    };
    const play = async ({ hits, miss, number = 2 }) => {
      const team = await turnTeam();
      const other = team === 'Blue' ? 'Orange' : 'Blue';
      const sp = spyOf[team], g = guesserOf[team];
      await sp.until(`document.querySelector('.ws-input')`, T);
      const key = (await keyOf(sp)).filter((c) => !c.done);
      const clue = await giveClue(sp, number);
      await tv.until(`document.querySelector('.ws-clue')?.textContent.startsWith(${JSON.stringify(clue.toUpperCase())})`, T);
      await g.until(`document.querySelector('.ws-pgrid.live')`, T);
      const own = key.filter((c) => c.kind === team.toLowerCase()).slice(0, hits);
      for (const c of own) await guess(g, c.word);
      await tvKeepsTheKey(tv);
      if (miss) {
        const by = key.find((c) => c.kind === 'bystander');
        await guess(g, by.word);
        await g.until(`window.__vib.some((x) => Array.isArray(x) && x.length === 3)`, T);
      } else {
        await g.click('[data-a="pass"]:not([disabled])');
      }
      await tv.until(`document.querySelector('.ws-team.active .ws-team-name')?.textContent === ${JSON.stringify(other)}`, T);
      return team;
    };

    const first = await play({ hits: 1 });
    await play({ hits: 0, miss: true });
    await play({ hits: 2, number: 2 });
    await play({ hits: 1, miss: true });
    await tvKeepsTheKey(tv);
    console.log(`four turns played (${first} started): ok`);

    if (DOCS) {
      const team = await turnTeam();
      const sp = spyOf[team], g = guesserOf[team];
      await sp.until(`document.querySelector('.ws-input')`, T);
      const key = (await keyOf(sp)).filter((c) => !c.done);
      // The spymaster with a clue typed in.
      const draft = await giveClue(sp, 3, { send: false });
      await settledShot(sp, `${DOCS}/phone-key.png`);
      await s.theme('night');
      await settledShot(sp, `${DOCS}/phone-key-night.png`);
      await s.theme('day');
      await sp.until(`document.querySelector('.ws-input').value === ${JSON.stringify(draft)}`);
      await sp.click('[data-a="clue"]:not([disabled])');
      // A clue on the table, one card flipped this turn.
      await g.until(`document.querySelector('.ws-pgrid.live')`, T);
      await guess(g, key.find((c) => c.kind === team.toLowerCase()).word);
      await settledShot(g, `${DOCS}/phone-guess.png`);
      await settledShot(tv, `${DOCS}/tv-day.png`);
      await s.theme('night');
      await settledShot(tv, `${DOCS}/tv-night.png`);
      await s.theme('day');
      await g.click('[data-a="pass"]:not([disabled])');
      await tv.until(`document.querySelector('.ws-team.active .ws-team-name')?.textContent !== ${JSON.stringify(team)}`, T);
    }

    // The assassin ends it; the main screen then shows the whole key.
    const team = await turnTeam();
    const sp = spyOf[team], g = guesserOf[team];
    await sp.until(`document.querySelector('.ws-input')`, T);
    const ass = (await keyOf(sp)).find((c) => c.kind === 'assassin');
    await giveClue(sp, 1);
    await g.until(`document.querySelector('.ws-pgrid.live')`, T);
    await g.click(`.ws-pgrid.live .ws-card[data-i="${await cardIndex(g, ass.word)}"]`);
    await tv.until(`document.querySelector('.ws-boom')`, T);
    const winner = team === 'Blue' ? 'Orange' : 'Blue';
    await tv.until(`document.body.innerText.includes(${JSON.stringify(winner + ' wins!')})`, T);
    assert.ok(await tv.eval(`document.querySelectorAll('.ws-tv .ws-card.key').length > 0`), 'key revealed at the end');
    await ann.click('[data-a="rematch"]');
    for (const p of phones) await p.until(`document.querySelector('.ws-pgrid') && !document.querySelector('[data-a="rematch"]')`, T);
    const after = await Promise.all(phones.map(roleOf));
    assert.deepEqual(after.map((r) => r.role), ['guesser', 'spymaster', 'spymaster', 'guesser'], 'spymasters rotate');
    await tvKeepsTheKey(tv);
    console.log('assassin, rematch: ok');

    assert.deepEqual(errorsOf(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}

// ------------------------------------- 1 phone, 3 bots, a pasted word list
const MY_WORDS = ['pikachu', 'gandalf', 'zeppelin', 'origami', 'kimono', 'tsunami', 'yeti', 'sudoku', 'karaoke', 'bonsai',
  'haiku', 'wasabi', 'tofu', 'emoji', 'avocado', 'burrito', 'nacho', 'pretzel', 'dumpling', 'croissant',
  'macaron', 'espresso', 'lasagna', 'falafel', 'quinoa', 'kombucha', 'tiramisu', 'meringue', 'nougat', 'ice cream'];
{
  const s = await startSession({ players: 1 });
  try {
    const [ann] = s.phones;
    for (let n = 1; n <= 3; n++) {
      await ann.click('[data-addbot]');
      await s.tv.until(`document.querySelectorAll('.lb-seat.bot').length === ${n}`);
    }
    await ann.click('[data-start="codenames"]:not([disabled])');
    await ann.until(`document.body.innerText.includes('Pick teams')`, T);
    assert.equal(await s.tv.eval(`document.querySelectorAll('.ws-tv .ws-bot').length`), 3, 'bots are marked');
    await s.tv.until(`document.querySelector('.ws-list')?.textContent.includes('Built-in')`);

    // Paste 30 words (with a duplicate and a bad one) and choose Mine only.
    await ann.click('[data-a="list"]');
    await ann.until(`document.querySelector('.ws-words')`);
    const paste = async (text) => ann.eval(`(() => { const t = document.querySelector('.ws-words'); t.value = ${JSON.stringify(text)}; t.dispatchEvent(new Event('input')); })()`);
    await paste(MY_WORDS.slice(0, 20).join(', '));
    assert.ok(await ann.eval(`document.querySelector('input[value="mine"]').disabled`), 'Mine only needs 25 words');
    await paste(MY_WORDS.map((w, i) => (i % 3 ? w : w.toUpperCase())).join(',\n') + ', Pikachu, r2-d2');
    await ann.until(`!document.querySelector('input[value="mine"]').disabled`);
    assert.match(await ann.eval(`document.querySelector('.ws-count-line').textContent`), /^30 words · 1 skipped/);
    await ann.eval(`(() => { const r = document.querySelector('input[value="mine"]'); r.checked = true; r.dispatchEvent(new Event('change')); })()`);
    await ann.until(`document.querySelector('input[value="mine"]').checked`);
    if (DOCS) await settledShot(ann, `${DOCS}/phone-words.png`);
    if (DOCS) { await s.theme('night'); await settledShot(ann, 'tests/e2e/out/codenames-words-night.png'); await s.theme('day'); }
    await ann.click('[data-a="use"]');
    await ann.until(`document.body.innerText.includes('Pick teams')`, T);
    await s.tv.until(`document.querySelector('.ws-list')?.textContent.includes("Ann's list · 30 words")`, T);
    const tvText = (await s.tv.text()).toLowerCase();
    for (const w of MY_WORDS) assert.ok(!tvText.includes(w), `the main screen does not show ${w} before the deal`);
    assert.ok((await ann.eval(`localStorage.getItem('couchlink.codenames.words')`)).includes('kombucha'), 'the phone remembers the list');
    if (DOCS) await settledShot(s.tv, `${DOCS}/tv-words.png`);
    await ann.click('[data-a="start"]:not([disabled])');
    await s.tv.until(`document.querySelectorAll('.ws-tv .ws-card').length === 25`, T);
    const dealt = await s.tv.eval(`[...document.querySelectorAll('.ws-tv .ws-card .ws-word')].map((w) => w.textContent.toLowerCase())`);
    assert.equal(new Set(dealt).size, 25);
    assert.ok(dealt.every((w) => MY_WORDS.includes(w)), `only my words: ${dealt}`);
    if (DOCS) { await s.theme('night'); await settledShot(s.tv, 'tests/e2e/out/codenames-custom-tv.png'); await s.theme('day'); }
    console.log('pasted list, Mine only, dealt from it: ok');
    // Ann is Blue's spymaster; the bots guess for her and play Orange.
    let cluesGiven = 0;
    for (let i = 0; i < 2; i++) {
      await ann.until(`document.querySelector('.ws-input') || document.querySelector('[data-a="rematch"]')`, 40000);
      if (await ann.eval(`!!document.querySelector('[data-a="rematch"]')`)) break;
      await giveClue(ann, 1);
      cluesGiven++;
      await ann.until(`!document.querySelector('.ws-input')`, T);
    }
    // The bot guesser answers, then Orange's bots take a whole turn.
    await s.tv.until(`document.querySelectorAll('.ws-tv .ws-card.up').length >= 2 || document.body.innerText.includes('wins!')`, 40000);
    const orangeClues = await s.tv.eval(`document.querySelectorAll('.ws-team.t-orange .ws-hist li').length`);
    assert.ok(cluesGiven >= 1);
    assert.ok(orangeClues >= 1 || (await s.tv.text()).includes('wins!'), 'the orange bot spymaster gave a clue');
    await tvKeepsTheKey(s.tv).catch(async (e) => { if (!(await s.tv.text()).includes('wins!')) throw e; });
    console.log('one phone with three bots on a custom list: ok');
    assert.deepEqual(errorsOf(s), [], 'no page errors');
  } finally {
    await s.close();
  }
}
console.log('codenames e2e: ok');
