// Dominoes renderers. The rules live in rust/games/dominoes (wasm).
// TV: the line of play with its two numbered open ends, tile counts, scores
// and the boneyard. Phone: your tiles, which ends each one fits, draw / pass.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

// ------------------------------------------------------------- tile drawing

// Pip spots on one half, in units of a quarter of the half, for 0..6.
const PIPS = [
  [], [[0, 0]], [[-1, -1], [1, 1]], [[-1, -1], [0, 0], [1, 1]],
  [[-1, -1], [1, -1], [-1, 1], [1, 1]], [[-1, -1], [1, -1], [0, 0], [-1, 1], [1, 1]],
  [[-1, -1], [-1, 0], [-1, 1], [1, -1], [1, 0], [1, 1]],
];

const f = (n) => Math.round(n * 100) / 100;

function halfPips(cx, n, S) {
  const off = S * 0.25, r = S * 0.085;
  return PIPS[n].map(([dx, dy]) => `<circle cx="${f(cx + dx * off)}" cy="${f(dy * off)}" r="${f(r)}" class="dm-p${n}"/>`).join('');
}

/** A horizontal tile a|b centred on 0,0: 2S long, S high. */
function tileG(a, b, S) {
  const i = Math.max(1, S * 0.03);
  return `<rect class="dm-face" x="${f(-S + i)}" y="${f(-S / 2 + i)}" width="${f(2 * S - 2 * i)}" height="${f(S - 2 * i)}" rx="${f(S * 0.16)}"/>
    <line class="dm-mid" x1="0" y1="${f(-S * 0.32)}" x2="0" y2="${f(S * 0.32)}" stroke-width="${f(Math.max(1, S * 0.035))}"/>
    ${halfPips(-S / 2, a, S)}${halfPips(S / 2, b, S)}`;
}

/** A standalone tile as an <svg>, for phones and the end-of-hand reveal. */
function tileSvg(a, b, { cls = '', vertical = false } = {}) {
  const S = 40;
  const vb = vertical ? `${-S / 2} ${-S} ${S} ${2 * S}` : `${-S} ${-S / 2} ${2 * S} ${S}`;
  return `<svg class="dm-tile ${cls}" viewBox="${vb}" aria-hidden="true"><g ${vertical ? 'transform="rotate(90)"' : ''}>${tileG(a, b, S)}</g></svg>`;
}

/** One half of a tile, to show an open end's value. */
function halfSvg(n, cls = '') {
  const S = 40;
  return `<svg class="dm-half ${cls}" viewBox="${-S / 2} ${-S / 2} ${S} ${S}" aria-hidden="true">
    <rect class="dm-face" x="${-S / 2 + 1}" y="${-S / 2 + 1}" width="${S - 2}" height="${S - 2}" rx="${S * 0.18}"/>${halfPips(0, n, S)}</svg>`;
}

const tileName = (a, b) => `${a}·${b}`;

// ------------------------------------------------------------ line layout

/**
 * Lays the line out as a snake inside W x H: left to right, then right to
 * left on the next row, and so on. items: { w } in half-tile units (2 for a
 * tile or a ghost, 1 for a crosswise double). Returns the size S of a half
 * tile and each item's centre, plus the row turns.
 */
function snake(items, W, H) {
  let best = null;
  // 66px at 1280×720; the main screen's rem grows with the window, so does the largest tile.
  const rem = parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
  for (let S = Math.round(66 * rem / 16); S >= 12; S -= 1) {
    const gap = S * 0.1, maxW = W - S * 2.6, rowH = S * 2.3;
    const rows = [[]];
    let rowW = 0;
    for (const it of items) {
      const w = it.w * S;
      if (rows[rows.length - 1].length && rowW + gap + w > maxW) { rows.push([]); rowW = 0; }
      rowW += (rowW ? gap : 0) + w;
      rows[rows.length - 1].push(it);
    }
    best = { S, gap, rowH, rows };
    if (rows.length * rowH <= H) break;
  }
  const { S, gap, rowH, rows } = best;
  const widths = rows.map((r) => r.reduce((s, it) => s + it.w * S, 0) + gap * (r.length - 1));
  const blockW = Math.max(...widths);
  const x0 = (W - blockW) / 2;
  const top = (H - rows.length * rowH) / 2 + rowH / 2;
  const out = [];
  const turns = [];
  rows.forEach((row, r) => {
    const rtl = r % 2 === 1;
    // A single row is centred; in a snake every row hugs its turn.
    let x = rows.length === 1 ? (W - widths[0]) / 2 : rtl ? x0 + blockW : x0;
    const cy = top + r * rowH;
    for (const it of row) {
      const w = it.w * S;
      const cx = rtl ? x - w / 2 : x + w / 2;
      out.push({ ...it, cx, cy, rtl });
      x += rtl ? -(w + gap) : w + gap;
    }
    if (r < rows.length - 1) turns.push({ x: rtl ? x0 - S * 0.15 : x0 + blockW + S * 0.15, y1: cy, y2: cy + rowH, side: rtl ? -1 : 1, rx: S * 0.8 });
  });
  return { S, items: out, turns };
}

function lineSvg(v, W, H, { fresh }) {
  const playing = v.phase === 'play';
  const items = [];
  const newest = v.line.reduce((m, t) => Math.max(m, t.n), 0);
  if (!v.line.length) {
    if (playing) items.push({ ghost: 0, w: 2, opening: true });
  } else {
    if (playing) items.push({ ghost: 1, w: 2 });
    for (const t of v.line) items.push({ t, w: t.a === t.b ? 1 : 2 });
    if (playing) items.push({ ghost: 2, w: 2 });
  }
  const { S, items: laid, turns } = snake(items, W, H);
  let g = '';
  for (const tn of turns) {
    const r = (tn.y2 - tn.y1) / 2;
    g += `<path class="dm-turn" d="M ${f(tn.x)} ${f(tn.y1)} a ${f(tn.rx)} ${f(r)} 0 0 ${tn.side > 0 ? 1 : 0} 0 ${f(2 * r)}"/>`;
  }
  for (const it of laid) {
    const at = `translate(${f(it.cx)} ${f(it.cy)})`;
    if (it.ghost != null) {
      const label = it.opening ? '' : it.ghost;
      g += `<g transform="${at}" class="dm-ghost ${it.opening ? 'open' : ''}">
        <rect x="${f(-S + 3)}" y="${f(-S / 2 + 3)}" width="${f(2 * S - 6)}" height="${f(S - 6)}" rx="${f(S * 0.16)}"/>
        ${label ? `<circle r="${f(S * 0.34)}"/><text y="${f(S * 0.13)}" font-size="${f(S * 0.4)}">${label}</text>` : ''}</g>`;
      continue;
    }
    const t = it.t;
    const dbl = t.a === t.b;
    // Right-to-left rows are read backwards, so the halves swap.
    const [a, b] = it.rtl ? [t.b, t.a] : [t.a, t.b];
    const isNew = t.n === newest && v.last?.kind === 'play';
    g += `<g transform="${at}${dbl ? ' rotate(90)' : ''}"><g class="dm-placed ${isNew ? 'newest' : ''} ${isNew && fresh ? 'drop' : ''}">${tileG(a, b, S)}</g></g>`;
  }
  return `<svg class="dm-line" viewBox="0 0 ${f(W)} ${f(H)}" width="${f(W)}" height="${f(H)}" role="img" aria-label="Line of play, ${v.line.length} tiles">${g}</svg>`;
}

// -------------------------------------------------------------------- TV

let tvSeen = -1;
let tvLast = null;
let tvHooked = false;

// The line is laid out to the measured size of the felt, so lay it out again
// once the stylesheet has loaded and whenever the window changes size.
function relayoutLater(args) {
  tvLast = args;
  const again = () => { if (tvLast && tvLast[0].isConnected) renderTV(...tvLast); };
  const link = [...document.querySelectorAll('link[rel=stylesheet]')].find((l) => l.href.endsWith('/css/games/dominoes.css'));
  if (link && !link.sheet && !link.dataset.dmWait) {
    link.dataset.dmWait = '1';
    link.addEventListener('load', again, { once: true });
  }
  if (!tvHooked) { tvHooked = true; addEventListener('resize', again); }
}

function renderTV(el, v, ctx) {
  useGameCss('dominoes');
  relayoutLater([el, v, ctx]);
  const { players } = ctx;
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const fresh = v.seq !== tvSeen;
  const first = tvSeen === -1;
  tvSeen = v.seq;
  const L = v.last;
  const O = v.outcome;
  if (fresh && !first) {
    if (v.phase === 'over' && O) sound(O.kind === 'out' ? 'win' : 'alert');
    else if (L?.kind === 'play') sound('card');
    else if (L?.kind === 'draw') sound('tick');
  }

  let banner;
  if (v.phase === 'over') {
    banner = O.kind === 'out' ? `<b style="color:${color(O.winner)}">${name(O.winner)}</b> went out` : 'The line is blocked';
  } else if (!v.line.length) {
    banner = `<b style="color:${color(v.turn)}">${name(v.turn)}</b> opens with any tile`;
  } else {
    banner = `<b style="color:${color(v.turn)}">${name(v.turn)}</b>'s turn`;
  }

  let lastMove = '<span class="muted">No moves yet</span>';
  if (L) {
    if (L.kind === 'play') {
      const where = L.end == null ? 'to open' : `on end ${L.end + 1}`;
      lastMove = `${name(L.by)} played <span class="dm-tag">${tileName(L.tile[0], L.tile[1])}</span> ${where}`;
    } else if (L.kind === 'draw') lastMove = `${name(L.by)} drew from the boneyard`;
    else lastMove = `${name(L.by)} passed`;
  }

  const rows = v.order.map((pid) => {
    const n = v.tiles[pid];
    const active = v.phase === 'play' && v.turn === pid;
    const won = O && O.winner === pid;
    const backs = Array.from({ length: Math.min(n, 12) }, () => '<i></i>').join('');
    return `<div class="dm-seat ${active ? 'on' : ''} ${won ? 'won' : ''}" style="--pc:${color(pid)}">
      <span class="dm-dot"></span>
      <div class="dm-who"><b>${name(pid)}</b><span class="dm-backs">${backs}<em>${n} tile${n === 1 ? '' : 's'}</em></span></div>
      <span class="dm-score">${v.scores[pid]}</span></div>`;
  }).join('');

  const flash = fresh && L && v.phase === 'play' && (L.kind === 'pass' || L.kind === 'draw')
    ? `<div class="dm-flash">${name(L.by)} ${L.kind === 'pass' ? 'passes' : 'draws'}</div>` : '';

  el.innerHTML = `<div class="dm-tv">
    <div class="dm-felt">
      <div class="dm-banner">${banner}</div>
      <div class="dm-board"></div>
      ${flash}
      ${O ? outcomeCard(v, name, color, fresh) : ''}
    </div>
    <aside class="dm-side">
      <div class="dm-cap">Scores · hand ${v.round}</div>
      <div class="dm-seats">${rows}</div>
      <div class="dm-cap">Last move</div>
      <div class="dm-last ${fresh ? 'fresh' : ''}">${lastMove}</div>
      <div class="dm-yard ${fresh && L?.kind === 'draw' ? 'bump' : ''}">
        <span class="dm-stack"><i></i><i></i><i></i></span>
        <span><b>${v.boneyard}</b> in the boneyard</span>
      </div>
    </aside>
  </div>`;

  const board = el.querySelector('.dm-board');
  const r = board.getBoundingClientRect();
  const W = Math.max(320, r.width), H = Math.max(200, r.height);
  board.innerHTML = lineSvg(v, W, H, { fresh });
}

function outcomeCard(v, name, color, fresh) {
  const O = v.outcome;
  let title, sub;
  if (O.kind === 'out') {
    title = 'Domino!';
    sub = `<b style="color:${color(O.winner)}">${name(O.winner)}</b> played the last tile and scores the pips left in the other hand${v.order.length > 2 ? 's' : ''}`;
  } else if (O.winner) {
    title = 'Blocked!';
    sub = `Nobody can play. <b style="color:${color(O.winner)}">${name(O.winner)}</b> has the lightest hand and scores the difference`;
  } else {
    title = 'Blocked!';
    sub = 'Nobody can play and the lightest hands tie. No points this hand';
  }
  const hands = v.order.map((pid) => {
    const h = O.hands[pid];
    return `<div class="dm-reveal ${O.winner === pid ? 'won' : ''}" style="--pc:${color(pid)}">
      <span class="dm-rname"><i></i>${name(pid)}</span>
      <span class="dm-rtiles">${h.length ? h.map(([a, b]) => tileSvg(a, b)).join('') : '<em>out</em>'}</span>
      <span class="dm-rpips">${O.pips[pid]} pip${O.pips[pid] === 1 ? '' : 's'}</span></div>`;
  }).join('');
  return `<div class="dm-over ${fresh ? 'pop' : ''}"><div class="dm-card">
    <div class="dm-title ${O.kind}">${title}${O.points ? ` <span class="dm-plus">+${O.points}</span>` : ''}</div>
    <p>${sub}.</p>
    <div class="dm-reveals">${hands}</div>
    <p class="dm-next">Tap <b>Next hand</b> on any phone</p>
  </div></div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { sel: null, seq: -1, over: false };

function renderPhone(el, v, ctx) {
  useGameCss('dominoes');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = '<div class="dm-phone"><h2>Watching</h2><p class="muted">This hand is on the main screen.</p></div>';
    return;
  }
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');

  // Buzz on new events: your turn, and the end of a hand.
  if (v.seq !== ui.seq) {
    const first = ui.seq === -1;
    if (v.phase === 'over' && !ui.over) {
      const O = v.outcome;
      vibrate(O.winner === v.me ? [80, 60, 80, 60, 260] : O.kind === 'blocked' ? [200, 80, 200] : [300], { silent: true });
      if (!first) sound(O.winner === v.me ? 'win' : 'lose');
    } else if (v.my_turn && v.last?.by !== v.me) vibrate(60);
    else if (!first && v.last?.by === v.me && v.last.kind !== 'pass') sound(v.last.kind === 'play' ? 'card' : 'tick');
    ui.seq = v.seq;
    ui.over = v.phase === 'over';
  }

  const key = (t) => `${t.a}-${t.b}`;
  if (!v.hand.some((t) => key(t) === ui.sel)) ui.sel = null;
  const sel = v.hand.find((t) => key(t) === ui.sel);

  if (v.phase === 'over') return renderOver(el, v, ctx, name);

  const stuck = v.my_turn && (v.can_draw || v.can_pass);
  const opening = !v.ends;

  let head, sub;
  if (v.my_turn) {
    head = 'Your turn';
    if (v.can_draw) sub = 'No tile fits. Draw from the boneyard';
    else if (v.can_pass) sub = 'No tile fits and the boneyard is empty';
    else if (opening) sub = 'You open. Pick any tile';
    else if (!sel) sub = 'Pick a tile';
    else if (!sel.ends.length) sub = `${tileName(sel.a, sel.b)} doesn't fit. Pick another`;
    else sub = 'Now pick the end it goes on';
  } else {
    head = `${name(v.turn)} is choosing…`;
    sub = sel
      ? (sel.ends.length ? `${tileName(sel.a, sel.b)} would fit ${sel.ends.map((e) => `end ${e + 1}`).join(' or ')} right now` : `${tileName(sel.a, sel.b)} fits nowhere right now`)
      : 'Plan ahead: tap a tile to see where it fits now';
  }

  const ends = opening
    ? `<div class="dm-ends empty">The table is empty</div>`
    : `<div class="dm-ends">${[0, 1].map((e) => `<span class="dm-end"><b>${e + 1}</b>${halfSvg(v.ends[e])}</span>`).join('<span class="dm-dots"></span>')}</div>`;

  // A drawn tile glows once, not again each time a tile is tapped.
  const glow = ui.drawn !== v.seq;
  ui.drawn = v.seq;
  const rack = v.hand.map((t) => {
    const dead = v.my_turn && !t.ends.length;
    const cls = [key(t) === ui.sel ? 'sel' : '', dead ? 'dead' : '', t.fresh ? (glow ? 'fresh' : 'fresh still') : ''].join(' ');
    return `<button class="dm-rt ${cls}" data-t="${key(t)}" aria-label="Tile ${t.a} ${t.b}${dead ? ', does not fit' : ''}">${tileSvg(t.a, t.b)}</button>`;
  }).join('');

  let controls = '';
  if (v.my_turn && !stuck) {
    const can = (e) => sel && sel.ends.includes(e);
    controls = opening
      ? `<button class="btn primary dm-go" data-end="0" ${sel ? '' : 'disabled'}>${sel ? `Open with ${tileName(sel.a, sel.b)}` : 'Pick a tile to open'}</button>`
      : `<div class="dm-endbtns">${[0, 1].map((e) => `<button class="dm-endbtn ${can(e) ? 'ok' : ''}" data-end="${e}" ${can(e) ? '' : 'disabled'}>
          <span>End</span><b>${e + 1}</b><small>shows ${v.ends[e]}</small></button>`).join('')}</div>`;
  } else if (v.can_draw) {
    controls = `<button class="btn primary dm-go" data-a="draw">Draw a tile <small>· ${v.boneyard} left</small></button>`;
  } else if (v.can_pass) {
    controls = `<button class="btn primary dm-go" data-a="pass">Pass</button>`;
  } else {
    controls = `<div class="pill">Look at the main screen</div>`;
  }

  // Your own move stays on your phone until the next one replaces it.
  const L = v.last;
  let mine = '';
  if (L && L.by === v.me && !v.my_turn) {
    mine = L.kind === 'play'
      ? `You played <span class="dm-tag">${tileName(L.tile[0], L.tile[1])}</span> ${L.end == null ? 'to open' : `on end ${L.end + 1}`}`
      : L.kind === 'draw' ? 'You drew from the boneyard' : 'You passed';
  } else if (L && L.by === v.me && L.kind === 'draw') {
    mine = 'You drew from the boneyard';
  }

  el = freshRoot(el);
  el.innerHTML = `<div class="dm-phone ${v.my_turn ? 'turn' : ''}">
    <div class="dm-ph-head"><h2>${head}</h2><p class="muted">${sub}</p></div>
    ${mine ? `<div class="dm-mine">${mine}</div>` : ''}
    ${ends}
    <div class="dm-rack ${v.hand.length <= 8 ? 'roomy' : ''}">${rack}</div>
    <div class="dm-controls">${controls}</div>
    <div class="dm-stats"><span>${v.hand.length} tile${v.hand.length === 1 ? '' : 's'} · ${v.pips} pips</span><span>Score <b>${v.scores[v.me]}</b></span></div>
  </div>`;

  onTap(el, '[data-t]', (b) => {
    ui.sel = ui.sel === b.dataset.t ? null : b.dataset.t;
    renderPhone(el.parentNode, v, ctx);
  });
  onTap(el, '[data-end]', (b) => {
    if (!sel) return;
    send({ type: 'play', a: sel.a, b: sel.b, end: +b.dataset.end });
    ui.sel = null;
  });
  onTap(el, '[data-a]', (b) => send({ type: b.dataset.a }));
}

function renderOver(el, v, { send }, name) {
  const O = v.outcome;
  const won = O.winner === v.me;
  let head, sub;
  if (O.kind === 'out') {
    head = won ? 'Domino!' : `${name(O.winner)} went out`;
    sub = won ? `You played your last tile: +${O.points}` : `They score the pips left in the other hands (+${O.points})`;
  } else {
    head = 'Blocked';
    sub = !O.winner ? 'The lightest hands tie. No points' : won ? `Your hand is the lightest: +${O.points}` : `${name(O.winner)} has the lightest hand: +${O.points}`;
  }
  const standings = [...v.order].sort((a, b) => v.scores[b] - v.scores[a]).map((pid) => `<div class="dm-row ${pid === v.me ? 'me' : ''}">
    <span>${name(pid)}${pid === v.me ? ' (you)' : ''}</span><small>${O.pips[pid]} pips left</small><b>${v.scores[pid]}</b></div>`).join('');
  el = freshRoot(el);
  el.innerHTML = `<div class="dm-phone over ${won ? 'won' : ''}">
    <div class="dm-ph-head"><h2>${head}</h2><p class="muted">${sub}</p></div>
    ${v.hand.length ? `<div class="dm-rack small">${v.hand.map((t) => `<span class="dm-rt">${tileSvg(t.a, t.b)}</span>`).join('')}</div>` : ''}
    <div class="dm-cap">Scores after hand ${v.round}</div>
    <div class="dm-table">${standings}</div>
    <div class="dm-controls"><button class="btn primary dm-go" data-a="rematch">Next hand</button></div>
  </div>`;
  onTap(el, '[data-a]', () => send({ type: 'rematch' }));
}

export default {
  id: 'dominoes',
  name: 'Dominoes',
  blurb: 'Match the open ends. Your tiles stay on your phone.',
  players: [2, 4],
  renderTV,
  renderPhone,
};
