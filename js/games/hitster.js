// Hitster renderers. The rules live in rust/games/hitster (wasm).
// A music timeline game without the music: every card is a well-known song
// told by its facts. The main screen shows the card in a record sleeve with
// the year hidden, the timeline of the player whose turn it is, big, and
// everyone else's timelines below (years visible). The active phone slots
// the card into its own timeline; the others may spend a token to challenge
// the placement. The reveal is the big moment: the year flips over, and the
// card slides into place or burns. Phones buzz on right and wrong.
//
// Before the game any phone can bring the room's own cards ("Your own
// songs", remembered on that phone). The main screen only shows whose list
// it is and how many cards it has.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';
import { packToggles, bindPackToggles, packChips } from '../packs.js';

const YEAR_MIN = 1900;
const YEAR_MAX = 2030;
const CLUES = {
  both: { name: 'Title & artist', short: 'Title & artist' },
  artist: { name: 'Artist only', short: 'Hard: artist only' },
  title: { name: 'Title only', short: 'Hard: title only' },
};
const plural = (n, one, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
const ord = (n) => `${n}${[, 'st', 'nd', 'rd'][n % 100 > 10 && n % 100 < 14 ? 0 : n % 10] || 'th'}`;

/** A decade class for a year: hs-d50 … hs-d20, hs-dold before 1950. */
const dec = (y) => (y < 1950 ? 'hs-dold' : `hs-d${String(Math.floor(y / 10) * 10).slice(2)}`);

/** Inline style that starts a CSS animation at time t0 (performance.now()),
 *  in step across re-renders: a negative delay once it has begun. */
const at = (t0) => `animation-delay:${Math.round(t0 - performance.now())}ms`;

function who(players) {
  return {
    name: (pid) => esc(players[pid]?.name || '?'),
    color: (pid) => colorById(players[pid]?.color).hex,
    bot: (pid) => !!players[pid]?.bot,
  };
}

function av(players, pid, cls = '', style = '') {
  const p = players[pid] || {};
  const initial = p.bot ? '🤖' : esc((String(p.name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="hs-av ${cls} ${p.bot ? 'bot' : ''}" style="--pc:${colorById(p.color).hex};${style}" title="${esc(p.name || '')}">${initial}</span>`;
}

const coins = (n, max = 5) => `<span class="hs-coins" title="${plural(n, 'token')}">${'<i></i>'.repeat(Math.min(n, max))}${n ? '' : '<em>no tokens</em>'}</span>`;

/** The years of a timeline. */
const yearsOf = (v, pid) => (v.lines[pid] || []).map((c) => c.year);

/** The years a gap allows, like slot_range in the rules. */
function range(years, slot) {
  return [slot === 0 ? YEAR_MIN : years[slot - 1], slot >= years.length ? YEAR_MAX : years[slot]];
}

/** "before 1965", "between 1965 and 1983", "after 1999", "in 1985". */
function gapText(years, slot) {
  if (!years.length) return 'anywhere';
  if (slot === 0) return `before ${years[0]}`;
  if (slot >= years.length) return `after ${years[years.length - 1]}`;
  const [lo, hi] = [years[slot - 1], years[slot]];
  return lo === hi ? `in ${lo}` : `between ${lo} and ${hi}`;
}

// ------------------------------------------------------------ own songs

const MIN_MINE = 20;
const MAX_ENTRIES = 500;
const MAX_TEXT = 50000;
const STORE = 'couchlink.hitster.custom';

/** Mirrors check / parse_cards in the Rust rules (which have the last
 *  word): { ok: [{ title, artist, year }], bad: [{ line, why }] }. */
export function parseOwnCards(text) {
  const t = [...String(text || '')].slice(0, MAX_TEXT).join('');
  const ok = [], bad = [], seen = new Set();
  const squeeze = (x) => x.trim().split(/\s+/).filter(Boolean).join(' ');
  const len = (x) => [...x].length;
  const check = (f) => {
    if (f.length < 3) return 'Needs Title | Artist | Year';
    if (f.length > 3) return 'Too many | (Title | Artist | Year)';
    const [title, artist, year] = f;
    if (!title) return 'The title is empty';
    if (!artist) return 'The artist is empty';
    if (len(title) > 80) return 'Title over 80 characters';
    if (len(artist) > 60) return 'Artist over 60 characters';
    if (!/^[0-9]{4}$/.test(year)) return 'The year must be four digits, like 1985';
    const y = +year;
    if (y < YEAR_MIN || y > YEAR_MAX) return 'Year outside 1900–2030';
    return { title, artist, year: y };
  };
  t.split('\n').forEach((raw, i) => {
    const line = raw.trim();
    if (!line || line.startsWith('#')) return;
    const r = check(line.split('|').map(squeeze));
    let why = typeof r === 'string' ? r : null;
    const key = why ? '' : `${r.title.toLowerCase()}|${r.artist.toLowerCase()}`;
    if (!why && seen.has(key)) why = 'Already in the list';
    else if (!why && ok.length >= MAX_ENTRIES) why = 'Over 500 cards';
    if (why) bad.push({ line: i + 1, why });
    else { seen.add(key); ok.push(r); }
  });
  return { ok, bad };
}

const loadOwn = () => {
  try { return JSON.parse(localStorage.getItem(STORE) || 'null') || {}; } catch { return {}; }
};
const saveOwn = (text, mode) => {
  try { localStorage.setItem(STORE, JSON.stringify({ text, mode })); } catch { /* private mode */ }
};

/** "Built-in · 594 songs", "Ann's songs · 40" or "Mix · Ann's 12 + built-in". */
function listLine(list, W) {
  const whose = list.by ? `${W.name(list.by)}'s` : 'Own';
  if (list.mode === 'mine') return `<b>${whose} songs</b> · ${list.custom}`;
  if (list.mode === 'mix') return `<b>Mix</b> · ${whose} ${list.custom} + built-in`;
  return `<b>Built-in</b> · ${plural(list.size, 'song')}`;
}

/** Players by cards, then tokens; ties keep seat order. */
const ranked = (v) => [...v.order].sort((a, b) => (v.lines[b].length - v.lines[a].length) || (v.tokens[b] - v.tokens[a]));

// -------------------------------------------------------------------- TV

// When this main screen first saw the current turn, the placement, each
// challenge and the reveal, so animations play once and stay in step.
const tv = { key: null, turnAt: 0, placeAt: -1e9, revealAt: -1e9, chAt: new Map(), phase: null, init: false };

function track(t, v) {
  const key = `${v.game}:${v.turn}`;
  const now = performance.now();
  if (t.key !== key) {
    t.key = key; t.turnAt = now; t.placeAt = -1e9; t.revealAt = -1e9; t.chAt.clear(); t.placed = false; t.revealed = false;
    if (t.init && v.phase === 'place') sound('card');
  }
  if (v.slot != null && !t.placed) { t.placed = true; t.placeAt = now; if (t.init) sound('tick'); }
  for (const c of v.challenges) if (!t.chAt.has(c.pid)) { t.chAt.set(c.pid, now); if (t.init) sound('alert'); }
  if (v.reveal && v.phase === 'reveal' && !t.revealed) {
    t.revealed = true; t.revealAt = now;
    if (t.init) setTimeout(() => sound(v.reveal.taker ? 'win' : 'lose'), 650);
  }
  if (v.phase === 'over' && t.phase !== 'over' && t.init) sound('win');
  t.phase = v.phase;
  t.init = true;
}

/** One card of a timeline. */
function card(c, cls = '', style = '') {
  return `<div class="hs-card ${dec(c.year)} ${cls}" style="${style}">
    <b>${c.year}</b><span class="hs-ct">${esc(c.title)}</span><span class="hs-ca">${esc(c.artist)}</span>
  </div>`;
}

/** The active player's timeline, big: the ghost card in the picked gap,
 *  challengers' coins in theirs, and at the reveal the card dropping in
 *  or burning. */
function bigLine(v, pid, players, { markers = true } = {}) {
  const cards = v.lines[pid] || [];
  const r = v.phase === 'reveal' ? v.reveal : null;
  const keeps = r && r.right && r.taker === pid;
  const n = cards.length - (keeps ? 1 : 0);
  // Gaps count without the new card, as the player saw them.
  const shown = keeps ? cards.filter((_, i) => i !== r.at) : cards;
  const ghostAt = markers && v.slot != null && !keeps ? v.slot : null;
  const out = [];
  const W = who(players);
  for (let i = 0; i <= n; i++) {
    const chs = markers ? v.challenges.filter((c) => c.slot === i) : [];
    const marks = chs.map((c) => {
      const won = r && r.taker === c.pid;
      const lost = r && !won;
      return `<span class="hs-mark ${won ? 'won' : ''} ${lost ? 'lost' : ''}" style="${at(tv.chAt.get(c.pid) ?? -1e9)}">${av(players, c.pid, 'sm')}</span>`;
    }).join('');
    out.push(`<div class="hs-gap ${chs.length ? 'ch' : ''}">${marks}</div>`);
    if (keeps && i === r.at) out.push(card(r.card, 'new', at(tv.revealAt + 700)));
    if (ghostAt === i) {
      if (r) {
        out.push(`<div class="hs-card hs-ghost burn ${dec(r.card.year)}" style="--pc:${W.color(pid)};${at(tv.revealAt + 700)}">
          <b>${r.card.year}</b><span class="hs-ct">${esc(r.card.title)}</span><span class="hs-fire">🔥</span></div>`);
      } else {
        out.push(`<div class="hs-card hs-ghost" style="--pc:${W.color(pid)};${at(tv.placeAt)}"><b>?</b><span class="hs-ct">${W.name(pid)}'s pick</span></div>`);
      }
    }
    if (i < n) out.push(card(shown[i]));
  }
  const size = cards.length + 1 > 10 ? 's' : cards.length + 1 > 7 ? 'm' : 'l';
  return `<div class="hs-line big ${size}">${out.join('')}</div>`;
}

/** A compact row for one player: name, tokens, cards and the year chips. */
function row(v, pid, players, target) {
  const W = who(players);
  const r = v.phase === 'reveal' ? v.reveal : null;
  const cards = v.lines[pid] || [];
  const chips = cards.map((c, i) => {
    const fresh = r && r.taker === pid && i === r.at;
    return `<span class="hs-chip ${dec(c.year)} ${fresh ? 'new' : ''}" style="${fresh ? at(tv.revealAt + 900) : ''}" title="${esc(c.title)} · ${esc(c.artist)}">${c.year}</span>`;
  }).join('');
  const state = v.phase === 'challenge'
    ? (v.challenges.some((c) => c.pid === pid) ? '<span class="hs-tag ch">Challenged</span>'
      : v.passed.includes(pid) ? '<span class="hs-tag">Passed</span>'
        : v.waiting.includes(pid) ? '<span class="hs-tag wait">Deciding…</span>' : '')
    : '';
  return `<div class="hs-row ${v.active === pid ? 'on' : ''} ${r && r.taker === pid && !r.right ? 'stole' : ''}" style="--pc:${W.color(pid)}">
    <div class="hs-rhead">${av(players, pid)}<b>${W.name(pid)}</b>${state}${coins(v.tokens[pid])}
      <span class="hs-count"><b>${cards.length}</b>/${target}</span></div>
    <div class="hs-chips">${chips}</div>
  </div>`;
}

/** The current card as a record sleeve: title and artist, the year hidden
 *  until the reveal flips it over. */
function sleeve(v) {
  const r = v.phase === 'reveal' || v.phase === 'over' ? v.reveal : null;
  const c = r ? r.card : v.card;
  if (!c) return '';
  const hidden = (what) => `<span class="hs-hidden">${what} hidden</span>`;
  const title = c.title != null ? esc(c.title) : hidden('Title');
  const artist = c.artist != null ? esc(c.artist) : hidden('Artist');
  const tag = c.own ? '<span class="hs-own">✍️ Own card</span>' : '';
  const year = r
    ? `<div class="hs-year flip ${dec(r.card.year)}" style="${at(tv.revealAt)}"><span class="back">? ? ? ?</span><span class="front">${r.card.year}</span></div>`
    : '<div class="hs-year"><span class="back">? ? ? ?</span></div>';
  const len = String(c.title || c.artist || '').length;
  return `<div class="hs-sleeve ${r ? dec(r.card.year) : ''}" style="${at(tv.turnAt)}">
    <div class="hs-disc"><i></i></div>
    <div class="hs-face">
      <div class="hs-ftop">${tag}<span class="hs-note">♪</span></div>
      <div class="hs-title ${len > 34 ? 'long' : ''}">${title}</div>
      <div class="hs-artist">${artist}</div>
      ${year}
    </div>
  </div>`;
}

function status(v, players) {
  const W = who(players);
  const a = v.active;
  const years = yearsOf(v, a);
  if (v.phase === 'place') {
    return `<div class="hs-status"><span class="hs-big">${W.name(a)} is placing the card</span>
      <span class="hs-hint">${W.bot(a) ? 'The bot is thinking it over…' : 'On their phone, in their own timeline. Title and artist are on the card; the year is not.'}</span></div>`;
  }
  if (v.phase === 'challenge') {
    const shownYears = years;
    const deciding = v.waiting.map((p) => av(players, p, 'sm')).join('');
    return `<div class="hs-status"><span class="hs-big">${W.name(a)} says: ${gapText(shownYears, v.slot)}</span>
      <span class="hs-hint">Think it's wrong? Challenge on your phone with a token.
      ${v.waiting.length ? `<span class="hs-deciding">${deciding} deciding</span>` : ''}</span></div>`;
  }
  const r = v.reveal;
  const y = r.card.year;
  let big, hint = '', cls;
  if (r.right) {
    cls = 'good';
    big = `✓ Right! ${y} — ${W.name(a)} keeps it`;
    if (r.exact) hint = `Spot on: the exact year! +1 token for ${W.name(a)}`;
    else if (r.guess) hint = `${W.name(a)} guessed ${r.guess}`;
  } else if (r.taker) {
    cls = 'steal';
    big = `✗ Wrong! It's from ${y}. ${W.name(r.taker)} takes it`;
    hint = `${W.name(r.taker)}'s challenge was right: the card goes into their timeline`;
  } else {
    cls = 'bad';
    big = `✗ Wrong! It's from ${y}. The card burns`;
    if (v.challenges.length) hint = 'No challenge was right either';
  }
  if (v.winners.length) hint = `🏆 ${v.winners.map(W.name).join(' & ')} reached ${v.target} cards!`;
  return `<div class="hs-status ${cls}" style="${at(tv.revealAt + 700)}"><span class="hs-big">${big}</span>${hint ? `<span class="hs-hint">${hint}</span>` : ''}</div>`;
}

function renderTV(el, v, ctx) {
  useGameCss('hitster');
  track(tv, v);
  const { players } = ctx;
  const W = who(players);
  let body;

  if (v.phase === 'setup') {
    const seats = v.order.map((p) => `<span class="hs-seat" style="--pc:${W.color(p)}">${av(players, p)}<b>${W.name(p)}</b></span>`).join('');
    body = `<div class="hs-title-screen">
      <div class="hs-logo"><span class="hs-disc small"><i></i></span>Hitster</div>
      <p class="hs-lead"><b>${W.name(v.host)}</b> sets up the game on their phone</p>
      <div class="hs-opts">
        <div class="hs-opt"><small>Cards to win</small><b>${v.target}</b></div>
        <div class="hs-opt"><small>The card shows</small><b>${CLUES[v.clue].name}</b></div>
        <div class="hs-opt"><small>Tokens</small><b>${v.start_tokens} each</b></div>
      </div>
      <div class="hs-list">Cards: ${listLine(v.list, W)}${v.list.mode === 'mine' ? '' : ` ${packChips(v.packs)}`}</div>
      <ol class="hs-how">
        <li><b>1</b><span>A song comes up on the main screen: title and artist, but not the year.</span></li>
        <li><b>2</b><span>On your turn, slot it into your timeline on your phone. Right keeps it, wrong burns it.</span></li>
        <li><b>3</b><span>Others can spend a token to challenge. First to ${v.target} cards wins.</span></li>
      </ol>
      <div class="hs-seats">${seats}</div>
    </div>`;
  } else if (v.phase === 'over') {
    const win = v.winners;
    const title = win.length > 1 ? `${win.map(W.name).join(' & ')} share the win!` : `${W.name(win[0])} wins!`;
    const list = ranked(v);
    const rows = list.map((p, i) => `<div class="hs-orow" style="--pc:${W.color(p)}"><span class="hs-rk">${i + 1}</span>${av(players, p)}<b>${W.name(p)}</b>
      <span class="hs-chips">${(v.lines[p] || []).map((c) => `<span class="hs-chip ${dec(c.year)}">${c.year}</span>`).join('')}</span>
      <span class="hs-count"><b>${v.lines[p].length}</b></span></div>`).join('');
    body = `<div class="hs-over">
      <div class="hs-confetti">${[...Array(18).keys()].map((k) => `<i style="--k:${k}"></i>`).join('')}</div>
      <div class="hs-win">🏆 ${title}</div>
      <p class="hs-lead">${v.lines[win[0]].length} cards in ${W.name(win[0])}'s timeline · Rematch on any phone</p>
      ${win[0] ? bigLine({ ...v, phase: 'over', slot: null, challenges: [] }, win[0], players, { markers: false }) : ''}
      <div class="hs-orows">${rows}</div>
    </div>`;
  } else {
    const a = v.active;
    const others = v.order.filter((p) => p !== a);
    body = `<div class="hs-play">
      <section class="hs-stage">
        ${sleeve(v)}
        <div class="hs-info">
          <div class="hs-turn" style="--pc:${W.color(a)}">${av(players, a, 'big')}<span><span class="hs-who"><b>${W.name(a)}</b>'s turn</span><small>Card ${v.turn} · ${CLUES[v.clue].short} · ${v.target} to win</small></span>
            <span class="hs-mine">${coins(v.tokens[a])}<span class="hs-count"><b>${v.lines[a].length}</b>/${v.target}</span></span></div>
          ${status(v, players)}
        </div>
      </section>
      <section class="hs-main" style="--pc:${W.color(a)}">
        <h3>${W.name(a)}'s timeline</h3>
        ${bigLine(v, a, players)}
      </section>
      <section class="hs-board n${others.length}">${others.map((p) => row(v, p, players, v.target)).join('')}</section>
    </div>`;
  }
  el.innerHTML = `<div class="hs-tv">${body}</div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ph = {
  turnKey: null, sel: null, guessOn: false, guess: null, buzzed: null, turnBuzz: null, shown: null,
  listOpen: false, listText: null, listMode: null, listSel: null,
};

/** A vertical timeline with tappable gaps. `gap(i)` gives each gap's html. */
function vline(cards, gap) {
  const out = [];
  for (let i = 0; i <= cards.length; i++) {
    out.push(gap(i));
    if (i < cards.length) {
      const c = cards[i];
      out.push(`<div class="hs-vcard ${dec(c.year)}"><b>${c.year}</b><span><em>${esc(c.title)}</em><small>${esc(c.artist)}</small></span></div>`);
    }
  }
  return `<div class="hs-vline">${out.join('')}</div>`;
}

/** The card being placed, small, for the phone. */
function clue(v) {
  const c = v.card;
  if (!c) return '';
  const hidden = (what) => `<span class="hs-hidden">${what} hidden</span>`;
  return `<div class="hs-pclue"><span class="hs-disc mini"><i></i></span><span>
    <b>${c.title != null ? esc(c.title) : hidden('Title')}</b>
    <small>${c.artist != null ? esc(c.artist) : hidden('Artist')}</small></span><span class="hs-q">????</span></div>`;
}

function defaultGuess(years, slot) {
  const [lo, hi] = range(years, slot);
  if (slot === 0 && years.length) return Math.max(lo, years[0] - 5);
  if (slot >= years.length && years.length) return Math.min(hi, years[years.length - 1] + 5);
  if (!years.length) return 1990;
  return Math.round((lo + hi) / 2);
}

function renderPhone(el, v, ctx) {
  useGameCss('hitster');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = `<div class="hs-phone"><div class="hs-pcard"><h2>Watching</h2><p class="muted">This game is under way. You can join the next one from the lobby.</p></div></div>`;
    return;
  }
  const W = who(players);
  const ae = document.activeElement;
  ph.listSel = ae?.classList?.contains('hs-words') ? [ae.selectionStart, ae.selectionEnd, ae.scrollTop] : null;
  if (!v.can_list) ph.listOpen = false;
  if (ph.listOpen) return ownSongs(freshRoot(el), v, ctx, W);

  const key = `${v.game}:${v.turn}`;
  if (ph.turnKey !== key) { ph.turnKey = key; ph.sel = null; ph.guessOn = false; ph.guess = null; }
  const rerender = () => renderPhone(el, v, ctx);
  const me = v.me;
  const mine = v.lines[me] || [];
  const myYears = mine.map((c) => c.year);
  const head = v.phase === 'setup' ? '' : `<div class="hs-me"><span>${coins(v.tokens[me])}</span><span><b>${mine.length}</b> / ${v.target} cards</span></div>`;

  // Buzz once when it becomes your turn, and once per reveal you were in.
  if (v.can_place && ph.turnBuzz !== key) { ph.turnBuzz = key; vibrate(60); }
  if (v.phase === 'reveal' && v.reveal && ph.buzzed !== key) {
    ph.buzzed = key;
    const r = v.reveal;
    const challenged = v.challenges.some((c) => c.pid === me);
    if (v.active === me || challenged) {
      setTimeout(() => {
        if (r.taker === me) { vibrate([60, 50, 60, 50, 120], { silent: true }); sound('win'); }
        else if (v.active === me || challenged) { vibrate(400, { silent: true }); sound('lose'); }
      }, 700);
    }
  }

  let body = '';
  const listRow = v.can_list ? `<div class="hs-plist"><span>${listLine(v.list, W)}</span><button class="btn" data-a="list">Your own songs</button></div>` : '';
  if (v.phase === 'setup') {
    if (v.can_config) {
      body = `<div class="hs-pcard"><h2>Set up Hitster</h2>
        <div class="hs-field"><small>Cards to win</small><div class="hs-seg">${v.targets.map((n) =>
          `<button class="${n === v.target ? 'on' : ''}" data-target="${n}">${n}</button>`).join('')}</div></div>
        <div class="hs-field"><small>The card shows</small><div class="hs-seg three">${Object.entries(CLUES).map(([k, c]) =>
          `<button class="${k === v.clue ? 'on' : ''}" data-clue="${k}">${c.name}</button>`).join('')}</div>
          <p class="muted small">${v.clue === 'both' ? 'Title and artist are shown; only the year is hidden.' : `Hard mode: the ${v.clue === 'artist' ? 'title' : 'artist'} stays hidden until the reveal too.`}</p></div>
        ${packToggles(v.packs, { unit: 'song', off: v.list.mode === 'mine', note: 'not used with “Mine only”' })}
        </div>
        ${listRow}
        <button class="btn primary big hs-go" data-a="start">Start the game</button>`;
    } else {
      body = `<div class="hs-pcard"><h2>Get ready</h2><p class="muted"><b>${W.name(v.host)}</b> is setting up: first to ${v.target} cards, ${CLUES[v.clue].name.toLowerCase()} on the card.</p>
        <p class="muted small">You get one starting card and ${v.start_tokens} tokens. Place songs in your timeline by year; challenge others with a token.</p>
        ${v.list.mode === 'mine' ? '' : packChips(v.packs)}</div>
        ${listRow}`;
    }
  } else if (v.phase === 'place' && v.can_place) {
    const sel = ph.sel;
    const gap = (i) => {
      const on = sel === i;
      return `<button class="hs-slot ${on ? 'on' : ''}" data-slot="${i}">${on ? '<span class="hs-ghostcard">?</span>' : ''}<span>${on ? 'It goes here' : `Place it ${gapText(myYears, i)}`}</span></button>`;
    };
    let guess = '';
    if (sel != null) {
      const [lo, hi] = range(myYears, sel);
      if (ph.guess == null || ph.guess < lo || ph.guess > hi) ph.guess = defaultGuess(myYears, sel);
      guess = `<div class="hs-guess ${ph.guessOn ? 'on' : ''}">
        <label><input type="checkbox" data-a="guess" ${ph.guessOn ? 'checked' : ''}><span><b>Name the exact year too</b><small>Spot on and right earns a token</small></span></label>
        ${ph.guessOn ? `<div class="hs-step">
          <button data-y="-10" ${ph.guess - 10 < lo ? 'disabled' : ''}>−10</button><button data-y="-1" ${ph.guess <= lo ? 'disabled' : ''}>−</button>
          <b>${ph.guess}</b>
          <button data-y="1" ${ph.guess >= hi ? 'disabled' : ''}>+</button><button data-y="10" ${ph.guess + 10 > hi ? 'disabled' : ''}>+10</button></div>` : ''}
      </div>`;
    }
    body = `<p class="hs-sub">Your turn · card ${v.turn}</p>${clue(v)}
      <h2 class="hs-h">Where does it go?</h2>
      ${vline(mine, gap)}
      ${guess}
      <button class="btn primary big hs-go" data-a="place" ${sel == null ? 'disabled' : ''}>${sel == null ? 'Tap a gap in your timeline' : `Place it ${gapText(myYears, sel)}`}</button>
      ${v.can_skip ? '<button class="btn hs-skip" data-a="skip">Skip this card <small>costs 1 token</small></button>' : ''}`;
  } else if (v.phase === 'challenge' && v.can_challenge) {
    const a = v.active;
    const ay = yearsOf(v, a);
    const taken = new Map(v.challenges.map((c) => [c.slot, c.pid]));
    const sel = ph.sel;
    const gap = (i) => {
      if (i === v.slot) return `<div class="hs-slot pick" style="--pc:${W.color(a)}"><span class="hs-ghostcard">?</span><span>${W.name(a)}'s pick</span></div>`;
      if (taken.has(i)) return `<div class="hs-slot taken">${av(players, taken.get(i), 'sm')}<span>${W.name(taken.get(i))} challenged here</span></div>`;
      const on = sel === i;
      return `<button class="hs-slot ${on ? 'on' : ''}" data-slot="${i}">${on ? '<span class="hs-ghostcard">!</span>' : ''}<span>${on ? 'My challenge' : `Challenge: ${gapText(ay, i)}`}</span></button>`;
    };
    body = `<p class="hs-sub">${W.name(a)}'s card</p>${clue(v)}
      <h2 class="hs-h">${W.name(a)} says ${gapText(ay, v.slot)}</h2>
      <p class="hs-flat muted small">Know better? Spend a token on the right gap. If ${W.name(a)} is wrong and you are right, the card goes into your timeline.</p>
      ${vline(v.lines[a], gap)}
      <button class="btn primary big hs-go" data-a="challenge" ${sel == null ? 'disabled' : ''}>${sel == null ? 'Tap a gap to challenge' : `Challenge ${gapText(ay, sel)} · 1 token`}</button>
      <button class="btn big hs-go" data-a="pass">Pass</button>
      ${v.can_reveal ? '<button class="btn hs-skip" data-a="reveal">Reveal now</button>' : ''}`;
  } else if (v.phase === 'place' || v.phase === 'challenge') {
    const a = v.active;
    let card;
    if (v.phase === 'place') {
      card = `<div class="hs-pcard"><h2>${W.name(a)} is placing</h2><p class="muted">Eyes on the main screen. When ${W.name(a)} has placed it, you can challenge with a token.</p></div>`;
    } else {
      const mineCh = v.challenges.find((c) => c.pid === me);
      const ay = yearsOf(v, a);
      const line = v.active === me
        ? `${v.waiting.length ? `${v.waiting.map(W.name).join(', ')} ${v.waiting.length === 1 ? 'is' : 'are'} deciding whether to challenge.` : ''}`
        : mineCh ? `You challenged: ${gapText(ay, mineCh.slot)}.` : v.passed.includes(me) ? 'You let it stand.' : 'No tokens left to challenge with.';
      card = `<div class="hs-pcard"><h2>${v.active === me ? `You said ${gapText(myYears, v.slot)}` : `${W.name(a)} says ${gapText(ay, v.slot)}`}</h2><p class="muted">${line}</p></div>
        ${v.can_reveal ? '<button class="btn primary big hs-go" data-a="reveal">Reveal now</button>' : ''}`;
    }
    body = `${clue(v)}${card}<h3 class="hs-mine-h">Your timeline</h3>${vline(mine, () => '<div class="hs-slot flat"></div>')}`;
  } else if (v.phase === 'reveal') {
    const r = v.reveal;
    const a = v.active;
    const challenged = v.challenges.some((c) => c.pid === me);
    let cls, big, sub = '';
    if (r.taker === me && a === me) { cls = 'good'; big = 'Right!'; sub = r.exact ? 'The exact year! +1 token' : 'It stays in your timeline'; }
    else if (r.taker === me) { cls = 'good'; big = 'Your challenge won!'; sub = 'The card is yours'; }
    else if (a === me) { cls = 'bad'; big = 'Not quite'; sub = r.taker ? `${W.name(r.taker)} takes it` : 'The card burns'; }
    else if (challenged) { cls = 'bad'; big = 'Challenge lost'; sub = r.right ? `${W.name(a)} was right` : 'Nobody gets it'; }
    else { cls = 'none'; big = r.right ? `${W.name(a)} got it` : r.taker ? `${W.name(r.taker)} took it` : 'It burned'; }
    const result = `<div class="hs-result ${cls} ${ph.shown === key ? 'seen' : ''}">
      <div class="hs-big">${big}</div>
      <div class="hs-ryear ${dec(r.card.year)}">${r.card.year}</div>
      <p><b>${esc(r.card.title)}</b> · ${esc(r.card.artist)}</p>
      ${sub ? `<p class="hs-rsub">${sub}</p>` : ''}</div>`;
    ph.shown = key;
    const last = v.winners.length > 0;
    body = `<p class="hs-sub">Card ${v.turn}</p>${result}
      ${v.can_next ? `<button class="btn primary big hs-go" data-a="next">${last ? 'Final results' : 'Next turn'}</button>` : `<p class="hs-wait">${W.name(a)} moves on</p>`}
      <h3 class="hs-mine-h">Your timeline</h3>${vline(mine, () => '<div class="hs-slot flat"></div>')}`;
  } else {
    const list = ranked(v);
    const place = list.indexOf(me) + 1;
    const won = v.winners.includes(me);
    body = `<div class="hs-result ${won ? 'good' : 'none'}"><div class="hs-big">${won ? (v.winners.length > 1 ? 'Shared win!' : 'You win! 🏆') : `${ord(place)} place`}</div>
      <p>${plural(mine.length, 'card')} in your timeline</p></div>
      <button class="btn primary big hs-go" data-a="rematch">Rematch</button>
      <h3 class="hs-mine-h">Your timeline</h3>${vline(mine, () => '<div class="hs-slot flat"></div>')}`;
  }

  const root = freshRoot(el);
  root.innerHTML = `<div class="hs-phone">${head}${body}</div>`;

  onTap(root, '[data-target]', (b) => send({ type: 'config', target: +b.dataset.target }));
  bindPackToggles(root, v.packs, send);
  onTap(root, '[data-clue]', (b) => send({ type: 'config', clue: b.dataset.clue }));
  onTap(root, '[data-slot]', (b) => {
    const i = +b.dataset.slot;
    ph.sel = ph.sel === i ? null : i;
    vibrate(15, { silent: true });
    sound('tick');
    rerender();
  });
  onTap(root, '[data-y]', (b) => {
    const [lo, hi] = range(myYears, ph.sel);
    ph.guess = Math.min(hi, Math.max(lo, ph.guess + +b.dataset.y));
    rerender();
  });
  root.querySelector('input[data-a="guess"]')?.addEventListener('change', (e) => { ph.guessOn = e.target.checked; rerender(); });
  onTap(root, 'button[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'start') send({ type: 'start' });
    if (a === 'list') { ph.listOpen = true; rerender(); }
    if (a === 'place' && ph.sel != null) {
      send({ type: 'place', slot: ph.sel, year: ph.guessOn ? ph.guess : null, turn: v.turn });
      sound('card');
    }
    if (a === 'skip') send({ type: 'skip', turn: v.turn });
    if (a === 'challenge' && ph.sel != null) send({ type: 'challenge', slot: ph.sel, turn: v.turn });
    if (a === 'pass') send({ type: 'pass', turn: v.turn });
    if (a === 'reveal') send({ type: 'reveal', turn: v.turn });
    if (a === 'next') send({ type: 'next', turn: v.turn });
    if (a === 'rematch') send({ type: 'rematch' });
  });
}

/** The "Your own songs" sheet: a textarea (remembered on this phone), a
 *  live count with the skipped lines, and which cards to deal. */
function ownSongs(root, v, ctx, W) {
  const { send } = ctx;
  const rerender = () => renderPhone(root.parentNode, v, ctx);
  if (ph.listText == null) { const saved = loadOwn(); ph.listText = saved.text || ''; ph.listMode = saved.mode || null; }
  const sel = ph.listSel;
  const { ok } = parseOwnCards(ph.listText);
  const allowed = (m) => m === 'builtin' || (m === 'mine' ? ok.length >= MIN_MINE : ok.length >= 1);
  let mode = ph.listMode || (v.list.mode !== 'builtin' ? v.list.mode : ok.length >= MIN_MINE ? 'mine' : 'mix');
  if (!allowed(mode)) mode = allowed('mix') ? 'mix' : 'builtin';
  const opt = (m, label, sub) => `<label class="hs-mode ${allowed(m) ? '' : 'off'}">
      <input type="radio" name="hs-mode" value="${m}" ${mode === m ? 'checked' : ''} ${allowed(m) ? '' : 'disabled'}>
      <span><b>${label}</b><small>${sub}</small></span></label>`;
  const count = () => {
    const { ok: o, bad: b } = parseOwnCards(ph.listText);
    const skipped = b.slice(0, 3).map((x) => `<li>Line ${x.line}: ${esc(x.why)}</li>`).join('');
    return `<b>${plural(o.length, 'card')}</b>${b.length ? ` · ${b.length} skipped<ul>${skipped}${b.length > 3 ? '<li>…</li>' : ''}</ul>` : ''}`;
  };
  root.innerHTML = `<div class="hs-phone">
    <h2 class="hs-h">Your own songs</h2>
    <p class="muted small hs-flat">Family favourites, party lists, local hits: the game deals them like its own. The main screen only shows whose list it is and how many cards it has.</p>
    <p class="hs-format">Format: one per line, <code>Title | Artist | Year</code>. <code>#</code> starts a comment.</p>
    <textarea class="hs-words" rows="7" maxlength="${MAX_TEXT}" spellcheck="false" placeholder="Our Wedding Song | The Band at the Barn | 1994&#10;Grandad's Favourite | The Village Choir | 1962" aria-label="Your own songs">${esc(ph.listText)}</textarea>
    <div class="hs-tally ${parseOwnCards(ph.listText).bad.length ? 'bad' : ''}">${count()}</div>
    <div class="hs-modes">
      ${opt('builtin', 'Built-in only', 'The game\'s own songs')}
      ${opt('mine', 'Mine only', ok.length >= MIN_MINE ? `Only these ${ok.length}` : `Needs ${MIN_MINE} cards (${ok.length} so far)`)}
      ${opt('mix', 'Mix', 'Every other card is one of these')}
    </div>
    <div class="hs-foot">
      <button class="btn" data-a="back">Back</button>
      <button class="btn primary" data-a="use">Use this</button>
    </div></div>`;
  const ta = root.querySelector('.hs-words');
  if (sel) { ta.focus(); ta.setSelectionRange(sel[0], sel[1]); ta.scrollTop = sel[2]; }
  let was = [ok.length >= MIN_MINE, ok.length >= 1];
  ta.addEventListener('input', () => {
    ph.listText = ta.value;
    saveOwn(ph.listText, ph.listMode);
    const { ok: o, bad: b } = parseOwnCards(ph.listText);
    const line = root.querySelector('.hs-tally');
    line.innerHTML = count();
    line.classList.toggle('bad', b.length > 0);
    // Crossing the minimum or the first card changes which modes are allowed.
    const now = [o.length >= MIN_MINE, o.length >= 1];
    if (now[0] !== was[0] || now[1] !== was[1]) rerender();
    was = now;
  });
  root.querySelectorAll('input[name="hs-mode"]').forEach((r) => r.addEventListener('change', () => {
    ph.listMode = r.value;
    saveOwn(ph.listText, ph.listMode);
    rerender();
  }));
  onTap(root, '[data-a]', (b) => {
    if (b.dataset.a === 'back') { ph.listOpen = false; rerender(); }
    if (b.dataset.a === 'use') {
      const m = root.querySelector('input[name="hs-mode"]:checked')?.value || 'builtin';
      ph.listMode = m;
      saveOwn(ph.listText, m);
      send({ type: 'custom', mode: m, text: m === 'builtin' ? '' : ph.listText });
      ph.listOpen = false;
      rerender();
    }
  });
}

export default {
  id: 'hitster',
  name: 'Hitster',
  blurb: 'Songs by their facts: slot each one into your timeline by year. First to 10 cards wins.',
  players: [2, 8],
  renderTV,
  renderPhone,
  // Bots think a moment before placing, challenge one by one, and let the
  // reveal play out before moving on.
  get botDelay() {
    if (tv.phase === 'place') return 2600;
    if (tv.phase === 'challenge') return 1500 + Math.random() * 1200;
    if (tv.phase === 'reveal') return 5200;
    return 1500;
  },
};
