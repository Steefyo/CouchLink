// Checkers / draughts renderers. The rules live in rust/games/checkers (wasm).
// TV: the big board with White at the bottom. The last move slides along its
// path, taken pieces leave the board one by one, crownings are a big moment.
// Phone: the board from your side. Tap a piece, its destinations light up
// (whole capture sequences, with the path drawn), tap one, then confirm.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const RULES = {
  international: {
    title: 'International',
    sub: 'Dammen · 10×10',
    points: [
      '20 pieces each, White moves first',
      'Men also capture backwards',
      'Kings fly along open diagonals',
      'You must take the most pieces',
      'Draw after 25 king moves each without a capture',
    ],
  },
  english: {
    title: 'English',
    sub: 'Checkers · 8×8',
    points: [
      '12 pieces each, Black moves first',
      'Men move and capture forwards only',
      'Kings step one square any way',
      'Captures are compulsory, pick any',
      'Draw after 40 moves each without progress',
    ],
  },
};

const CROWN = `<svg class="ck-crown" viewBox="0 0 40 40" aria-hidden="true"><path d="M7 28 L5 13 L14 20 L20 9 L26 20 L35 13 L33 28 Z"/><rect x="7" y="29.5" width="26" height="4" rx="1.5"/></svg>`;

const isWhite = (ch) => ch === 'w' || ch === 'W';

function piece(ch, extra = '', style = '') {
  if (!ch || ch === '.') return '';
  const king = ch === 'W' || ch === 'B';
  return `<div class="ck-pc ${isWhite(ch) ? 'w' : 'b'} ${king ? 'king' : ''} ${extra}"${style ? ` style="${style}"` : ''}><i>${king ? CROWN : ''}</i></div>`;
}

/** A disc on its own, for counters and trays. */
const disc = (ch, cls = '') => `<span class="ck-disc ${isWhite(ch) ? 'w' : 'b'} ${ch === 'W' || ch === 'B' ? 'king' : ''} ${cls}">${ch === 'W' || ch === 'B' ? CROWN : ''}</span>`;

/** Screen position of a cell. */
function place(v, cell, flip) {
  const n = v.size, r = Math.floor(cell / n), c = cell % n;
  return flip ? { row: n - 1 - r, col: n - 1 - c } : { row: r, col: c };
}

/**
 * The board. opts: flip, cls, sel (cell), dots (Map cell -> 'move'|'take'),
 * movable (Set), route ({ path, caps, cls }), ghosts ([{cell, ch, delay}]),
 * moved (cell to give the slide animation), crownDelay.
 */
function boardHtml(v, o = {}) {
  const { flip = false, cls = '', sel = null, dots = new Map(), movable = new Set(), route = null, ghosts = [], moved = null } = o;
  const n = v.size;
  const L = v.last;
  const lastCells = new Set(L ? [L.path[0], L.path[L.path.length - 1]] : []);
  const ghostAt = new Map(ghosts.map((g) => [g.cell, g]));
  let h = `<div class="ck-board ${cls}" style="--n:${n}">`;
  for (let row = 0; row < n; row++) {
    for (let col = 0; col < n; col++) {
      const r = flip ? n - 1 - row : row, c = flip ? n - 1 - col : col;
      const cell = r * n + c;
      const dark = (r + c) % 2 === 1;
      if (!dark) { h += '<div class="ck-sq lt"></div>'; continue; }
      let k = 'ck-sq dk';
      if (lastCells.has(cell) && !route?.mine) k += ' last';
      if (cell === sel) k += ' sel';
      if (movable.has(cell)) k += ' can';
      const d = dots.get(cell);
      if (d) k += ` tgt ${d}`;
      const g = ghostAt.get(cell);
      let inner = g ? piece(g.ch, 'gone', `--d:${g.delay}ms`) : piece(v.board[cell], cell === moved ? 'moved' : '');
      h += `<div class="${k}" data-c="${cell}">${inner}</div>`;
    }
  }
  if (route) h += routeSvg(v, route, flip);
  return h + '</div>';
}

/** The path of a move drawn over the board, with crosses on taken pieces. */
function routeSvg(v, { path, caps = [], cls = '', mark = false }, flip) {
  const pts = path.map((c) => place(v, c, flip)).map((p) => `${p.col + 0.5},${p.row + 0.5}`).join(' ');
  const ends = path.slice(1).map((c, i) => {
    const p = place(v, c, flip);
    return `<circle cx="${p.col + 0.5}" cy="${p.row + 0.5}" r="${i === path.length - 2 ? 0.16 : 0.09}"/>`;
  }).join('');
  const xs = mark ? caps.map((c) => {
    const p = place(v, c, flip), x = p.col + 0.5, y = p.row + 0.5, s = 0.2;
    return `<path class="x" d="M${x - s} ${y - s} L${x + s} ${y + s} M${x + s} ${y - s} L${x - s} ${y + s}"/>`;
  }).join('') : '';
  return `<svg class="ck-route ${cls}" viewBox="0 0 ${v.size} ${v.size}" aria-hidden="true">
    <polyline points="${pts}" pathLength="100"/>${ends}${xs}</svg>`;
}

function trayHtml(letters) {
  if (!letters.length) return '<span class="ck-none">Nothing taken yet</span>';
  const kings = [...letters].filter((c) => c === 'W' || c === 'B');
  const men = [...letters].filter((c) => c === 'w' || c === 'b');
  return `<span class="ck-tray">${[...kings, ...men].map((c) => disc(c, 'mini')).join('')}</span>`;
}

function countHtml(counts, white) {
  const ch = white ? 'w' : 'b';
  return `<span class="ck-count">${disc(ch)}<b>${counts[0]}</b>${counts[1] ? `${disc(ch.toUpperCase())}<b>${counts[1]}</b>` : ''}</span>`;
}

const pluralPieces = (k) => `${k} piece${k === 1 ? '' : 's'}`;

function resultText(v, name) {
  const R = v.result;
  if (!R) return '';
  if (!R.winner) return esc(R.text);
  if (R.reason === 'resignation') return `${name(R.winner)} wins by resignation`;
  const loser = v.order.find((p) => p !== R.winner);
  const left = v.pieces[loser === v.white ? 'white' : 'black'];
  return `${name(R.winner)} wins: ${name(loser)} ${left[0] + left[1] ? 'is blocked in' : 'has no pieces left'}`;
}

// -------------------------------------------------------------------- TV

const tv = { seq: null, moves: -1, round: 0 };

function renderTV(el, v, { players }) {
  useGameCss('checkers');
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const fresh = tv.seq !== null && v.seq !== tv.seq && v.round === tv.round;
  const newMove = fresh && v.phase !== 'setup' && v.moves.length > tv.moves;
  tv.seq = v.seq; tv.moves = v.moves.length; tv.round = v.round;

  const L = v.last;
  const hops = L ? L.path.length - 1 : 0;
  const HOP = Math.max(240, Math.min(380, 1300 / Math.max(1, hops)));
  const slide = HOP * hops;

  if (v.phase === 'setup') return tvSetup(el, v, name, color);

  const card = (pid, side) => {
    const white = side === 'white';
    const turn = v.phase === 'play' && v.turn === pid;
    let tag = '';
    if (turn) tag = v.must_take ? '<span class="ck-tag take">Must capture</span>' : '<span class="ck-tag">To move</span>';
    if (v.result) {
      if (v.result.winner === pid) tag = '<span class="ck-tag win">Winner</span>';
      else if (!v.result.winner) tag = '<span class="ck-tag">Draw</span>';
    }
    if (v.draw_offer === pid) tag += '<span class="ck-tag offer">Offers a draw</span>';
    return `<div class="ck-card ${turn ? 'turn' : ''}" style="--pc:${color(pid)}">
      <div class="ck-who">${disc(white ? 'w' : 'b', 'badge')}<div><b>${name(pid)}</b><small>${white ? 'White' : 'Black'}${v.first === side ? ' · opened' : ''}</small></div>
        ${countHtml(v.pieces[side], white)}</div>
      <div class="ck-tags">${tag}</div>
      <div class="ck-took">${trayHtml(v.taken[side])}</div>
    </div>`;
  };

  // Move list: one row per full move, the opening colour first.
  const rows = [];
  for (let i = 0; i < v.moves.length; i += 2) rows.push([i / 2 + 1, v.moves[i], v.moves[i + 1]]);
  const lastIdx = v.moves.length - 1;
  const cell = (m, idx) => (m ? `<span class="${idx === lastIdx ? 'now' : ''}">${esc(m)}</span>` : '<span></span>');
  const list = rows.length
    ? rows.slice(-14).map(([k, a, b]) => `<div class="ck-row"><i>${k}.</i>${cell(a, (k - 1) * 2)}${cell(b, (k - 1) * 2 + 1)}</div>`).join('')
    : `<p class="ck-empty">${v.first === 'white' ? 'White' : 'Black'} opens the game.</p>`;
  const head = `<div class="ck-row head"><i></i><span>${v.first === 'white' ? 'White' : 'Black'}</span><span>${v.first === 'white' ? 'Black' : 'White'}</span></div>`;

  let status;
  if (v.result) status = `<div class="ck-status over">${resultText(v, name)}</div>`;
  else if (L) {
    const what = L.caps.length ? `took ${pluralPieces(L.caps.length)}` : 'moved';
    status = `<div class="ck-status"><span>${name(L.by)} ${what}</span><b class="ck-not ${newMove ? 'pop' : ''}">${esc(L.notation)}</b></div>`;
  } else {
    const opener = v.first === 'white' ? v.white : v.black;
    status = `<div class="ck-status"><span><b>${name(opener)}</b> plays ${v.first === 'white' ? 'White' : 'Black'} and moves first</span></div>`;
  }

  // Taken pieces stay on the board until the moving piece has passed them.
  const ghosts = newMove && L ? L.caps.map((c, i) => ({ cell: c, ch: L.taken[i], delay: Math.round(HOP * (i + 0.75)) })) : [];

  let moment = '';
  if (v.result) {
    const R = v.result;
    const big = R.winner ? (R.reason === 'resignation' ? 'Resigned' : 'Game over') : 'Draw';
    const sub = R.winner ? `<b style="color:${color(R.winner)}">${name(R.winner)}</b> wins` : esc(R.text);
    moment = `<div class="ck-moment over ${fresh ? 'enter' : ''}" style="--d:${newMove ? slide : 0}ms"><div><h2>${big}</h2><p>${sub}</p>${R.winner && R.reason !== 'resignation' ? `<small>${resultText(v, name)}</small>` : ''}</div></div>`;
  } else if (newMove && L.promote) {
    moment = `<div class="ck-moment flash crown" style="--d:${slide}ms"><h2>${CROWN}<span>Crowned!</span></h2><p>${name(L.by)} has a new king</p></div>`;
  } else if (newMove && L.caps.length >= 3) {
    moment = `<div class="ck-moment flash multi" style="--d:${slide}ms"><h2><span>×${L.caps.length}</span></h2><p>${name(L.by)} takes ${pluralPieces(L.caps.length)}</p></div>`;
  }

  const quietLeft = Math.ceil((v.quiet_limit - v.quiet) / 2);
  const foot = `${esc(v.variant_name)} · ${v.size}×${v.size}${v.round > 1 ? ` · game ${v.round}` : ''}${!v.result && v.quiet >= v.quiet_limit - 20 ? ` · <b>draw in ${quietLeft} quiet move${quietLeft === 1 ? '' : 's'}</b>` : ''}`;

  el.innerHTML = `<div class="ck-tv">
    <aside class="ck-side">
      ${card(v.black, 'black')}
      <div class="ck-vs">${v.round > 1 ? `Game ${v.round}` : ''}</div>
      ${card(v.white, 'white')}
    </aside>
    <div class="ck-stage">${boardHtml(v, {
      cls: `tv ${v.size === 8 ? 'eight' : ''}`,
      route: L ? { path: L.path, cls: `${L.by === v.white ? 'w' : 'b'} ${newMove ? 'draw' : ''}` } : null,
      ghosts,
      moved: newMove && L ? L.path[L.path.length - 1] : null,
    })}${moment}</div>
    <aside class="ck-side ck-log">
      ${status}
      <div class="ck-moves">${head}${list}</div>
      <div class="ck-foot">${foot}</div>
    </aside>
  </div>`;

  if (newMove && L) {
    const pc = el.querySelector('.ck-board.tv .ck-pc.moved');
    const pts = L.path.map((c) => place(v, c, false));
    const end = pts[pts.length - 1];
    if (pc && pc.animate) {
      pc.animate(pts.map((p) => ({ transform: `translate(${(p.col - end.col) * 100}%, ${(p.row - end.row) * 100}%) scale(${p === end ? 1 : 1.12})` })),
        { duration: slide, easing: 'ease-in-out', fill: 'backwards' });
    }
    el.querySelector('.ck-route.draw')?.style.setProperty('--slide', `${slide}ms`);
    const crown = pc?.querySelector('.ck-crown');
    if (L.promote && crown) crown.style.setProperty('--d', `${slide}ms`), crown.classList.add('pop');
    if (L.caps.length) setTimeout(() => sound('card'), HOP * 0.75);
    if (L.promote) setTimeout(() => sound('win'), slide);
  }
}

function tvSetup(el, v, name, color) {
  const chooser = name(v.host);
  const R = RULES[v.variant];
  const seat = (pid, side) => `<div class="ck-card" style="--pc:${color(pid)}">
    <div class="ck-who">${disc(side === 'white' ? 'w' : 'b', 'badge')}<div><b>${name(pid)}</b><small>${side === 'white' ? 'White' : 'Black'}${v.first === side ? ' · moves first' : ''}</small></div></div></div>`;
  el.innerHTML = `<div class="ck-tv setup">
    <aside class="ck-side">
      ${seat(v.black, 'black')}
      <div class="ck-vs">${v.round > 1 ? `Game ${v.round}` : 'vs'}</div>
      ${seat(v.white, 'white')}
    </aside>
    <div class="ck-stage">${boardHtml(v, { cls: `tv ${v.size === 8 ? 'eight' : ''}` })}</div>
    <aside class="ck-side ck-log">
      <div class="ck-status"><span>New game</span><b class="ck-not">${esc(R.title)}</b><span>${esc(R.sub)}</span></div>
      <ul class="ck-rules">${R.points.map((p) => `<li>${esc(p)}</li>`).join('')}</ul>
      <div class="ck-foot"><b>${chooser}</b> picks the rules on their phone</div>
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

const ui = { sel: null, pick: null, confirm: false, seq: null, round: 0, buzz: null, turnSeen: null, over: null };

function renderPhone(host, v, ctx) {
  useGameCss('checkers');
  const { send, players } = ctx;
  if (v.spectator) {
    const el = freshRoot(host);
    el.innerHTML = `<div class="ck-phone"><h2>Watching</h2>${boardHtml(v, { cls: 'phone' })}<p class="muted">Follow the game on the main screen.</p></div>`;
    return;
  }
  const name = (pid) => esc(players[pid]?.name || '?');
  const flip = v.color === 'black';
  const mi = v.color === 'white' ? 0 : 1;

  // Buzz when you lose pieces, a tap when it becomes your turn.
  if (ui.buzz !== null && v.round === ui.round && v.buzz[mi] > ui.buzz) vibrate(v.last?.caps.length >= 2 ? [160, 60, 160, 60, 240] : [140, 60, 220]);
  else if (v.my_turn && ui.turnSeen !== v.seq && ui.seq !== null) vibrate(40);
  ui.buzz = v.buzz[mi];
  ui.turnSeen = v.my_turn ? v.seq : null;
  if (v.phase === 'over' && ui.over !== v.round && ui.seq !== null) {
    if (v.result.winner && v.result.winner !== v.me) vibrate([300, 100, 300]);
    ui.over = v.round;
  }
  if (v.seq !== ui.seq) ui.confirm = false;
  if (v.round !== ui.round) { ui.sel = null; ui.pick = null; }
  ui.seq = v.seq; ui.round = v.round;

  if (v.phase === 'setup') return phoneSetup(host, v, ctx, name);

  if (!v.my_turn) { ui.sel = null; ui.pick = null; }
  const byFrom = new Map();
  for (const [i, m] of v.legal.entries()) {
    const f = m.path[0];
    if (!byFrom.has(f)) byFrom.set(f, []);
    byFrom.get(f).push(i);
  }
  // A single piece that can move (a forced capture, say) is picked up for you.
  if (ui.sel == null && byFrom.size === 1) ui.sel = [...byFrom.keys()][0];
  if (ui.sel != null && !byFrom.has(ui.sel)) { ui.sel = null; ui.pick = null; }
  if (ui.pick != null && v.legal[ui.pick]?.path[0] !== ui.sel) ui.pick = null;
  const mine = ui.sel != null ? byFrom.get(ui.sel) : [];
  if (ui.pick == null && mine.length === 1) ui.pick = mine[0];

  const dots = new Map();
  for (const i of mine) {
    const m = v.legal[i];
    dots.set(m.path[m.path.length - 1], m.caps.length ? 'take' : 'move');
  }
  const pick = ui.pick != null ? v.legal[ui.pick] : null;
  const end = (m) => m.path[m.path.length - 1];
  const sameEnd = pick ? mine.filter((i) => end(v.legal[i]) === end(pick)) : [];

  const myCounts = v.pieces[v.color];
  const oppColor = v.color === 'white' ? 'black' : 'white';

  let head, foot = '';
  if (v.result) {
    const R = v.result;
    const won = R.winner === v.me;
    head = `<h2>${R.winner ? (won ? 'You win!' : `${name(R.winner)} wins`) : 'Draw'}</h2>
      <p class="muted">${R.winner ? (R.reason === 'resignation' ? 'By resignation' : won ? `${name(v.opp)} has no moves left` : 'You have no moves left') : esc(R.text)}</p>`;
    foot = `<button class="btn primary" data-a="rematch">Rematch · swap colours</button>`;
  } else {
    const L = v.last;
    if (v.my_turn) head = v.must_take ? '<h2 class="ck-alert">You must capture</h2>' : '<h2>Your move</h2>';
    else head = `<h2>${name(v.opp)} is thinking…</h2>`;
    let sub;
    if (pick) sub = pick.caps.length ? `Takes ${pluralPieces(pick.caps.length)}${pick.promote ? ' and crowns' : ''}` : pick.promote ? 'Reaches the far row: crowned!' : 'Tap Move to play it';
    else if (ui.sel != null) sub = 'Tap a lit square';
    else if (v.my_turn) sub = v.must_take ? 'Captures are compulsory' + (v.variant === 'international' ? ', taking the most pieces' : '') : 'Tap one of your pieces';
    else if (L && L.by === v.opp) sub = L.caps.length ? `They took ${pluralPieces(L.caps.length)} with ${esc(L.notation)}` : `Last move: ${esc(L.notation)}`;
    else sub = `You play ${v.color === 'white' ? 'White' : 'Black'}`;
    head += `<p class="muted">${sub}</p>`;

    if (v.my_turn) {
      const label = pick ? (pick.caps.length ? `Take ${pluralPieces(pick.caps.length)}` : 'Move') : 'Pick a move';
      foot += `<div class="row">
        ${sameEnd.length > 1 ? `<button class="btn" data-a="other">Other route (${sameEnd.indexOf(ui.pick) + 1}/${sameEnd.length})</button>` : ''}
        <button class="btn primary ck-go" data-a="go" ${pick ? '' : 'disabled'}>${label}</button></div>`;
    }
    const offered = v.draw_offer === v.me, incoming = v.draw_offer === v.opp;
    if (incoming) {
      foot += `<div class="ck-offer"><span>${name(v.opp)} offers a draw</span>
        <div class="row"><button class="btn" data-a="decline_draw">Decline</button><button class="btn primary" data-a="accept_draw">Accept draw</button></div></div>`;
    }
    foot += `<div class="row small">
      <button class="btn" data-a="${offered ? 'decline_draw' : 'offer_draw'}">${offered ? 'Withdraw offer' : 'Offer draw'}</button>
      <button class="btn ${ui.confirm ? 'danger' : ''}" data-a="resign">${ui.confirm ? 'Tap again to resign' : 'Resign'}</button></div>`;
  }

  const strip = (pid, side, me) => `<div class="ck-strip ${me ? 'me' : ''}">
    ${disc(side === 'white' ? 'w' : 'b', 'badge')}<b>${me ? 'You' : name(pid)}</b>${countHtml(v.pieces[side], side === 'white')}
    <span class="ck-took">${trayHtml(v.taken[side])}</span></div>`;

  let route = null;
  if (pick) route = { path: pick.path, caps: pick.caps, cls: 'pick', mark: true, mine: true };
  else if (v.last && !v.result) route = { path: v.last.path, cls: 'faint' };

  const el = freshRoot(host);
  el.innerHTML = `<div class="ck-phone ${v.my_turn ? 'myturn' : ''}">
    <div class="ck-head">${head}</div>
    ${strip(v.opp, oppColor, false)}
    ${boardHtml(v, {
      flip, sel: ui.sel, dots, route,
      movable: v.my_turn && ui.sel == null ? new Set(byFrom.keys()) : new Set(),
      cls: `phone ${v.my_turn ? 'live' : ''} ${v.size === 8 ? 'eight' : ''}`,
    })}
    ${strip(v.me, v.color, true)}
    <div class="foot">${foot}</div>
  </div>`;
  void myCounts;

  const again = () => renderPhone(host, v, ctx);
  onTap(el, '.ck-board.live .ck-sq.dk', (sq) => {
    const c = +sq.dataset.c;
    if (ui.sel != null && dots.has(c)) {
      const options = mine.filter((i) => end(v.legal[i]) === c);
      // Tapping the same destination again switches between routes to it.
      const at = options.indexOf(ui.pick);
      ui.pick = options[(at + 1) % options.length];
      ui.confirm = false;
      again();
      return;
    }
    if (byFrom.has(c)) { ui.sel = c === ui.sel && byFrom.size > 1 ? null : c; ui.pick = null; again(); return; }
    if (byFrom.size > 1) { ui.sel = null; ui.pick = null; again(); }
  });
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'other') {
      const at = sameEnd.indexOf(ui.pick);
      ui.pick = sameEnd[(at + 1) % sameEnd.length];
      again();
      return;
    }
    if (a === 'go') {
      if (!pick) return;
      send({ type: 'move', path: pick.path });
      ui.sel = null; ui.pick = null;
      return;
    }
    if (a === 'resign') {
      if (!ui.confirm) { ui.confirm = true; again(); return; }
      ui.confirm = false;
    }
    send({ type: a });
  });
}

function phoneSetup(host, v, { send }, name) {
  const el = freshRoot(host);
  const side = v.color === 'white' ? 'White' : 'Black';
  const first = v.first === v.color;
  const opt = (id) => {
    const R = RULES[id];
    const on = v.variant === id;
    return `<button class="ck-rule ${on ? 'on' : ''}" data-v="${id}" ${v.chooser ? '' : 'disabled'}>
      <span class="ck-mini">${miniBoard(id === 'international' ? 10 : 8)}</span>
      <span class="ck-rt"><b>${R.title}</b><small>${R.sub}</small></span>
      <ul>${R.points.slice(1, 4).map((p) => `<li>${esc(p)}</li>`).join('')}</ul>
    </button>`;
  };
  el.innerHTML = `<div class="ck-phone ck-setup">
    <div class="ck-head"><h2>${v.chooser ? 'Pick the rules' : `${name(v.host)} is picking the rules`}</h2>
      <p class="muted">You play <b>${side}</b> vs ${name(v.opp)}${first ? ' and move first' : ''}</p></div>
    ${opt('international')}
    ${opt('english')}
    <div class="foot">${v.chooser
      ? `<div class="row"><button class="btn" data-a="swap">Swap colours</button><button class="btn primary" data-a="start">Start</button></div>`
      : `<div class="pill">Waiting for ${name(v.host)} to start</div>`}</div>
  </div>`;
  if (!v.chooser) return;
  onTap(el, '[data-v]', (b) => send({ type: 'rules', variant: b.dataset.v }));
  onTap(el, '[data-a]', (b) => send({ type: b.dataset.a }));
}

function miniBoard(n) {
  let s = `<svg viewBox="0 0 ${n} ${n}" aria-hidden="true"><rect width="${n}" height="${n}" class="l"/>`;
  const rows = n === 10 ? 4 : 3;
  for (let r = 0; r < n; r++) {
    for (let c = 0; c < n; c++) {
      if ((r + c) % 2 === 0) continue;
      s += `<rect x="${c}" y="${r}" width="1" height="1" class="d"/>`;
      if (r < rows) s += `<circle cx="${c + 0.5}" cy="${r + 0.5}" r=".36" class="b"/>`;
      else if (r >= n - rows) s += `<circle cx="${c + 0.5}" cy="${r + 0.5}" r=".36" class="w"/>`;
    }
  }
  return s + '</svg>';
}

export default {
  id: 'checkers',
  name: 'Checkers',
  blurb: 'Draughts, international 10×10 or English 8×8. Jump, chain captures and crown your kings.',
  players: [2, 2],
  // Long capture chains slide square by square before the next bot move.
  botDelay: 1700,
  renderTV,
  renderPhone,
};
