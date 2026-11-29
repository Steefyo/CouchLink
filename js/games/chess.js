// Chess renderers. The rules live in rust/games/chess (wasm).
// TV: the big board with White at the bottom, the last move, captured
// pieces and the move list. Check and checkmate play out on the board.
// Phone: the board from your side. Tap a piece, its legal targets light up,
// tap a target to move (with a picker when a pawn promotes).

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

// Filled glyphs for both colours, as in the original; U+FE0E keeps them text, not emoji.
const GLYPH = { k: '♚', q: '♛', r: '♜', b: '♝', n: '♞', p: '♟' };
const NAMES = { q: 'Queen', r: 'Rook', b: 'Bishop', n: 'Knight' };
const NAMESFULL = { ...NAMES, k: 'King', p: 'Pawn' };
const FILES = 'abcdefgh';
const sqName = (s) => FILES[s & 7] + ((s >> 3) + 1);

const isWhite = (ch) => ch !== '.' && ch === ch.toUpperCase();

function piece(ch, extra = '') {
  if (!ch || ch === '.') return '';
  const k = ch.toLowerCase();
  return `<svg class="ch-pc ${isWhite(ch) ? 'w' : 'b'} ${extra}" viewBox="0 0 100 100" aria-label="${isWhite(ch) ? 'white' : 'black'} ${k}">
    <text x="50" y="52">${GLYPH[k]}&#xFE0E;</text></svg>`;
}

/** Squares in screen order, top-left first, from White's or Black's side. */
function squares(flip) {
  const out = [];
  for (let row = 0; row < 8; row++) {
    for (let col = 0; col < 8; col++) {
      const r = flip ? row : 7 - row, f = flip ? 7 - col : col;
      out.push({ s: r * 8 + f, row, col, r, f });
    }
  }
  return out;
}

/**
 * The board. opts: flip, sel, targets (Map sq -> 'move'|'take'), slide
 * (animate the last move), cls.
 */
function boardHtml(v, { flip = false, sel = null, targets = new Map(), slide = false, cls = '' } = {}) {
  const L = v.last;
  const moved = new Map(); // destination square -> [dCol, dRow] it came from
  if (slide && L) {
    const delta = (from, to) => {
      const c = (s) => (flip ? 7 - (s & 7) : s & 7), r = (s) => (flip ? s >> 3 : 7 - (s >> 3));
      return [c(from) - c(to), r(from) - r(to)];
    };
    moved.set(L.to, delta(L.from, L.to));
    if (L.rook) moved.set(L.rook[1], delta(L.rook[0], L.rook[1]));
  }
  let h = `<div class="ch-board ${cls}">`;
  for (const q of squares(flip)) {
    const ch = v.board[q.s];
    const dark = (q.r + q.f) % 2 === 0;
    let c = dark ? 'dk' : 'lt';
    if (L && (q.s === L.from || q.s === L.to)) c += ' last';
    if (q.s === sel) c += ' sel';
    if (v.check && q.s === v.check_sq) c += ' check';
    const t = targets.get(q.s);
    if (t) c += ` tgt ${t}`;
    let inner = '';
    if (q.col === 0) inner += `<span class="ch-rk">${q.r + 1}</span>`;
    if (q.row === 7) inner += `<span class="ch-fl">${FILES[q.f]}</span>`;
    const m = moved.get(q.s);
    inner += piece(ch, m ? 'slide' : '').replace('<svg ', m ? `<svg style="--dx:${m[0]};--dy:${m[1]}" ` : '<svg ');
    h += `<div class="ch-sq ${c}" data-s="${q.s}">${inner}</div>`;
  }
  return h + '</div>';
}

function capturedHtml(letters, { lead = 0 } = {}) {
  const pcs = [...letters].map((ch) => piece(ch, 'mini')).join('');
  return `<div class="ch-caps">${pcs ? `<span class="ch-capbox">${pcs}</span>` : '<span class="ch-none">No captures</span>'}${lead > 0 ? `<b class="ch-lead">+${lead}</b>` : ''}</div>`;
}

function resultLine(v, name) {
  const R = v.result;
  if (!R) return '';
  if (R.winner) return `${name(R.winner)} wins ${esc(R.text)}`;
  return esc(R.text);
}

// -------------------------------------------------------------------- TV

const tv = { seq: null, moves: -1, round: 0, over: null };

function renderTV(el, v, { players }) {
  useGameCss('chess');
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const fresh = tv.seq !== null && v.seq !== tv.seq && v.round === tv.round;
  const newMove = fresh && v.moves.length > tv.moves;
  tv.seq = v.seq; tv.moves = v.moves.length; tv.round = v.round;
  // Sounds once per event: the result, a check, a capture.
  if (v.result) { if (fresh && tv.over !== v.round) sound('win'); tv.over = v.round; }
  else if (newMove && v.check) sound('alert');
  else if (newMove && v.last?.captured) sound('card');

  const card = (pid, side) => {
    const white = side === 'white';
    const turn = v.phase === 'play' && v.turn === pid;
    const caps = white ? v.captured.white : v.captured.black;
    const lead = white ? v.material : -v.material;
    let tag = '';
    if (v.phase === 'play' && turn) tag = v.check ? '<span class="ch-tag check">Check</span>' : '<span class="ch-tag">To move</span>';
    if (v.result) {
      if (v.result.winner === pid) tag = '<span class="ch-tag win">Winner</span>';
      else if (!v.result.winner) tag = '<span class="ch-tag">Draw</span>';
    }
    if (v.draw_offer === pid) tag += '<span class="ch-tag offer">Offers a draw</span>';
    return `<div class="ch-card ${turn ? 'turn' : ''}" style="--pc:${color(pid)}">
      <div class="ch-who"><span class="ch-tile">${piece(white ? 'K' : 'k', 'badge')}</span><div><b>${name(pid)}</b><small>${white ? 'White' : 'Black'}</small></div></div>
      <div class="ch-tags">${tag}</div>
      ${capturedHtml(caps, { lead })}
    </div>`;
  };

  // Move list, two half-moves per row, newest at the bottom.
  const rows = [];
  for (let i = 0; i < v.moves.length; i += 2) rows.push([i / 2 + 1, v.moves[i], v.moves[i + 1]]);
  const shown = rows.slice(-15);
  const lastIdx = v.moves.length - 1;
  const cell = (san, idx) => (san ? `<span class="${idx === lastIdx ? 'now' : ''}">${esc(san)}</span>` : '<span></span>');
  const list = shown.length
    ? shown.map(([n, w, b]) => `<div class="ch-row"><i>${n}.</i>${cell(w, (n - 1) * 2)}${cell(b, (n - 1) * 2 + 1)}</div>`).join('')
    : '<p class="ch-empty">White opens the game.</p>';

  let status;
  if (v.result) status = `<div class="ch-status over">${resultLine(v, name)}</div>`;
  else if (v.last) {
    status = `<div class="ch-status"><span>${name(v.last.by)} played</span><b class="ch-san ${newMove ? 'pop' : ''}">${esc(v.last.san)}</b></div>`;
  } else status = `<div class="ch-status"><span><b>${name(v.white)}</b> has White and moves first</span></div>`;

  // The big moments, laid over the board.
  let moment = '';
  if (v.result) {
    const R = v.result;
    const big = R.reason === 'checkmate' ? 'Checkmate' : R.reason === 'resignation' ? 'Resigned' : 'Draw';
    const sub = R.winner ? `<b style="color:${color(R.winner)}">${name(R.winner)}</b> wins ${esc(R.text)}` : esc(R.text);
    moment = `<div class="ch-moment over ${fresh ? 'enter' : ''}"><div><h2>${big}</h2><p>${sub}</p></div></div>`;
  } else if (v.check && newMove) {
    moment = `<div class="ch-moment flash"><h2>Check!</h2></div>`;
  }

  el.innerHTML = `<div class="ch-tv">
    <aside class="ch-side">
      ${card(v.black, 'black')}
      <div class="ch-vs">${v.round > 1 ? `Game ${v.round}` : ''}</div>
      ${card(v.white, 'white')}
    </aside>
    <div class="ch-stage">${boardHtml(v, { slide: newMove, cls: 'tv' })}${moment}</div>
    <aside class="ch-side ch-log">
      ${status}
      <div class="ch-moves">${list}</div>
      <div class="ch-foot">Move ${v.fullmove}${v.halfmove >= 60 && !v.result ? ` · ${Math.max(0, 50 - Math.floor(v.halfmove / 2))} moves to the fifty-move draw` : ''}</div>
    </aside>
  </div>`;
}

// ------------------------------------------------------------------ phone

/** The last move and what it did, from this phone's side: "You played
 *  Nxe5 · took a Pawn · Check!" or "Ann played Qxd4 · took your Knight". */
function lastLine(L, me, name) {
  const mine = L.by === me;
  const bits = [];
  const what = (ch) => NAMESFULL[ch.toLowerCase()];
  if (L.captured) bits.push(mine ? `took a ${what(L.captured)}` : `took your ${what(L.captured)}`);
  if (L.castle) bits.push('castled');
  if (L.promo) bits.push(`promoted to a ${what(L.promo)}`);
  if (L.mate) bits.push('<b>Checkmate!</b>');
  else if (L.check) bits.push('<b>Check!</b>');
  const cls = L.mate || L.check || L.captured ? (mine ? 'good' : 'bad') : '';
  return `<p class="ch-last ${cls}"><span>${mine ? 'You' : name(L.by)} played <b>${esc(L.san)}</b></span>${bits.map((b) => `<span>${b}</span>`).join('')}</p>`;
}

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { sel: null, promo: null, confirm: false, seq: null, round: 0, over: null };

function renderPhone(el, v, ctx) {
  useGameCss('chess');
  const { send, players } = ctx;
  if (v.spectator) {
    el = freshRoot(el);
    el.innerHTML = `<div class="ch-phone"><h2>Watching</h2>${boardHtml(v, { cls: 'phone' })}<p class="muted">Follow the game on the main screen.</p></div>`;
    return;
  }
  const name = (pid) => esc(players[pid]?.name || '?');
  const flip = v.color === 'black';

  // Buzz: a short tap when it becomes your turn, a strong one when you are in
  // check; the game's end plays a win or lose sound.
  const freshSeq = v.seq !== ui.seq;
  if (ui.seq !== null && v.seq !== ui.seq) {
    const L = v.last;
    const movedNow = L && L.by === v.opp && v.round === ui.round;
    if (v.result) {
      if (v.round === ui.round && ui.over !== v.round) {
        const lost = v.result.winner === v.opp;
        vibrate(lost ? [300, 100, 300, 100, 500] : 60, { silent: true });
        sound(v.result.winner === v.me ? 'win' : lost ? 'lose' : 'tick');
      }
      ui.over = v.round;
    } else if (movedNow && L.check) vibrate([200, 80, 200]);
    else if (movedNow) vibrate(40);
    else if (v.draw_offer === v.opp) vibrate([60, 60, 60]);
  }
  if (v.seq !== ui.seq) { ui.confirm = false; }
  if (v.round !== ui.round) { ui.sel = null; ui.promo = null; }
  ui.seq = v.seq; ui.round = v.round;
  if (!v.my_turn) { ui.sel = null; ui.promo = null; }

  const fromSq = new Map(); // from -> [{to, promo}]
  for (const m of v.legal) {
    if (!fromSq.has(m.from)) fromSq.set(m.from, []);
    fromSq.get(m.from).push(m);
  }
  if (ui.sel != null && !fromSq.has(ui.sel)) ui.sel = null;
  const targets = new Map();
  for (const m of fromSq.get(ui.sel) || []) targets.set(m.to, v.board[m.to] !== '.' ? 'take' : 'move');
  // En passant lands on an empty square but takes.
  if (ui.sel != null && v.board[ui.sel].toLowerCase() === 'p') {
    for (const m of fromSq.get(ui.sel)) if ((m.from & 7) !== (m.to & 7)) targets.set(m.to, 'take');
  }

  const myCaps = v.color === 'white' ? v.captured.white : v.captured.black;
  const oppCaps = v.color === 'white' ? v.captured.black : v.captured.white;
  const myLead = v.color === 'white' ? v.material : -v.material;

  let head, foot;
  if (v.result) {
    const R = v.result;
    const won = R.winner === v.me;
    head = `<h2>${R.winner ? (won ? 'You win!' : `${name(R.winner)} wins`) : 'Draw'}</h2>
      <p class="muted">${R.winner ? esc(R.text[0].toUpperCase() + R.text.slice(1)) : esc(R.text)}</p>`;
    foot = `<button class="btn primary" data-a="rematch">Rematch · swap colours</button>`;
  } else {
    const L = v.last;
    if (v.my_turn) {
      head = v.check ? `<h2 class="${freshSeq ? 'ch-alert' : 'ch-check'}">Check! Your move</h2>` : `<h2>Your move</h2>`;
    } else {
      head = `<h2>${name(v.opp)} is thinking…</h2>`;
    }
    const sub = ui.sel != null
      ? `${NAMESFULL[v.board[ui.sel].toLowerCase()]} on ${sqName(ui.sel)} · tap a lit square`
      : L ? '' : `You play ${v.color === 'white' ? 'White and move first' : 'Black'}`;
    if (sub) head += `<p class="muted">${sub}</p>`;
    else if (L) head += lastLine(L, v.me, name);
    const offered = v.draw_offer === v.me, incoming = v.draw_offer === v.opp;
    foot = incoming
      ? `<div class="ch-offer"><span>${name(v.opp)} offers a draw</span>
          <div class="row"><button class="btn" data-a="decline_draw">Decline</button><button class="btn primary" data-a="accept_draw">Accept draw</button></div></div>`
      : '';
    foot += `<div class="row">
      <button class="btn" data-a="${offered ? 'decline_draw' : 'offer_draw'}">${offered ? 'Withdraw offer' : 'Offer draw'}</button>
      <button class="btn ${ui.confirm ? 'danger' : ''}" data-a="resign">${ui.confirm ? 'Tap again to resign' : 'Resign'}</button></div>`;
  }

  const strip = (pid, caps, lead, me) => `<div class="ch-strip ${me ? 'me' : ''}">
    <span class="ch-tile">${piece((pid === v.white) ? 'K' : 'k', 'badge')}</span><b>${me ? 'You' : name(pid)}</b>${capturedHtml(caps, { lead })}</div>`;

  let picker = '';
  if (ui.promo) {
    const white = v.color === 'white';
    picker = `<div class="sheet ch-sheet"><div class="sheet-card">
      <h3>Promote to…</h3>
      <div class="ch-promos">${['q', 'r', 'b', 'n'].map((k) => `<button class="ch-promo" data-promo="${k}">
        ${piece(white ? k.toUpperCase() : k)}<span>${NAMES[k]}</span></button>`).join('')}</div>
      <button class="btn ghost" data-a="cancel">Cancel</button></div></div>`;
  }

  el = freshRoot(el);
  el.innerHTML = `<div class="ch-phone ${v.my_turn ? 'myturn' : ''}">
    <div class="ch-head">${head}</div>
    ${strip(v.opp, oppCaps, -myLead, false)}
    ${boardHtml(v, { flip, sel: ui.sel, targets, cls: `phone ${v.my_turn ? 'live' : ''}` })}
    ${strip(v.me, myCaps, myLead, true)}
    <div class="foot">${foot}</div>
    ${picker}
  </div>`;

  const again = () => renderPhone(el.parentNode, v, ctx);
  onTap(el, '.ch-board.live .ch-sq', (sq) => {
    const s = +sq.dataset.s;
    if (ui.sel != null && targets.has(s)) {
      const m = fromSq.get(ui.sel).find((x) => x.to === s);
      if (m.promo) { ui.promo = { from: ui.sel, to: s }; again(); return; }
      send({ type: 'move', from: ui.sel, to: s });
      ui.sel = null;
      return;
    }
    ui.sel = fromSq.has(s) && s !== ui.sel ? s : null;
    again();
  });
  onTap(el, '[data-promo]', (b) => {
    if (!ui.promo) return;
    send({ type: 'move', from: ui.promo.from, to: ui.promo.to, promo: b.dataset.promo });
    ui.promo = null; ui.sel = null;
  });
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'cancel') { ui.promo = null; again(); return; }
    if (a === 'resign') {
      if (!ui.confirm) { ui.confirm = true; again(); return; }
      ui.confirm = false;
    }
    send({ type: a });
  });
}

export default {
  id: 'chess',
  name: 'Chess',
  blurb: 'The classic. Your phone shows the board from your side.',
  players: [2, 2],
  renderTV,
  renderPhone,
};
