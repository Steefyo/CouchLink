// Catan renderers. The rules live in rust/games/catan (wasm).
// TV: the island, the dice, the robber and every player's public points and
// card counts. Phone: your resource and development cards, the dice when it
// is your turn, and a mini-map of legal spots for building.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const RES = ['wood', 'brick', 'sheep', 'wheat', 'ore'];
const RES_LABEL = ['Wood', 'Brick', 'Sheep', 'Wheat', 'Ore'];
const COST = { road: [1, 1, 0, 0, 0], settlement: [1, 1, 1, 1, 0], city: [0, 0, 0, 2, 3], dev: [0, 0, 1, 1, 1] };
const BUILD_LABEL = { road: 'Road', settlement: 'Settlement', city: 'City', dev: 'Development card' };

// Board lattice (see rust/games/catan) to SVG units: hex size 60.
const UX = 52, UY = 30;
const P = ([x, y]) => [x * UX, y * UY];
const CORNERS = [[0, -2], [1, -1], [1, 1], [0, 2], [-1, 1], [-1, -1]];
const PIPS = { 2: 1, 3: 2, 4: 3, 5: 4, 6: 5, 8: 5, 9: 4, 10: 3, 11: 2, 12: 1 };
const VB = [-325, -300, 650, 600];

const pc = (players, pid) => colorById(players[pid]?.color).hex;
const pname = (players, pid) => esc(players[pid]?.name || '?');

/** Log lines name players as @pid@. */
function logLine(text, players) {
  return esc(text).replace(/@([^@]+)@/g, (_, pid) => `<b style="color:${pc(players, pid)}">${pname(players, pid)}</b>`);
}

// Animation clock: remembers when each event (by seq) was first drawn, so a
// re-render mid-animation continues it instead of restarting or cutting it.
function clock() {
  const seen = {};
  return (key, seq) => {
    if (seq == null) return Infinity;
    const now = performance.now();
    if (!(key in seen)) { seen[key] = { seq, at: -1e9 }; return Infinity; } // first draw: no replay
    if (seen[key].seq !== seq) seen[key] = { seq, at: now };
    return now - seen[key].at;
  };
}
const delay = (t, d = 0) => `animation-delay:${Math.round(d - t)}ms`;

// ------------------------------------------------------------------ pieces

function hexPoints(cx, cy, k = 1) {
  return CORNERS.map(([dx, dy]) => `${(cx + dx * UX * k).toFixed(1)},${(cy + dy * UY * k).toFixed(1)}`).join(' ');
}

function terrainIcon(t, x, y) {
  const g = (inner) => `<g class="ct-ico" transform="translate(${x} ${y})">${inner}</g>`;
  switch (t) {
    case 0: return g('<path d="M-14 8 L-8 -6 L-2 8 Z M-4 8 L3 -10 L10 8 Z M6 8 L12 -3 L17 8 Z"/>');
    case 1: return g('<rect x="-15" y="-8" width="13" height="7" rx="1"/><rect x="0" y="-8" width="13" height="7" rx="1"/><rect x="-8" y="1" width="13" height="7" rx="1"/><rect x="7" y="1" width="9" height="7" rx="1"/><rect x="-16" y="1" width="6" height="7" rx="1"/>');
    case 2: return g('<circle cx="-6" cy="0" r="6"/><circle cx="2" cy="-3" r="6"/><circle cx="8" cy="2" r="5"/><circle cx="-1" cy="4" r="5"/><rect x="-6" y="6" width="2.5" height="5"/><rect x="4" y="6" width="2.5" height="5"/>');
    case 3: return g('<path d="M-9 10 V-6 M0 10 V-9 M9 10 V-6" stroke-width="2.4" fill="none"/><ellipse cx="-9" cy="-6" rx="3" ry="6"/><ellipse cx="0" cy="-9" rx="3" ry="6"/><ellipse cx="9" cy="-6" rx="3" ry="6"/>');
    case 4: return g('<path d="M-17 9 L-6 -9 L1 2 L6 -4 L17 9 Z"/>');
    default: return g('<path d="M-16 6 Q-8 -4 0 4 T16 2 L16 8 L-16 8 Z"/>');
  }
}

function house(x, y, color, city, cls = '') {
  const d = city
    ? `M${x - 16},${y + 11} V${y - 3} H${x - 4} V${y - 9} L${x + 5},${y - 18} L${x + 14},${y - 9} V${y + 11} Z`
    : `M${x - 11},${y + 10} V${y - 2} L${x},${y - 13} L${x + 11},${y - 2} V${y + 10} Z`;
  return `<path class="ct-bld ${cls}" d="${d}" style="fill:${color}"/>`;
}

function robberSvg(x, y, cls = '', style = '') {
  return `<g class="ct-robber ${cls}" style="${style}" transform="translate(${x} ${y})">
    <ellipse cx="0" cy="17" rx="13" ry="4" class="ct-robber-shadow"/>
    <path d="M-11 16 C-12 4 -7 -2 -5 -4 C-9 -7 -9 -15 -3 -18 C1 -20 6 -18 7 -13 C8 -9 7 -6 5 -4 C8 -1 12 5 11 16 Z"/>
  </g>`;
}

function dieSvg(n, cls = '', style = '') {
  const spots = { 1: [[1, 1]], 2: [[0, 0], [2, 2]], 3: [[0, 0], [1, 1], [2, 2]], 4: [[0, 0], [2, 0], [0, 2], [2, 2]], 5: [[0, 0], [2, 0], [1, 1], [0, 2], [2, 2]], 6: [[0, 0], [2, 0], [0, 1], [2, 1], [0, 2], [2, 2]] }[n] || [];
  return `<svg class="ct-die ${cls}" style="${style}" viewBox="0 0 40 40" aria-label="${n}">
    <rect x="1" y="1" width="38" height="38" rx="8"/>${spots.map(([c, r]) => `<circle cx="${10 + c * 10}" cy="${10 + r * 10}" r="3.6"/>`).join('')}</svg>`;
}

/**
 * The island as SVG. opts:
 *   hot: Set of hex ids that just produced, hotT: ms since the roll
 *   spots: { verts, edges, hexes } to light up, chosen: spot id
 *   robT: ms since the robber moved
 */
function boardSvg(v, players, opts = {}) {
  const B = v.board;
  const vert = (i) => P(B.verts[i]);
  const hot = opts.hot || new Set();
  const spots = opts.spots || {};
  let h = `<svg class="ct-board" viewBox="${VB.join(' ')}" preserveAspectRatio="xMidYMid meet" role="img" aria-label="The island">`;
  h += `<polygon class="ct-shore" points="${[0, 1, 2, 3, 4, 5].map((i) => {
    const a = Math.PI / 3 * i;
    return `${(Math.cos(a) * 292).toFixed(1)},${(Math.sin(a) * 270).toFixed(1)}`;
  }).join(' ')}"/>`;

  // harbours
  for (const port of B.ports) {
    const [a, b] = B.edges[port.edge];
    const [x1, y1] = vert(a), [x2, y2] = vert(b);
    const mx = (x1 + x2) / 2, my = (y1 + y2) / 2, L = Math.hypot(mx, my);
    const px = mx + mx / L * 40, py = my + my / L * 40;
    const generic = port.kind === 5;
    h += `<g class="ct-port"><line x1="${x1}" y1="${y1}" x2="${px}" y2="${py}"/><line x1="${x2}" y1="${y2}" x2="${px}" y2="${py}"/>
      <circle cx="${px}" cy="${py}" r="19" class="${generic ? '' : 'ct-f-' + RES[port.kind]}"/>
      <text x="${px}" y="${py + 5}">${generic ? '3:1' : '2:1'}</text></g>`;
  }

  // terrain
  B.hexes.forEach((hx, i) => {
    const [cx, cy] = P([hx.x, hx.y]);
    const isHot = hot.has(i);
    h += `<polygon class="ct-hex ct-f-${RES[hx.terrain] || 'desert'} ${isHot ? 'hot' : ''}" points="${hexPoints(cx, cy)}"/>`;
    h += terrainIcon(hx.terrain, cx, cy - 32);
    if (hx.num) {
      const red = hx.num === 6 || hx.num === 8;
      const n = PIPS[hx.num];
      h += `<g class="ct-token ${red ? 'red' : ''}"><circle cx="${cx}" cy="${cy + 4}" r="19"/>
        <text x="${cx}" y="${cy + 9}">${hx.num}</text>
        ${Array.from({ length: n }, (_, k) => `<circle class="pip" cx="${cx - (n - 1) * 2.6 + k * 5.2}" cy="${cy + 15}" r="1.6"/>`).join('')}</g>`;
    }
    if (isHot && opts.hotT < 4000) {
      h += `<polygon class="ct-hex-flash" style="${delay(opts.hotT, 700)}" points="${hexPoints(cx, cy, 0.92)}"/>`;
    }
  });

  // robber-target hexes
  for (const i of spots.hexes || []) {
    const hx = B.hexes[i];
    const [cx, cy] = P([hx.x, hx.y]);
    h += `<polygon class="ct-spot-h ${opts.chosen === i ? 'chosen' : ''}" points="${hexPoints(cx, cy, 0.9)}"/>`;
  }

  // roads
  for (const r of v.roads) {
    const [a, b] = B.edges[r.e];
    const [x1, y1] = vert(a), [x2, y2] = vert(b);
    const dx = (x2 - x1) * 0.16, dy = (y2 - y1) * 0.16;
    const c = `x1="${x1 + dx}" y1="${y1 + dy}" x2="${x2 - dx}" y2="${y2 - dy}"`;
    h += `<line class="ct-road-o" ${c}/><line class="ct-road" ${c} style="stroke:${pc(players, r.owner)}"/>`;
  }
  for (const e of spots.edges || []) {
    const [a, b] = B.edges[e];
    const [x1, y1] = vert(a), [x2, y2] = vert(b);
    const dx = (x2 - x1) * 0.2, dy = (y2 - y1) * 0.2;
    const c = `x1="${x1 + dx}" y1="${y1 + dy}" x2="${x2 - dx}" y2="${y2 - dy}"`;
    h += `<g class="ct-spot-e ${opts.chosen === e ? 'chosen' : ''}"><line class="o" ${c}/><line class="i" ${c}/></g>`;
  }

  // buildings
  for (const b of v.buildings) {
    const [x, y] = vert(b.v);
    h += house(x, y, pc(players, b.owner), b.city);
  }
  for (const i of spots.verts || []) {
    const [x, y] = vert(i);
    h += `<circle class="ct-spot-v ${opts.chosen === i ? 'chosen' : ''}" cx="${x}" cy="${y}" r="${opts.chosen === i ? 13 : 10}"/>`;
  }

  // robber
  const rh = B.hexes[v.robber];
  const [rx, ry] = P([rh.x, rh.y]);
  const drop = opts.robT < 1500;
  h += robberSvg(rx + (rh.num ? 30 : 0), ry + (rh.num ? 2 : -6), drop ? 'drop' : '', drop ? delay(opts.robT) : '');
  return h + '</svg>';
}

function costChips(cost) {
  return cost.map((n, i) => (n ? `<span class="ct-chip ct-f-${RES[i]}">${n}</span>` : '')).join('');
}

function resText(r) {
  const parts = r.map((n, i) => (n ? `${n} ${RES[i]}` : '')).filter(Boolean);
  return parts.length ? parts.join(' · ') : 'nothing';
}

// -------------------------------------------------------------------- TV

function awards(v, players) {
  const card = (title, p, detail, need) => `<div class="ct-award ${p ? 'held' : ''}" style="${p ? `--pc:${pc(players, p.pid)}` : ''}">
    <span>${title} <small>+2 VP</small></span>
    <b>${p ? pname(players, p.pid) : 'Unclaimed'}</b><small>${p ? detail(p) : need}</small></div>`;
  return `<div class="ct-awards">
    ${card('Longest Road', v.players.find((p) => p.longest), (p) => `${p.road} roads in a row`, 'First to 5 roads in a row')}
    ${card('Largest Army', v.players.find((p) => p.army), (p) => `${p.knights} knights`, 'First to 3 knights')}
  </div>`;
}

const tvClock = clock();

// Plays a sound once when `val` changes (never on the first draw).
function once() {
  const seen = {};
  return (key, val, name) => {
    if (val == null) { seen[key] = val; return; }
    if (key in seen && seen[key] !== val) sound(name);
    seen[key] = val;
  };
}
const tvOnce = once();

function statusLine(v, players) {
  const who = `<b style="color:${pc(players, v.turn)}">${pname(players, v.turn)}</b>`;
  const n = v.highlight;
  switch (v.phase) {
    case 'setup_settlement': return `${who} places a settlement`;
    case 'setup_road': return `${who} places a road`;
    case 'roll': return `${who} rolls the dice`;
    case 'discard': {
      const d = v.players.filter((p) => p.owe > 0).map((p) => `${pname(players, p.pid)} (${p.owe})`);
      return `Robber! Discarding: ${d.join(', ')}`;
    }
    case 'robber': return `${who} moves the robber`;
    case 'steal': return `${who} picks whom to rob`;
    case 'road_building': return `${who} places ${v.free_roads} free road${v.free_roads === 1 ? '' : 's'}`;
    case 'over': return `<b style="color:${pc(players, v.winner)}">${pname(players, v.winner)}</b> wins!`;
    default:
      if (n.what) return `${who} is choosing where to build a ${esc(n.what)}`;
      if (v.trading) return `${who} is trading`;
      return `${who} builds and trades`;
  }
}

// The log shows the newest lines that fit: older lines that would be cut off
// by the side panel are hidden, and shown again when there is room.
function fitLog(log) {
  const kids = [...log.children];
  for (const k of kids) k.hidden = false;
  const top = log.getBoundingClientRect().top - 1;
  for (let i = 0; i < kids.length && kids[i].getBoundingClientRect().top < top; i++) kids[i].hidden = true;
}
const logWatch = typeof ResizeObserver === 'function' ? new ResizeObserver((es) => es.forEach((e) => fitLog(e.target))) : null;

function renderTV(el, v, { players }) {
  useGameCss('catan');
  const rollT = tvClock('roll', v.roll?.seq);
  const robT = tvClock('rob', v.robbery?.seq);
  const roll = v.roll;
  tvOnce('roll', roll?.seq, 'dice');
  tvOnce('rob', v.robbery?.seq, 'alert');
  tvOnce('over', v.phase === 'over' ? `${v.round}` : null, 'win');
  const rollFresh = roll && roll.by === v.turn && v.phase !== 'roll';
  const hot = new Set(rollFresh ? roll.hexes : []);
  const H = v.highlight;
  const spots = { verts: H.verts, edges: H.edges, hexes: H.hexes };

  const tumbling = rollT < 900;
  const dice = roll
    ? `<div class="ct-dice ${roll.sum === 7 ? 'seven' : ''}">
        ${dieSvg(roll.dice[0], tumbling ? 'tumble' : '', tumbling ? delay(rollT) : '')}
        ${dieSvg(roll.dice[1], tumbling ? 'tumble b' : '', tumbling ? delay(rollT, 80) : '')}
        <div class="ct-sum ${rollT < 1500 ? 'pop' : ''}" style="${rollT < 1500 ? delay(rollT, 650) : ''}">
          <small>${pname(players, roll.by)} rolled</small><b>${roll.sum}</b></div></div>`
    : `<div class="ct-dice idle">${dieSvg(1)}${dieSvg(1)}<div class="ct-sum"><small>Opening placement</small><b>—</b></div></div>`;

  const rows = v.players.map((p) => {
    const i = v.order.indexOf(p.pid);
    const gain = rollFresh && roll.gains[i] ? `<span class="ct-gain ${rollT < 3000 ? 'pop' : ''}" style="${rollT < 3000 ? delay(rollT, 900) : ''}">+${roll.gains[i]}</span>` : '';
    const badges = [
      p.owe ? `<span class="ct-badge warn">Discard ${p.owe}</span>` : '',
    ].join('');
    const robbed = v.robbery?.victim === p.pid && robT < 2500;
    return `<div class="ct-player ${p.pid === v.turn ? 'now' : ''} ${robbed ? 'robbed' : ''}" style="--pc:${pc(players, p.pid)};${robbed ? delay(robT, 900) : ''}">
      <i class="sw"></i>
      <div class="who"><b>${pname(players, p.pid)}${players[p.pid]?.bot ? ' <span title="Bot">🤖</span>' : ''}</b>
        <span class="stats"><span class="cards" title="resource cards">${p.cards}</span>${gain}
          <span class="sep">·</span>${p.devs} dev<span class="sep">·</span>${p.knights} knight${p.knights === 1 ? '' : 's'}<span class="sep">·</span>road ${p.road}</span>
        ${badges ? `<span class="badges">${badges}</span>` : ''}</div>
      <div class="vp"><b>${p.vp}</b><small>${v.phase === 'over' && p.vp_cards ? `incl. ${p.vp_cards} card${p.vp_cards === 1 ? '' : 's'}` : 'VP'}</small></div>
    </div>`;
  }).join('');

  let moment = '';
  if (v.phase === 'over') {
    moment = `<div class="ct-moment win" style="--pc:${pc(players, v.winner)}"><b>${pname(players, v.winner)} wins!</b><span>Rematch from any phone</span></div>`;
  } else if (v.robbery && robT < 2600) {
    const R = v.robbery;
    moment = `<div class="ct-moment rob" style="${delay(robT)}"><b>Robber!</b><span>${R.victim
      ? `${pname(players, R.by)} robs ${pname(players, R.victim)}` : `${pname(players, R.by)} moves the robber`}</span></div>`;
  } else if (roll && roll.sum === 7 && rollT < 2600 && ['discard', 'robber'].includes(v.phase)) {
    moment = `<div class="ct-moment rob" style="${delay(rollT, 600)}"><b>Seven!</b><span>The robber wakes up</span></div>`;
  }

  el.innerHTML = `<div class="ct-tv" data-phase="${v.phase}" data-turn="${esc(v.turn)}" data-seq="${v.seq}">
    <div class="ct-sea">${boardSvg(v, players, { hot, hotT: rollT, spots, chosen: H.spot, robT })}${moment}</div>
    <aside class="ct-side">
      <div class="ct-status" style="--pc:${pc(players, v.turn)}">${statusLine(v, players)}</div>
      ${dice}
      <div class="ct-cap">Players <span>first to 10 points · ${v.deck} development cards left</span></div>
      <div class="ct-players">${rows}</div>
      ${awards(v, players)}
      <div class="ct-log">${v.log.slice(-4).map((l) => `<div>${logLine(l, players)}</div>`).join('')}</div>
    </aside>
  </div>`;
  const log = el.querySelector('.ct-log');
  fitLog(log);
  if (logWatch) { logWatch.disconnect(); logWatch.observe(log); }
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = {
  mode: null, spot: null, key: null,
  disc: [0, 0, 0, 0, 0], tGive: [0, 0, 0, 0, 0], tGet: [0, 0, 0, 0, 0], tTo: null,
  bankGive: null, bankGet: null, pick: [],
  buzz: null, gainSeen: null, noteSeen: null, turnSeen: null,
};

function resetPick() { ui.mode = null; ui.spot = null; ui.pick = []; }

function hand(res, { gain, small } = {}) {
  return `<div class="ct-hand ${small ? 'small' : ''}">${res.map((n, i) => `<div class="ct-card ct-f-${RES[i]} ${n ? '' : 'none'}">
    <b>${n}</b><span>${RES_LABEL[i]}</span>${gain && gain[i] ? `<em>+${gain[i]}</em>` : ''}</div>`).join('')}</div>`;
}

/** Mini-map with tappable spots. kind: 'verts' | 'edges' | 'hexes'. */
function miniMap(v, players, kind, ids, chosen) {
  const B = v.board;
  const pos = (id) => {
    if (kind === 'verts') return P(B.verts[id]);
    if (kind === 'hexes') return P([B.hexes[id].x, B.hexes[id].y]);
    const [a, b] = B.edges[id].map((x) => P(B.verts[x]));
    return [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
  };
  const btns = ids.map((id) => {
    const [x, y] = pos(id);
    const l = ((x - VB[0]) / VB[2]) * 100, t = ((y - VB[1]) / VB[3]) * 100;
    return `<button class="ct-spot ${kind} ${chosen === id ? 'on' : ''}" data-spot="${id}" style="left:${l.toFixed(2)}%;top:${t.toFixed(2)}%" aria-label="spot ${id}"></button>`;
  }).join('');
  const spots = { [kind]: ids };
  return `<div class="ct-map">${boardSvg(v, players, { spots, chosen })}<div class="ct-spots">${btns}</div></div>`;
}

const SPOT_KIND = { road: 'edges', settlement: 'verts', city: 'verts', robber: 'hexes' };

function renderPhone(el, v, ctx) {
  useGameCss('catan');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = '<p class="muted center">Watching this game on the main screen.</p>';
    return;
  }
  const host = el; // el becomes a fresh root below; redraws must start from the original
  const rerender = () => renderPhone(host, v, ctx);
  const me = v.me;
  const myTurn = v.turn === me;
  const phase = v.phase;
  const name = (pid) => pname(players, pid);

  // Clear a half-made choice once the situation moves on.
  const key = `${v.round}:${v.turns}:${phase}:${v.turn}`;
  if (ui.key !== key) {
    resetPick();
    ui.pickWhat = null;
    ui.tGive = [0, 0, 0, 0, 0]; ui.tGet = [0, 0, 0, 0, 0]; ui.tTo = null; ui.bankGive = null; ui.bankGet = null;
    ui.disc = [0, 0, 0, 0, 0];
    ui.key = key;
  }

  // Haptics: robbed / forced to discard; your turn; cards collected.
  if (ui.buzz != null && v.buzz > ui.buzz) vibrate([120, 60, 220]);
  ui.buzz = v.buzz;
  const turnKey = myTurn ? `${v.round}:${v.turns}` : null;
  if (turnKey && ui.turnSeen !== turnKey && ['roll', 'setup_settlement'].includes(phase)) vibrate(50);
  ui.turnSeen = turnKey;
  const gainNew = ui.gainSeen != null && v.gain_seq !== ui.gainSeen;
  if (gainNew && v.gain.some((x) => x)) { vibrate(35, { silent: true }); sound('card'); }
  ui.gainSeen = v.gain_seq;
  // Your own roll rattles on your phone; the game's end, once.
  if (v.roll?.by === me && ui.rollSeen != null && v.roll.seq !== ui.rollSeen) sound('dice');
  ui.rollSeen = v.roll?.seq ?? 0;
  const overKey = phase === 'over' ? `${v.round}` : null;
  if (overKey && ui.overSeen !== overKey && 'overSeen' in ui) sound(v.winner === me ? 'win' : 'lose');
  ui.overSeen = overKey;

  const recentGain = v.roll && v.gain_seq >= v.roll.seq && v.gain.some((x) => x) ? v.gain : null;
  // What your own roll did, this turn: the number, and what it brought you.
  const myRoll = myTurn && v.roll?.by === me && phase !== 'roll' && phase !== 'over' ? v.roll : null;
  const rolled = myRoll ? `You rolled <b>${myRoll.sum}</b>${myRoll.sum === 7 ? ': the robber wakes up' : recentGain ? '' : ' · nothing for you'}` : '';
  const note = v.note && v.note.seq !== ui.noteSeen ? v.note : null;

  let title = '', sub = '', body = '', foot = '';
  const heading = (t, s = '') => { title = t; sub = s; };

  const mapPick = (what, ids, confirmLabel, hint) => {
    const kind = SPOT_KIND[what];
    const chosen = ids.includes(ui.spot) ? ui.spot : null;
    let extra = '';
    if (what === 'robber' && chosen != null) {
      const vs = v.legal.robber_victims[v.legal.robber.indexOf(chosen)] || [];
      extra = `<p class="ct-hint">${vs.length ? `You can rob ${vs.map(name).join(' or ')}` : 'Nobody to rob there'}</p>`;
    }
    body += `<p class="ct-hint">${hint}</p>${miniMap(v, players, kind, ids, chosen)}${extra}`;
    foot = `<button class="btn primary" data-a="confirm" ${chosen == null ? 'disabled' : ''}>${chosen == null ? 'Tap a glowing spot' : confirmLabel}</button>`;
    ui.mode = ui.mode || what;
    ui.confirm = () => {
      if (chosen == null) return;
      if (what === 'road') send({ type: 'road', edge: chosen });
      if (what === 'settlement') send({ type: 'settlement', vertex: chosen });
      if (what === 'city') send({ type: 'city', vertex: chosen });
      if (what === 'robber') send({ type: 'robber', hex: chosen });
      resetPick();
    };
    ui.pickWhat = what;
  };

  if (phase === 'over') {
    const won = v.winner === me;
    heading(won ? 'You win!' : `${name(v.winner)} wins`, `You finished with ${v.total_vp} points.`);
    body += hand(v.res, { small: true });
    foot = '<button class="btn primary" data-a="rematch">New game</button>';
  } else if (v.owe > 0) {
    // ------------------------------------------------------- discard
    const tot = ui.disc.reduce((a, b) => a + b, 0);
    heading('The robber!', `You hold more than 7 cards. Discard ${v.owe}.`);
    body += `<div class="ct-steps">${RES.map((r, i) => `<div class="ct-step ct-f-${r}">
      <span>${RES_LABEL[i]}</span><b>${ui.disc[i]}<small>/${v.res[i]}</small></b>
      <div><button class="btn" data-d="${i}" data-n="-1" ${ui.disc[i] ? '' : 'disabled'}>−</button>
      <button class="btn" data-d="${i}" data-n="1" ${ui.disc[i] < v.res[i] && tot < v.owe ? '' : 'disabled'}>+</button></div></div>`).join('')}</div>`;
    foot = `<button class="btn primary" data-a="discard" ${tot === v.owe ? '' : 'disabled'}>Discard ${tot} of ${v.owe}</button>`;
  } else if (phase === 'discard') {
    heading('The robber!', 'Waiting for players to discard…');
    body += hand(v.res);
  } else if (!myTurn) {
    // ------------------------------------------------- someone else
    const wait = {
      setup_settlement: 'is placing a settlement', setup_road: 'is placing a road', roll: 'is rolling',
      robber: 'is moving the robber', steal: 'is picking whom to rob', road_building: 'is building roads',
    }[phase] || 'is building and trading';
    const theirRoll = v.roll && v.roll.by === v.turn && phase !== 'roll' ? `${name(v.turn)} rolled <b>${v.roll.sum}</b>` : '';
    heading(recentGain ? 'You collected' : `${name(v.turn)} ${wait}`, recentGain ? `<span class="ct-good">+${resText(recentGain)}</span>${theirRoll ? ` · ${theirRoll}` : ''}` : theirRoll || 'Watch the main screen');
    body += hand(v.res, { gain: recentGain });
    body += offerCard(v, name);
    body += devList(v, false);
  } else if (phase === 'setup_settlement') {
    const placed = v.buildings.some((b) => b.owner === me);
    heading(placed ? 'Second settlement' : 'First settlement',
      placed ? 'This one collects a card from each touching hex.' : 'Pick a corner for your first settlement.');
    mapPick('settlement', v.legal.settlements, 'Settle here', 'Corners next to another settlement are not allowed.');
  } else if (phase === 'setup_road') {
    heading('Place a road', 'Next to the settlement you just built.');
    mapPick('road', v.legal.roads, 'Build road here', 'Tap a glowing edge.');
  } else if (phase === 'roll') {
    // ---------------------------------------------------- the dice
    heading('Your turn', 'Tap the dice to roll.');
    body += `<button class="ct-roll" data-a="roll" aria-label="Roll the dice">${dieSvg(ui.d1 || 3)}${dieSvg(ui.d2 || 5)}<span>Tap to roll</span></button>`;
    body += hand(v.res, { small: true });
    body += devList(v, true);
  } else if (phase === 'robber') {
    heading('Move the robber', myRoll?.sum === 7 ? `${rolled}. It blocks a hex and lets you rob a neighbour.` : 'It blocks a hex and lets you rob a neighbour.');
    mapPick('robber', v.legal.robber, 'Move robber here', 'Tap any other hex.');
  } else if (phase === 'steal') {
    heading('Rob whom?', 'You take one random card.');
    body += `<div class="ct-list">${v.legal.steal.map((p) => {
      const pub = v.players.find((x) => x.pid === p);
      return `<button class="btn ct-who" data-steal="${esc(p)}" style="--pc:${pc(players, p)}"><i></i>${name(p)}<span class="muted">${pub.cards} cards</span></button>`;
    }).join('')}</div>`;
  } else if (phase === 'road_building') {
    heading('Road Building', `${v.free_roads} free road${v.free_roads === 1 ? '' : 's'} to place.`);
    mapPick('road', v.legal.roads, 'Build free road', 'Tap a glowing edge.');
  } else if (ui.mode && SPOT_KIND[ui.mode]) {
    // ------------------------------------------------- build on map
    const ids = { road: v.legal.roads, settlement: v.legal.settlements, city: v.legal.cities }[ui.mode];
    heading(`Build a ${BUILD_LABEL[ui.mode].toLowerCase()}`, `Costs ${costChips(COST[ui.mode])}`);
    mapPick(ui.mode, ids, `Build ${BUILD_LABEL[ui.mode].toLowerCase()} here`, 'The same spots glow on the main screen.');
    foot += '<button class="btn ghost" data-a="back">Cancel</button>';
  } else if (ui.mode === 'trade') {
    heading('Trade', 'With the bank and harbours, or the other players.');
    body += hand(v.res, { small: true });
    body += tradeScreen(v, players, name);
    foot = '<button class="btn" data-a="back">Done</button>';
  } else if (ui.mode === 'plenty' || ui.mode === 'monopoly') {
    const plenty = ui.mode === 'plenty';
    heading(plenty ? 'Year of Plenty' : 'Monopoly', plenty ? 'Take any 2 cards from the bank.' : 'Name a resource: everyone gives you all of theirs.');
    body += `<div class="ct-hand pick">${RES.map((r, i) => `<button class="ct-card ct-f-${r} ${ui.pick.includes(i) ? 'on' : ''}" data-pick="${i}">
      <b>${plenty ? ui.pick.filter((x) => x === i).length || '' : ''}</b><span>${RES_LABEL[i]}</span></button>`).join('')}</div>`;
    const ready = plenty ? ui.pick.length === 2 : ui.pick.length === 1;
    foot = `<button class="btn primary" data-a="play-${ui.mode}" ${ready ? '' : 'disabled'}>${plenty ? 'Take these 2' : 'Claim them all'}</button>
      <button class="btn ghost" data-a="back">Cancel</button>`;
  } else {
    // -------------------------------------------------- main menu
    heading(recentGain ? 'You collected' : 'Build and trade', [rolled, recentGain ? `<span class="ct-good">+${resText(recentGain)}</span>` : `You have ${v.total_vp} points${v.vp_cards ? ` (${v.vp_cards} hidden)` : ''}.`].filter(Boolean).join(' · '));
    body += hand(v.res, { gain: recentGain });
    body += `<div class="ct-builds">${['road', 'settlement', 'city', 'dev'].map((k) => {
      const ok = v.can[k];
      const why = ok ? 'Ready' : missingText(v, k);
      return `<button class="ct-build ${ok ? 'ok' : ''}" data-build="${k}" ${ok ? '' : 'disabled'}>
        <span class="nm">${BUILD_LABEL[k]}</span><span class="cost">${costChips(COST[k])}</span><span class="st">${why}</span></button>`;
    }).join('')}</div>`;
    body += offerCard(v, name);
    body += devList(v, true);
    foot = `<div class="ct-row"><button class="btn" data-a="trade">Trade</button><button class="btn primary" data-a="end">End turn</button></div>`;
  }

  const noteHtml = note ? `<div class="ct-note"><span>${logLine(note.text, players)}</span><button class="link" data-a="note">OK</button></div>` : '';

  el = freshRoot(el);
  el.innerHTML = `<div class="ct-phone" data-phase="${phase}" data-turn="${esc(v.turn)}" data-me="${esc(me)}" data-seq="${v.seq}">
    <div class="ct-top"><span class="ct-turn" style="--pc:${pc(players, v.turn)}">${myTurn ? 'Your turn' : `${name(v.turn)}'s turn`}</span>
      <span class="ct-vp">${v.total_vp} VP${v.vp_cards ? ` · ${v.vp_cards} hidden` : ''}</span></div>
    ${noteHtml}
    <h2>${title}</h2>${sub ? `<p class="ct-sub">${sub}</p>` : ''}
    ${body}
    <div class="ct-foot">${foot}</div>
  </div>`;

  // ----------------------------------------------------------- taps
  onTap(el, '[data-spot]', (b) => {
    ui.spot = +b.dataset.spot;
    send({ type: 'aim', what: ui.pickWhat, spot: ui.spot });
    rerender();
  });
  onTap(el, '[data-build]', (b) => {
    const k = b.dataset.build;
    if (k === 'dev') { send({ type: 'buy_dev' }); return; }
    ui.mode = k; ui.spot = null;
    send({ type: 'aim', what: k });
    rerender();
  });
  onTap(el, '[data-d]', (b) => {
    const i = +b.dataset.d;
    ui.disc[i] = Math.max(0, ui.disc[i] + +b.dataset.n);
    rerender();
  });
  onTap(el, '[data-steal]', (b) => send({ type: 'steal', victim: b.dataset.steal }));
  onTap(el, '[data-pick]', (b) => {
    const i = +b.dataset.pick;
    if (ui.mode === 'monopoly') ui.pick = [i];
    else if (ui.pick.length < 2) ui.pick.push(i);
    else ui.pick = [i];
    rerender();
  });
  onTap(el, '[data-play]', (b) => {
    const k = b.dataset.play;
    if (k === 'knight') send({ type: 'knight' });
    if (k === 'road_building') send({ type: 'road_building' });
    if (k === 'plenty' || k === 'monopoly') { ui.mode = k; ui.pick = []; rerender(); }
  });
  onTap(el, '[data-tg]', (b) => {
    const [side, i, n] = b.dataset.tg.split(':');
    const arr = side === 'give' ? ui.tGive : ui.tGet;
    arr[+i] = Math.max(0, Math.min(side === 'give' ? v.res[+i] : 9, arr[+i] + +n));
    if (arr[+i] > 0) (side === 'give' ? ui.tGet : ui.tGive)[+i] = 0;
    rerender();
  });
  onTap(el, '[data-to]', (b) => { ui.tTo = b.dataset.to || null; rerender(); });
  onTap(el, '[data-bg]', (b) => { ui.bankGive = +b.dataset.bg; if (ui.bankGet === ui.bankGive) ui.bankGet = null; rerender(); });
  onTap(el, '[data-bt]', (b) => { ui.bankGet = +b.dataset.bt; rerender(); });
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'roll') {
      b.classList.add('rolling');
      vibrate(25, { silent: true });
      setTimeout(() => send({ type: 'roll' }), 250);
    }
    if (a === 'confirm') ui.confirm?.();
    if (a === 'back') { if (ui.pickWhat || SPOT_KIND[ui.mode]) send({ type: 'aim' }); resetPick(); ui.pickWhat = null; rerender(); }
    if (a === 'trade') { ui.mode = 'trade'; rerender(); }
    if (a === 'end') { resetPick(); send({ type: 'end_turn' }); }
    if (a === 'discard') { send({ type: 'discard', res: ui.disc }); ui.disc = [0, 0, 0, 0, 0]; }
    if (a === 'rematch') send({ type: 'rematch' });
    if (a === 'note') { ui.noteSeen = v.note?.seq; rerender(); }
    if (a === 'play-plenty') { send({ type: 'plenty', a: ui.pick[0], b: ui.pick[1] }); resetPick(); }
    if (a === 'play-monopoly') { send({ type: 'monopoly', res: ui.pick[0] }); resetPick(); }
    if (a === 'bank' && ui.bankGive != null && ui.bankGet != null) { send({ type: 'bank', give: ui.bankGive, get: ui.bankGet }); }
    if (a === 'offer') {
      send({ type: 'offer', give: ui.tGive, get: ui.tGet, to: ui.tTo });
    }
    if (a === 'cancel-offer') send({ type: 'cancel_offer' });
    if (a === 'accept') send({ type: 'accept' });
    if (a === 'decline') send({ type: 'decline' });
  });
}

function missingText(v, k) {
  if (v.phase !== 'main') return '';
  const have = v.res;
  const short = COST[k].some((n, i) => have[i] < n);
  if (short) return 'Missing';
  if (k === 'dev') return 'Sold out';
  return 'No spot';
}

function devList(v, mine) {
  if (!v.devs.length) return '';
  return `<div class="ct-cap">Development cards</div><div class="ct-devs">${v.devs.map((d) => {
    const total = d.count + d.fresh;
    const info = d.kind === 'victory' ? 'Counts on its own' : d.fresh && !d.count ? 'Playable next turn' : '';
    const btn = mine && d.playable ? `<button class="btn primary small" data-play="${d.kind}">Play</button>` : `<span class="muted small">${info}</span>`;
    return `<div class="ct-dev ${d.kind}"><b>${esc(d.name)}${total > 1 ? ` ×${total}` : ''}</b>${btn}</div>`;
  }).join('')}</div>`;
}

function offerCard(v, name) {
  const o = v.offer;
  if (!o) return '';
  const line = `${resText(o.give)} <span class="muted">for</span> ${resText(o.get)}`;
  if (o.mine) {
    const who = o.to ? name(o.to) : 'everyone';
    const dec = o.declined.length ? `<p class="ct-hint">Declined by ${o.declined.map(name).join(', ')}</p>` : '<p class="ct-hint">Waiting for an answer…</p>';
    return `<div class="ct-offer"><div class="ct-cap">Your offer to ${who}</div><div class="ln">You give ${line}</div>${dec}
      <button class="btn" data-a="cancel-offer">Withdraw offer</button></div>`;
  }
  const declined = o.declined.includes(v.me);
  return `<div class="ct-offer in"><div class="ct-cap">${name(o.from)} offers you</div>
    <div class="ln">${resText(o.give)} <span class="muted">for your</span> ${resText(o.get)}</div>
    ${declined ? '<p class="ct-hint">You declined.</p>' : `<div class="ct-row">
      <button class="btn" data-a="decline">Decline</button>
      <button class="btn primary" data-a="accept" ${o.can_accept ? '' : 'disabled'}>${o.can_accept ? 'Accept' : 'Not enough cards'}</button></div>`}</div>`;
}

function tradeScreen(v, players, name) {
  // bank
  const g = ui.bankGive, t = ui.bankGet;
  const okBank = g != null && t != null && v.res[g] >= v.rates[g] && v.bank[t] > 0;
  let h = `<div class="ct-cap">Bank and harbours</div>
    <div class="ct-bank"><div class="ct-mini">${RES.map((r, i) => `<button class="ct-tag ct-f-${r} ${g === i ? 'on' : ''}" data-bg="${i}" ${v.res[i] >= v.rates[i] ? '' : 'disabled'}>
      ${v.rates[i]} ${RES_LABEL[i]}</button>`).join('')}</div>
    <div class="ct-arrow">for 1</div>
    <div class="ct-mini">${RES.map((r, i) => `<button class="ct-tag ct-f-${r} ${t === i ? 'on' : ''}" data-bt="${i}" ${g === i || !v.bank[i] ? 'disabled' : ''}>${RES_LABEL[i]}</button>`).join('')}</div>
    <button class="btn" data-a="bank" ${okBank ? '' : 'disabled'}>${okBank ? `Trade ${v.rates[g]} ${RES[g]} for 1 ${RES[t]}` : 'Pick what to give and get'}</button></div>`;

  // players
  if (v.offer && v.offer.mine) return h + offerCard(v, name);
  const others = v.order.filter((p) => p !== v.me);
  const sum = (a) => a.reduce((x, y) => x + y, 0);
  const okOffer = sum(ui.tGive) > 0 && sum(ui.tGet) > 0 && ui.tGive.every((n, i) => n <= v.res[i]);
  h += `<div class="ct-cap">Offer to players</div><div class="ct-tgrid">
    <span></span>${RES.map((r, i) => `<span class="hd ct-f-${r}">${RES_LABEL[i]}</span>`).join('')}
    ${['give', 'get'].map((side) => `<span class="lb">${side === 'give' ? 'Give' : 'Get'}</span>${RES.map((r, i) => {
      const n = (side === 'give' ? ui.tGive : ui.tGet)[i];
      return `<span class="cell"><button data-tg="${side}:${i}:1" ${side === 'give' && n >= v.res[i] ? 'disabled' : ''}>+</button><b>${n}</b><button data-tg="${side}:${i}:-1" ${n ? '' : 'disabled'}>−</button></span>`;
    }).join('')}`).join('')}
  </div>
  <div class="ct-mini to"><button class="ct-tag ${ui.tTo ? '' : 'on'}" data-to="">Anyone</button>${others.map((p) => `<button class="ct-tag who ${ui.tTo === p ? 'on' : ''}" data-to="${esc(p)}" style="--pc:${pc(players, p)}">${name(p)}</button>`).join('')}</div>
  <button class="btn primary" data-a="offer" ${okOffer ? '' : 'disabled'}>Make offer</button>`;
  return h;
}

export default {
  id: 'catan',
  name: 'Catan',
  blurb: 'Settle the island. Your cards stay on your phone; the dice roll on the main screen.',
  players: [3, 4],
  renderTV,
  renderPhone,
};
