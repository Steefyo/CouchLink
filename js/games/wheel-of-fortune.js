// Wheel of Fortune renderers. The rules live in rust/games/wheel-of-fortune (wasm).
// The main screen is the studio: the wheel on the left (it spins, ticking past
// its pegs, and lands under the pointer), the puzzle board with its category,
// the letters called, and every contestant's round money and bank. Called
// letters light up one tile at a time. The solution never reaches any screen
// before it is solved.
// Phones are the controls: flick (or tap) the wheel to spin, call a
// consonant on the keyboard, buy a vowel or fill the blanks to solve.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';
import { packToggles, bindPackToggles, packChips } from '../packs.js';

const ROWS = ['QWERTYUIOP', 'ASDFGHJKL', 'ZXCVBNM'];
const ALPHA = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';
const VOWELS = 'AEIOU';
const COLS = 14, LINES = 4;
const fmt = (n) => Number(n || 0).toLocaleString('en-US');
const ord = (n) => `${n}${[, 'st', 'nd', 'rd'][n % 100 > 10 && n % 100 < 14 ? 0 : n % 10] || 'th'}`;
const plural = (n, one, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
const isVowel = (l) => VOWELS.includes(l);
const isLetter = (c) => /^[A-Z]$/.test(c || '');

function who(players) {
  return {
    name: (pid) => esc(players[pid]?.name || '?'),
    color: (pid) => colorById(players[pid]?.color).hex,
  };
}

function av(players, pid, cls = '') {
  const p = players[pid] || {};
  const initial = p.bot ? '🤖' : esc((String(p.name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="wf-av ${cls} ${p.bot ? 'bot' : ''}" style="--pc:${colorById(p.color).hex}" title="${esc(p.name || '')}">${initial}</span>`;
}

/** Inline style that keeps an animation in step across re-renders. */
const since = (t0, extra = 0) => `animation-delay:${Math.round(extra - Math.max(0, performance.now() - t0))}ms`;

/** Redraws once at `ms` from now, if still on screen. */
function later(store, ms, fn) {
  clearTimeout(store.timer);
  if (ms > 0 && ms < 60000) store.timer = setTimeout(fn, ms + 40);
}

// Sounds play once per event key, however often the screen redraws.
const cued = new Set();
function cue(key, name, delay = 0) {
  if (cued.has(key)) return;
  if (cued.size > 500) cued.clear();
  cued.add(key);
  if (delay <= 20) sound(name);
  else setTimeout(() => sound(name), delay);
}

// ----------------------------------------------------------- own puzzles
//
// Any seated phone can send the room's own puzzles before the game. The
// rules (parse_puzzles in Rust) have the final say; this mirror only drives
// the live count and the list of skipped lines.

export const MIN_MINE = 6;
const MAX_CUSTOM = 500;
const MAX_TEXT = 50000;
const MAX_CATEGORY = 24;
const DEFAULT_CATEGORY = 'Puzzle';
const STORE = 'couchlink.wheel-of-fortune.custom';

/** Whether a phrase fits the board: lines of at most 14, at most 4 lines. */
function fitsBoard(phrase) {
  const words = phrase.split(' ');
  if (words.some((w) => !w || w.length > COLS)) return false;
  let lines = 1, len = 0;
  for (const w of words) {
    if (!len) len = w.length;
    else if (len + 1 + w.length <= COLS) len += 1 + w.length;
    else { lines++; len = w.length; }
  }
  return lines <= LINES;
}

/** Mirrors parse_puzzles: { ok: [{ category, text }], bad: [{ line, why }] }. */
export function parsePuzzles(text) {
  const t = [...String(text || '')].slice(0, MAX_TEXT).join('');
  const ok = [], bad = [], seen = new Set();
  for (const raw of t.split(/\r?\n|\r/)) {
    const line = raw.trim();
    if (!line || line.startsWith('#')) continue;
    const skip = (why) => bad.push({ line: [...line].slice(0, 60).join(''), why });
    const fields = line.split('|');
    if (fields.length > 2) { skip('more than one |'); continue; }
    let cat = DEFAULT_CATEGORY, phrase = fields[0];
    if (fields.length === 2) {
      const c = fields[0].trim().split(/\s+/).filter(Boolean).join(' ');
      cat = c ? [...c].slice(0, MAX_CATEGORY).join('') : DEFAULT_CATEGORY;
      phrase = fields[1];
    }
    phrase = phrase.replace(/[\u2018\u2019]/g, "'").replace(/[\u2013\u2014]/g, '-')
      .trim().split(/\s+/).filter(Boolean).join(' ').toUpperCase();
    const key = phrase.replace(/[^A-Z]/g, '');
    if (!phrase) skip('no phrase');
    else if (!/^[A-Z '&-]+$/.test(phrase)) skip('letters A to Z only');
    else if (key.length < 3) skip('at least 3 letters');
    else if (!fitsBoard(phrase)) skip('too long for the board');
    else if (seen.has(key)) skip('already in the list');
    else if (ok.length < MAX_CUSTOM) { seen.add(key); ok.push({ category: cat, text: phrase }); }
  }
  return { ok, bad };
}

const loadList = () => {
  try { return JSON.parse(localStorage.getItem(STORE) || 'null') || {}; } catch { return {}; }
};
const saveList = (text, mode) => {
  try { localStorage.setItem(STORE, JSON.stringify({ text, mode })); } catch { /* private mode */ }
};

/** "Built-in · 363 puzzles", "Ann's puzzles · 12" or "Mix · 12 of Ann's + built-in". */
function listLine(list, players) {
  const who = list.by ? `${esc(players[list.by]?.name || '?')}'s` : 'Own';
  if (list.mode === 'mine') return `<b>${who} puzzles</b> · ${list.custom}`;
  if (list.mode === 'mix') return `<b>Mix</b> · ${list.custom} of ${list.by ? who : 'your own'} + built-in`;
  return `<b>Built-in</b> · ${plural(list.size, 'puzzle')}`;
}

// ----------------------------------------------------------------- wheel

const N = 24, SEG = 360 / N;
const PALETTE = [
  ['#E8553D', '#fff'], ['#F29A2E', '#2A1A05'], ['#F5CF3A', '#2A1A05'], ['#45AE68', '#fff'],
  ['#1E9EA6', '#fff'], ['#3B74D6', '#fff'], ['#8B5AD5', '#fff'], ['#DE5298', '#fff'],
];
const P = (r, a) => {
  const t = (a * Math.PI) / 180;
  return [(200 + r * Math.sin(t)).toFixed(2), (200 - r * Math.cos(t)).toFixed(2)];
};

const wheelCache = new Map();
/** The wheel face for this round's wedges; wedge i is centred at i × 15°. */
function wheelSvg(wheel) {
  const key = wheel.map((w) => `${w.kind}${w.value ?? ''}`).join();
  if (wheelCache.has(key)) return wheelCache.get(key);
  let wedges = '', labels = '', pegs = '';
  wheel.forEach((w, i) => {
    const a0 = i * SEG - SEG / 2, a1 = a0 + SEG;
    let [fill, ink] = PALETTE[i % PALETTE.length];
    if (w.kind === 'bankrupt') [fill, ink] = ['#141418', '#fff'];
    if (w.kind === 'lose') [fill, ink] = ['#F7F4EC', '#1B1B1F'];
    if (w.kind === 'free') [fill, ink] = ['#16A57A', '#fff'];
    if (w.kind === 'top') [fill, ink] = ['url(#wf-gold)', '#3A2600'];
    const [x0, y0] = P(186, a0), [x1, y1] = P(186, a1);
    wedges += `<path class="wf-wedge ${w.kind}" d="M200 200 L${x0} ${y0} A186 186 0 0 1 ${x1} ${y1} Z" fill="${fill}"/>`;
    let label;
    if (w.value != null) {
      const digits = String(w.value).split('');
      const step = digits.length > 3 ? 20 : 23;
      label = digits.map((d, k) => `<text x="200" y="${36 + k * step}" class="wf-digit" fill="${ink}">${d}</text>`).join('');
    } else {
      const word = { bankrupt: 'BANKRUPT', lose: 'LOSE A TURN', free: 'FREE SPIN' }[w.kind];
      const mid = w.kind === 'bankrupt' ? 100 : 98;
      label = `<text x="200" y="${mid}" transform="rotate(90 200 ${mid})" class="wf-word ${w.kind}" fill="${ink}">${word}</text>`;
    }
    labels += `<g transform="rotate(${(i * SEG).toFixed(1)} 200 200)">${label}</g>`;
    const [px, py] = P(181, a0);
    pegs += `<circle cx="${px}" cy="${py}" r="3.6"/>`;
  });
  const svg = `<svg viewBox="0 0 400 400" class="wf-wheel-svg" aria-hidden="true">
    <defs><linearGradient id="wf-gold" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#FFE9A3"/><stop offset=".5" stop-color="#F2C14E"/><stop offset="1" stop-color="#D99A1E"/></linearGradient>
      <radialGradient id="wf-hubg" cx=".4" cy=".35" r=".8"><stop offset="0" stop-color="#FFF6D8"/><stop offset=".6" stop-color="#E9B949"/><stop offset="1" stop-color="#B07A1C"/></radialGradient></defs>
    <circle cx="200" cy="200" r="199" class="wf-rim"/>
    ${wedges}
    <g class="wf-seams">${wheel.map((_, i) => { const [x, y] = P(186, i * SEG - SEG / 2); return `<path d="M200 200 L${x} ${y}"/>`; }).join('')}</g>
    <g class="wf-labels">${labels}</g>
    <circle cx="200" cy="200" r="186" class="wf-edge"/>
    <g class="wf-pegs">${pegs}</g>
    <circle cx="200" cy="200" r="46" fill="url(#wf-hubg)" class="wf-hub"/>
    <path class="wf-star" d="${star(200, 200, 26, 11)}"/>
  </svg>`;
  wheelCache.set(key, svg);
  return svg;
}

function star(cx, cy, R, r) {
  let d = '';
  for (let k = 0; k < 16; k++) {
    const [x, y] = P(k % 2 ? r : R, k * 22.5).map(Number);
    d += `${k ? 'L' : 'M'}${(x - 200 + cx).toFixed(1)} ${(y - 200 + cy).toFixed(1)}`;
  }
  return `${d}Z`;
}

// The spin: from where the wheel last stopped to the new wedge under the
// pointer, plus whole turns, easing out. Keyed to when this page first saw
// the spin, so redraws pick up where it was. A loop turns every wheel on
// the page and ticks as pegs pass the pointer.
const restAngle = (wedge, off) => (((-(wedge + off) * SEG) % 360) + 360) % 360;
const spinMs = (sp) => 3600 + 420 * sp.turns;
const ease = (t) => 1 - Math.pow(1 - t, 4);
const wheelClock = { seq: undefined, at: -1e9 };

function spinOf(v) {
  const sp = v.spin;
  if (!sp) {
    if (wheelClock.seq === undefined) wheelClock.seq = 0; // the first spin of the game will animate
    return { angle: 0, spinning: false, left: 0 };
  }
  if (wheelClock.seq === undefined) { wheelClock.seq = sp.seq; wheelClock.at = -1e9; } // first look: no replay
  else if (wheelClock.seq !== sp.seq) { wheelClock.seq = sp.seq; wheelClock.at = performance.now(); }
  const from = restAngle(sp.from, sp.from_off);
  const target = restAngle(sp.wedge, sp.off);
  const to = from + 360 * sp.turns + ((target - from + 360) % 360);
  const dur = spinMs(sp);
  const t = Math.min(1, (performance.now() - wheelClock.at) / dur);
  const spinning = t < 1;
  anim.from = from; anim.to = to; anim.dur = dur; anim.at = wheelClock.at; anim.seq = sp.seq;
  if (spinning) startLoop();
  return { angle: from + (to - from) * ease(t), spinning, left: spinning ? dur * (1 - t) : 0, sp };
}

const anim = { from: 0, to: 0, dur: 1, at: -1e9, seq: -1, running: false, peg: null, lastTick: 0, ticks: false };
function startLoop() {
  if (anim.running) return;
  anim.running = true;
  const step = () => {
    const t = Math.min(1, (performance.now() - anim.at) / anim.dur);
    const angle = anim.from + (anim.to - anim.from) * ease(t);
    for (const el of document.querySelectorAll('.wf-rot')) el.style.transform = `rotate(${angle.toFixed(2)}deg)`;
    // Pegs sit between wedges: one passes the pointer every 15°.
    const peg = Math.floor((angle + SEG / 2) / SEG);
    if (anim.peg !== null && peg !== anim.peg) {
      for (const f of document.querySelectorAll('.wf-flap')) { f.classList.remove('kick'); void f.offsetWidth; f.classList.add('kick'); }
      const now = performance.now();
      if (anim.ticks && now - anim.lastTick > 55) { anim.lastTick = now; sound('tick'); }
    }
    anim.peg = peg;
    if (t < 1) requestAnimationFrame(step);
    else { anim.running = false; anim.peg = null; }
  };
  requestAnimationFrame(step);
}

function wheelHtml(v, s, cls = '') {
  return `<div class="wf-wheel ${cls} ${s.spinning ? 'spinning' : ''}">
    <div class="wf-rot" style="transform:rotate(${s.angle.toFixed(2)}deg)">${wheelSvg(v.wheel)}</div>
    <div class="wf-flap"><svg viewBox="0 0 40 52"><path d="M4 4 Q20 -2 36 4 L22 48 Q20 52 18 48 Z"/></svg></div>
  </div>`;
}

const wedgeName = (w) => (w.value != null ? fmt(w.value) : { bankrupt: 'Bankrupt', lose: 'Lose a Turn', free: 'Free Spin' }[w.kind]);

// ----------------------------------------------------------------- board

/** Board cells: 4 × 14, each line centred. `fill` (solve mode) shows typed letters. */
function boardCells(v) {
  const lines = v.board;
  const top = Math.floor((LINES - lines.length) / 2);
  const rows = [];
  for (let r = 0; r < LINES; r++) {
    const li = r - top;
    const line = lines[li];
    const start = line ? Math.floor((COLS - line.length) / 2) : COLS;
    const row = [];
    for (let c = 0; c < COLS; c++) {
      const ci = c - start;
      if (!line || ci < 0 || ci >= line.length) { row.push({ off: true }); continue; }
      const ch = line[ci];
      row.push({ li, ci, ch, space: ch === ' ' });
    }
    rows.push(row);
  }
  return rows;
}

/** The board. opts: fresh (Set of letters lighting up now, at `at`), solve
 *  (animate every newly shown letter), fill (Map 'li:ci' → typed letter,
 *  with `next` the cursor), size 'tv' | 'ph'. */
function board(v, { fresh = null, at = 0, solve = false, fill = null, size = 'tv', hiddenBefore = null } = {}) {
  const rows = boardCells(v);
  let lit = 0, flip = 0;
  const html = rows.map((row) => `<div class="wf-row">${row.map((c) => {
    if (c.off) return '<span class="wf-cell off"></span>';
    if (c.space) return '<span class="wf-cell gap"></span>';
    const ch = c.ch;
    if (ch && !isLetter(ch)) return `<span class="wf-cell tile punct">${esc(ch)}</span>`;
    if (ch) {
      let cls = 'wf-cell tile shown', style = '';
      if (fresh && fresh.has(ch) && (!hiddenBefore || hiddenBefore.has(ch))) { cls += ' fresh'; style = ` style="${since(at, lit++ * 700)}"`; }
      else if (solve && hiddenBefore && hiddenBefore.has(ch)) { cls += ' flip'; style = ` style="${since(at, 300 + flip++ * 70)}"`; }
      return `<span class="${cls}"${style}>${ch}</span>`;
    }
    const key = `${c.li}:${c.ci}`;
    if (fill) {
      const f = fill.get(key);
      return `<span class="wf-cell tile ${f ? 'typed' : 'blank'} ${fill.next === key ? 'cursor' : ''}">${f || ''}</span>`;
    }
    return '<span class="wf-cell tile blank"></span>';
  }).join('')}</div>`).join('');
  return `<div class="wf-board ${size}"><div class="wf-grid">${html}</div></div>`;
}

const hiddenKeys = (v) => boardCells(v).flat().filter((c) => !c.off && !c.space && c.ch == null).map((c) => `${c.li}:${c.ci}`);

function solveText(v, fill) {
  return v.board.map((line, li) => line.map((c, ci) => c ?? fill.get(`${li}:${ci}`) ?? '').join('')).join(' ');
}

function letterStrip(v) {
  return `<div class="wf-abc">${[...ALPHA].map((l) => {
    const cls = v.hits.includes(l) ? 'hit' : v.misses.includes(l) ? 'miss' : '';
    return `<span class="${cls} ${isVowel(l) ? 'vowel' : ''}">${l}</span>`;
  }).join('')}</div>`;
}

// -------------------------------------------------------------------- TV

const tv = { seq: -1, at: 0, key: null, phaseAt: 0, phase: null, kind: null, count: 0, spinLeft: 0, prevCalled: [] , timer: null };

function track(v) {
  const now = performance.now();
  const key = `${v.game}:${v.round}:${v.phase}`;
  if (key !== tv.key) { tv.key = key; tv.phaseAt = tv.seq === -1 ? -1e9 : now; }
  const e = v.last;
  if (e && e.seq !== tv.seq) {
    const first = tv.seq === -1;
    tv.seq = e.seq;
    tv.at = first ? -1e9 : now;
  } else if (!e && tv.seq === -1) tv.seq = 0;
  tv.phase = v.phase;
  tv.kind = e?.kind ?? null;
  tv.count = e?.count ?? 0;
}

/** Event sounds, delayed until the wheel stops. */
function tvSounds(v, s) {
  const e = v.last;
  if (!e || tv.at < 0) return;
  const k = `tv:${v.game}:${e.seq}`;
  const wait = s.spinning ? s.left : 0;
  if (e.kind === 'bankrupt' || e.kind === 'lose') cue(`${k}:land`, 'lose', wait);
  else if (e.kind === 'free') cue(`${k}:land`, 'win', wait);
  else if (e.kind === 'cash') cue(`${k}:land`, 'turn', wait);
  else if (e.kind === 'hit' || e.kind === 'vowel' || e.kind === 'picks') {
    for (let i = 0; i < Math.min(e.count, 12); i++) cue(`${k}:t${i}`, 'card', 250 + i * 700);
    if (e.done) cue(`${k}:done`, 'win', 400 + e.count * 700);
  } else if (e.kind === 'miss' || e.kind === 'no_vowel' || e.kind === 'wrong' || e.kind === 'bonus_miss') cue(k, 'lose');
  else if (e.kind === 'solve' || e.kind === 'bonus_win') cue(k, 'win');
}

function eventLine(v, W, s) {
  const e = v.last;
  if (!e) return '';
  const n = W.name(e.pid);
  const keep = e.token ? ' · a Free Spin token keeps the turn' : '';
  const L = e.letter ? `<span class="wf-key">${e.letter}</span>` : '';
  const times = (c) => (c === 1 ? 'one' : c);
  switch (e.kind) {
    case 'cash': return `<b>${n}</b> landed on <em>${fmt(e.amount)}</em> · calling a consonant`;
    case 'bankrupt': return `<b class="wf-bk">Bankrupt!</b> ${n} ${e.amount ? `loses ${fmt(e.amount)}` : 'had nothing to lose'}`;
    case 'lose': return `<b>${n}</b> lands on <b>Lose a Turn</b>${keep}`;
    case 'free': return `<b>${n}</b> wins a <b>Free Spin</b> token and spins again`;
    case 'hit': return `${e.count > 1 ? `There are <em>${e.count}</em>` : 'There is <em>one</em>'} ${L} · <b>${n}</b> +${fmt(e.amount)}`;
    case 'miss': return `No ${L} in the puzzle · ${n}'s turn ends${keep}`;
    case 'vowel': return `<b>${n}</b> buys ${L} · ${times(e.count)} in the puzzle${e.amount ? ` · −${e.amount}` : ' · free'}`;
    case 'no_vowel': return `No ${L} in the puzzle · ${n}'s turn ends${keep}`;
    case 'wrong': return `<b>${n}</b> tried <s>${esc(e.text)}</s> · not it${keep}`;
    case 'solve': return `<b>${n}</b> solved it!`;
    case 'picks': return `<b>${n}</b> picks ${e.letters.map((l) => `<span class="wf-key">${l}</span>`).join('')}`;
    default: return '';
  }
}

function seatCards(v, players, s) {
  const W = who(players);
  const e = v.last;
  const turn = s.spinning ? s.sp.pid : v.turn;
  return `<div class="wf-seats n${v.order.length}">${v.order.map((p) => {
    const sc = v.scores[p];
    let cash = sc.cash, tokens = sc.tokens, cls = '';
    if (e && e.pid === p && s.spinning && e.kind === 'bankrupt') cash = e.amount;
    if (e && e.pid === p && s.spinning && e.kind === 'free') tokens -= 1;
    if (e && e.pid === p && !s.spinning && e.kind === 'bankrupt' && tv.at > 0) cls = 'bankrupt';
    const solved = v.phase === 'solved' && v.solver === p;
    const lost = v.phase === 'solved' && v.solver !== p && cash > 0;
    const gain = e && e.pid === p && !s.spinning && e.kind === 'hit' ? `<span class="wf-gain" style="${since(tv.at, 300)}">+${fmt(e.amount)}</span>` : '';
    return `<div class="wf-seat ${turn === p && !['solved', 'over'].includes(v.phase) ? 'on' : ''} ${solved ? 'solver' : ''} ${cls}" style="--pc:${W.color(p)}${cls ? `;${since(tv.at)}` : ''}">
      ${av(players, p)}
      <div class="wf-seat-t"><b>${W.name(p)}</b><span>Bank ${fmt(sc.bank)}${tokens > 0 ? ` · <i class="wf-tok" title="Free Spin tokens">★${tokens > 1 ? tokens : ''}</i>` : ''}</span></div>
      <div class="wf-cash ${lost ? 'lost' : ''}">${solved ? `<small>banked</small>${fmt(v.results[v.results.length - 1]?.banked)}` : fmt(cash)}</div>${gain}
    </div>`;
  }).join('')}</div>`;
}

function renderTV(el, v, ctx) {
  useGameCss('wheel-of-fortune');
  track(v);
  anim.ticks = true;
  const { players } = ctx;
  const W = who(players);
  const s = spinOf(v);
  tvSounds(v, s);
  tv.spinLeft = s.left;
  later(tv, s.spinning ? s.left : 0, () => { if (el.isConnected) renderTV(el, v, ctx); });
  let html;

  if (v.phase === 'setup') {
    const idle = { ...v, spin: null };
    html = `<div class="wf-tv title">
      <div class="wf-title-wheel">${wheelHtml(idle, { angle: 0 }, 'idle')}</div>
      <div class="wf-title-text">
        <div class="wf-logo"><span>Wheel</span><small>of</small><span>Fortune</span></div>
        <p class="wf-lead"><b>${W.name(v.host)}</b> sets up on their phone</p>
        <div class="wf-opts">
          <div class="wf-opt"><small>Puzzles</small><b>${v.rounds}</b><em>highest bank wins</em></div>
          <div class="wf-opt"><small>Bonus round</small><b>${v.bonus_on ? 'On' : 'Off'}</b><em>${v.bonus_on ? 'for the winner' : 'straight to the scores'}</em></div>
        </div>
        <p class="wf-listline">Puzzles: ${listLine(v.list, players)}${v.list.mode === 'mine' ? '' : ` ${packChips(v.packs)}`}${v.list.mode === 'builtin' ? ' · <span>bring your own from any phone</span>' : ''}</p>
        <ul class="wf-how">
          <li>Flick the wheel on your phone, then call a consonant: each one pays the wedge.</li>
          <li>Buy a vowel for ${v.vowel_cost}, or solve the puzzle to bank your round money.</li>
          <li>Watch out for Bankrupt and Lose a Turn.</li>
        </ul>
        <div class="wf-seatline">${v.order.map((p) => `<span class="wf-chip" style="--pc:${W.color(p)}">${av(players, p)}<b>${W.name(p)}</b></span>`).join('')}</div>
      </div></div>`;
  } else if (v.phase === 'over') {
    const win = v.winners;
    const title = win.length > 1 ? `${win.map(W.name).join(' & ')} share the win!` : `${W.name(win[0])} wins!`;
    const ranked = [...v.order].sort((a, b) => v.ranks[a] - v.ranks[b]);
    const rows = ranked.map((p) => `<li class="${win.includes(p) ? 'win' : ''}" style="--pc:${W.color(p)}">
        <span class="wf-rk">${v.ranks[p] === 1 ? '🏆' : v.ranks[p]}</span>${av(players, p, 'big')}<b>${W.name(p)}</b>
        <span class="wf-solved">${plural(v.scores[p].solved, 'puzzle')}</span><span class="wf-pts">${fmt(v.scores[p].bank)}</span></li>`).join('');
    let bonus = '';
    if (v.bonus) {
      const b = v.bonus;
      bonus = `<div class="wf-bonus-end ${b.won ? 'won' : 'missed'}">
        <div class="wf-env open" style="${since(tv.phaseAt)}"><span>Envelope</span><b>${fmt(b.prize)}</b></div>
        <div><p class="wf-cat">Bonus round · ${esc(v.category || '')}</p>
          <div class="wf-bonus-sol">${esc(v.solution || '')}</div>
          <p class="wf-lead">${b.won ? `<b>${W.name(b.pid)}</b> solved it and adds ${fmt(b.prize)}!` : `${W.name(b.pid)} ${v.last?.text ? 'didn\'t get it' : 'passed'} · the envelope held ${fmt(b.prize)}`}</p></div>
      </div>`;
    }
    html = `<div class="wf-tv over">
      <div class="wf-win">${title}</div>
      ${bonus}
      <ol class="wf-final">${rows}</ol>
      <p class="wf-lead">${plural(v.results.length, 'puzzle')} played · Rematch on any phone</p></div>`;
  } else {
    const e = v.last;
    const freshEv = e && e.seq === tv.seq && tv.at > 0 ? e : null;
    let fresh = null, solveAnim = false, hiddenBefore = null, at = tv.at;
    if (freshEv && ['hit', 'vowel', 'picks'].includes(freshEv.kind)) fresh = new Set(freshEv.letters.length ? freshEv.letters : [freshEv.letter]);
    if (v.phase === 'bonus_pick' && !e) { fresh = new Set(v.given); at = tv.phaseAt; }
    if (v.phase === 'solved') {
      solveAnim = true;
      hiddenBefore = new Set([...ALPHA].filter((l) => !v.called.includes(l)));
      at = tv.phaseAt;
      // The last letter found: it lights up first, then the rest flips.
      if (freshEv && fresh) { hiddenBefore = new Set([...hiddenBefore, ...fresh]); }
    }
    const turn = s.spinning ? s.sp.pid : v.turn;
    const bonusRound = v.phase === 'bonus_pick' || v.phase === 'bonus_solve';
    let status;
    if (v.phase === 'solved') {
      const r = v.results[v.results.length - 1];
      const how = e?.kind === 'solve' ? 'solved it' : 'found the last letter';
      const last = v.round >= v.rounds;
      const next = v.order.every((p) => players[p]?.bot) ? (last ? 'Final scores next' : 'Next puzzle coming up') : (last ? (v.bonus_on ? 'Bonus round on any phone' : 'Final scores on any phone') : 'Next puzzle on any phone');
      status = `<div class="wf-status good" style="--pc:${W.color(v.solver)};${since(tv.phaseAt)}">${av(players, v.solver, 'big')}<span><b>${W.name(v.solver)}</b> ${how}! Banks <em>${fmt(r?.banked)}</em><small>${next}</small></span></div>`;
    } else if (bonusRound) {
      const b = v.bonus;
      status = `<div class="wf-status" style="--pc:${W.color(b.pid)}">${av(players, b.pid, 'big')}<span>${v.phase === 'bonus_pick'
        ? `<b>${W.name(b.pid)}</b> gets ${[...v.given].map((l) => `<span class="wf-key">${l}</span>`).join('')}<small>and picks three more consonants and a vowel</small>`
        : `<b>${W.name(b.pid)}</b> has one try to solve it<small>${freshEv?.kind === 'picks' ? eventLine(v, W, s) : 'The envelope stays sealed until then'}</small>`}</span></div>`;
    } else if (s.spinning) {
      status = `<div class="wf-status" style="--pc:${W.color(turn)}">${av(players, turn, 'big')}<span><b>${W.name(turn)}</b> spins the wheel…<small>Round money ${fmt(v.scores[turn]?.cash)}</small></span></div>`;
    } else {
      const doing = v.phase === 'call' ? `Calling a consonant for <em>${fmt(v.wedge_value)}</em> each` : v.consonants_left ? 'Spin, buy a vowel or solve' : 'Only vowels left · buy a vowel or solve';
      status = `<div class="wf-status" style="--pc:${W.color(turn)}">${av(players, turn, 'big')}<span><b>${W.name(turn)}</b>'s turn<small>${doing}</small></span></div>`;
    }
    const line = !s.spinning && e && !bonusRound && v.phase !== 'solved' && e.kind !== 'cash'
      ? `<div class="wf-banner ${e.kind}" style="--pc:${W.color(e.pid)};${since(tv.at)}">${eventLine(v, W, s)}</div>` : '';
    const landed = !s.spinning && e && e.seq === tv.seq && ['cash', 'bankrupt', 'lose', 'free'].includes(e.kind) && v.spin
      ? `<div class="wf-landed ${v.wheel[v.spin.wedge].kind}" style="${since(tv.at, Math.max(0, tv.at > 0 ? spinMs(v.spin) : 0))}">${wedgeName(v.wheel[v.spin.wedge])}</div>` : '';
    const tries = v.attempts.length ? `<div class="wf-tries">${v.attempts.slice(-3).map((a) => `<span style="--pc:${W.color(a.pid)}">${av(players, a.pid, 'sm')}<s>${esc(a.text)}</s></span>`).join('')}</div>` : '';
    const left = bonusRound
      ? `<div class="wf-envbox"><div class="wf-env"><span>Envelope</span><b>?</b></div><p>A prize from ${fmt(10000)} to ${fmt(40000)}</p></div>`
      : `<div class="wf-wheelbox">${wheelHtml(v, s)}${landed}</div>`;
    html = `<div class="wf-tv ${v.phase === 'solved' ? 'is-solved' : ''}">
      <div class="wf-left">${left}</div>
      <div class="wf-main">
        <div class="wf-top"><span class="wf-round">${bonusRound ? '<b>Bonus round</b>' : `Puzzle <b>${v.round}</b> of ${v.rounds}`}</span>
          <span class="wf-cat">${esc(v.category || '')}</span></div>
        ${board(v, { fresh, at, solve: solveAnim, hiddenBefore })}
        ${letterStrip(v)}
        ${line}${tries}${status}
      </div>
      ${seatCards(v, players, s)}
    </div>`;
  }
  el.innerHTML = html;
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ph = { seq: -1, turnKey: null, mode: null, modeKey: null, fill: null, picks: [], pending: null, timer: null, drag: null, view: null, send: null, rerender: null, listOpen: false, listText: null, listMode: null, listSel: null };

function keyboard(v, { active, allow = () => true, mark = () => '', back = false }) {
  return `<div class="wf-kbd">${ROWS.map((row, r) => `<div class="wf-krow">${[...row].map((l) => {
    const cls = v.hits.includes(l) ? 'hit' : v.misses.includes(l) ? 'miss' : '';
    const ok = active && allow(l);
    return `<button class="wf-k ${cls} ${isVowel(l) ? 'vowel' : ''} ${mark(l)}" data-k="${l}" ${ok ? '' : 'disabled'}>${l}</button>`;
  }).join('')}${r === 2 && back ? '<button class="wf-k wide" data-a="back" aria-label="Delete">⌫</button>' : ''}</div>`).join('')}</div>`;
}

// Flicks: the speed of the last bit of a drag across the phone's wheel sets
// how hard it spins (only how long it turns; where it lands is up to the
// rules). A tap is a medium spin.
function spinNow(power) {
  const v = ph.view;
  if (!v?.can_spin || ph.pending) return;
  ph.pending = { seq: v.seq, kind: 'spin' };
  vibrate(30, { silent: true });
  ph.send({ type: 'spin', power: Math.round(power * 100) / 100 });
  ph.rerender?.();
}
addEventListener('pointerup', (ev) => {
  const d = ph.drag;
  if (!d || d.id !== ev.pointerId) return;
  ph.drag = null;
  const dt = Math.max(1, ev.timeStamp - d.t);
  const dist = Math.hypot(ev.clientX - d.x, ev.clientY - d.y);
  if (dist < 12) spinNow(0.45);
  else spinNow(Math.max(0.15, Math.min(1, (dist / dt) / 2.2)));
});
addEventListener('pointermove', (ev) => {
  const d = ph.drag;
  if (!d || d.id !== ev.pointerId) return;
  // Keep only the last stretch, so a slow drag that ends fast still flicks.
  if (ev.timeStamp - d.t > 140) { d.t = ev.timeStamp - 70; d.x = (d.x + ev.clientX) / 2; d.y = (d.y + ev.clientY) / 2; }
});

function renderPhone(el, v, ctx) {
  useGameCss('wheel-of-fortune');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = `<div class="wf-phone"><div class="wf-card"><h2>Watching</h2><p class="muted">This game is under way. You can join the next one from the lobby.</p></div></div>`;
    return;
  }
  const W = who(players);
  const rerender = () => { if (el.isConnected) renderPhone(el, v, ctx); };
  ph.view = v; ph.send = send; ph.rerender = rerender;
  anim.ticks = false;
  const s = spinOf(v);
  later(ph, s.spinning ? s.left : 0, rerender);
  const roundKey = `${v.game}:${v.round}:${v.in_bonus}`;

  // Buzz once per event: Bankrupt, Lose a Turn and solves; letters of mine found.
  const e = v.last;
  if (e && e.seq !== ph.seq) {
    const first = ph.seq === -1;
    ph.seq = e.seq;
    if (!first) {
      const wait = s.spinning ? s.left : 0;
      const buzz = (p, o) => (wait ? setTimeout(() => vibrate(p, o), wait) : vibrate(p, o));
      if (e.pid === v.me && e.kind === 'bankrupt') buzz([220, 80, 220, 80, 400]);
      else if (e.pid === v.me && e.kind === 'lose') buzz([300]);
      else if (e.pid === v.me && e.kind === 'free') buzz([40, 40, 40, 40, 120]);
      else if (e.pid === v.me && (e.kind === 'hit' || e.kind === 'vowel')) vibrate([40, 40, 40].concat(e.count > 1 ? [40, 120] : []), { silent: true });
      else if (e.pid === v.me && (e.kind === 'miss' || e.kind === 'no_vowel' || e.kind === 'wrong')) vibrate(200);
      else if (e.pid === v.me && (e.kind === 'solve' || e.kind === 'bonus_win')) vibrate([80, 50, 80, 50, 300]);
      else if (e.kind === 'solve' || (e.done && v.phase === 'solved')) vibrate([60, 60, 160], { silent: e.pid !== v.me });
      else if (e.kind === 'bonus_miss' && e.pid === v.me) vibrate(400);
    } else if (first && v.seq === 0) ph.seq = e.seq;
  }
  const myTurn = (v.can_spin || v.can_buy || v.can_solve || v.can_call || v.can_pick);
  const turnKey = myTurn ? `${roundKey}:${v.turn}` : null;
  if (turnKey && ph.turnKey !== turnKey && !s.spinning) vibrate(50);
  if (!s.spinning || !turnKey) ph.turnKey = turnKey;
  if (ph.pending && ph.pending.seq !== v.seq) ph.pending = null;
  if (ph.modeKey !== `${roundKey}:${v.phase}:${v.turn}`) { ph.mode = null; ph.fill = null; ph.picks = []; ph.modeKey = `${roundKey}:${v.phase}:${v.turn}`; }

  const inRound = !['setup', 'over'].includes(v.phase);
  const head = inRound ? `<div class="wf-me">
      <div><small>Round</small><b>${fmt(s.spinning && e?.kind === 'bankrupt' && e.pid === v.me ? e.amount : v.cash)}</b></div>
      <div><small>Bank</small><b>${fmt(v.bank)}</b></div>
      ${v.tokens ? `<div class="tok"><small>Free spins</small><b>★ ${v.tokens}</b></div>` : ''}
    </div>
    <p class="wf-sub">${v.in_bonus ? 'Bonus round' : `Puzzle ${v.round} of ${v.rounds}`} · <b>${esc(v.category || '')}</b></p>` : '';
  let body = '';
  const turnName = s.spinning ? W.name(s.sp.pid) : W.name(v.turn);

  if (v.phase !== 'setup') ph.listOpen = false;
  if (v.phase === 'setup' && ph.listOpen) {
    phoneList(el, v, ctx, rerender);
    return;
  }
  const listCard = `<div class="wf-plist"><span>${listLine(v.list, players)}</span><button class="btn" data-a="list">Your own puzzles</button></div>`;

  if (v.phase === 'setup') {
    if (v.can_config) {
      body = `<div class="wf-card"><h2>Set up the show</h2>
        <div class="wf-field"><small>Puzzles</small><div class="wf-seg">${v.round_options.map((n) => `<button class="${n === v.rounds ? 'on' : ''}" data-rounds="${n}">${n}</button>`).join('')}</div></div>
        <div class="wf-field"><small>Bonus round for the winner</small><div class="wf-seg">
          <button class="${v.bonus_on ? 'on' : ''}" data-bonus="1">On</button><button class="${v.bonus_on ? '' : 'on'}" data-bonus="0">Off</button></div></div>
        <p class="muted wf-small">${v.order.length === 1 ? 'Solo: beat your own best bank.' : `${plural(v.order.length, 'contestant')}, taking turns at the wheel.`}</p>
        ${packToggles(v.packs, { unit: 'puzzle', off: v.list.mode === 'mine', note: 'not used with “Mine only”' })}</div>
        ${listCard}
        <button class="btn primary big wf-go" data-a="start">Start</button>`;
    } else {
      body = `<div class="wf-card"><h2>Get ready</h2><p class="muted"><b>${W.name(v.host)}</b> is setting up: ${plural(v.rounds, 'puzzle')}${v.bonus_on ? ' and a bonus round' : ''}.</p>
        <p class="muted wf-small">On your turn, flick the wheel on this phone and call letters. Watch the wheel on the main screen.</p>
        ${v.list.mode === 'mine' ? '' : packChips(v.packs)}</div>
        ${listCard}`;
    }
  } else if (v.phase === 'turn' || v.phase === 'call') {
    const mine = !s.spinning && (v.can_spin || v.can_buy || v.can_solve || v.can_call);
    if (s.spinning && s.sp.pid === v.me) {
      body = `${head}<h2 class="wf-h">Spinning…</h2>${wheelHtml(v, s, 'ph')}<p class="wf-pwait">Watch the main screen!</p>`;
    } else if (mine && v.can_call) {
      const val = v.wedge_value;
      body = `${head}<h2 class="wf-h turn">${fmt(val)} a letter</h2><p class="wf-hint">Call a consonant · each one in the puzzle pays ${fmt(val)}</p>
        ${board(v, { size: 'ph' })}
        ${keyboard(v, { active: !ph.pending, allow: (l) => !isVowel(l) && !v.called.includes(l) })}`;
    } else if (mine && ph.mode === 'buy') {
      body = `${head}<h2 class="wf-h">Buy a vowel</h2><p class="wf-hint">${v.vowel_free ? 'Only vowels are left, and this one is on the house' : `${v.vowel_cost} from your round money`}</p>
        ${board(v, { size: 'ph' })}
        <div class="wf-vowels">${[...VOWELS].map((l) => `<button class="wf-k big ${v.hits.includes(l) ? 'hit' : v.misses.includes(l) ? 'miss' : ''}" data-v="${l}" ${v.called.includes(l) || ph.pending ? 'disabled' : ''}>${l}</button>`).join('')}</div>
        <div class="wf-foot"><button class="btn" data-a="cancel">Back</button></div>`;
    } else if (mine && ph.mode === 'solve') {
      body = `${head}${solveBody(v)}`;
    } else if (mine) {
      const spinOk = v.can_spin && !ph.pending;
      body = `${head}<h2 class="wf-h turn">Your turn!</h2>
        <div class="wf-spinpad ${spinOk ? 'live' : 'off'}" data-pad>${wheelHtml(v, s, 'ph')}
          <span class="wf-padhint">${v.can_spin ? (ph.pending ? 'Spinning…' : 'Flick the wheel or tap to spin') : 'Only vowels left: the wheel is closed'}</span></div>
        <div class="wf-actions">
          <button class="btn primary big" data-a="spin" ${spinOk ? '' : 'disabled'}>Spin</button>
          <button class="btn big" data-a="buy" ${v.can_buy ? '' : 'disabled'}>${v.vowel_free ? 'Free vowel' : `Buy a vowel <small>${v.vowel_cost}</small>`}</button>
          <button class="btn big" data-a="solving">Solve</button>
        </div>`;
    } else {
      const doing = s.spinning ? 'is spinning the wheel' : v.phase === 'call' ? `is calling a consonant for ${fmt(v.wedge_value)}` : 'is up';
      body = `${head}<div class="wf-waiting" style="--pc:${W.color(s.spinning ? s.sp.pid : v.turn)}">${av(players, s.spinning ? s.sp.pid : v.turn)}<span><b>${turnName}</b> ${doing}</span></div>
        ${board(v, { size: 'ph' })}${letterStrip(v)}
        <p class="wf-pwait">${s.spinning ? 'Watch the wheel on the main screen' : 'Your turn comes round soon'}</p>`;
    }
  } else if (v.phase === 'solved') {
    const r = v.results[v.results.length - 1];
    const me = v.solver === v.me;
    const last = v.round >= v.rounds;
    body = `${head}${board(v, { size: 'ph' })}
      <div class="wf-result ${me ? 'good' : 'none'}"><div class="wf-big">${me ? 'You solved it!' : `${W.name(v.solver)} solved it`}</div>
        ${me ? `<div class="wf-plus">+${fmt(r?.banked)}</div><p>banked</p>` : `<p>${v.scores[v.me]?.cash ? `Your ${fmt(v.scores[v.me].cash)} round money is gone` : 'On to the next one'}</p>`}</div>
      <button class="btn primary big wf-go" data-a="next">${last ? (v.bonus_on ? 'Bonus round' : 'Final scores') : 'Next puzzle'}</button>`;
  } else if (v.phase === 'bonus_pick') {
    if (v.can_pick) {
      const picks = ph.picks;
      const cons = picks.filter((l) => !isVowel(l)).length, vow = picks.filter(isVowel).length;
      const allow = (l) => picks.includes(l) || (!v.called.includes(l) && (isVowel(l) ? vow < 1 : cons < 3));
      body = `${head}<h2 class="wf-h turn">Bonus round!</h2><p class="wf-hint">You get R S T L N E. Pick three more consonants and one vowel.</p>
        ${board(v, { size: 'ph' })}
        <div class="wf-picks">${[0, 1, 2, 3].map((i) => `<span class="${picks[i] ? 'on' : ''} ${i === 3 ? 'vowel' : ''}">${picks.filter((l) => (i === 3 ? isVowel(l) : !isVowel(l)))[i === 3 ? 0 : i] || ''}</span>`).join('')}</div>
        ${keyboard(v, { active: !ph.pending, allow, mark: (l) => (picks.includes(l) ? 'picked' : '') })}
        <div class="wf-foot"><button class="btn primary big" data-a="pick" ${cons === 3 && vow === 1 && !ph.pending ? '' : 'disabled'}>Reveal my letters</button></div>`;
    } else {
      body = `${head}<div class="wf-waiting" style="--pc:${W.color(v.bonus.pid)}">${av(players, v.bonus.pid)}<span><b>${W.name(v.bonus.pid)}</b> plays the bonus round</span></div>
        ${board(v, { size: 'ph' })}<p class="wf-pwait">They're picking three consonants and a vowel</p>`;
    }
  } else if (v.phase === 'bonus_solve') {
    if (v.can_solve) { ph.mode = 'solve'; body = `${head}${solveBody(v, true)}`; }
    else {
      body = `${head}<div class="wf-waiting" style="--pc:${W.color(v.bonus.pid)}">${av(players, v.bonus.pid)}<span><b>${W.name(v.bonus.pid)}</b> has one try</span></div>
        ${board(v, { size: 'ph' })}<p class="wf-pwait">Fingers crossed…</p>`;
    }
  } else {
    const won = v.winners.includes(v.me);
    const b = v.bonus;
    body = `<div class="wf-result ${won ? 'good' : 'none'}"><div class="wf-big">${won ? (v.winners.length > 1 ? 'Shared win!' : 'You win! 🏆') : `${ord(v.ranks[v.me])} place`}</div>
      <div class="wf-plus">${fmt(v.bank)}</div><p>in the bank · ${plural(v.scores[v.me].solved, 'puzzle')} solved</p>
      ${b && b.pid === v.me ? `<p class="wf-bonusline">${b.won ? `Bonus solved: +${fmt(b.prize)}` : `The envelope held ${fmt(b.prize)}`}</p>` : ''}</div>
      <button class="btn primary big wf-go" data-a="rematch">Rematch</button>`;
  }

  const root = freshRoot(el);
  root.innerHTML = `<div class="wf-phone">${body}</div>`;

  const pad = root.querySelector('[data-pad]');
  if (pad) {
    pad.addEventListener('pointerdown', (ev) => {
      if (!v.can_spin || ph.pending) return;
      ph.drag = { id: ev.pointerId, x: ev.clientX, y: ev.clientY, t: ev.timeStamp };
    });
  }
  onTap(root, '[data-rounds]', (b) => send({ type: 'config', rounds: +b.dataset.rounds }));
  bindPackToggles(root, v.packs, send);
  onTap(root, '[data-bonus]', (b) => send({ type: 'config', bonus: b.dataset.bonus === '1' }));
  onTap(root, '[data-v]', (b) => {
    if (ph.pending) return;
    ph.pending = { seq: v.seq };
    send({ type: 'buy', letter: b.dataset.v });
    ph.mode = null;
    rerender();
  });
  onTap(root, '[data-k]', (b) => {
    const l = b.dataset.k;
    if (ph.mode === 'solve' && ph.fill) {
      const next = ph.fill.next;
      if (!next) return;
      ph.fill.set(next, l);
      vibrate(10, { silent: true });
      ph.fill.next = ph.fill.keys.find((k) => !ph.fill.has(k));
      rerender();
      return;
    }
    if (v.can_pick) {
      ph.picks = ph.picks.includes(l) ? ph.picks.filter((x) => x !== l) : [...ph.picks, l];
      vibrate(10, { silent: true });
      rerender();
      return;
    }
    if (v.can_call && !ph.pending) {
      ph.pending = { seq: v.seq };
      vibrate(20, { silent: true });
      send({ type: 'call', letter: l });
      rerender();
    }
  });
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'start') send({ type: 'start' });
    if (a === 'list') { ph.listOpen = true; rerender(); }
    if (a === 'spin') spinNow(0.6);
    if (a === 'buy') { ph.mode = 'buy'; rerender(); }
    if (a === 'cancel') { ph.mode = null; ph.fill = null; rerender(); }
    if (a === 'solving') {
      ph.mode = 'solve';
      const keys = hiddenKeys(v);
      ph.fill = new Map();
      ph.fill.keys = keys;
      ph.fill.next = keys[0];
      rerender();
    }
    if (a === 'back' && ph.fill) {
      const filled = ph.fill.keys.filter((k) => ph.fill.has(k));
      if (filled.length) ph.fill.delete(filled[filled.length - 1]);
      ph.fill.next = ph.fill.keys.find((k) => !ph.fill.has(k));
      rerender();
    }
    if (a === 'solve' && ph.fill) {
      const text = solveText(v, ph.fill);
      ph.mode = null; ph.fill = null;
      send({ type: 'solve', text });
    }
    if (a === 'pick' && ph.picks.length === 4) { ph.pending = { seq: v.seq }; send({ type: 'pick', letters: ph.picks.join('') }); }
    if (a === 'pass') send({ type: 'pass' });
    if (a === 'next') send({ type: 'next', round: v.round - 1 });
    if (a === 'rematch') send({ type: 'rematch' });
  });
  // If the main screen ignores a tap, free the controls again.
  if (ph.pending) {
    const p = ph.pending;
    setTimeout(() => { if (ph.pending === p) { ph.pending = null; rerender(); } }, 3000);
  }
}

/** The room's own puzzles: a textarea (remembered on this phone) and a mode. */
function phoneList(el, v, { send }, rerender) {
  if (ph.listText == null) { const saved = loadList(); ph.listText = saved.text || ''; ph.listMode = saved.mode || null; }
  const { ok } = parsePuzzles(ph.listText);
  const allowed = (m) => m === 'builtin' || (m === 'mine' ? ok.length >= MIN_MINE : ok.length >= 1);
  let mode = ph.listMode || (v.list.mode !== 'builtin' ? v.list.mode : ok.length >= MIN_MINE ? 'mine' : 'mix');
  if (!allowed(mode)) mode = allowed('mix') ? 'mix' : 'builtin';
  const opt = (m, label, sub) => `<label class="wf-mode ${allowed(m) ? '' : 'off'}">
      <input type="radio" name="wf-mode" value="${m}" ${mode === m ? 'checked' : ''} ${allowed(m) ? '' : 'disabled'}>
      <span><b>${label}</b><small>${sub}</small></span></label>`;
  const report = () => {
    const { ok: o, bad: b } = parsePuzzles(ph.listText);
    const skipped = b.slice(0, 4).map((x) => `<li><s>${esc(x.line)}</s> · ${esc(x.why)}</li>`).join('');
    return `<p class="wf-count ${b.length ? 'bad' : ''}">${plural(o.length, 'puzzle')}${b.length ? ` · ${b.length} skipped` : ''}</p>
      ${b.length ? `<ul class="wf-skips">${skipped}${b.length > 4 ? `<li>…and ${b.length - 4} more</li>` : ''}</ul>` : ''}`;
  };
  const root = freshRoot(el);
  root.innerHTML = `<div class="wf-phone">
    <h2 class="wf-h">Your own puzzles</h2>
    <p class="muted wf-small">One puzzle per line, with its category first if you like. Letters, spaces, <b>'</b> <b>-</b> and <b>&amp;</b>; it has to fit the board (four rows of 14). The main screen only shows how many there are.</p>
    <p class="wf-format">Format: <code>Food &amp; Drink | Grandma's apple pie</code> or just <code>A day at the beach</code> · <code>#</code> starts a comment</p>
    <textarea class="wf-text" rows="8" maxlength="${MAX_TEXT}" spellcheck="false" autocapitalize="sentences" placeholder="Holiday | Camping in the rain" aria-label="Your puzzles">${esc(ph.listText)}</textarea>
    <div class="wf-report">${report()}</div>
    <div class="wf-modes">
      ${opt('builtin', 'Built-in only', 'The game\'s own puzzles')}
      ${opt('mine', 'Mine only', ok.length >= MIN_MINE ? `Only these ${ok.length}` : `Needs ${MIN_MINE} puzzles (${ok.length} so far)`)}
      ${opt('mix', 'Mix', 'These and the built-in ones')}
    </div>
    <div class="wf-foot"><button class="btn" data-a="listback">Back</button><button class="btn primary" data-a="use">Use this list</button></div>
  </div>`;
  const ta = root.querySelector('.wf-text');
  const sel = ph.listSel;
  if (sel) { ta.focus(); ta.setSelectionRange(sel[0], sel[1]); ta.scrollTop = sel[2]; }
  let wasMine = ok.length >= MIN_MINE, hadAny = ok.length >= 1;
  ta.addEventListener('input', () => {
    ph.listText = ta.value;
    ph.listSel = [ta.selectionStart, ta.selectionEnd, ta.scrollTop];
    saveList(ph.listText, ph.listMode);
    const { ok: o } = parsePuzzles(ph.listText);
    root.querySelector('.wf-report').innerHTML = report();
    // Crossing the minimums changes which modes are allowed.
    if ((o.length >= MIN_MINE) !== wasMine || (o.length >= 1) !== hadAny) rerender();
    wasMine = o.length >= MIN_MINE; hadAny = o.length >= 1;
  });
  ta.addEventListener('blur', () => { ph.listSel = null; });
  root.querySelectorAll('input[name="wf-mode"]').forEach((r) => r.addEventListener('change', () => {
    ph.listMode = r.value;
    saveList(ph.listText, ph.listMode);
    rerender();
  }));
  onTap(root, '[data-a]', (b) => {
    if (b.dataset.a === 'listback') { ph.listOpen = false; ph.listSel = null; rerender(); }
    if (b.dataset.a === 'use') {
      const m = root.querySelector('input[name="wf-mode"]:checked')?.value || 'builtin';
      ph.listMode = m;
      saveList(ph.listText, m);
      send({ type: 'custom', mode: m, text: m === 'builtin' ? '' : ph.listText });
      ph.listOpen = false; ph.listSel = null;
      rerender();
    }
  });
}

function solveBody(v, bonus = false) {
  if (!ph.fill) {
    const keys = hiddenKeys(v);
    ph.fill = new Map(); ph.fill.keys = keys; ph.fill.next = keys[0];
  }
  const done = !ph.fill.next;
  return `<h2 class="wf-h turn">${bonus ? 'Your one try' : 'Solve it'}</h2>
    <p class="wf-hint">Fill every blank with the keyboard</p>
    ${board(v, { size: 'ph', fill: ph.fill })}
    ${keyboard(v, { active: true, back: true })}
    <div class="wf-foot">${bonus ? '<button class="btn" data-a="pass">I don\'t know</button>' : '<button class="btn" data-a="cancel">Back</button>'}
      <button class="btn primary" data-a="solve" ${done ? '' : 'disabled'}>${done ? 'Solve!' : 'Fill every blank'}</button></div>
    ${bonus ? '' : '<p class="muted wf-small wf-note">A wrong answer ends your turn.</p>'}`;
}

export default {
  id: 'wheel-of-fortune',
  name: 'Wheel of Fortune',
  blurb: 'Flick the wheel on your phone, call letters and solve the puzzle on the main screen.',
  players: [1, 8],
  renderTV,
  renderPhone,
  // Let the wheel stop and the letters light up before bots move on.
  get botDelay() {
    if (tv.spinLeft > 0) return tv.spinLeft + 1500;
    if (tv.phase === 'solved') return 6500;
    if (tv.phase === 'bonus_pick') return 3800;
    if ((tv.kind === 'hit' || tv.kind === 'vowel' || tv.kind === 'picks') && tv.count) return 1200 + tv.count * 700;
    return 1700 + Math.random() * 800;
  },
};
