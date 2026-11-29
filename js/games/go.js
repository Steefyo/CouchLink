// Go renderers. The rules live in rust/games/go (wasm).
// TV: the big board, the last stone, captures, and the count at the end.
// Phone: the same board; tap near a point, a magnifier shows the exact
// intersection, then confirm. Only legal points can be picked.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const BLACK = 1, WHITE = 2;
const COLS = 'ABCDEFGHJKLMNOPQRST';
const M = 0.95; // board margin around the grid, in grid units
const ptName = (p, n) => COLS[p % n] + (n - Math.floor(p / n));
const colorName = (c) => (c === BLACK ? 'Black' : 'White');
const fmt = (x) => (Number.isInteger(x) ? String(x) : x.toFixed(1));
const BIG_CAPTURE = 3;

function stars(n) {
  const pts = n === 9 ? [2, 6] : n === 13 ? [3, 9] : [3, 9, 15];
  const out = [];
  for (const y of pts) for (const x of pts) out.push(y * n + x);
  if (n !== 19) out.push(((n - 1) / 2) * n + (n - 1) / 2);
  return out;
}

const counting = (v) => v.owner && v.owner.length > 0;

// ---------------------------------------------------------------- the board

let gid = 0;

/** Stone gradients, one set per SVG so hidden SVGs never break another's fill. */
function defs(u) {
  return `<defs>
    <radialGradient id="${u}b" cx="35%" cy="30%" r="70%"><stop offset="0%" style="stop-color:var(--go-b-hi)"/><stop offset="100%" style="stop-color:var(--go-b-lo)"/></radialGradient>
    <radialGradient id="${u}w" cx="35%" cy="30%" r="70%"><stop offset="0%" style="stop-color:var(--go-w-hi)"/><stop offset="100%" style="stop-color:var(--go-w-lo)"/></radialGradient>
  </defs>`;
}

function stone(u, x, y, c, cls = '', style = '') {
  return `<g class="go-st ${cls}" style="--x:${x}px;--y:${y}px;${style}">
    <circle cx="${x + 0.04}" cy="${y + 0.06}" r=".47" class="go-shadow"/>
    <circle cx="${x}" cy="${y}" r=".47" fill="url(#${u}${c === BLACK ? 'b' : 'w'})" class="${c === BLACK ? 'go-sb' : 'go-sw'}"/></g>`;
}

/**
 * The board as an SVG string.
 * o.view    [x, y, w, h] window in grid units (default: the whole board)
 * o.labels  coordinates on the margin
 * o.fresh   animate the last stone and the stones it captured
 * o.reveal  animate the territory markers (final count)
 * o.sel     a point the phone is aiming at; o.me its stone colour
 */
function boardSvg(v, o = {}) {
  const n = v.size;
  const u = 'go' + (++gid);
  const span = n - 1 + 2 * M;
  const vb = o.view || [-M, -M, span, span];
  const xy = (p) => [p % n, Math.floor(p / n)];
  const L = v.last;
  let s = `<svg class="go-svg ${o.cls || ''}" viewBox="${vb.join(' ')}" xmlns="http://www.w3.org/2000/svg">${defs(u)}`;
  s += `<rect x="${-M}" y="${-M}" width="${span}" height="${span}" rx=".25" class="go-wood"/>`;

  let d = '';
  for (let i = 1; i < n - 1; i++) d += `M0 ${i}H${n - 1}M${i} 0V${n - 1}`;
  s += `<path d="${d}" class="go-line" vector-effect="non-scaling-stroke"/>`;
  s += `<rect x="0" y="0" width="${n - 1}" height="${n - 1}" class="go-edge" vector-effect="non-scaling-stroke"/>`;
  for (const p of stars(n)) { const [x, y] = xy(p); s += `<circle cx="${x}" cy="${y}" r="${n === 19 ? 0.11 : 0.12}" class="go-star"/>`; }

  if (o.labels) {
    const fs = n === 19 ? 0.42 : 0.36;
    for (let i = 0; i < n; i++) {
      s += `<text x="${i}" y="${n - 1 + M * 0.62}" font-size="${fs}" class="go-lab">${COLS[i]}</text>`;
      s += `<text x="${-M * 0.55}" y="${i + fs * 0.36}" font-size="${fs}" class="go-lab">${n - i}</text>`;
      if (o.labels === 'all') {
        s += `<text x="${i}" y="${-M * 0.62 + fs * 0.72}" font-size="${fs}" class="go-lab">${COLS[i]}</text>`;
        s += `<text x="${n - 1 + M * 0.55}" y="${i + fs * 0.36}" font-size="${fs}" class="go-lab">${n - i}</text>`;
      }
    }
  }

  const dead = v.dead?.length ? v.dead : null;
  for (let p = 0; p < v.board.length; p++) {
    const c = v.board[p];
    if (!c) continue;
    const [x, y] = xy(p);
    let cls = dead && dead[p] ? 'dead' : '';
    if (o.fresh && L?.kind === 'play' && L.p === p) cls += ' drop';
    s += stone(u, x, y, c, cls);
  }

  // Captured stones fade off the board once.
  if (o.fresh && L?.captured?.length) {
    const c = 3 - L.color;
    L.captured.forEach((p, i) => { const [x, y] = xy(p); s += stone(u, x, y, c, 'gone', `animation-delay:${350 + i * 40}ms`); });
  }

  if (L?.kind === 'play' && L.p != null && v.board[L.p] && !counting(v)) {
    const [x, y] = xy(L.p);
    s += `<circle cx="${x}" cy="${y}" r=".21" class="go-last ${v.board[L.p] === BLACK ? 'on-b' : 'on-w'}"/>`;
  }
  if (v.ko != null && v.phase === 'play') {
    const [x, y] = xy(v.ko);
    s += `<rect x="${x - 0.17}" y="${y - 0.17}" width=".34" height=".34" class="go-ko"/>`;
  }

  if (counting(v)) {
    const marks = [];
    for (let p = 0; p < v.owner.length; p++) {
      const own = v.owner[p];
      if (!own || (v.board[p] && !v.dead[p])) continue;
      marks.push([p, own]);
    }
    marks.forEach(([p, own], i) => {
      const [x, y] = xy(p);
      const delay = o.reveal ? `style="animation-delay:${Math.round(300 + (i / marks.length) * 1600)}ms"` : '';
      s += `<rect x="${x - 0.16}" y="${y - 0.16}" width=".32" height=".32" rx=".04" class="go-terr ${own === BLACK ? 'tb' : 'tw'} ${o.reveal ? 'pop' : ''}" ${delay}/>`;
    });
  }

  if (o.sel != null) {
    const [x, y] = xy(o.sel);
    s += `<path d="M${-M} ${y}H${n - 1 + M}M${x} ${-M}V${n - 1 + M}" class="go-cross" vector-effect="non-scaling-stroke"/>`;
    s += `<g class="go-ghost">${stone(u, x, y, o.me)}</g>`;
    s += `<circle cx="${x}" cy="${y}" r=".56" class="go-ring" vector-effect="non-scaling-stroke"/>`;
  }
  return s + '</svg>';
}

function stoneIcon(c, cls = '') {
  const u = 'gi' + (++gid);
  return `<svg class="go-ic ${cls}" viewBox="-.55 -.55 1.15 1.15">${defs(u)}${stone(u, 0, 0, c)}</svg>`;
}

/** Score lines while counting or at the end. */
function scoreTable(v, name) {
  const s = v.score;
  if (!s) return '';
  const row = (label, b, w) => `<tr><th>${label}</th><td>${b}</td><td>${w}</td></tr>`;
  return `<table class="go-score">
    <thead><tr><th></th><td>${stoneIcon(BLACK)}<span>${name(v.black)}</span></td><td>${stoneIcon(WHITE)}<span>${name(v.white)}</span></td></tr></thead>
    <tbody>
      ${row('Stones', s.black_stones, s.white_stones)}
      ${row('Territory', s.black_territory, s.white_territory)}
      ${row('Komi', '–', fmt(s.komi))}
    </tbody>
    <tfoot>${row('Total', fmt(s.black), fmt(s.white))}</tfoot>
  </table>`;
}

function resultText(v, name) {
  const r = v.result;
  if (!r) return '';
  return r.by === 'resignation'
    ? `${name(r.winner_pid)} wins by resignation`
    : `${name(r.winner_pid)} wins by ${fmt(r.margin)}`;
}

// -------------------------------------------------------------------- TV

const tv = { seq: null, over: null };

function renderTV(el, v, { players }) {
  useGameCss('go');
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');
  const pc = (pid) => colorById(players[pid]?.color).hex;
  const L = v.last;
  const fresh = !!L && L.seq !== tv.seq;
  tv.seq = L?.seq ?? null;
  const overKey = v.phase === 'over' ? `${v.round}` : null;
  const ended = !!overKey && overKey !== tv.over;
  const reveal = ended && !!v.result?.score;
  tv.over = overKey;
  // Sounds once per event: the result, a capture.
  if (ended) sound('win');
  else if (fresh && L?.captured?.length) sound(L.captured.length >= BIG_CAPTURE ? 'alert' : 'card');

  // Headline
  let title, sub = '';
  if (v.phase === 'setup') {
    title = `New game · ${v.size}×${v.size}`;
    sub = 'Pick the board and colours on a phone, then start.';
  } else if (v.phase === 'over') {
    const r = v.result;
    title = `<span class="go-win" style="--pc:${pc(r.winner_pid)}"><b>${name(r.winner_pid)}</b> wins</span>`;
    sub = r.by === 'resignation' ? `${name(v.last?.by)} resigned` : `by ${fmt(r.margin)} points · ${colorName(r.winner)} ${fmt(r.winner === BLACK ? r.score.black : r.score.white)} – ${fmt(r.winner === BLACK ? r.score.white : r.score.black)}`;
  } else if (v.phase === 'scoring') {
    title = 'Counting';
    sub = 'Both passed. Mark dead groups on your phones, then both accept.';
  } else if (L?.kind === 'pass') {
    title = `${name(L.by)} passed`;
    sub = `${name(v.turn)} to play. Another pass ends the game.`;
  } else if (L?.kind === 'play') {
    title = `${name(L.by)} played ${esc(L.name)}`;
    sub = L.captured.length
      ? `and captured ${L.captured.length} stone${L.captured.length === 1 ? '' : 's'}`
      : `${name(v.turn)} to play`;
  } else {
    title = `${name(v.black)} plays first`;
    sub = 'Black moves first. White gets 7.5 komi.';
  }

  const card = (pid, c) => {
    const turn = v.phase === 'play' && v.turn === pid;
    let tag = '';
    if (turn) tag = '<span class="go-tag on">to play</span>';
    else if (v.phase === 'play' && v.passes > 0 && L?.kind === 'pass' && L.by === pid) tag = '<span class="go-tag">passed</span>';
    if (v.phase === 'scoring') tag = v.accepted[c - 1] ? '<span class="go-tag ok">accepted ✓</span>' : '<span class="go-tag">counting…</span>';
    if (v.phase === 'over' && v.result.winner === c) tag = '<span class="go-tag ok">winner</span>';
    return `<div class="go-card ${turn ? 'turn' : ''}" style="--pc:${pc(pid)}">
      ${stoneIcon(c, 'big')}
      <div class="go-who"><b>${name(pid)}</b><small>${colorName(c)}${c === BLACK ? ' · moves first' : ` · komi ${fmt(v.komi)}`}</small></div>
      <div class="go-caps"><b>${v.captures[c - 1]}</b><small>captured</small></div>
      ${tag}
    </div>`;
  };

  let extra = '';
  if (counting(v)) extra = scoreTable(v, name);
  else if (v.phase === 'setup') extra = `<div class="go-note">Area scoring: your stones plus the empty points you surround. Simple ko, no suicide. Two passes in a row end the game.</div>`;

  let burst = '';
  if (fresh && L?.captured?.length >= BIG_CAPTURE) {
    burst = `<div class="go-burst" style="--pc:${pc(L.by)}"><b>+${L.captured.length}</b><span>${name(L.by)} captures ${L.captured.length} stones</span></div>`;
  } else if (reveal) {
    burst = `<div class="go-burst final" style="--pc:${pc(v.result.winner_pid)}"><span>Final count</span><b>${fmt(v.result.score.black)} – ${fmt(v.result.score.white)}</b></div>`;
  }

  const foot = `${v.size}×${v.size} · komi ${fmt(v.komi)} · area scoring${v.moves ? ` · move ${v.moves}` : ''}${v.round > 1 ? ` · game ${v.round}` : ''}`;

  el.innerHTML = `<div class="go-tv">
    <div class="go-board-wrap">${boardSvg(v, { labels: 'all', fresh, reveal, cls: 'tv' })}${burst}</div>
    <aside class="go-side">
      <div class="go-head ${v.phase === 'over' ? 'over' : ''} ${fresh ? 'fresh' : ''}"><h2>${title}</h2><p>${sub}</p></div>
      ${card(v.black, BLACK)}
      ${card(v.white, WHITE)}
      ${extra}
      <div class="go-foot">${foot}</div>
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

const ui = { sel: null, seq: undefined, buzz: null, turnSeen: null, resign: false, over: null };

/** Grid coordinates of a tap on a board SVG. */
function tapUnits(svg, e, v) {
  const r = svg.getBoundingClientRect();
  const vb = svg.viewBox.baseVal;
  return [vb.x + ((e.clientX - r.left) / r.width) * vb.width, vb.y + ((e.clientY - r.top) / r.height) * vb.height];
}

/** The closest point in `points` to a tap, if it is near enough. */
function nearest(points, n, ux, uy, max) {
  let best = null, bd = Infinity;
  for (const p of points) {
    const d = Math.hypot((p % n) - ux, Math.floor(p / n) - uy);
    if (d < bd) { bd = d; best = p; }
  }
  return bd <= max ? best : null;
}

function renderPhone(host, v, ctx) {
  useGameCss('go');
  const { players } = ctx;
  const name = (pid) => esc(players[pid]?.name || '?');
  const L = v.last;

  if (v.spectator) {
    const el = freshRoot(host);
    el.innerHTML = `<div class="go-phone"><p class="muted center">Watching on the main screen.</p><div class="go-pb">${boardSvg(v, { labels: true })}</div></div>`;
    return;
  }

  // Lost stones: buzz, harder for a big capture.
  if (ui.buzz != null && v.buzz > ui.buzz) {
    vibrate(L?.captured?.length >= BIG_CAPTURE ? [120, 60, 120, 60, 260] : [90, 50, 180]);
  }
  ui.buzz = v.buzz;
  if (v.my_turn && ui.turnSeen !== (L?.seq ?? 0)) vibrate(40);
  ui.turnSeen = v.my_turn ? (L?.seq ?? 0) : null;
  if (v.phase === 'over' && ui.over !== v.round) {
    const won = v.result.winner === v.color;
    vibrate(won ? [60, 40, 60, 40, 160] : [300], { silent: true });
    sound(won ? 'win' : 'lose');
    ui.over = v.round;
  }

  // A new move invalidates the aim.
  if ((L?.seq ?? 0) !== ui.seq) { ui.seq = L?.seq ?? 0; ui.sel = null; ui.resign = false; }
  if (ui.sel != null && !v.legal.includes(ui.sel)) ui.sel = null;

  const me = v.color;
  const opp = name(v.opp);
  const head = `<div class="go-me">${stoneIcon(me)}<span>You play <b>${colorName(me)}</b> · vs ${opp}</span></div>`;
  const rerender = () => renderPhone(host, v, ctx);
  const el = freshRoot(host);

  if (v.phase === 'setup') return phoneSetup(el, v, ctx, head, opp);
  if (v.phase === 'scoring' || v.phase === 'over') return phoneCount(el, v, ctx, head, name);

  // ---- playing
  const n = v.size;
  let h2;
  if (v.my_turn) {
    if (L?.kind === 'pass') h2 = `${opp} passed. Your move`;
    else if (L?.kind === 'play' && L.captured.length) h2 = `${opp} captured ${L.captured.length} of yours`;
    else h2 = 'Your move';
  } else {
    // Your own move stays on your phone while they think.
    h2 = L?.by === v.me && L.kind === 'play'
      ? `You played ${esc(L.name)}${L.captured.length ? ` · captured ${L.captured.length} stone${L.captured.length === 1 ? '' : 's'}!` : ''}`
      : `${opp} is thinking…`;
  }

  let hint;
  if (!v.my_turn) hint = L?.kind === 'pass' && L.by === v.me ? 'You passed. One more pass from them ends the game.' : 'Your phone buzzes if you lose stones.';
  else if (ui.sel == null) hint = 'Tap near a point to aim your stone.';
  else hint = n > 9 ? 'Check the magnifier. Tap again or nudge to adjust.' : 'Tap again to adjust, or place it.';

  let loupe = '';
  if (ui.sel != null && n > 9) {
    const x = ui.sel % n, y = Math.floor(ui.sel / n), R = n === 19 ? 2.3 : 2.6;
    const corner = (y < n / 2 ? 'b' : 't') + (x < n / 2 ? 'r' : 'l');
    loupe = `<div class="go-loupe ${corner}">${boardSvg(v, { view: [x - R, y - R, 2 * R, 2 * R], sel: ui.sel, me })}<span>${ptName(ui.sel, n)}</span></div>`;
  }

  let controls;
  if (v.my_turn) {
    const nudge = n > 9 && ui.sel != null
      ? `<div class="go-nudge">${[['l', '←'], ['u', '↑'], ['d', '↓'], ['r', '→']].map(([d, t]) => `<button class="btn" data-nudge="${d}" aria-label="Nudge ${d}">${t}</button>`).join('')}</div>`
      : '';
    controls = `${nudge}<div class="go-row">
      <button class="btn" data-a="pass">Pass</button>
      <button class="btn primary go-place" data-a="place" ${ui.sel == null ? 'disabled' : ''}>${ui.sel == null ? 'Pick a point' : `Place at ${ptName(ui.sel, n)}`}</button>
    </div>`;
  } else {
    controls = `<div class="pill">${L?.kind === 'pass' && L.by === v.me ? `Waiting for ${opp}` : 'Look at the main screen'}</div>`;
  }

  el.innerHTML = `<div class="go-phone">${head}<h2>${h2}</h2>
    <div class="go-pb ${v.my_turn ? 'aim' : ''}">${boardSvg(v, { labels: true, sel: ui.sel, me })}${loupe}</div>
    <p class="go-hint">${hint}</p>
    <div class="go-stats"><span>Captured: you <b>${v.captures[me - 1]}</b></span><span>${opp} <b>${v.captures[2 - me]}</b></span><span>Move ${v.moves + 1}</span></div>
    <div class="go-foot">${controls}</div>
    <button class="link go-resign ${ui.resign ? 'sure' : ''}" data-a="resign">${ui.resign ? 'Tap again to resign' : 'Resign'}</button>
  </div>`;

  if (v.my_turn) {
    const svg = el.querySelector('.go-pb > svg');
    onTap(el, '.go-pb', (_, e) => {
      const [ux, uy] = tapUnits(svg, e, v);
      const p = nearest(v.legal, n, ux, uy, 1.3);
      if (p != null) { ui.sel = p; ui.resign = false; rerender(); }
    });
    onTap(el, '[data-nudge]', (b) => {
      const [dx, dy] = { l: [-1, 0], r: [1, 0], u: [0, -1], d: [0, 1] }[b.dataset.nudge];
      let x = ui.sel % n, y = Math.floor(ui.sel / n);
      for (;;) {
        x += dx; y += dy;
        if (x < 0 || y < 0 || x >= n || y >= n) return;
        if (v.legal.includes(y * n + x)) { ui.sel = y * n + x; rerender(); return; }
      }
    });
  }
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'place' && ui.sel != null) { send(ctx, { type: 'play', p: ui.sel }); ui.sel = null; }
    if (a === 'pass') { ui.sel = null; send(ctx, { type: 'pass' }); }
    if (a === 'resign') {
      if (ui.resign) { ui.resign = false; send(ctx, { type: 'resign' }); } else { ui.resign = true; rerender(); }
    }
  });
}

function send(ctx, a) { ctx.send(a); }

function phoneSetup(el, v, ctx, head, opp) {
  const sizes = [[9, 'Quick'], [13, 'Medium'], [19, 'Full board']];
  const mine = v.color;
  el.innerHTML = `<div class="go-phone">${head}<h2>New game</h2>
    <div class="go-label">Board</div>
    <div class="go-sizes">${sizes.map(([s, t]) => `<button class="go-size ${v.size === s ? 'on' : ''}" data-size="${s}"><b>${s}×${s}</b><small>${t}</small></button>`).join('')}</div>
    <div class="go-label">Colours</div>
    <div class="go-colours">
      <div>${stoneIcon(mine)}<span><span><b>You</b> play ${colorName(mine)}</span><small>${mine === BLACK ? 'moves first' : 'gets 7.5 komi'}</small></span></div>
      <div>${stoneIcon(3 - mine)}<span><span><b>${opp}</b> plays ${colorName(3 - mine)}</span><small>${mine === BLACK ? 'gets 7.5 komi' : 'moves first'}</small></span></div>
      <button class="btn" data-a="swap">Swap colours</button>
    </div>
    <p class="go-hint">Either phone can change these. The main screen shows the board.</p>
    <div class="go-foot"><button class="btn primary" data-a="start">Start ${v.size}×${v.size} game</button></div>
  </div>`;
  onTap(el, '[data-size]', (b) => send(ctx, { type: 'size', size: +b.dataset.size }));
  onTap(el, '[data-a]', (b) => send(ctx, { type: b.dataset.a }));
}

function phoneCount(el, v, ctx, head, name) {
  const me = v.color, n = v.size;
  const over = v.phase === 'over';
  const s = v.score;
  let h2, sub;
  if (over) {
    const won = v.result.winner === me;
    h2 = won ? 'You win!' : `${name(v.result.winner_pid)} wins`;
    sub = v.result.by === 'resignation'
      ? (won ? `${name(v.opp)} resigned.` : 'You resigned.')
      : `by ${fmt(v.result.margin)} points`;
  } else {
    h2 = 'Counting';
    sub = 'Tap a group to mark it dead or alive. The computer has guessed already.';
  }
  let lead = '';
  if (s && !over) {
    const diff = s.black - s.white;
    lead = `<div class="go-lead">${diff > 0 ? 'Black' : 'White'} leads by <b>${fmt(Math.abs(diff))}</b></div>`;
  }
  const oppAccepted = v.accepted[2 - me], iAccepted = v.accepted[me - 1];
  const foot = over
    ? `<button class="btn primary" data-a="rematch">Rematch · you play ${colorName(3 - me)}</button>`
    : `<div class="go-row"><button class="btn" data-a="resume">Resume play</button>
        <button class="btn primary" data-a="accept" ${iAccepted ? 'disabled' : ''}>${iAccepted ? 'Accepted ✓' : 'Accept count'}</button></div>
       <p class="go-hint">${oppAccepted ? `${name(v.opp)} has accepted.` : iAccepted ? `Waiting for ${name(v.opp)}…` : 'Both players accept to finish.'}</p>`;

  el.innerHTML = `<div class="go-phone">${head}<h2>${h2}</h2><p class="go-hint">${sub}</p>
    <div class="go-pb ${over ? '' : 'mark'}">${boardSvg(v, { labels: true })}</div>
    ${lead}${s ? scoreTable(v, name) : ''}
    <div class="go-foot">${foot}</div>
  </div>`;

  if (!over) {
    const svg = el.querySelector('.go-pb > svg');
    const stones = [];
    v.board.forEach((c, p) => { if (c) stones.push(p); });
    onTap(el, '.go-pb', (_, e) => {
      const [ux, uy] = tapUnits(svg, e, v);
      const p = nearest(stones, n, ux, uy, 0.9);
      if (p != null) send(ctx, { type: 'toggle', p });
    });
  }
  onTap(el, '[data-a]', (b) => send(ctx, { type: b.dataset.a }));
}

export default {
  id: 'go',
  name: 'Go',
  blurb: 'Surround territory on the big board. Place stones from your phone.',
  players: [2, 2],
  renderTV,
  renderPhone,
};
