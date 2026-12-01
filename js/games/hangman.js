// Hangman renderers. The rules live in rust/games/hangman (wasm).
// The main screen is the public table: the blanks and found letters, the letters
// tried, whose turn it is, and the drawing: a hot-air balloon that gets one
// more stroke for every wrong guess. At the seventh its tether comes loose
// and it floats away. The secret only ever reaches the setter's phone.
// Phones are an on-screen keyboard (used letters greyed) with a Solve mode
// that fills the blanks; the setter types a word or takes a random one.
// Before the first round any phone can bring the room's own words ("Your own
// words", remembered on that phone); random words then come from that list,
// or from both. The main screen only shows whose list it is and how long.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';
import { packToggles, bindPackToggles, packChips } from '../packs.js';

const ROWS = ['QWERTYUIOP', 'ASDFGHJKL', 'ZXCVBNM'];
const ALPHA = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';
const ord = (n) => `${n}${[, 'st', 'nd', 'rd'][n % 100 > 10 && n % 100 < 14 ? 0 : n % 10] || 'th'}`;
const plural = (n, one, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

function who(players) {
  return {
    name: (pid) => esc(players[pid]?.name || '?'),
    color: (pid) => colorById(players[pid]?.color).hex,
  };
}

function av(players, pid, cls = '') {
  const p = players[pid] || {};
  const initial = p.bot ? '🤖' : esc((String(p.name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="hm-av ${cls} ${p.bot ? 'bot' : ''}" style="--pc:${colorById(p.color).hex}" title="${esc(p.name || '')}">${initial}</span>`;
}

// -------------------------------------------------------------- own words

const MIN_MINE = 5;
const MAX_ENTRIES = 500;
const MAX_TEXT = 50000;
const STORE = 'couchlink.hangman.custom';

/** Mirrors parse_words in the Rust rules (which have the last word):
 *  { ok: [{ cat, text }], bad: [{ line, why }] }. One entry per line,
 *  `word or phrase` or `Category | word or phrase`; `#` starts a comment. */
export function parseOwnWords(text) {
  const t = [...String(text || '')].slice(0, MAX_TEXT).join('');
  const ok = [], bad = [], seen = new Set();
  const squeeze = (x) => x.trim().split(/\s+/).filter(Boolean).join(' ');
  t.split('\n').forEach((raw, i) => {
    const line = raw.trim();
    if (!line || line.startsWith('#')) return;
    const skip = (why) => bad.push({ line: i + 1, why });
    const f = line.split('|').map(squeeze);
    if (f.length > 2) return skip('Use: word, or Category | word');
    const cat = f.length === 2 && f[0] ? f[0] : null;
    if (cat && [...cat].length > 24) return skip('Category over 24 characters');
    const why = problemOf(f[f.length - 1]);
    if (why) return skip(why === 'Type a word' ? 'At least 3 letters' : why);
    const word = squeeze(f[f.length - 1]).toUpperCase();
    if (seen.has(word)) return skip('Already in the list');
    if (ok.length >= MAX_ENTRIES) return skip('Over 500 entries');
    seen.add(word);
    ok.push({ cat, text: word });
  });
  return { ok, bad };
}

const loadOwn = () => {
  try { return JSON.parse(localStorage.getItem(STORE) || 'null') || {}; } catch { return {}; }
};
const saveOwn = (text, mode) => {
  try { localStorage.setItem(STORE, JSON.stringify({ text, mode })); } catch { /* private mode */ }
};

/** "Built-in · 650 words", "Ann's words · 30" or "Mix · Ann's 30 + built-in". */
function listLine(list, W) {
  const whose = list.by ? `${W.name(list.by)}'s words` : 'Own words';
  if (list.mode === 'mine') return `<b>${whose}</b> · ${list.custom}`;
  if (list.mode === 'mix') return `<b>Mix</b> · ${whose.replace(' words', '')} ${plural(list.custom, 'word')} + built-in`;
  return `<b>Built-in</b> · ${plural(list.size, 'word')}`;
}

/** Players from first to last; ties keep seat order. */
const ranked = (v) => [...v.order].sort((a, b) => v.ranks[a] - v.ranks[b]);

/** Inline style that keeps an animation in step across re-renders. */
const since = (t0, extra = 0) => `animation-delay:${Math.round(extra - Math.max(0, performance.now() - t0))}ms`;

// ---------------------------------------------------------------- drawing

// The balloon scene, one stroke per wrong guess. Coordinates in a 300×340 box.
const STROKES = [
  // 1. The hill and the tether peg.
  { cls: 'hill', d: 'M8 322 Q150 286 292 322 M146 296 L154 296 L153 311 L147 311 Z' },
  // 2. The tether rope, peg to basket.
  { cls: 'rope tether', d: 'M150 238 C140 252 160 266 150 280 C142 288 152 292 150 296' },
  // 3. The basket.
  { cls: 'basket', d: 'M126 206 L174 206 L167 238 L133 238 Z M129 218 L171 218 M131 228 L169 228' },
  // 4. The envelope.
  { cls: 'env', d: 'M136 172 C88 140 76 112 80 90 A70 70 0 0 1 220 90 C224 112 212 140 164 172 Z' },
  // 5. The gores and the ropes down to the basket.
  { cls: 'rope', d: 'M150 21 C118 60 116 132 143 172 M150 21 C182 60 184 132 157 172 M137 174 L129 206 M163 174 L171 206' },
  // 6. The passenger.
  { cls: 'pilot', d: 'M150 186 m-8 0 a8 8 0 1 0 16 0 a8 8 0 1 0 -16 0 M150 194 L150 210' },
  // 7. Arms waving goodbye.
  { cls: 'pilot', d: 'M150 200 L137 186 M150 200 L163 186' },
];

/** The scene with `n` strokes; `fresh` (0-based) draws in now; `away` floats off. */
function scene(n, { fresh = -1, at = 0, away = false, big = false } = {}) {
  const part = (i) => {
    const s = STROKES[i];
    if (i >= n) return '';
    const anim = i === fresh ? ` fresh" style="${since(at)}` : '';
    return `<path class="hm-st ${s.cls}${anim}" d="${s.d}" pathLength="1"/>`;
  };
  const env = n >= 4 ? `<path class="hm-fill${fresh === 3 ? ' fresh' : ''}" style="${fresh === 3 ? since(at) : ''}" d="${STROKES[3].d}"/>
      <path class="hm-band" d="M80 92 C120 104 180 104 220 92 L218 110 C178 122 122 122 82 110 Z"/>` : '';
  const basketFill = n >= 3 ? `<path class="hm-bfill" d="M126 206 L174 206 L167 238 L133 238 Z"/>` : '';
  // Balloon parts move together when it floats away; the hill and peg stay.
  const ship = `<g class="hm-ship ${away ? 'away' : ''}" style="${away ? since(at) : ''}">
      ${env}${part(3)}${part(4)}${part(5)}${part(6)}${basketFill}${part(2)}
      ${!away ? part(1) : `<path class="hm-st rope tether" d="M150 238 C146 250 154 262 150 272" pathLength="1"/>`}
    </g>`;
  const slack = away ? `<path class="hm-st rope slack" d="M150 296 C162 300 176 304 196 300 C208 298 214 304 222 308" pathLength="1"/>` : '';
  return `<svg class="hm-scene ${big ? 'big' : ''}" viewBox="0 0 300 340" role="img" aria-label="The balloon: ${n} of 7 strokes">
    <g class="hm-sky"><circle class="hm-sun" cx="248" cy="52" r="20"/>
      <path class="hm-cloud" d="M28 90 a14 14 0 0 1 26 -6 a12 12 0 0 1 20 10 h-46 z"/>
      <path class="hm-cloud" d="M196 150 a12 12 0 0 1 22 -5 a10 10 0 0 1 18 9 h-40 z"/>
      <path class="hm-star" d="M40 40 l2 5 5 2 -5 2 -2 5 -2 -5 -5 -2 5 -2 z M262 120 l1.5 4 4 1.5 -4 1.5 -1.5 4 -1.5 -4 -4 -1.5 4 -1.5 z M90 30 l1 3 3 1 -3 1 -1 3 -1 -3 -3 -1 3 -1 z"/></g>
    ${part(0)}${slack}${ship}
  </svg>`;
}

function lifeDots(v) {
  return `<span class="hm-lives" aria-label="${v.wrong} of ${v.lives} wrong">${[...Array(v.lives).keys()]
    .map((i) => `<i class="${i < v.wrong ? 'gone' : ''}"></i>`).join('')}</span>`;
}

// ----------------------------------------------------------------- board

/** The puzzle as tiles, word by word. Letters found so far show plainly
 *  (`fresh` ones flip in); `word`, when given, also fills the rest with the
 *  `rest` class: still hidden on the setter's phone, never found or solved
 *  on the reveal. With `fill` (solve mode) the blanks show what was typed. */
function board(v, { word = v.word, fresh = null, at = 0, size = 'tv', fill = null, rest = '' } = {}) {
  const chars = word ? [...word] : v.slots.map((c) => c ?? '');
  const words = [];
  let cur = [];
  chars.forEach((c, i) => {
    if (c === ' ') { words.push(cur); cur = []; } else cur.push(i);
  });
  words.push(cur);
  const longest = Math.max(1, ...words.map((w) => w.length));
  let k = 0;
  const tile = (i) => {
    const c = chars[i];
    let cls = 'hm-tile', txt = '', style = '';
    if (c && v.guessed.includes(c)) {
      txt = c;
      if (fresh === c) { cls += ' fresh'; style = ` style="${since(at, k++ * 140)}"`; }
    } else if (c) {
      txt = c;
      cls += ` rest ${rest}`;
      style = ` style="${since(at, 250 + k++ * 60)}"`;
    } else if (fill) {
      const f = fill.get(i);
      if (f) { txt = f; cls += ' typed'; } else cls += ' blank';
      if (i === fill.next) cls += ' cursor';
    } else {
      cls += ' blank';
    }
    return `<span class="${cls}"${style}>${esc(txt)}</span>`;
  };
  return `<div class="hm-board ${size}" style="--long:${longest};--total:${chars.length}">${words
    .map((w) => `<span class="hm-word">${w.map(tile).join('')}</span>`).join('')}</div>`;
}

function alphabet(v) {
  return `<div class="hm-abc">${[...ALPHA].map((l) => {
    const cls = v.hits.includes(l) ? 'hit' : v.misses.includes(l) ? 'miss' : '';
    return `<span class="${cls}">${l}</span>`;
  }).join('')}</div>`;
}

// -------------------------------------------------------------------- TV

const tv = { seq: -1, at: 0, phase: null, key: null, revealAt: 0 };

function track(v) {
  const now = performance.now();
  if (v.last && v.last.seq !== tv.seq) {
    const first = tv.seq === -1;
    tv.seq = v.last.seq;
    tv.at = now;
    if (first) { /* a reload: no sound for an old guess */ } else if (v.last.kind === 'hit') sound(v.last.count > 1 ? 'win' : 'card');
    else if (v.last.kind === 'solve') sound('win');
    else sound('lose');
  }
  const key = `${v.game}:${v.round}:${v.phase}`;
  if (key !== tv.key) { tv.key = key; if (v.phase === 'reveal') tv.revealAt = now; }
  tv.phase = v.phase;
}

function banner(v, W) {
  const e = v.last;
  if (!e) return '';
  const pc = `style="--pc:${W.color(e.pid)};${since(tv.at)}"`;
  if (e.kind === 'hit') {
    const many = e.count > 1;
    return `<div class="hm-banner hit ${many ? 'many' : ''}" ${pc}><b>${W.name(e.pid)}</b> found ${many ? `${e.count} × ` : ''}<span class="hm-key">${e.letter}</span><em>+${e.points}</em></div>`;
  }
  if (e.kind === 'miss') return `<div class="hm-banner miss" ${pc}>No <span class="hm-key">${e.letter}</span> · ${W.name(e.pid)} adds a stroke</div>`;
  if (e.kind === 'wrong') return `<div class="hm-banner miss" ${pc}><b>${W.name(e.pid)}</b> tried <s>${esc(e.text)}</s> · not it</div>`;
  return '';
}

function sideBoard(v, players) {
  const W = who(players);
  const rows = ranked(v).map((p) => {
    const s = v.scores[p];
    const role = v.setter === p && v.phase !== 'over'
      ? '<span class="hm-role" title="Set this word">✎</span>'
      : v.turn === p ? '<span class="hm-role turn" title="Guessing">▶</span>' : '';
    const gain = s.gain && (v.phase === 'reveal' || v.phase === 'guess')
      ? `<span class="hm-gain" style="${since(tv.at)}">+${s.gain}</span>` : '';
    return `<li class="${v.turn === p ? 'on' : ''}" style="--pc:${W.color(p)}">
      <span class="hm-rk">${v.ranks[p]}</span>${av(players, p)}<b>${W.name(p)}</b>${role}${gain}<span class="hm-pts">${s.points}</span></li>`;
  }).join('');
  return `<aside class="hm-side"><h3>Scores</h3><ol class="hm-lb">${rows}</ol>
    <p class="hm-rules">Letter <b>+10</b> a place · Solve <b>+50</b> + 10 a hidden letter · Balloon away: setter <b>+100</b></p></aside>`;
}

function renderTV(el, v, ctx) {
  useGameCss('hangman');
  track(v);
  const { players } = ctx;
  const W = who(players);
  const solo = v.order.length === 1;
  let html;

  if (v.phase === 'setup') {
    html = `<div class="hm-tv wide"><div class="hm-title">
      <div class="hm-title-art">${scene(7)}</div>
      <div class="hm-title-text">
        <div class="hm-logo">Hangman<small>the balloon edition</small></div>
        <p class="hm-lead"><b>${W.name(v.host)}</b> sets up on their phone</p>
        <div class="hm-opts">
          <div class="hm-opt"><small>Rounds</small><b>${v.rounds}</b><em>${solo ? `${v.rounds} words picked by the main screen` : `everyone sets ${plural(v.laps, 'word')}`}</em></div>
          <div class="hm-opt"><small>Lives</small><b>${v.lives}</b><em>strokes until the balloon floats away</em></div>
        </div>
        <div class="hm-list">Random words: ${listLine(v.list, W)}${v.list.mode === 'mine' ? '' : ` ${packChips(v.packs)}`}</div>
        <ul class="hm-how">
          <li>${solo ? 'The main screen picks a word or phrase.' : 'Each round one player sets a secret word or phrase on their phone.'}</li>
          <li>Guess a letter on your turn, or solve the whole thing.</li>
          <li>Right letters score, a solve scores a bonus, wrong guesses add to the balloon.</li>
        </ul>
        <div class="hm-seats">${v.order.map((p) => `<span class="hm-seat" style="--pc:${W.color(p)}">${av(players, p)}<b>${W.name(p)}</b></span>`).join('')}</div>
      </div></div></div>`;
  } else if (v.phase === 'over') {
    const win = v.winners;
    const title = win.length > 1 ? `${win.map(W.name).join(' & ')} share the win!` : `${W.name(win[0])} wins!`;
    const rows = ranked(v).map((p) => `<li class="${win.includes(p) ? 'win' : ''}" style="--pc:${W.color(p)}">
        <span class="hm-rk">${v.ranks[p] === 1 ? '🏆' : v.ranks[p]}</span>${av(players, p, 'big')}<b>${W.name(p)}</b>
        <span class="hm-solved">${plural(v.scores[p].solved, 'word')} solved</span><span class="hm-pts">${v.scores[p].points}</span></li>`).join('');
    html = `<div class="hm-tv wide"><div class="hm-over">
      <div class="hm-over-art">${scene(7, { away: true, at: -1e9 })}</div>
      <div class="hm-over-text"><div class="hm-win">${title}</div>
        <p class="hm-lead">${plural(v.rounds, 'round')} played · Rematch on any phone</p>
        <ol class="hm-final">${rows}</ol></div></div></div>`;
  } else {
    const e = v.last;
    const fresh = e && e.seq === tv.seq ? e : null;
    const away = v.outcome?.type === 'away';
    const freshStroke = fresh && (fresh.kind === 'miss' || fresh.kind === 'wrong') ? v.wrong - 1 : -1;
    const art = scene(v.wrong, { fresh: freshStroke, at: tv.at, away, big: true });

    const top = `<div class="hm-top">
      <span class="hm-round">Round <b>${v.round}</b> of ${v.rounds}</span>
      ${v.hint ? `<span class="hm-hint">Category · <b>${esc(v.hint)}</b></span>`
    : v.own ? `<span class="hm-hint">From ${v.list.by ? `${W.name(v.list.by)}'s` : 'your own'} words</span>`
      : v.setter && v.phase !== 'set' ? `<span class="hm-hint">${W.name(v.setter)}'s word</span>` : ''}
      </div>`;

    let main;
    if (v.phase === 'set') {
      main = `<div class="hm-wait">${av(players, v.setter, 'big')}
        <div><b>${W.name(v.setter)}</b> is choosing a secret word…</div>
        <p>${players[v.setter]?.bot ? `Picking one from ${v.list.mode === 'builtin' ? 'the list' : v.list.by ? `${W.name(v.list.by)}'s words` : 'the room\'s words'}` : 'Typed on their phone, or a random one'}</p>
        <div class="hm-dots"><i></i><i></i><i></i></div></div>`;
    } else {
      let status;
      if (v.phase === 'guess') {
        status = `<div class="hm-turn" style="--pc:${W.color(v.turn)}">${av(players, v.turn, 'big')}<span class="hm-says"><span><b>${W.name(v.turn)}</b>'s turn</span><small>Guess a letter or solve it</small></span></div>`;
      } else if (v.outcome?.type === 'solved') {
        const p = v.outcome.pid;
        const how = e?.kind === 'solve' ? 'solved it' : 'found the last letter';
        status = `<div class="hm-result good" style="--pc:${W.color(p)};${since(tv.revealAt)}">${av(players, p, 'big')}<span class="hm-says"><span><b>${W.name(p)}</b> ${how}!</span><small>+${e?.points ?? 0} for that ${e?.kind === 'solve' ? 'solve' : 'letter'} · ${nextHint(v, players)}</small></span></div>`;
      } else {
        status = `<div class="hm-result away" style="${since(tv.revealAt)}"><span class="hm-up">🎈</span><span class="hm-says"><b>Up, up and away!</b><small>${v.setter ? `${W.name(v.setter)} scores ${100} · ` : ''}${nextHint(v, players)}</small></span></div>`;
      }
      const tries = v.attempts.length
        ? `<div class="hm-tries">${v.attempts.map((a) => `<span style="--pc:${W.color(a.pid)}">${av(players, a.pid)}<s>${esc(a.text)}</s></span>`).join('')}</div>` : '';
      main = `<div class="hm-puzzle">${board(v, { fresh: fresh?.kind === 'hit' ? fresh.letter : null, at: tv.at, rest: away ? 'missed' : 'solved' })}</div>
        ${v.phase === 'guess' ? banner(v, W) : ''}
        ${alphabet(v)}${tries}${status}`;
    }
    html = `<div class="hm-tv ${away ? 'is-away' : ''}">
      <div class="hm-art"><div class="hm-life">${lifeDots(v)}<span><b>${v.lives - v.wrong}</b> ${v.lives - v.wrong === 1 ? 'life' : 'lives'} left</span></div>${art}${away ? `<div class="hm-away-tag" style="${since(tv.at, 600)}">Floated away!</div>` : ''}</div>
      <div class="hm-main">${top}${main}</div>
      ${sideBoard(v, players)}</div>`;
  }
  el.innerHTML = html;
}

function nextHint(v, players) {
  const last = v.round >= v.rounds;
  if (players[v.host]?.bot && v.order.every((p) => players[p]?.bot)) return last ? 'Final scores next' : 'Next round coming up';
  return last ? 'Final scores on any phone' : 'Next round on any phone';
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ph = { seq: -1, turnKey: null, draft: '', setKey: null, solving: null, pending: null, ended: null, listOpen: false, listText: null, listMode: null, listSel: null };

function keyboard(v, { active, solving, pending }) {
  const keys = ROWS.map((row, r) => `<div class="hm-krow">${[...row].map((l) => {
    const used = v.guessed.includes(l) || pending === l;
    const cls = v.hits.includes(l) ? 'hit' : v.misses.includes(l) ? 'miss' : pending === l ? 'pend' : '';
    const off = !active || (!solving && used);
    return `<button class="hm-k ${cls}" data-k="${l}" ${off ? 'disabled' : ''}>${l}</button>`;
  }).join('')}${r === 2 && solving ? '<button class="hm-k wide" data-a="back" aria-label="Delete">⌫</button>' : ''}</div>`).join('');
  return `<div class="hm-kbd ${solving ? 'solving' : ''}">${keys}</div>`;
}

function renderPhone(el, v, ctx) {
  useGameCss('hangman');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = `<div class="hm-phone"><div class="hm-card"><h2>Watching</h2><p class="muted">This game is under way. You can join the next one from the lobby.</p></div></div>`;
    return;
  }
  const W = who(players);
  const rerender = () => renderPhone(el, v, ctx);
  const roundKey = `${v.game}:${v.round}`;

  // Buzz once per event: my letter found (more for several places), my
  // miss, a solve, the balloon floating away; and when my turn comes.
  const e = v.last;
  if (e && e.seq !== ph.seq) {
    const first = ph.seq === -1;
    ph.seq = e.seq;
    if (!first) {
      if (e.pid === v.me && e.kind === 'hit') vibrate(e.count > 1 ? [60, 40, 60, 40, 140] : [50, 40, 50]);
      else if (e.pid === v.me && e.kind === 'solve') vibrate([80, 50, 80, 50, 220]);
      else if (e.pid === v.me && !e.last) vibrate(260);
      if (e.last && v.outcome?.type === 'away') vibrate(v.is_setter ? [80, 60, 80, 60, 260] : 450);
      else if (e.last && e.pid !== v.me) vibrate([40, 60, 120], { silent: true });
    }
  }
  const turnKey = v.can_guess ? `${roundKey}:${v.seq}` : null;
  if (turnKey && !ph.turnKey) vibrate(50);
  ph.turnKey = turnKey;
  if (!v.can_guess) ph.solving = null;
  if (ph.solving && ph.solving.key !== roundKey) ph.solving = null;
  if (ph.pending && ph.pending.seq !== v.seq) ph.pending = null;
  if (v.can_set && ph.setKey !== roundKey) { ph.setKey = roundKey; ph.draft = ''; }

  const focused = document.activeElement?.classList?.contains('hm-input');
  const ae = document.activeElement;
  ph.listSel = ae?.classList?.contains('hm-words') ? [ae.selectionStart, ae.selectionEnd, ae.scrollTop] : null;
  if (!v.can_list) ph.listOpen = false;
  if (ph.listOpen) return ownWords(freshRoot(el), v, ctx, W, rerender);
  const listRow = v.can_list ? `<div class="hm-plist"><span>${listLine(v.list, W)}</span><button class="btn" data-a="list">Your own words</button></div>` : '';
  const status = v.phase === 'setup' ? '' : `<div class="hm-me"><span>${v.points} points</span><span>${v.order.length > 1 ? `${ord(v.rank)} place` : ''}</span></div>`;
  const sub = `<p class="hm-sub">Round ${v.round} of ${v.rounds}${v.hint ? ` · ${esc(v.hint)}` : ''}</p>`;
  let body = '';

  if (v.phase === 'setup') {
    if (v.can_config) {
      body = `<div class="hm-card"><h2>Set up Hangman</h2>
        <div class="hm-field"><small>${v.order.length > 1 ? 'Words each' : 'Laps of five words'}</small><div class="hm-seg">${v.lap_options.map((n) =>
          `<button class="${n === v.laps ? 'on' : ''}" data-laps="${n}">${v.order.length > 1 ? n : n * 5}</button>`).join('')}</div>
          <p class="muted hm-small">${plural(v.rounds, 'round')}${v.order.length > 1 ? ': everyone sets the word in turn' : ', words picked by the main screen'}.</p></div>
        ${packToggles(v.packs, { unit: 'word', off: v.list.mode === 'mine', note: 'not used with “Mine only”' })}</div>
        ${listRow}
        <button class="btn primary big hm-go" data-a="start">Start</button>`;
    } else {
      body = `<div class="hm-card"><h2>Get ready</h2><p class="muted"><b>${W.name(v.host)}</b> is setting up: ${plural(v.rounds, 'round')}.</p>
        <p class="muted hm-small">When it's your turn to set, type a secret word or take a random one. Otherwise guess letters on this phone.</p>
        ${v.list.mode === 'mine' ? '' : packChips(v.packs)}</div>
        ${listRow}`;
    }
  } else if (v.phase === 'set') {
    if (v.can_set) {
      const problem = problemOf(ph.draft);
      body = `${sub}<h2 class="hm-h">Your turn to set a word</h2>
        <div class="hm-card">
          <input class="hm-input" type="text" inputmode="text" autocomplete="off" autocapitalize="characters" spellcheck="false"
            maxlength="40" placeholder="A word or short phrase" value="${esc(ph.draft)}" aria-label="Secret word">
          <p class="hm-why ${problem && ph.draft ? 'bad' : ''}">${whyText(ph.draft)}</p>
          <button class="btn primary big" data-a="set" ${problem ? 'disabled' : ''}>Use this word</button>
        </div>
        <div class="hm-or"><span>or</span></div>
        <button class="btn big hm-random" data-a="random">🎲 Random word <small>${randomFrom(v, W)}</small></button>
        <p class="muted hm-small hm-note">Only your phone sees the word. You score 100 if the balloon floats away.</p>`;
    } else {
      body = `${sub}<div class="hm-card center">${av(players, v.setter, 'big')}<h2>${W.name(v.setter)} is choosing a word…</h2>
        <p class="muted">Get ready to guess. You'll take turns, one letter each.</p></div>`;
    }
  } else if (v.phase === 'guess' && v.is_setter) {
    body = `${sub}<h2 class="hm-h">Your word</h2>
      <div class="hm-secret">${board(v, { word: v.secret, size: 'ph', at: -1e9, rest: 'secret' })}</div>
      <div class="hm-card row"><span class="hm-mini">${scene(v.wrong)}</span>
        <p><b>${W.name(v.turn)}</b> is guessing.<br><span class="muted">${v.lives - v.wrong} of ${v.lives} lives left · faded letters are still hidden</span></p></div>
      ${keyboard(v, { active: false })}`;
  } else if (v.phase === 'guess') {
    const solving = ph.solving;
    let fill = null;
    if (solving) {
      fill = new Map(solving.letters);
      const hidden = v.slots.map((c, i) => (c ? null : i)).filter((i) => i != null);
      fill.next = hidden.find((i) => !fill.has(i));
      solving.hidden = hidden;
    }
    const pending = ph.pending?.letter;
    const head = v.can_guess
      ? (solving ? '<h2 class="hm-h">Solve it</h2>' : '<h2 class="hm-h turn">Your turn!</h2>')
      : `<h2 class="hm-h">${W.name(v.turn)} is guessing</h2>`;
    const life = `<div class="hm-plife">${lifeDots(v)}<span>${v.lives - v.wrong} ${v.lives - v.wrong === 1 ? 'life' : 'lives'} left</span></div>`;
    const done = solving && fill.next == null;
    const foot = !v.can_guess ? `<p class="hm-pwait">Wait for your turn · used letters are greyed</p>`
      : solving
        ? `<div class="hm-foot"><button class="btn" data-a="cancel">Cancel</button><button class="btn primary" data-a="solve" ${done ? '' : 'disabled'}>${done ? 'Solve!' : 'Fill every blank'}</button></div>
           <p class="muted hm-small hm-note">A wrong solve costs a life.</p>`
        : `<div class="hm-foot"><button class="btn primary big hm-solvebtn" data-a="solving">Solve the whole thing</button></div>`;
    body = `${sub}${head}${life}<div class="hm-pboard">${board(v, { size: 'ph', fill })}</div>
      ${v.attempts.length ? `<p class="hm-ptries">Tried: ${v.attempts.map((a) => `<s>${esc(a.text)}</s>`).join(' · ')}</p>` : ''}
      ${keyboard(v, { active: v.can_guess && !pending, solving: !!solving, pending })}${foot}`;
  } else if (v.phase === 'reveal') {
    const mine = v.scores[v.me]?.gain || 0;
    const o = v.outcome;
    let card;
    if (o?.type === 'solved' && o.pid === v.me) {
      card = `<div class="hm-result-ph good"><div class="hm-big">${e?.kind === 'solve' ? 'You solved it!' : 'Last letter!'}</div><div class="hm-plus">+${mine}</div><p>this round</p></div>`;
    } else if (o?.type === 'away' && v.is_setter) {
      card = `<div class="hm-result-ph good"><div class="hm-big">Floated away! 🎈</div><div class="hm-plus">+${mine}</div><p>Nobody got your word</p></div>`;
    } else if (o?.type === 'away') {
      card = `<div class="hm-result-ph bad"><div class="hm-big">Floated away</div><p>${mine ? `You scored +${mine} in letters` : 'No points this round'}</p></div>`;
    } else {
      card = `<div class="hm-result-ph ${mine ? 'good' : 'none'}"><div class="hm-big">${W.name(o.pid)} ${v.is_setter ? 'solved your word' : 'got it'}</div><p>${mine ? `You scored +${mine} this round` : 'No points this round'}</p></div>`;
    }
    const last = v.round >= v.rounds;
    body = `${sub}<div class="hm-pboard">${board(v, { size: 'ph', at: -1e9, rest: v.outcome?.type === 'away' ? 'missed' : 'solved' })}</div>${card}
      <button class="btn primary big hm-go" data-a="next">${last ? 'Final scores' : 'Next round'}</button>`;
  } else {
    const won = v.winners.includes(v.me);
    body = `<div class="hm-result-ph ${won ? 'good' : 'none'}"><div class="hm-big">${won ? (v.winners.length > 1 ? 'Shared win!' : 'You win! 🏆') : `${ord(v.rank)} place`}</div>
      <p>${v.points} points · ${plural(v.scores[v.me].solved, 'word')} solved</p></div>
      <button class="btn primary big hm-go" data-a="rematch">Rematch</button>`;
  }

  const root = freshRoot(el);
  root.innerHTML = `<div class="hm-phone">${status}${body}</div>`;

  const input = root.querySelector('.hm-input');
  if (input) {
    if (focused) { input.focus(); input.setSelectionRange(input.value.length, input.value.length); }
    input.addEventListener('input', () => {
      ph.draft = input.value;
      const problem = problemOf(ph.draft);
      const why = root.querySelector('.hm-why');
      why.textContent = whyText(ph.draft);
      why.classList.toggle('bad', !!(problem && ph.draft));
      root.querySelector('[data-a="set"]').disabled = !!problem;
    });
    input.addEventListener('keydown', (ev) => {
      if (ev.key === 'Enter' && !problemOf(ph.draft)) { send({ type: 'set', text: ph.draft }); input.blur(); }
    });
  }
  onTap(root, '[data-laps]', (b) => send({ type: 'config', laps: +b.dataset.laps }));
  bindPackToggles(root, v.packs, send);
  onTap(root, '[data-k]', (b) => {
    const l = b.dataset.k;
    if (!v.can_guess) return;
    if (ph.solving) {
      const next = ph.solving.hidden?.find((i) => !ph.solving.letters.some(([j]) => j === i));
      if (next == null) return;
      ph.solving.letters.push([next, l]);
      vibrate(10, { silent: true });
      rerender();
      return;
    }
    if (ph.pending || v.guessed.includes(l)) return;
    ph.pending = { seq: v.seq, letter: l };
    vibrate(20, { silent: true });
    send({ type: 'letter', letter: l });
    rerender();
    // If the main screen ignores it, free the keyboard again.
    setTimeout(() => { if (ph.pending?.letter === l && ph.pending.seq === v.seq) { ph.pending = null; rerender(); } }, 3000);
  });
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'start') send({ type: 'start' });
    if (a === 'list') { ph.listOpen = true; rerender(); }
    if (a === 'set' && !problemOf(ph.draft)) send({ type: 'set', text: ph.draft });
    if (a === 'random') send({ type: 'random' });
    if (a === 'solving') { ph.solving = { key: roundKey, letters: [] }; rerender(); }
    if (a === 'cancel') { ph.solving = null; rerender(); }
    if (a === 'back' && ph.solving) { ph.solving.letters.pop(); rerender(); }
    if (a === 'solve' && ph.solving) {
      const fill = new Map(ph.solving.letters);
      const text = v.slots.map((c, i) => c || fill.get(i) || '').join('');
      ph.solving = null;
      send({ type: 'solve', text });
    }
    if (a === 'next') send({ type: 'next', round: v.round - 1 });
    if (a === 'rematch') send({ type: 'rematch' });
  });
}

function randomFrom(v, W) {
  const by = v.list.by ? `${W.name(v.list.by)}'s words` : 'your own words';
  if (v.list.mode === 'mine') return `from ${by}`;
  if (v.list.mode === 'mix') return `from ${by} or the built-in list`;
  return 'with its category as a hint';
}

/** The "Your own words" sheet: a textarea (remembered on this phone), a live
 *  count with the skipped lines, and where random words come from. */
function ownWords(root, v, { send }, W, rerender) {
  if (ph.listText == null) { const saved = loadOwn(); ph.listText = saved.text || ''; ph.listMode = saved.mode || null; }
  const sel = ph.listSel;
  const { ok } = parseOwnWords(ph.listText);
  const allowed = (m) => m === 'builtin' || (m === 'mine' ? ok.length >= MIN_MINE : ok.length >= 1);
  let mode = ph.listMode || (v.list.mode !== 'builtin' ? v.list.mode : ok.length >= MIN_MINE ? 'mine' : 'mix');
  if (!allowed(mode)) mode = allowed('mix') ? 'mix' : 'builtin';
  const opt = (m, label, sub) => `<label class="hm-mode ${allowed(m) ? '' : 'off'}">
      <input type="radio" name="hm-mode" value="${m}" ${mode === m ? 'checked' : ''} ${allowed(m) ? '' : 'disabled'}>
      <span><b>${label}</b><small>${sub}</small></span></label>`;
  const count = () => {
    const { ok: o, bad: b } = parseOwnWords(ph.listText);
    const skipped = b.slice(0, 3).map((x) => `<li>Line ${x.line}: ${esc(x.why)}</li>`).join('');
    return `<b>${plural(o.length, 'word')}</b>${b.length ? ` · ${b.length} skipped<ul>${skipped}${b.length > 3 ? '<li>…</li>' : ''}</ul>` : ''}`;
  };
  root.innerHTML = `<div class="hm-phone">
    <h2 class="hm-h">Your own words</h2>
    <p class="muted hm-small hm-flat">Random words come from this list: when the main screen picks, or a setter taps Random word. The main screen only shows whose list it is and how many words it has.</p>
    <p class="hm-format">Format: one per line, <code>polar bear</code> or <code>Animals | polar bear</code> (the category is the hint). Letters and spaces, 3 to 30 characters. <code>#</code> starts a comment.</p>
    <textarea class="hm-words" rows="7" maxlength="${MAX_TEXT}" spellcheck="false" autocapitalize="none" placeholder="Pets | Biscuit the dog&#10;Places | the old pier&#10;pizza friday" aria-label="Your own words">${esc(ph.listText)}</textarea>
    <div class="hm-count ${parseOwnWords(ph.listText).bad.length ? 'bad' : ''}">${count()}</div>
    <div class="hm-modes">
      ${opt('builtin', 'Built-in only', 'The game\'s own words, with categories')}
      ${opt('mine', 'Mine only', ok.length >= MIN_MINE ? `Only these ${ok.length}` : `Needs ${MIN_MINE} words (${ok.length} so far)`)}
      ${opt('mix', 'Mix', 'These and the built-in words, about half each')}
    </div>
    <div class="hm-foot">
      <button class="btn" data-a="back">Back</button>
      <button class="btn primary" data-a="use">Use this</button>
    </div></div>`;
  const ta = root.querySelector('.hm-words');
  if (sel) { ta.focus(); ta.setSelectionRange(sel[0], sel[1]); ta.scrollTop = sel[2]; }
  let was = [ok.length >= MIN_MINE, ok.length >= 1];
  ta.addEventListener('input', () => {
    ph.listText = ta.value;
    saveOwn(ph.listText, ph.listMode);
    const { ok: o, bad: b } = parseOwnWords(ph.listText);
    const line = root.querySelector('.hm-count');
    line.innerHTML = count();
    line.classList.toggle('bad', b.length > 0);
    // Crossing the minimum or the first word changes which modes are allowed.
    const now = [o.length >= MIN_MINE, o.length >= 1];
    if (now[0] !== was[0] || now[1] !== was[1]) rerender();
    was = now;
  });
  root.querySelectorAll('input[name="hm-mode"]').forEach((r) => r.addEventListener('change', () => {
    ph.listMode = r.value;
    saveOwn(ph.listText, ph.listMode);
    rerender();
  }));
  onTap(root, '[data-a]', (b) => {
    if (b.dataset.a === 'back') { ph.listOpen = false; rerender(); }
    if (b.dataset.a === 'use') {
      const m = root.querySelector('input[name="hm-mode"]:checked')?.value || 'builtin';
      ph.listMode = m;
      saveOwn(ph.listText, m);
      send({ type: 'custom', mode: m, text: m === 'builtin' ? '' : ph.listText });
      ph.listOpen = false;
      rerender();
    }
  });
}

/** Mirrors the rules' check of a typed secret (rust normalize). */
function problemOf(text) {
  const s = String(text || '').trim().split(/\s+/).filter(Boolean).join(' ').toUpperCase();
  if (!s) return 'Type a word';
  if (!/^[A-Z ]+$/.test(s)) return 'Letters A to Z and spaces only';
  if (s.replace(/ /g, '').length < 3) return 'At least 3 letters';
  if (s.length > 30) return 'At most 30 characters';
  return null;
}

function whyText(draft) {
  if (!draft) return '3 to 30 characters, letters and spaces';
  return problemOf(draft) || 'Looks good. Only you can see it.';
}

export default {
  id: 'hangman',
  name: 'Hangman',
  blurb: 'Take turns setting a secret word and guessing letters before the balloon floats away.',
  players: [1, 8],
  renderTV,
  renderPhone,
  // Let letters flip in and the reveal sink in before bots move on.
  get botDelay() {
    if (tv.phase === 'guess') return 1500 + Math.random() * 900;
    if (tv.phase === 'reveal') return 5500;
    if (tv.phase === 'set') return 2200;
    return 1500;
  },
};
