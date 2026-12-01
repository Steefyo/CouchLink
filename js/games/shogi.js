// Shogi renderers. The rules live in rust/games/shogi (wasm).
// The main screen shows the board from Sente's side, both hands (komadai) beside
// it, the last move, check, promotions and captures flying into the hand.
// Each phone shows the board from its own side: tap a piece (or a piece in
// your hand) and its legal squares light up, tap one to move or drop; a
// prompt asks whether to promote when promotion is optional.
//
// Board: an 81-char string, sq = row * 9 + col, row 0 = the far side from
// Sente, col 0 = file 9. Letters: K king, R rook, B bishop, G gold, S silver,
// N knight, L lance, P pawn; promoted D dragon, H horse, A silver, M knight,
// U lance, T tokin. Upper case Sente, lower case Gote, '.' empty.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

// ------------------------------------------------------------ the pieces

const PROMOTED = { R: 'D', B: 'H', S: 'A', N: 'M', L: 'U', P: 'T' };
const UNPROMOTED = { D: 'R', H: 'B', A: 'S', M: 'N', U: 'L', T: 'P' };
const KANJI = { R: '飛', B: '角', G: '金', S: '銀', N: '桂', L: '香', P: '歩', D: '龍', H: '馬', A: '全', M: '圭', U: '杏', T: 'と' };
const NAMES = {
  K: 'King', R: 'Rook', B: 'Bishop', G: 'Gold', S: 'Silver', N: 'Knight', L: 'Lance', P: 'Pawn',
  D: 'Dragon', H: 'Horse', A: 'Promoted silver', M: 'Promoted knight', U: 'Promoted lance', T: 'Tokin',
};
const HINTS = {
  K: 'one step in any direction', R: 'any distance straight', B: 'any distance diagonally',
  G: 'one step, but not diagonally back', S: 'one step forward or diagonally', N: 'jumps two forward and one aside',
  L: 'any distance straight forward', P: 'one step forward', D: 'a rook that also steps diagonally',
  H: 'a bishop that also steps straight', A: 'moves like a gold', M: 'moves like a gold', U: 'moves like a gold', T: 'moves like a gold',
};
const HAND_ORDER = 'RBGSNLP';
// Real pieces get smaller from king to pawn.
const SIZE = { K: 1, R: 0.97, D: 0.97, B: 0.97, H: 0.97, G: 0.94, S: 0.94, A: 0.94, N: 0.91, M: 0.91, L: 0.89, U: 0.89, P: 0.86, T: 0.86 };

const ALL8 = [[-1, -1], [-1, 0], [-1, 1], [0, -1], [0, 1], [1, -1], [1, 0], [1, 1]];
const GOLD = [[-1, -1], [-1, 0], [-1, 1], [0, -1], [0, 1], [1, 0]];
const ORTH = [[-1, 0], [1, 0], [0, -1], [0, 1]];
const DIAG = [[-1, -1], [-1, 1], [1, -1], [1, 1]];
const STEPS = {
  K: ALL8, G: GOLD, S: [[-1, -1], [-1, 0], [-1, 1], [1, -1], [1, 1]], N: [[-2, -1], [-2, 1]], P: [[-1, 0]],
  D: DIAG, H: ORTH, A: GOLD, M: GOLD, U: GOLD, T: GOLD,
};
const SLIDES = { R: ORTH, B: DIAG, L: [[-1, 0]], D: ORTH, H: DIAG };

const isSente = (ch) => ch >= 'A' && ch <= 'Z';
const ownerOf = (ch) => (isSente(ch) ? 0 : 1);
const up = (ch) => ch.toUpperCase();
const isPromoted = (ch) => up(ch) in UNPROMOTED;
const pieceName = (ch) => NAMES[up(ch)];
const kanjiOf = (ch) => (up(ch) === 'K' ? (isSente(ch) ? '玉' : '王') : KANJI[up(ch)]);
const FILES = '987654321';
const RANKS_W = 'abcdefghi';
const RANKS_K = '一二三四五六七八九';
const WIDE = '０１２３４５６７８９';
const sqName = (s) => FILES[s % 9] + RANKS_W[Math.floor(s / 9)];
const sqKanji = (s) => WIDE[+FILES[s % 9]] + RANKS_K[Math.floor(s / 9)];
const SIDE_MARK = ['☗', '☖'];
const SIDE_NAME = ['Sente', 'Gote'];
/** Sente's black and Gote's white pentagon, as a badge. */
const markSvg = (s, cls = '') => `<svg class="sg-mark s${s} ${cls}" viewBox="-30 -32 60 64" aria-label="${SIDE_NAME[s]}"><path d="M0,-28 L18.5,-19.5 L24.5,27 Q0,29.5 -24.5,27 L-18.5,-19.5 Z"/></svg>`;

/** The tile outline, centred on 0,0, pointing up (towards the opponent). */
const TILE = 'M0,-28 L18.5,-19.5 L24.5,27 Q0,29.5 -24.5,27 L-18.5,-19.5 Z';

/** A movement diagram: dots for steps, strokes for slides (forward is up). */
function picto(letter, cy = 15, g = 3.9) {
  const L = up(letter);
  let h = `<g class="sg-picto" transform="translate(0 ${cy})">`;
  for (const [dr, dc] of SLIDES[L] || []) {
    h += `<line x1="${dc * g * 0.6}" y1="${dr * g * 0.6}" x2="${dc * g * 2.2}" y2="${dr * g * 2.2}"/>`;
  }
  for (const [dr, dc] of STEPS[L] || []) h += `<circle cx="${dc * g}" cy="${dr * g}" r="1.75"/>`;
  return h + '<rect class="sg-picto-me" x="-1.5" y="-1.5" width="3" height="3" rx=".7"/></g>';
}

function face(ch, labels, cls = '') {
  const promo = isPromoted(ch) ? 'promo' : '';
  if (labels === 'kanji') {
    return `<g class="sg-face ${cls} ${promo}"><text class="sg-kanji" y="3">${kanjiOf(ch)}</text></g>`;
  }
  const L = up(ch);
  const letter = isPromoted(ch) ? UNPROMOTED[L] : L;
  return `<g class="sg-face ${cls} ${promo}">
    <text class="sg-letter" y="-6">${isPromoted(ch) ? `<tspan class="sg-plus" dy="-3">+</tspan><tspan dy="3">${letter}</tspan>` : letter}</text>
    ${picto(L)}</g>`;
}

/**
 * One piece, centred on 0,0. rot: turned to point down (the far player's).
 * from: the piece it promoted from, for the flip flourish.
 */
function tileSvg(ch, labels, { rot = false, cls = '', from = null } = {}) {
  const s = SIZE[up(ch)] || 0.9;
  const faces = from ? face(from, labels, 'old') + face(ch, labels, 'new') : face(ch, labels);
  return `<g class="sg-pc ${cls}"${rot ? ' transform="rotate(180)"' : ''}><g class="sg-flip ${from ? 'go' : ''}"><g transform="scale(${s})">
    <path class="sg-shade" d="${TILE}" transform="translate(${rot ? -1.5 : 1.5} ${rot ? -3 : 3})"/>
    <path class="sg-wood" d="${TILE}"/>${faces}</g></g></g>`;
}

/** A standalone piece (hands, legend, prompts). */
const pieceIcon = (ch, labels, rot = false, cls = '') =>
  `<svg class="sg-icon ${cls}" viewBox="-30 -32 60 64" aria-label="${pieceName(ch)}">${tileSvg(ch, labels, { rot })}</svg>`;

// ------------------------------------------------------------- the board

const CW = 60, CH = 64; // one square, in SVG units

/**
 * The board as SVG. opts: flip (Gote at the bottom), M (margin), coords,
 * labels, sel, targets (Map sq -> capture?), last, check (sq), anim
 * (animate the last move), taps, hideTo (a dropped piece that lands later).
 */
function boardSvg(board, opts = {}) {
  const { flip = false, M = 30, coords = true, labels = 'western', sel = null, targets = new Map(), last = null, check = -1, anim = false, taps = false } = opts;
  const bottom = flip ? 1 : 0;
  const W = 9 * CW + 2 * M, H = 9 * CH + 2 * M;
  const pos = (s) => {
    const r = Math.floor(s / 9), c = s % 9;
    return [M + ((flip ? 8 - c : c) + 0.5) * CW, M + ((flip ? 8 - r : r) + 0.5) * CH];
  };
  let h = `<svg class="sg-board" viewBox="0 0 ${W} ${H}" xmlns="http://www.w3.org/2000/svg">`;
  h += `<rect class="sg-ban" x="0" y="0" width="${W}" height="${H}" rx="${M * 0.3}"/>`;
  h += `<rect class="sg-grain" x="0" y="0" width="${W}" height="${H}" rx="${M * 0.3}"/>`;
  for (let i = 0; i <= 9; i++) {
    const cls = i === 0 || i === 9 ? 'sg-ln edge' : 'sg-ln';
    h += `<line class="${cls}" x1="${M}" y1="${M + i * CH}" x2="${M + 9 * CW}" y2="${M + i * CH}"/>`;
    h += `<line class="${cls}" x1="${M + i * CW}" y1="${M}" x2="${M + i * CW}" y2="${M + 9 * CH}"/>`;
  }
  for (const r of [3, 6]) for (const c of [3, 6]) h += `<circle class="sg-star" cx="${M + c * CW}" cy="${M + r * CH}" r="4"/>`;
  if (coords) {
    for (let i = 0; i < 9; i++) {
      const c = flip ? 8 - i : i, r = flip ? 8 - i : i;
      h += `<text class="sg-coord" x="${M + (i + 0.5) * CW}" y="${M / 2}">${FILES[c]}</text>`;
      h += `<text class="sg-coord" x="${W - M / 2}" y="${M + (i + 0.5) * CH}">${labels === 'kanji' ? RANKS_K[r] : RANKS_W[r]}</text>`;
    }
  }

  if (last) {
    const [tx, ty] = pos(last.to);
    if (last.from != null) {
      const [fx, fy] = pos(last.from);
      h += `<rect class="sg-from" x="${fx - CW / 2 + 3}" y="${fy - CH / 2 + 3}" width="${CW - 6}" height="${CH - 6}" rx="5"/>`;
    }
    h += `<rect class="sg-to" data-to="1" x="${tx - CW / 2 + 1.5}" y="${ty - CH / 2 + 1.5}" width="${CW - 3}" height="${CH - 3}" rx="5"/>`;
    if (anim && last.captured) {
      const rot = ownerOf(last.captured) !== bottom;
      h += `<g transform="translate(${tx} ${ty})"><g class="sg-gone">${tileSvg(last.captured, labels, { rot })}</g></g>`;
    }
  }

  for (let s = 0; s < 81; s++) {
    const ch = board[s];
    if (ch === '.') continue;
    const [x, y] = pos(s);
    const cls = [s === sel ? 'sel' : '', s === check ? 'check' : '', targets.has(s) ? 'prey' : ''].join(' ');
    const rot = ownerOf(ch) !== bottom;
    const moved = anim && last && last.to === s;
    const from = moved && last.promote ? last.piece : null;
    let inner = tileSvg(ch, labels, { rot, cls, from });
    if (moved && last.from != null) {
      const [fx, fy] = pos(last.from);
      inner = `<g class="sg-slide" style="--dx:${fx - x}px;--dy:${fy - y}px">${inner}</g>`;
    } else if (moved) {
      inner = `<g class="sg-land">${inner}</g>`;
    }
    if (moved && last.promote) inner += `<circle class="sg-burst" r="24"/>`;
    h += `<g transform="translate(${x} ${y})">${inner}</g>`;
  }

  for (const [s, cap] of targets) {
    const [x, y] = pos(s);
    h += cap ? `<rect class="sg-hit" x="${x - CW / 2 + 4}" y="${y - CH / 2 + 4}" width="${CW - 8}" height="${CH - 8}" rx="8"/>` : `<circle class="sg-dot" cx="${x}" cy="${y}" r="9"/>`;
  }
  if (taps) {
    for (let s = 0; s < 81; s++) {
      const [x, y] = pos(s);
      h += `<rect class="sg-tap" data-s="${s}" x="${x - CW / 2}" y="${y - CH / 2}" width="${CW}" height="${CH}"/>`;
    }
  }
  return h + '</svg>';
}

const kingSq = (board, side) => board.indexOf(side === 0 ? 'K' : 'k');
const sideToMove = (v) => (v.turn === v.sente ? 0 : 1);

/** Groups a hand string ("RPPP") into [[letter, count]] in display order. */
function handGroups(hand) {
  const n = {};
  for (const c of hand) n[c] = (n[c] || 0) + 1;
  return [...HAND_ORDER].filter((c) => n[c]).map((c) => [c, n[c]]);
}

/** Move text: Western ("P-7f", "Bx2b+", "S*5e") or Japanese ("☗７六歩"). */
function moveText(m, labels) {
  const pc = m.side === 0 ? m.piece.toUpperCase() : m.piece.toLowerCase();
  if (labels === 'kanji') {
    const suffix = m.from == null ? '打' : m.promote ? '成' : '';
    return `${SIDE_MARK[m.side]}${sqKanji(m.to)}${kanjiOf(pc)}${suffix}`;
  }
  const L = up(m.piece);
  const name = isPromoted(L) ? `+${UNPROMOTED[L]}` : L;
  const how = m.from == null ? '*' : m.captured ? 'x' : '-';
  const promo = m.promote ? '+' : m.from != null && canPromote(m) ? '=' : '';
  return `${SIDE_MARK[m.side]}${name}${how}${sqName(m.to)}${promo}`;
}

/** Was promotion an option (and declined) for this move? */
function canPromote(m) {
  const L = up(m.piece);
  if (!(L in PROMOTED)) return false;
  const zone = (s) => (m.side === 0 ? Math.floor(s / 9) <= 2 : Math.floor(s / 9) >= 6);
  return zone(m.from) || zone(m.to);
}

function resultText(v, name) {
  const w = v.winner ? name(v.winner) : '';
  const loser = v.winner ? name(v.winner === v.sente ? v.gote : v.sente) : '';
  const [ps, pg] = v.points;
  switch (v.reason) {
    case 'checkmate': return { big: '詰み', line: `Checkmate — <b>${w}</b> wins` };
    case 'stuck': return { big: '詰み', line: `No legal moves — <b>${w}</b> wins` };
    case 'resign': return { big: '投了', line: `${loser} resigns — <b>${w}</b> wins` };
    case 'repetition': return { big: '千日手', line: 'Sennichite: the same position four times, a draw' };
    case 'perpetual': return { big: '千日手', line: `Perpetual check by ${loser} — <b>${w}</b> wins` };
    case 'impasse': return { big: '持将棋', line: v.winner ? `Impasse on points (${ps}–${pg}) — <b>${w}</b> wins` : `Impasse: ${ps}–${pg} points, a draw` };
    default: return { big: '引分', line: 'Move limit reached — a draw' };
  }
}

/** The legend: every piece with its moves. */
function legendHtml(labels, cls = '') {
  const row = (L) => `<div class="sg-leg"><span class="sg-leg-pc">${pieceIcon(L, labels)}</span>
    <span><b>${NAMES[L]}</b><small>${HINTS[L]}</small></span></div>`;
  return `<div class="sg-legend ${cls}">${[...'KRBGSNLP'].map(row).join('')}${row('D')}${row('H')}
    <div class="sg-leg"><span class="sg-leg-pc">${pieceIcon('T', labels)}</span><span><b>Other promoted</b><small>tokin, silver, knight, lance: move as gold</small></span></div></div>`;
}

// -------------------------------------------------------------------- TV

let tvSeenSeq = 0, tvOver = null;

function renderTV(el, v, { players }) {
  useGameCss('shogi');
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const labels = v.labels;
  const animate = !!v.last && v.last.seq !== tvSeenSeq;
  tvSeenSeq = v.last ? v.last.seq : 0;
  const over = v.phase === 'over';
  const side = sideToMove(v);
  const check = v.check ? kingSq(v.board, side) : -1;
  if (over) { if (tvOver !== v.round) sound('win'); tvOver = v.round; }
  else if (animate && v.check) sound('alert');
  else if (animate && v.last.captured) sound('card');

  const L = v.last;
  // The piece flying into a hand (a capture) arrives late in that hand.
  const arriving = animate && L && L.captured ? up(UNPROMOTED[up(L.captured)] || up(L.captured)) : null;

  const stand = (s) => {
    const groups = handGroups(v.hands[s]);
    const rot = s === 1;
    const slots = groups.map(([c, n]) => `<div class="sg-slot ${arriving === c && L.side === s ? 'arrive' : ''}" data-hand="${s}" data-k="${c}">
        ${pieceIcon(s === 0 ? c : c.toLowerCase(), labels, rot)}${n > 1 ? `<span class="sg-count">×${n}</span>` : ''}</div>`).join('');
    return `<div class="sg-stand s${s}" data-stand="${s}"><div class="sg-stand-top">${SIDE_MARK[s]} In hand</div>
      <div class="sg-slots">${slots || '<span class="sg-empty">—</span>'}</div></div>`;
  };

  const card = (pid, s) => {
    const active = !over && v.turn === pid;
    const won = over && v.winner === pid;
    let status = active ? (v.check ? 'In check!' : 'To move') : '';
    if (over) status = won ? 'Winner' : v.winner ? '' : 'Draw';
    const camp = v.camp[s] && !over ? `<span class="sg-camp">King in camp · ${v.points[s]} pts</span>` : '';
    return `<div class="sg-card s${s} ${active ? 'active' : ''} ${active && v.check ? 'checked' : ''} ${won ? 'won' : ''}">
      ${markSvg(s)}
      <div class="sg-who"><b><i style="background:${color(pid)}"></i>${name(pid)}</b><small>${SIDE_NAME[s]} · ${s === 0 ? 'Black, moves first' : 'White'}</small>${camp}</div>
      ${status ? `<span class="sg-status">${status}</span>` : ''}
    </div>`;
  };

  const first = v.ply - v.recent.length + 1;
  const recent = v.recent.slice(-10);
  const offset = v.recent.length - recent.length;
  const list = recent.length
    ? recent.map((m, i) => `<div class="sg-row ${i === recent.length - 1 ? 'now' : ''}"><span class="sg-n">${first + offset + i}</span><span>${moveText(m, labels)}</span>${m.check ? '<span class="sg-plus">check</span>' : ''}</div>`).join('')
    : '<div class="sg-empty">No moves yet</div>';

  let headline;
  if (over) headline = resultText(v, name).line;
  else if (L) {
    const what = L.from == null ? `drops a ${pieceName(L.piece)} on ${sqName(L.to)}` : `${pieceName(L.piece)} ${sqName(L.from)} → ${sqName(L.to)}`;
    headline = `${name(L.by)}: ${what}` + (L.captured ? `, takes the ${pieceName(L.captured)}` : '') + (L.promote ? ' and promotes' : '');
  } else headline = `<b>${name(v.sente)}</b> plays Sente ☗ and moves first`;

  let stamp = '';
  if (over) {
    const r = resultText(v, name);
    stamp = `<div class="sg-stamp end ${animate ? 'pop' : ''}"><div class="sg-stamp-jp">${r.big}</div><div class="sg-stamp-line">${r.line}</div></div>`;
  } else if (v.check && animate) {
    stamp = `<div class="sg-stamp check pop fade"><div class="sg-stamp-jp">王手</div><div class="sg-stamp-line">Check on ${name(v.turn)}!</div></div>`;
  } else if (animate && L.promote) {
    stamp = `<div class="sg-stamp promo pop fade"><div class="sg-stamp-jp">成</div><div class="sg-stamp-line">${pieceName(L.piece)} promotes to ${pieceName(PROMOTED[up(L.piece)])}</div></div>`;
  }

  const info = [];
  if (!over && v.repeats >= 2) info.push(`<div class="sg-note">Position repeated ${v.repeats}× · 4 is sennichite</div>`);
  if (!over && (v.camp[0] || v.camp[1])) info.push(`<div class="sg-note">Impasse at 24 points · ☗ ${v.points[0]} · ☖ ${v.points[1]}</div>`);

  el.innerHTML = `<div class="sg-tv">
    <aside class="sg-col left">
      ${card(v.gote, 1)}
      ${stand(1)}
      ${legendHtml(labels, 'tv')}
    </aside>
    <div class="sg-boardbox">${boardSvg(v.board, { M: 30, labels, last: L, check, anim: animate })}${stamp}</div>
    <aside class="sg-col right">
      <div class="sg-moment">
        <div class="sg-headline ${animate ? 'fresh' : ''}">${headline}</div>
        ${!over && v.check ? `<div class="sg-checkbar">${name(v.turn)} is in check</div>` : ''}
        ${info.join('')}
        <div class="sg-list">${list}</div>
        <div class="sg-hint">${over ? 'Rematch from a phone' : `Move ${v.ply + 1} · ${name(v.turn)} ${SIDE_MARK[side]} to play`}</div>
      </div>
      ${stand(0)}
      ${card(v.sente, 0)}
    </aside>
  </div>`;

  if (animate && L) requestAnimationFrame(() => fly(el, L, labels));
}

/** Captured pieces fly from the board into the captor's hand; dropped ones fly out of it. */
function fly(el, L, labels) {
  const root = el.querySelector('.sg-tv');
  const sq = el.querySelector('[data-to]');
  if (!root || !sq || !root.animate) return;
  const R = root.getBoundingClientRect();
  const box = (e) => { const r = e.getBoundingClientRect(); return { x: r.left - R.left + r.width / 2, y: r.top - R.top + r.height / 2, w: r.width }; };
  const at = box(sq);
  const flyer = (ch, rot) => {
    const d = document.createElement('div');
    d.className = 'sg-flyer';
    d.innerHTML = pieceIcon(ch, labels, rot);
    root.appendChild(d);
    return d;
  };
  if (L.captured) {
    const k = UNPROMOTED[up(L.captured)] || up(L.captured);
    const slot = el.querySelector(`[data-hand="${L.side}"][data-k="${k}"]`) || el.querySelector(`[data-stand="${L.side}"]`);
    if (!slot) return;
    const to = box(slot);
    const ch = L.side === 0 ? k : k.toLowerCase();
    const d = flyer(ch, L.side === 1);
    const size = at.w * 0.95;
    d.style.width = d.style.height = `${size}px`;
    d.animate([
      { transform: `translate(${at.x - size / 2}px, ${at.y - size / 2}px) scale(1) rotate(180deg)`, opacity: 1 },
      { transform: `translate(${(at.x + to.x) / 2 - size / 2}px, ${Math.min(at.y, to.y) - size * 1.2}px) scale(1.3) rotate(270deg)`, opacity: 1, offset: 0.45 },
      { transform: `translate(${to.x - size / 2}px, ${to.y - size / 2}px) scale(0.8) rotate(360deg)`, opacity: 1 },
    ], { duration: 800, delay: 420, easing: 'cubic-bezier(.45,.05,.35,1)', fill: 'both' }).finished.then(() => d.remove(), () => d.remove());
  } else if (L.from == null) {
    const standEl = el.querySelector(`[data-stand="${L.side}"]`);
    if (!standEl) return;
    const from = box(standEl);
    const d = flyer(L.side === 0 ? up(L.piece) : L.piece.toLowerCase(), L.side === 1);
    const size = at.w * 0.95;
    d.style.width = d.style.height = `${size}px`;
    d.animate([
      { transform: `translate(${from.x - size / 2}px, ${from.y - size / 2}px) scale(.8)`, opacity: 0.2 },
      { transform: `translate(${at.x - size / 2}px, ${at.y - size / 2}px) scale(1)`, opacity: 1 },
    ], { duration: 520, easing: 'cubic-bezier(.3,.7,.3,1)', fill: 'both' }).finished.then(() => d.remove(), () => d.remove());
  }
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { sel: null, hand: null, promo: null, seq: -1, buzz: null, turnSeen: null, resign: false, over: null, legend: false };

function lastLine(L, me, name, labels) {
  const mine = L.by === me;
  const what = L.from == null ? `dropped a ${pieceName(L.piece)}` : `moved ${mine ? 'your' : 'a'} ${pieceName(L.piece)}`;
  const bits = [`${mine ? 'You' : name(L.by)} ${what}`, moveText(L, labels)];
  if (L.captured) bits.push(mine ? `took a ${pieceName(L.captured)}` : `took your ${pieceName(L.captured)}`);
  if (L.promote) bits.push('promoted');
  if (L.check) bits.push('<b>Check!</b>');
  const cls = L.captured || L.check ? (mine ? 'good' : 'bad') : '';
  return `<div class="sg-lastline ${cls}">${bits.map((b) => `<span>${b}</span>`).join('')}</div>`;
}

function renderPhone(el, v, ctx) {
  useGameCss('shogi');
  const { send, players } = ctx;
  const name = (pid) => esc(players[pid]?.name || '?');
  const labels = v.labels;
  if (v.spectator) {
    el = freshRoot(el);
    el.innerHTML = `<div class="sg-phone"><p class="muted center">Watching on the main screen.</p>
      <div class="sg-ph-board">${boardSvg(v.board, { M: 22, labels, last: v.last })}</div></div>`;
    return;
  }

  const fresh = !!v.last && v.last.seq !== ui.seq;
  if (fresh) { ui.sel = null; ui.hand = null; ui.promo = null; ui.resign = false; }
  const anim = fresh && ui.seq !== -1 && v.last.by !== v.me;
  ui.seq = v.last ? v.last.seq : 0;

  if (v.phase === 'over') {
    if (ui.buzz !== null && ui.over !== v.round) {
      const won = v.winner === v.me;
      vibrate(won ? 60 : [200, 80, 200, 80, 400], { silent: true });
      sound(!v.winner ? 'tick' : won ? 'win' : 'lose');
    }
    ui.over = v.round;
  } else if (ui.buzz !== null && v.buzz > ui.buzz) vibrate([120, 60, 120, 60, 240]);
  else if (v.my_turn && ui.turnSeen !== ui.seq) vibrate(40);
  ui.buzz = v.buzz;
  ui.turnSeen = v.my_turn ? ui.seq : null;

  const mySide = v.side === 'sente' ? 0 : 1;
  const flip = mySide === 1;
  const over = v.phase === 'over';
  const legal = new Map(); // from -> Map(to -> promotion mode)
  for (const [f, t, mode] of v.moves || []) (legal.get(f) || legal.set(f, new Map()).get(f)).set(t, mode);
  const drops = v.drops || {};
  if (!v.my_turn) { ui.sel = null; ui.hand = null; ui.promo = null; }
  if (ui.sel != null && !(v.board[ui.sel] !== '.' && ownerOf(v.board[ui.sel]) === mySide)) ui.sel = null;
  if (ui.hand && !drops[ui.hand] && !v.hands[mySide].includes(ui.hand)) ui.hand = null;

  let targets = new Map();
  if (ui.sel != null) for (const t of (legal.get(ui.sel) || new Map()).keys()) targets.set(t, v.board[t] !== '.');
  if (ui.hand) for (const t of drops[ui.hand] || []) targets.set(t, false);
  const check = v.check ? kingSq(v.board, sideToMove(v)) : -1;

  let head, sub;
  const focus = ui.sel != null ? v.board[ui.sel] : ui.hand;
  if (over) {
    head = !v.winner ? 'Draw' : v.winner === v.me ? 'You win!' : 'You lost';
    sub = resultText(v, name).line;
  } else if (v.my_turn) {
    head = v.check ? 'Check! Save your king' : 'Your move';
    if (focus) {
      const n = targets.size;
      sub = n ? `${ui.hand ? 'Drop your' : 'Your'} ${pieceName(focus)}: tap a lit square` : `Your ${pieceName(focus)} can't ${ui.hand ? 'be dropped' : 'move'} right now`;
    } else sub = v.hands[mySide] ? 'Tap a piece on the board or in your hand' : 'Tap one of your pieces';
  } else {
    head = `${name(v.opp)} is thinking…`;
    sub = v.last && v.last.by === v.opp && v.last.check ? 'You are in check' : 'Watch the main screen';
  }

  const oppSide = 1 - mySide;
  const handRow = (s, tappable) => {
    const groups = handGroups(v.hands[s]);
    if (!groups.length) return `<div class="sg-hand ${tappable ? 'mine' : ''}"><span class="sg-empty">${tappable ? 'Your hand is empty' : 'Empty hand'}</span></div>`;
    return `<div class="sg-hand ${tappable ? 'mine' : ''}">${groups.map(([c, n]) => {
      const can = tappable && v.my_turn && (drops[c] || []).length > 0;
      return `<button class="sg-hp ${ui.hand === c ? 'on' : ''} ${can ? 'can' : ''}" ${tappable && v.my_turn ? `data-h="${c}"` : 'disabled'} aria-label="${NAMES[c]} ×${n}">
        ${pieceIcon(s === 0 ? c : c.toLowerCase(), labels, s !== mySide)}${n > 1 ? `<span class="sg-count">×${n}</span>` : ''}</button>`;
    }).join('')}</div>`;
  };
  const strip = (pid, s) => `<div class="sg-strip">${markSvg(s, 'small')}<b>${name(pid)}</b><small>${SIDE_NAME[s]}</small></div>`;

  const focusInfo = focus && !over ? `<div class="sg-info">${pieceIcon(ui.hand ? (mySide === 0 ? focus : focus.toLowerCase()) : focus, labels, false)}<span><b>${pieceName(focus)}</b> ${HINTS[up(focus)]}</span></div>` : '';

  let foot;
  if (over) foot = `<button class="btn primary" data-a="rematch">Rematch · swap sides</button>`;
  else foot = `<button class="btn ${ui.resign ? 'danger' : ''}" data-a="resign">${ui.resign ? 'Tap again to resign' : 'Resign'}</button>`;

  let sheet = '';
  if (ui.promo) {
    const ch = v.board[ui.promo.from];
    const p = isSente(ch) ? PROMOTED[up(ch)] : PROMOTED[up(ch)].toLowerCase();
    sheet = `<div class="sg-sheet"><div class="sg-sheet-card">
      <h3>Promote your ${pieceName(ch)}?</h3>
      <div class="sg-choices">
        <button class="sg-choice yes" data-p="1">${pieceIcon(p, labels)}<b>Promote</b><small>${pieceName(p)}: ${HINTS[up(p)]}</small></button>
        <button class="sg-choice" data-p="0">${pieceIcon(ch, labels)}<b>Keep</b><small>${pieceName(ch)}: ${HINTS[up(ch)]}</small></button>
      </div>
      <button class="btn ghost" data-a="cancel">Cancel</button></div></div>`;
  }

  el = freshRoot(el);
  el.innerHTML = `<div class="sg-phone ${v.my_turn ? 'turn' : ''} ${v.my_turn && v.check ? 'checked' : ''}">
    <div class="sg-ph-head"><h2>${head}</h2><p class="muted">${sub}</p></div>
    ${strip(v.opp, oppSide)}${handRow(oppSide, false)}
    <div class="sg-ph-board">${boardSvg(v.board, { flip, M: 22, labels, sel: ui.sel, targets, last: v.last, check, anim, taps: v.my_turn })}</div>
    ${handRow(mySide, true)}
    ${focusInfo || (v.last ? lastLine(v.last, v.me, name, labels) : '')}
    <div class="sg-foot">${foot}
      <div class="sg-seg" role="group" aria-label="Piece labels">
        <button class="${labels === 'western' ? 'on' : ''}" data-l="western">Western</button>
        <button class="${labels === 'kanji' ? 'on' : ''}" data-l="kanji">漢字 Kanji</button>
      </div>
      <button class="sg-legbtn" data-a="legend">${ui.legend ? 'Hide' : 'How the pieces move'}</button>
      ${ui.legend ? legendHtml(labels, 'phone') : ''}
    </div>
    ${sheet}
  </div>`;

  const again = () => renderPhone(el.parentNode, v, ctx);
  onTap(el, '[data-s]', (t) => {
    const s = +t.dataset.s;
    if (targets.has(s)) {
      if (ui.hand) {
        send({ type: 'drop', piece: ui.hand, to: s });
        ui.hand = null;
        return;
      }
      const mode = legal.get(ui.sel).get(s);
      if (mode === 1) { ui.promo = { from: ui.sel, to: s }; again(); return; }
      send({ type: 'move', from: ui.sel, to: s, promote: mode === 2 });
      ui.sel = null;
      return;
    }
    const ch = v.board[s];
    ui.hand = null;
    ui.sel = ch !== '.' && ownerOf(ch) === mySide && s !== ui.sel ? s : null;
    again();
  });
  onTap(el, '[data-h]', (b) => {
    const c = b.dataset.h;
    ui.sel = null;
    ui.hand = ui.hand === c ? null : c;
    again();
  });
  onTap(el, '[data-p]', (b) => {
    if (!ui.promo) return;
    send({ type: 'move', from: ui.promo.from, to: ui.promo.to, promote: b.dataset.p === '1' });
    ui.promo = null; ui.sel = null;
  });
  onTap(el, '[data-l]', (b) => {
    if (b.dataset.l !== labels) send({ type: 'labels', style: b.dataset.l });
  });
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'resign') {
      if (ui.resign) { ui.resign = false; send({ type: 'resign' }); } else { ui.resign = true; again(); }
      return;
    }
    ui.resign = false;
    if (a === 'cancel') { ui.promo = null; again(); }
    if (a === 'legend') { ui.legend = !ui.legend; again(); }
    if (a === 'rematch') { ui.sel = null; ui.hand = null; send({ type: 'rematch' }); }
  });
}

export default {
  id: 'shogi',
  name: 'Shogi',
  blurb: 'Japanese chess. Captured pieces change sides and drop back in.',
  players: [2, 2],
  botDelay: 1500,
  renderTV,
  renderPhone,
};
