// Xiangqi renderers. The rules live in rust/games/xiangqi (wasm).
// The main screen shows the whole board (Red at the bottom), the last move, the move
// list and the captures. Each phone shows the board from its own side: tap a
// piece, its legal points light up, tap one to move.
//
// Board: a 90-char string, sq = rank * 9 + file (rank 0 = Red's back rank).
// Letters: K general, A advisor, B elephant, N horse, R chariot, C cannon,
// P soldier; upper case Red, lower case Black, '.' empty.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const CHARS = {
  red: { K: '帥', A: '仕', B: '相', N: '傌', R: '俥', C: '炮', P: '兵' },
  black: { K: '將', A: '士', B: '象', N: '馬', R: '車', C: '砲', P: '卒' },
};
const NAMES = { K: 'General', A: 'Advisor', B: 'Elephant', N: 'Horse', R: 'Chariot', C: 'Cannon', P: 'Soldier' };
const ORDER = 'RNCBAPK'; // how captured pieces are sorted: most valuable first

const isRed = (ch) => ch >= 'A' && ch <= 'Z';
const sideOf = (ch) => (isRed(ch) ? 'red' : 'black');
const glyph = (ch) => CHARS[sideOf(ch)][ch.toUpperCase()];
const pieceName = (ch) => NAMES[ch.toUpperCase()];
const sqName = (s) => 'abcdefghi'[s % 9] + Math.floor(s / 9);

// ------------------------------------------------------------- the board

const C = 60; // one grid step, in SVG units

function geometry(flip, M) {
  const pos = (s) => {
    const r = Math.floor(s / 9), f = s % 9;
    return [M + (flip ? 8 - f : f) * C, M + (flip ? r : 9 - r) * C];
  };
  return { pos, W: 8 * C + 2 * M, H: 9 * C + 2 * M };
}

function gridSvg(M, labels, flip) {
  const x = (f) => M + f * C, y = (r) => M + r * C;
  const L = (x1, y1, x2, y2, cls = '') => `<line class="xq-ln ${cls}" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}"/>`;
  let h = `<rect class="xq-frame" x="${M - 9}" y="${M - 9}" width="${8 * C + 18}" height="${9 * C + 18}" rx="3"/>`;
  for (let r = 0; r < 10; r++) h += L(x(0), y(r), x(8), y(r));
  for (let f = 0; f < 9; f++) {
    if (f === 0 || f === 8) h += L(x(f), y(0), x(f), y(9));
    else h += L(x(f), y(0), x(f), y(4)) + L(x(f), y(5), x(f), y(9));
  }
  for (const top of [0, 7]) h += L(x(3), y(top), x(5), y(top + 2)) + L(x(5), y(top), x(3), y(top + 2));
  // Little crosses where the cannons and soldiers start.
  const marks = [[2, 1], [2, 7], [7, 1], [7, 7], [3, 0], [3, 2], [3, 4], [3, 6], [3, 8], [6, 0], [6, 2], [6, 4], [6, 6], [6, 8]];
  for (const [r, f] of marks) {
    const cx = x(f), cy = y(r), d = 5, l = 11;
    for (const sx of [-1, 1]) {
      if ((f === 0 && sx < 0) || (f === 8 && sx > 0)) continue;
      for (const sy of [-1, 1]) {
        h += `<polyline class="xq-ln" points="${cx + sx * (d + l)},${cy + sy * d} ${cx + sx * d},${cy + sy * d} ${cx + sx * d},${cy + sy * (d + l)}"/>`;
      }
    }
  }
  h += `<text class="xq-river" x="${x(2)}" y="${y(4.5)}">楚 河</text><text class="xq-river" x="${x(6)}" y="${y(4.5)}">漢 界</text>`;
  if (labels) {
    for (let f = 0; f < 9; f++) {
      const file = 'abcdefghi'[flip ? 8 - f : f];
      h += `<text class="xq-coord" x="${x(f)}" y="${M - 46}">${file}</text><text class="xq-coord" x="${x(f)}" y="${y(9) + 46}">${file}</text>`;
    }
    for (let r = 0; r < 10; r++) {
      const rank = flip ? r : 9 - r;
      h += `<text class="xq-coord" x="${M - 48}" y="${y(r)}">${rank}</text><text class="xq-coord" x="${x(8) + 48}" y="${y(r)}">${rank}</text>`;
    }
  }
  return h;
}

function pieceSvg(ch, cls = '') {
  return `<g class="xq-pc ${sideOf(ch)} ${cls}">
    <circle class="xq-shadow" cx="1.5" cy="4" r="26"/>
    <circle class="xq-disc" r="26"/><circle class="xq-ring" r="21"/>
    <text class="xq-glyph" y="1">${glyph(ch)}</text></g>`;
}

/**
 * The board as SVG. opts: flip, M (margin), labels, sel, targets (Map sq ->
 * capture?), last, check (sq), anim (animate the last move), taps.
 */
function boardSvg(board, opts = {}) {
  const { flip = false, M = 50, labels = false, sel = null, targets = new Map(), last = null, check = -1, anim = false, taps = false } = opts;
  const { pos, W, H } = geometry(flip, M);
  let h = `<svg class="xq-board" viewBox="0 0 ${W} ${H}" xmlns="http://www.w3.org/2000/svg">`;
  h += `<rect class="xq-wood" x="0" y="0" width="${W}" height="${H}" rx="${M * 0.35}"/>`;
  h += gridSvg(M, labels, flip);

  if (last) {
    const [fx, fy] = pos(last.from);
    const [tx, ty] = pos(last.to);
    h += `<circle class="xq-from" cx="${fx}" cy="${fy}" r="11"/>`;
    h += `<rect class="xq-to" x="${tx - 31}" y="${ty - 31}" width="62" height="62" rx="12"/>`;
    if (anim && last.captured) {
      h += `<g transform="translate(${tx} ${ty})"><g class="xq-gone">${pieceSvg(last.captured)}</g></g>`;
    }
  }

  for (let s = 0; s < 90; s++) {
    const ch = board[s];
    if (ch === '.') continue;
    const [x, y] = pos(s);
    const cls = [s === sel ? 'sel' : '', s === check ? 'check' : '', targets.has(s) ? 'prey' : ''].join(' ');
    let inner = pieceSvg(ch, cls);
    if (anim && last && last.to === s) {
      const [fx, fy] = pos(last.from);
      inner = `<g class="xq-slide" style="--dx:${fx - x}px;--dy:${fy - y}px">${inner}</g>`;
    }
    h += `<g transform="translate(${x} ${y})">${inner}</g>`;
  }

  for (const [s, cap] of targets) {
    const [x, y] = pos(s);
    h += cap ? `<circle class="xq-hit" cx="${x}" cy="${y}" r="30"/>` : `<circle class="xq-dot" cx="${x}" cy="${y}" r="10"/>`;
  }

  if (taps) {
    for (let s = 0; s < 90; s++) {
      const [x, y] = pos(s);
      h += `<rect class="xq-tap" data-s="${s}" x="${x - C / 2}" y="${y - C / 2}" width="${C}" height="${C}"/>`;
    }
  }
  return h + '</svg>';
}

const generalSq = (board, side) => board.indexOf(side === 'red' ? 'K' : 'k');
const toMove = (v) => (v.turn === v.red ? 'red' : 'black');

function lostPieces(str) {
  return [...str].sort((a, b) => ORDER.indexOf(a.toUpperCase()) - ORDER.indexOf(b.toUpperCase()))
    .map((ch) => `<span class="xq-mini ${sideOf(ch)}" title="${pieceName(ch)}">${glyph(ch)}</span>`).join('');
}

function moveText(m) {
  return `<span class="xq-mini ${sideOf(m.piece)}">${glyph(m.piece)}</span>${sqName(m.from)}–${sqName(m.to)}` +
    (m.captured ? ` <span class="xq-x">×</span><span class="xq-mini ${sideOf(m.captured)}">${glyph(m.captured)}</span>` : '') +
    (m.check ? '<span class="xq-plus">+</span>' : '');
}

function resultText(v, name) {
  if (v.reason === 'draw') return { big: '和棋', line: 'Draw agreed' };
  const w = name(v.winner);
  if (v.reason === 'checkmate') return { big: '將死', line: `Checkmate — <b>${w}</b> wins` };
  if (v.reason === 'stalemate') return { big: '困斃', line: `No moves left — <b>${w}</b> wins` };
  return { big: '認輸', line: `${name(v.winner === v.red ? v.black : v.red)} resigns — <b>${w}</b> wins` };
}

// -------------------------------------------------------------------- TV

let tvSeenSeq = 0, tvOver = null;

function renderTV(el, v, { players }) {
  useGameCss('xiangqi');
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const animate = !!v.last && v.last.seq !== tvSeenSeq;
  tvSeenSeq = v.last ? v.last.seq : 0;
  const over = v.phase === 'over';
  const side = toMove(v);
  const check = v.check ? generalSq(v.board, side) : -1;
  // Sounds once per event: the result, a check, a capture.
  if (over) { if (tvOver !== v.round) sound('win'); tvOver = v.round; }
  else if (animate && v.check) sound('alert');
  else if (animate && v.last.captured) sound('card');

  const card = (pid, s) => {
    const active = !over && v.turn === pid;
    const won = over && v.winner === pid;
    const taken = s === 'red' ? v.lost_black : v.lost_red;
    let status = active ? (v.check ? 'In check!' : 'To move') : '';
    if (over) status = won ? 'Winner' : v.reason === 'draw' ? 'Draw' : '';
    if (!over && v.draw_offer === pid) status = 'Offers a draw';
    return `<div class="xq-card ${s} ${active ? 'active' : ''} ${active && v.check ? 'checked' : ''} ${won ? 'won' : ''}">
      <div class="xq-card-head">
        <span class="xq-seal ${s}">${s === 'red' ? '帥' : '將'}</span>
        <div class="xq-who"><b><i style="background:${color(pid)}"></i>${name(pid)}</b><small>${s === 'red' ? 'Red' : 'Black'}</small></div>
        ${status ? `<span class="xq-status">${status}</span>` : ''}
      </div>
      <div class="xq-taken">${taken ? lostPieces(taken) : '<span class="muted">No captures yet</span>'}</div>
    </div>`;
  };

  // The move list: the last few full moves, Red and Black side by side.
  const rows = [];
  for (let i = 0; i < v.moves.length; i += 2) rows.push([i / 2 + 1, v.moves[i], v.moves[i + 1]]);
  const recent = rows.slice(-6);
  const list = recent.length
    ? recent.map(([n, a, b]) => `<div class="xq-row"><span class="xq-n">${n}.</span><span>${moveText(a)}</span><span>${b ? moveText(b) : ''}</span></div>`).join('')
    : '<div class="muted xq-empty">No moves yet</div>';

  let headline;
  if (over) {
    headline = resultText(v, name).line;
  } else if (v.last) {
    const L = v.last;
    headline = `${name(L.by)}: ${pieceName(L.piece)} ${sqName(L.from)} → ${sqName(L.to)}` +
      (L.captured ? `, takes the ${pieceName(L.captured)}` : '');
  } else {
    headline = `<b>${name(v.red)}</b> plays Red and moves first`;
  }

  let stamp = '';
  if (over) {
    const r = resultText(v, name);
    stamp = `<div class="xq-stamp end ${animate ? 'pop' : ''}"><div class="xq-stamp-cjk">${r.big}</div><div class="xq-stamp-line">${r.line}</div></div>`;
  } else if (v.check && animate) {
    stamp = `<div class="xq-stamp check pop fade"><div class="xq-stamp-cjk">將軍</div><div class="xq-stamp-line">Check on ${name(v.turn)}!</div></div>`;
  }

  el.innerHTML = `<div class="xq-tv">
    <div class="xq-boardbox">${boardSvg(v.board, { M: 70, labels: true, last: v.last, check, anim: animate })}${stamp}</div>
    <aside class="xq-side">
      ${card(v.black, 'black')}
      <div class="xq-moment">
        <div class="xq-headline ${animate ? 'fresh' : ''}">${headline}</div>
        ${!over && v.check ? `<div class="xq-checkbar">${name(v.turn)} is in check</div>` : ''}
        <div class="xq-list">${list}</div>
        <div class="xq-hint">${over ? 'Rematch from a phone' : `${name(v.turn)} to move · ${side === 'red' ? 'Red' : 'Black'}`}</div>
      </div>
      ${card(v.red, 'red')}
    </aside>
  </div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { sel: null, seq: -1, buzz: null, turnSeen: null, resign: false, over: null };

/** The last move in words, from this phone's side: "You moved your Horse
 *  b0–c2 · took a Chariot · Check!" */
function lastLine(L, me, name) {
  const mine = L.by === me;
  const bits = [`${mine ? 'You' : name(L.by)} moved ${moveText(L)}`];
  if (L.captured) bits.push(mine ? `took a ${pieceName(L.captured)}` : `took your ${pieceName(L.captured)}`);
  if (L.check) bits.push('<b>Check!</b>');
  const cls = L.captured || L.check ? (mine ? 'good' : 'bad') : '';
  return `<div class="xq-lastline ${cls}">${bits.map((b) => `<span>${b}</span>`).join('')}</div>`;
}

function renderPhone(el, v, ctx) {
  useGameCss('xiangqi');
  const { send, players } = ctx;
  const name = (pid) => esc(players[pid]?.name || '?');
  if (v.spectator) {
    el = freshRoot(el);
    el.innerHTML = `<div class="xq-phone"><p class="muted center">Watching on the main screen.</p>
      ${boardSvg(v.board, { M: 34, last: v.last })}</div>`;
    return;
  }

  const fresh = !!v.last && v.last.seq !== ui.seq;
  if (fresh) { ui.sel = null; ui.resign = false; }
  const anim = fresh && ui.seq !== -1 && v.last.by !== v.me;
  ui.seq = v.last ? v.last.seq : 0;

  // Check buzzes the checked phone; a quick tap says it's your move; the
  // game's end plays a win or lose sound once.
  if (v.phase === 'over') {
    if (ui.buzz !== null && ui.over !== v.round) {
      const won = v.winner === v.me;
      vibrate(won ? 60 : [200, 80, 200, 80, 400], { silent: true });
      sound(v.reason === 'draw' ? 'tick' : won ? 'win' : 'lose');
    }
    ui.over = v.round;
  } else if (ui.buzz !== null && v.buzz > ui.buzz) vibrate([120, 60, 120, 60, 240]);
  else if (v.my_turn && ui.turnSeen !== ui.seq) vibrate(40);
  ui.buzz = v.buzz;
  ui.turnSeen = v.my_turn ? ui.seq : null;

  const mine = v.side;
  const flip = mine === 'black';
  const over = v.phase === 'over';
  const legal = new Map(); // from -> [to]
  for (const [f, t] of v.legal || []) (legal.get(f) || legal.set(f, []).get(f)).push(t);
  if (!v.my_turn || !ownPiece(v.board[ui.sel], mine)) ui.sel = null;
  const targets = new Map((legal.get(ui.sel) || []).map((t) => [t, v.board[t] !== '.']));
  const check = v.check ? generalSq(v.board, toMove(v)) : -1;

  let head, sub;
  if (over) {
    const won = v.winner === v.me;
    head = v.reason === 'draw' ? 'Draw' : won ? 'You win!' : 'You lost';
    sub = resultText(v, name).line;
  } else if (v.my_turn) {
    head = v.check ? 'Check! Save your general' : 'Your move';
    const selCh = ui.sel != null ? v.board[ui.sel] : null;
    sub = selCh
      ? (targets.size ? `${pieceName(selCh)} — tap a lit point` : `Your ${pieceName(selCh)} can't move right now`)
      : 'Tap one of your pieces';
  } else {
    head = `${name(v.opp)} is thinking…`;
    sub = v.last && v.last.by === v.opp && v.last.check ? 'You are in check' : 'Watch the main screen';
  }

  const strip = (pid, side, taken) => `<div class="xq-strip ${side}">
    <span class="xq-seal small ${side}">${side === 'red' ? '帥' : '將'}</span><b>${name(pid)}</b>
    <span class="xq-taken">${lostPieces(taken)}</span></div>`;
  const oppSide = mine === 'red' ? 'black' : 'red';
  const takenBy = (side) => (side === 'red' ? v.lost_black : v.lost_red);

  let foot;
  if (over) {
    foot = `<button class="btn primary" data-a="rematch">Rematch · swap colours</button>`;
  } else if (v.draw_offer && v.draw_offer !== v.me) {
    foot = `<div class="xq-offer">${name(v.opp)} offers a draw</div>
      <div class="xq-row2"><button class="btn" data-a="decline">Decline</button><button class="btn primary" data-a="draw">Accept draw</button></div>`;
  } else {
    foot = `<div class="xq-row2">
      <button class="btn" data-a="draw" ${v.draw_offer === v.me ? 'disabled' : ''}>${v.draw_offer === v.me ? 'Draw offered' : 'Offer draw'}</button>
      <button class="btn ${ui.resign ? 'danger' : ''}" data-a="resign">${ui.resign ? 'Tap again to resign' : 'Resign'}</button></div>`;
  }

  el = freshRoot(el);
  el.innerHTML = `<div class="xq-phone ${v.my_turn ? 'turn' : ''} ${v.my_turn && v.check ? 'checked' : ''}">
    <div class="xq-ph-head"><h2>${head}</h2><p class="muted">${sub}</p></div>
    ${strip(v.opp, oppSide, takenBy(oppSide))}
    <div class="xq-ph-board">${boardSvg(v.board, { flip, M: 34, sel: ui.sel, targets, last: v.last, check, anim, taps: v.my_turn })}</div>
    ${strip(v.me, mine, takenBy(mine))}
    ${v.last ? lastLine(v.last, v.me, name) : ''}
    <div class="xq-foot">${foot}</div>
  </div>`;

  const again = () => renderPhone(el.parentNode, v, ctx);
  onTap(el, '[data-s]', (t) => {
    const s = +t.dataset.s;
    if (ui.sel != null && targets.has(s)) {
      send({ type: 'move', from: ui.sel, to: s });
      ui.sel = null;
      return;
    }
    ui.sel = ownPiece(v.board[s], mine) && s !== ui.sel ? s : null;
    again();
  });
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'resign') {
      if (ui.resign) { ui.resign = false; send({ type: 'resign' }); } else { ui.resign = true; again(); }
      return;
    }
    ui.resign = false;
    if (a === 'draw') send({ type: 'draw' });
    if (a === 'decline') send({ type: 'decline' });
    if (a === 'rematch') { ui.sel = null; send({ type: 'rematch' }); }
  });
}

const ownPiece = (ch, side) => !!ch && ch !== '.' && sideOf(ch) === side;

export default {
  id: 'xiangqi',
  name: 'Xiangqi',
  blurb: 'Chinese chess. Cross the river, trap the general.',
  players: [2, 2],
  renderTV,
  renderPhone,
};
