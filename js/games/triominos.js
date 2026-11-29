// Triominos renderers. The rules live in rust/games/triominos (wasm).
// TV: the board with every open spot numbered, scores and tile counts.
// Phone: your rack; pick a tile and the spots it fits light up, already
// rotated, then tap a spot to play it there.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

// -------------------------------------------------------------- geometry
//
// Cell (x, y) points up when x + y is even. A corner (vx, vy) sits at
// (vx · S/2, vy · H). Corners run clockwise: up = top, bottom right,
// bottom left; down = top left, top right, bottom (as in the Rust crate).

const S = 100;
const H = S * Math.sqrt(3) / 2;
const isUp = (x, y) => (((x + y) % 2) + 2) % 2 === 0;

function corners(x, y) {
  return isUp(x, y) ? [[x + 1, y], [x + 2, y + 1], [x, y + 1]] : [[x, y], [x + 2, y], [x + 1, y + 1]];
}
const pt = ([vx, vy]) => [vx * S / 2, vy * H];

/** Corner points of cell (x, y) in board units, and its centre. */
function cellPts(x, y) {
  const p = corners(x, y).map(pt);
  return { p, cx: (p[0][0] + p[1][0] + p[2][0]) / 3, cy: (p[0][1] + p[1][1] + p[2][1]) / 3 };
}

const poly = (p) => p.map(([a, b]) => `${a.toFixed(1)},${b.toFixed(1)}`).join(' ');

/** Shrinks a triangle towards its centre so neighbouring tiles show a seam. */
function inset(p, cx, cy, d) {
  return p.map(([a, b]) => {
    const k = d / Math.hypot(a - cx, b - cy);
    return [a + (cx - a) * k, b + (cy - b) * k];
  });
}

/** A tile face with its numbers on the corners, as SVG markup. */
function tileFace(p, cx, cy, v, cls = '') {
  const face = inset(p, cx, cy, 2.5);
  const nums = p.map(([a, b], i) => {
    const tx = a + (cx - a) * 0.5, ty = b + (cy - b) * 0.5;
    return `<text x="${tx.toFixed(1)}" y="${ty.toFixed(1)}" class="tr-n tr-n${v[i]}">${v[i]}</text>`;
  }).join('');
  return `<g class="tr-tile ${cls}"><polygon class="tr-face" points="${poly(face)}"/>${nums}</g>`;
}

/** A standalone tile (rack or preview), pointing up or down. */
function tileSvg(v, up = true, cls = '') {
  const p = up ? [[S / 2, 0], [S, H], [0, H]] : [[0, 0], [S, 0], [S / 2, H]];
  const cx = S / 2, cy = up ? H * 2 / 3 : H / 3;
  return `<svg class="tr-svg ${cls}" viewBox="-4 -4 ${S + 8} ${(H + 8).toFixed(1)}" aria-hidden="true">${tileFace(p, cx, cy, v)}</svg>`;
}

const tileName = (v) => v.join('·');
const signed = (n) => (n > 0 ? `+${n}` : n < 0 ? `−${-n}` : '±0');

function bonusLabel(e) {
  if (e.hexagons) return e.hexagons === 1 ? 'Hexagon' : `${e.hexagons} hexagons`;
  if (e.bridge) return 'Bridge';
  if (e.opening) return 'Triple opening';
  return '';
}

function eventText(e, name) {
  const who = `<b>${name(e.by)}</b>`;
  const pts = `<span class="tr-pts ${e.points < 0 ? 'neg' : ''}">${signed(e.points)}</span>`;
  switch (e.kind) {
    case 'place': {
      const b = bonusLabel(e);
      return `${who} placed ${tileName(e.tile)} ${pts}${b ? ` <span class="tr-tag">${b}</span>` : ''}`;
    }
    case 'draw': return `${who} drew a tile ${pts}`;
    case 'pass': return e.points ? `${who} couldn't play ${pts}` : `${who} passed`;
    case 'out': return `${who} went out ${pts}`;
    case 'blocked': return `Blocked · ${who} collects ${pts}`;
    default: return '';
  }
}

// -------------------------------------------------------------------- TV

let tvSeen = -1;

function board(v, fresh) {
  const cells = [...v.board.map((t) => [t.x, t.y]), ...(v.phase === 'play' ? v.spots.map((s) => [s.x, s.y]) : [])];
  let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity;
  for (const [x, y] of cells.length ? cells : [[0, 0]]) {
    for (const [a, b] of corners(x, y).map(pt)) {
      x0 = Math.min(x0, a); x1 = Math.max(x1, a); y0 = Math.min(y0, b); y1 = Math.max(y1, b);
    }
  }
  // Never zoom in further than about seven tiles across, so a young board
  // doesn't fill the screen with one giant tile.
  const minW = 4.2 * S, minH = 3 * H;
  if (x1 - x0 < minW) { const m = (x0 + x1) / 2; x0 = m - minW / 2; x1 = m + minW / 2; }
  if (y1 - y0 < minH) { const m = (y0 + y1) / 2; y0 = m - minH / 2; y1 = m + minH / 2; }
  const pad = 14;
  const vb = `${(x0 - pad).toFixed(1)} ${(y0 - pad).toFixed(1)} ${(x1 - x0 + 2 * pad).toFixed(1)} ${(y1 - y0 + 2 * pad).toFixed(1)}`;

  const last = v.log.filter((e) => e.kind === 'place').pop();
  const lastKey = last ? `${last.at[0]},${last.at[1]}` : null;
  const tiles = v.board.map((t) => {
    const { p, cx, cy } = cellPts(t.x, t.y);
    const k = `${t.x},${t.y}`;
    const cls = (k === lastKey ? 'last' : '') + (k === lastKey && fresh ? ' fresh' : '');
    return `<g style="--ox:${cx.toFixed(1)}px;--oy:${cy.toFixed(1)}px">${tileFace(p, cx, cy, t.v, cls)}</g>`;
  }).join('');
  const spots = v.phase !== 'play' ? '' : v.spots.map((s) => {
    const { p, cx, cy } = cellPts(s.x, s.y);
    return `<g class="tr-spot"><polygon points="${poly(inset(p, cx, cy, 5))}"/>
      <circle cx="${cx.toFixed(1)}" cy="${cy.toFixed(1)}" r="17"/><text x="${cx.toFixed(1)}" y="${cy.toFixed(1)}">${s.n}</text></g>`;
  }).join('');
  return `<svg class="tr-board" viewBox="${vb}" preserveAspectRatio="xMidYMid meet" role="img" aria-label="Board with ${v.board.length} tiles and ${v.spots.length} open spots">${spots}${tiles}</svg>`;
}

function callout(e, name) {
  if (!e) return '';
  if (e.kind === 'out') return `<div class="tr-callout out"><small>${name(e.by)} went out</small><b>Triominos!</b><span>${signed(e.points)}</span></div>`;
  if (e.kind !== 'place') return '';
  if (e.hexagons) {
    const bonus = [0, 50, 60, 70][Math.min(e.hexagons, 3)];
    return `<div class="tr-callout hex"><small>${name(e.by)}</small><b>${e.hexagons === 1 ? 'Hexagon' : `${e.hexagons} hexagons`}</b><span>+${bonus}</span></div>`;
  }
  if (e.bridge) return `<div class="tr-callout bridge"><small>${name(e.by)}</small><b>Bridge</b><span>+40</span></div>`;
  if (e.opening) return `<div class="tr-callout triple"><small>${name(e.by)} opens with a triple</small><b>${tileName(e.tile)}</b><span>+${e.opening}</span></div>`;
  return '';
}

function roundPanel(v, name, color) {
  const R = v.round_end;
  if (!R) return '';
  const over = v.phase === 'over';
  const rows = [...v.players].sort((a, b) => b.score - a.score).map((p) => `<tr class="${R.by.includes(p.pid) ? 'got' : ''}">
      <td><i style="background:${color(p.pid)}"></i>${name(p.pid)}</td>
      <td>${R.left[p.pid]}</td><td>${signed(R.gained[p.pid])}</td><td><b>${p.score}</b></td></tr>`).join('');
  const why = R.kind === 'out'
    ? `${R.by.map(name).join(' & ')} went out: +25 and every number left in the other racks`
    : `Nobody could move. ${R.by.map(name).join(' & ')} held the lowest rack and collects the difference`;
  const title = over
    ? `<h2>${v.winners.map((w) => `<span style="color:${color(w)}">${name(w)}</span>`).join(' & ')} win${v.winners.length > 1 ? '' : 's'}!</h2>`
    : `<h2>Round ${v.round} over</h2>`;
  return `<div class="tr-round ${over ? 'over' : ''}">
    ${title}<p class="muted">${why}.</p>
    <table><thead><tr><th></th><th>Left in rack</th><th>This round</th><th>Total</th></tr></thead><tbody>${rows}</tbody></table>
    <p class="muted">${over ? 'Tap <b>New game</b> on a phone to play again' : `First to ${v.target} wins · tap <b>Next round</b> on a phone`}</p>
  </div>`;
}

function renderTV(el, v, { players }) {
  useGameCss('triominos');
  const name = (pid) => esc(players[pid]?.name || '?');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const fresh = v.seq !== tvSeen && tvSeen !== -1;
  const newEvents = fresh ? v.log.filter((e) => e.seq > tvSeen) : [];
  tvSeen = v.seq;
  // One sound per batch of news: the round's end beats a tile.
  if (newEvents.some((e) => e.kind === 'out')) sound('win');
  else if (newEvents.some((e) => e.kind === 'blocked')) sound('alert');
  else if (newEvents.some((e) => e.kind === 'place' || e.kind === 'draw')) sound('card');

  const scorer = new Set(newEvents.filter((e) => e.points).map((e) => e.by));
  const seats = v.players.map((p) => {
    const turn = v.phase === 'play' && p.pid === v.turn;
    const lead = v.round_end?.by.includes(p.pid);
    return `<div class="tr-seat ${turn ? 'turn' : ''} ${lead ? 'lead' : ''}" style="--pc:${color(p.pid)}">
      <i></i><span class="nm">${name(p.pid)}${players[p.pid]?.bot ? ' <span title="Bot">🤖</span>' : ''}</span>
      <span class="ct">${p.tiles} tile${p.tiles === 1 ? '' : 's'}</span>
      <b class="sc ${scorer.has(p.pid) ? 'pop' : ''}">${p.score}</b>
    </div>`;
  }).join('');

  const log = [...v.log].reverse().slice(0, 5);
  const big = newEvents.map((e) => callout(e, name)).filter(Boolean).pop() || '';
  const placeNew = newEvents.some((e) => e.kind === 'place');

  let status;
  if (v.phase === 'play') {
    const dots = Array.from({ length: v.max_draws }, (_, i) => `<i class="${i < v.draws ? 'on' : ''}"></i>`).join('');
    status = `<div class="tr-now" style="--pc:${color(v.turn)}"><span><b>${name(v.turn)}</b> ${v.board.length ? 'is choosing…' : 'opens the board'}</span>
      <span class="tr-draws" title="Tiles drawn this turn">${dots}</span></div>`;
  } else {
    status = `<div class="tr-now">${v.phase === 'over' ? 'Game over' : `Round ${v.round} over`}</div>`;
  }

  el.innerHTML = `<div class="tr-tv" data-seq="${v.seq}">
    <div class="tr-table ${v.round_end ? 'ended' : ''}">${board(v, placeNew)}${v.round_end ? '' : big}${roundPanel(v, name, color)}</div>
    <aside class="tr-side">
      <div class="tr-cap">Round ${v.round} · first to ${v.target}</div>
      ${status}
      <div class="tr-seats">${seats}</div>
      <div class="tr-cap">Last moves</div>
      <ol class="tr-log">${log.length ? log.map((e, i) => `<li class="${i === 0 ? 'first' : ''}">${eventText(e, name)}</li>`).join('') : '<li class="muted">No moves yet</li>'}</ol>
      <div class="tr-pool"><b>${v.pool}</b> tile${v.pool === 1 ? '' : 's'} left in the pool</div>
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

const ui = { sel: null, seen: null, wasTurn: false, round: null };

function renderPhone(el, v, ctx) {
  useGameCss('triominos');
  const { send, players } = ctx;
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this game on the main screen.</p>'; return; }
  const name = (pid) => esc(players[pid]?.name || '?');

  // Buzz for the big moments: my turn, my bonus, the end of a round.
  const mineNew = ui.seen == null ? [] : v.log.filter((e) => e.seq > ui.seen && e.by === v.me);
  if (mineNew.some((e) => e.kind === 'out')) { vibrate([120, 60, 120, 60, 260], { silent: true }); sound('win'); }
  else if (mineNew.some((e) => e.hexagons || e.bridge)) { vibrate([90, 50, 200], { silent: true }); sound('win'); }
  else if (mineNew.some((e) => e.kind === 'place' || e.kind === 'draw')) sound('card');
  if (v.phase === 'over' && ui.overSeen !== v.round && ui.seen != null && !mineNew.some((e) => e.kind === 'out')) {
    sound(v.winners.includes(v.me) ? 'win' : 'lose');
  }
  ui.overSeen = v.phase === 'over' ? v.round : null;
  if (v.round_end && ui.round !== `${v.round}-${v.phase}` && ui.seen != null && !mineNew.length) vibrate([60, 40, 60]);
  if (v.my_turn && !ui.wasTurn) vibrate(40);
  if (ui.seen != null && v.seq !== ui.seen) {
    // The rack changed under us (we played): keep the pick only if it still fits.
    const keep = v.rack.find((t) => t.i === ui.sel?.i && t.v.join() === ui.sel?.v);
    if (!keep) ui.sel = null;
  }
  ui.seen = v.seq;
  ui.wasTurn = v.my_turn;
  ui.round = v.round_end ? `${v.round}-${v.phase}` : null;

  el = freshRoot(el);
  if (v.phase !== 'play') return renderRoundPhone(el, v, ctx, name);

  const sel = v.rack.find((t) => t.i === ui.sel?.i && t.v.join() === ui.sel?.v) || null;
  const newFrom = v.my_turn ? v.rack.length - v.draws : Infinity;
  const me = v.players.find((p) => p.pid === v.me);

  let head;
  if (v.my_turn) {
    head = !v.can_play
      ? `<h2>No tile fits</h2><p class="muted">${v.can_draw ? 'Draw from the pool and try again.' : 'Pass your turn.'}</p>`
      : `<h2>Your turn · ${v.board.length ? 'pick a tile' : 'open the board'}</h2>`;
  } else {
    head = `<h2>${name(v.turn)} is choosing…</h2><p class="muted">Plan ahead: tap a tile to see where it would fit now.</p>`;
  }
  // Your own last move and what it scored, until your next one.
  const mine = [...v.log].reverse().find((e) => e.by === v.me && ['place', 'draw', 'pass'].includes(e.kind));
  if (mine && (!v.my_turn || (mine.kind === 'draw' && v.draws > 0))) {
    head += `<div class="tr-mine ${mine.points < 0 ? 'neg' : ''}">${eventText(mine, () => 'You')}</div>`;
  }

  const rack = v.rack.map((t) => {
    const cls = [
      sel && sel.i === t.i ? 'sel' : '',
      t.fits.length ? 'fits' : 'nofit',
      t.i >= newFrom ? 'new' : '',
    ].join(' ');
    return `<button class="tr-rt ${cls}" data-t="${t.i}" aria-label="Tile ${tileName(t.v)}">${tileSvg(t.v)}</button>`;
  }).join('');

  let pick = '';
  if (sel) {
    const n = new Set(sel.fits.map((m) => m.spot)).size;
    const say = !n ? `${tileName(sel.v)} doesn't fit anywhere yet`
      : n === 1 ? `${tileName(sel.v)} fits spot ${sel.fits[0].spot}` : `${tileName(sel.v)} fits ${n} spots`;
    const spots = sel.fits.map((m, k) => {
      const b = m.hexagons ? (m.hexagons === 1 ? 'Hexagon' : `${m.hexagons} hexagons`) : m.bridge ? 'Bridge' : m.opening ? 'Triple' : '';
      return `<button class="tr-sp ${b ? 'bonus' : ''}" data-m="${k}" ${v.my_turn ? '' : 'disabled'}>
        <span class="no">${m.spot}</span>${tileSvg(m.v, m.up, 'mini')}
        <span class="gain">${b ? `<em>${b}</em>` : ''}+${m.points}</span></button>`;
    }).join('');
    pick = `<p class="tr-say">${say}</p>${n ? `<div class="tr-spots">${spots}</div>` : ''}`;
  } else if (v.rack.length) {
    const fitting = v.rack.filter((t) => t.fits.length).length;
    pick = `<p class="tr-say muted">${fitting ? `${fitting} of your ${v.rack.length} tiles fit somewhere` : 'None of your tiles fit right now'}</p>`;
  }

  let foot;
  if (v.my_turn) {
    const left = v.max_draws - v.draws;
    foot = v.can_draw
      ? `<button class="btn ${v.can_play ? '' : 'primary'}" data-a="draw">Draw a tile (−${v.draw_cost})<small>${left} of ${v.max_draws} left</small></button>`
      : `<button class="btn ${v.can_play ? '' : 'primary'}" data-a="pass" ${v.can_pass ? '' : 'disabled'}>${v.pass_cost ? `Pass (−${v.pass_cost})` : 'Pass'}</button>`;
  } else {
    foot = `<div class="pill">Score ${me?.score ?? 0} · ${v.pool} in the pool</div>`;
  }

  const others = v.players.filter((p) => p.pid !== v.me)
    .map((p) => `<span style="--pc:${colorById(players[p.pid]?.color).hex}"><i></i>${name(p.pid)} <b>${p.score}</b> · ${p.tiles}</span>`).join('');

  el.innerHTML = `<div class="tr-phone">
    <div class="tr-head">${head}</div>
    <div class="tr-rack ${v.rack.length > 9 ? 'many' : ''}">${rack}</div>
    ${pick}
    <div class="tr-foot">${foot}</div>
    <div class="tr-others">${others}</div>
  </div>`;

  onTap(el, '[data-t]', (b) => {
    const t = v.rack.find((x) => x.i === +b.dataset.t);
    ui.sel = ui.sel?.i === t.i ? null : { i: t.i, v: t.v.join() };
    renderPhone(el.parentNode, v, ctx);
  });
  onTap(el, '[data-m]', (b) => {
    const m = sel?.fits[+b.dataset.m];
    if (!m || !v.my_turn) return;
    send({ type: 'place', tile: sel.i, x: m.x, y: m.y, rot: m.rot });
    ui.sel = null;
  });
  onTap(el, '[data-a]', (b) => {
    if (b.dataset.a === 'draw') send({ type: 'draw' });
    if (b.dataset.a === 'pass') { ui.sel = null; send({ type: 'pass' }); }
  });
}

function renderRoundPhone(el, v, { send }, name) {
  const R = v.round_end;
  const over = v.phase === 'over';
  const me = v.players.find((p) => p.pid === v.me);
  const iGot = R.by.includes(v.me);
  let title;
  if (over) title = v.winners.includes(v.me) ? 'You win!' : `${v.winners.map(name).join(' & ')} win${v.winners.length > 1 ? '' : 's'}`;
  else if (R.kind === 'out') title = iGot ? 'You went out!' : `${R.by.map(name).join(' & ')} went out`;
  else title = iGot ? 'Blocked: you collect' : 'Blocked';
  const rows = [...v.players].sort((a, b) => b.score - a.score).map((p) => `<li class="${p.pid === v.me ? 'me' : ''}">
    <span>${p.pid === v.me ? 'You' : name(p.pid)}</span><span class="muted">${signed(R.gained[p.pid])}</span><b>${p.score}</b></li>`).join('');
  el.innerHTML = `<div class="tr-phone tr-end">
    <h2>${title}</h2>
    <p class="muted">${over ? `Final score ${me?.score ?? 0}` : `Round ${v.round} · you made ${signed(R.gained[v.me])}`}</p>
    <ol class="tr-table-list">${rows}</ol>
    <div class="tr-foot"><button class="btn primary" data-a="${over ? 'rematch' : 'next'}">${over ? 'New game' : 'Next round'}</button></div>
  </div>`;
  onTap(el, '[data-a]', (b) => send({ type: b.dataset.a }));
}

export default {
  id: 'triominos',
  name: 'Triominos',
  blurb: 'Match the corners. The main screen numbers the spots, your phone knows where your tiles fit.',
  players: [2, 4],
  renderTV,
  renderPhone,
};
