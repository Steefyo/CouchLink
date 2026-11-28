// Battleship — TV shows both oceans with shots only; ships appear once sunk.
// Each phone shows your own fleet and a targeting grid.

import { esc, onTap, vibrate, cellName, COLS, colorById } from '../ui.js';

const SIZE = 10;
const FLEET = [
  { id: 'carrier', name: 'Carrier', len: 5 },
  { id: 'battleship', name: 'Battleship', len: 4 },
  { id: 'cruiser', name: 'Cruiser', len: 3 },
  { id: 'submarine', name: 'Submarine', len: 3 },
  { id: 'destroyer', name: 'Destroyer', len: 2 },
];

// ------------------------------------------------------------------ rules

export function shipCells(s) {
  const out = [];
  for (let i = 0; i < s.len; i++) out.push(s.dir === 'h' ? [s.r, s.c + i] : [s.r + i, s.c]);
  return out;
}

export function fleetValid(ships) {
  const seen = new Set();
  for (const s of ships) {
    for (const [r, c] of shipCells(s)) {
      if (r < 0 || c < 0 || r >= SIZE || c >= SIZE) return false;
      const k = r * SIZE + c;
      if (seen.has(k)) return false;
      seen.add(k);
    }
  }
  return true;
}

export function randomFleet(rand = Math.random) {
  for (;;) {
    const ships = [];
    let ok = true;
    for (const f of FLEET) {
      let placed = false;
      for (let tries = 0; tries < 200 && !placed; tries++) {
        const dir = rand() < 0.5 ? 'h' : 'v';
        const r = Math.floor(rand() * (dir === 'v' ? SIZE - f.len + 1 : SIZE));
        const c = Math.floor(rand() * (dir === 'h' ? SIZE - f.len + 1 : SIZE));
        const s = { ...f, r, c, dir };
        if (fleetValid([...ships, s])) { ships.push(s); placed = true; }
      }
      if (!placed) { ok = false; break; }
    }
    if (ok) return ships;
  }
}

const isHit = (side, r, c) => side.shots.some((s) => s.r === r && s.c === c);
const shipSunk = (side, ship) => shipCells(ship).every(([r, c]) => isHit(side, r, c));
const afloat = (side) => side.ships.filter((s) => !shipSunk(side, s)).length;

function freshSides(order) {
  const sides = {};
  for (const pid of order) sides[pid] = { ships: randomFleet(), shots: [], ready: false, buzz: 0 };
  return sides;
}

function setup(players) {
  const order = players.map((p) => p.pid);
  return { phase: 'place', order, turn: 0, sides: freshSides(order), last: null, seq: 0, winner: null, round: 1 };
}

function other(state, pid) {
  return state.order.find((p) => p !== pid);
}

function action(state, pid, a) {
  const me = state.sides[pid];
  if (!me || !a) return;

  if (state.phase === 'place') {
    if (a.type === 'shuffle' && !me.ready) me.ships = randomFleet();
    if (a.type === 'move' && !me.ready) {
      const idx = me.ships.findIndex((s) => s.id === a.ship);
      if (idx < 0) return;
      const moved = { ...me.ships[idx], r: a.r | 0, c: a.c | 0, dir: a.dir === 'v' ? 'v' : 'h' };
      const next = me.ships.map((s, i) => (i === idx ? moved : s));
      if (fleetValid(next)) me.ships = next;
    }
    if (a.type === 'ready') me.ready = !me.ready;
    if (state.order.every((p) => state.sides[p].ready)) state.phase = 'fire';
    return;
  }

  if (state.phase === 'fire' && a.type === 'fire') {
    if (state.order[state.turn] !== pid) return;
    const r = a.r | 0, c = a.c | 0;
    if (r < 0 || c < 0 || r >= SIZE || c >= SIZE) return;
    const target = state.sides[other(state, pid)];
    if (isHit(target, r, c)) return; // already shot there
    const ship = target.ships.find((s) => shipCells(s).some(([sr, sc]) => sr === r && sc === c));
    target.shots.push({ r, c, hit: !!ship });
    const sunk = ship && shipSunk(target, ship) ? ship.name : null;
    if (ship) target.buzz++;
    state.seq++;
    state.last = { seq: state.seq, by: pid, target: other(state, pid), r, c, hit: !!ship, sunk };
    if (afloat(target) === 0) {
      state.phase = 'over';
      state.winner = pid;
    } else {
      state.turn = 1 - state.turn;
    }
    return;
  }

  if (state.phase === 'over' && a.type === 'rematch') {
    state.order.reverse(); // the other captain fires first next round
    Object.assign(state, {
      phase: 'place', turn: 0, sides: freshSides(state.order), last: null, winner: null, round: state.round + 1,
    });
  }
}

// ------------------------------------------------------------------ views

function publicBoard(state, pid) {
  const side = state.sides[pid];
  const reveal = state.phase === 'over';
  return {
    shots: side.shots,
    sunk: side.ships.filter((s) => reveal || shipSunk(side, s)).map((s) => ({
      name: s.name, cells: shipCells(s), sunk: shipSunk(side, s),
    })),
    afloat: afloat(side),
    ready: side.ready,
  };
}

function publicView(state) {
  const boards = {};
  for (const pid of state.order) boards[pid] = publicBoard(state, pid);
  return {
    phase: state.phase, order: state.order, turn: state.order[state.turn],
    boards, last: state.last, winner: state.winner, round: state.round,
  };
}

function privateView(state, pid) {
  const pub = publicView(state);
  const side = state.sides[pid];
  if (!side) return { ...pub, spectator: true };
  return {
    ...pub,
    me: pid,
    opp: other(state, pid),
    fleet: side.ships.map((s) => ({ ...s, cells: shipCells(s), sunk: shipSunk(side, s) })),
    incoming: side.shots,
    ready: side.ready,
    buzz: side.buzz,
  };
}

// ---------------------------------------------------------------- shared UI

/** Build a 10x10 grid. cellFn(r, c) -> { cls, label } */
function grid(cellFn, { labels = true, cls = '' } = {}) {
  let h = `<div class="bs-grid ${cls}">`;
  if (labels) {
    h += '<div class="bs-lab"></div>';
    for (let c = 0; c < SIZE; c++) h += `<div class="bs-lab">${COLS[c]}</div>`;
  }
  for (let r = 0; r < SIZE; r++) {
    if (labels) h += `<div class="bs-lab">${r + 1}</div>`;
    for (let c = 0; c < SIZE; c++) {
      const v = cellFn(r, c);
      h += `<div class="bs-c ${v.cls || ''}" data-r="${r}" data-c="${c}">${v.label || ''}</div>`;
    }
  }
  return h + '</div>';
}

const key = (r, c) => r * SIZE + c;

function oceanCellFn(board, { highlight, fresh } = {}) {
  const shots = new Map(board.shots.map((s) => [key(s.r, s.c), s]));
  const sunk = new Map();
  for (const s of board.sunk) for (const [r, c] of s.cells) sunk.set(key(r, c), s);
  return (r, c) => {
    const k = key(r, c);
    const shot = shots.get(k);
    const ship = sunk.get(k);
    let cls = 'sea', label = '';
    if (ship) cls = ship.sunk ? 'sunk' : 'ship';
    if (shot) { cls += shot.hit ? ' hit' : ' miss'; label = shot.hit ? '✕' : '•'; }
    if (highlight === k) cls += ' sel';
    if (fresh === k) cls += ' fresh';
    return { cls, label };
  };
}

// -------------------------------------------------------------------- TV

let tvSeenSeq = 0;

function renderTV(el, v, { players }) {
  const name = (pid) => esc(players[pid]?.name || '?');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const animate = v.last && v.last.seq !== tvSeenSeq;
  if (v.last) tvSeenSeq = v.last.seq;

  let banner;
  if (v.phase === 'place') {
    banner = `<div class="bs-banner">Place your fleets on your phones</div>`;
  } else if (v.phase === 'over') {
    banner = `<div class="bs-banner big" style="--pc:${color(v.winner)}"><b>${name(v.winner)}</b> wins!</div>`;
  } else if (v.last) {
    const L = v.last;
    const result = L.sunk ? `Sunk ${esc(L.sunk)}!` : L.hit ? 'Hit' : 'Miss';
    banner = `<div class="bs-banner ${animate ? 'suspense' : ''}">
      <span>${name(L.by)} fires at ${cellName(L.r, L.c)}</span>
      <span class="bs-result ${L.hit ? 'hit' : 'miss'}">${result}</span></div>`;
  } else {
    banner = `<div class="bs-banner"><b>${name(v.turn)}</b> fires first</div>`;
  }

  const ocean = (pid) => {
    const b = v.boards[pid];
    const fresh = v.last && v.last.target === pid && animate ? key(v.last.r, v.last.c) : undefined;
    let status;
    if (v.phase === 'place') status = b.ready ? 'Ready ✓' : 'Placing ships…';
    else status = `${b.afloat} ship${b.afloat === 1 ? '' : 's'} afloat`;
    const aiming = v.phase === 'fire' && v.turn !== pid;
    return `<div class="bs-ocean ${aiming ? 'targeted' : ''}">
      <div class="bs-ocean-title"><i style="background:${color(pid)}"></i>${name(pid)}'s waters · ${status}</div>
      ${grid(oceanCellFn(b, { fresh }), { cls: 'tv' })}
    </div>`;
  };

  el.innerHTML = `<div class="bs-tv">${banner}<div class="bs-oceans">${v.order.map(ocean).join('')}</div>
    ${v.phase === 'fire' ? `<div class="bs-hint">${name(v.turn)} is aiming…</div>` : ''}</div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { sel: null, dir: null, aim: null, buzz: 0, peek: false, turnSeen: null };

function renderPhone(el, v, { send, players }) {
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this round on the TV.</p>'; return; }
  const oppName = esc(players[v.opp]?.name || 'Opponent');

  if (v.buzz > ui.buzz) vibrate([90, 50, 180]);
  ui.buzz = v.buzz;
  const myTurn = v.phase === 'fire' && v.turn === v.me;
  if (myTurn && ui.turnSeen !== v.last?.seq) vibrate(40);
  ui.turnSeen = myTurn ? v.last?.seq : null;

  if (v.phase === 'place') return renderPlace(el, v, send);

  const myBoard = { shots: v.incoming, sunk: v.fleet.map((s) => ({ name: s.name, cells: s.cells, sunk: s.sunk })) };
  const fleetLeft = v.fleet.filter((s) => !s.sunk).length;
  const showTarget = v.phase === 'fire' ? (myTurn !== ui.peek) : ui.peek;

  let head, body, foot = '';
  if (v.phase === 'over') {
    const won = v.winner === v.me;
    head = `<h2>${won ? 'Victory!' : 'Defeated'}</h2><p class="muted">${won ? `You sank ${oppName}'s fleet.` : `${oppName} sank your fleet.`}</p>`;
    foot = `<button class="btn primary" data-a="rematch">Rematch</button>`;
  } else if (myTurn) {
    head = `<h2>Your turn — tap to aim</h2>`;
    const can = ui.aim != null && !v.boards[v.opp].shots.some((s) => key(s.r, s.c) === ui.aim);
    foot = `<button class="btn primary" data-a="fire" ${can ? '' : 'disabled'}>
      ${can ? `Fire at ${cellName(Math.floor(ui.aim / SIZE), ui.aim % SIZE)}` : 'Pick a square'}</button>`;
  } else {
    const L = v.last;
    head = L && L.target === v.me
      ? `<h2>${L.sunk ? `Your ${esc(L.sunk)} was sunk` : L.hit ? `Hit at ${cellName(L.r, L.c)}` : `${oppName} missed`}</h2>`
      : `<h2>${oppName} is aiming…</h2>`;
    foot = `<div class="pill">Look at the TV</div>`;
  }

  if (showTarget) {
    body = `<div class="cap">Your shots on ${oppName}'s waters</div>` +
      grid(oceanCellFn(v.boards[v.opp], { highlight: myTurn ? ui.aim : undefined }), { cls: `phone ${myTurn ? 'aim' : ''}` });
  } else {
    body = `<div class="cap">Your fleet · ${fleetLeft} of ${v.fleet.length} afloat</div>` +
      grid(oceanCellFn(myBoard), { cls: 'phone mine' });
  }

  el = freshRoot(el);
  el.innerHTML = `<div class="bs-phone">${head}${body}
    <button class="link" data-a="peek">${showTarget ? 'Show my fleet' : `Show ${oppName}'s waters`}</button>
    <div class="foot">${foot}</div></div>`;

  if (myTurn && showTarget) {
    onTap(el, '.bs-c', (c) => {
      ui.aim = key(+c.dataset.r, +c.dataset.c);
      renderPhone(el.parentNode, v, { send, players });
    });
  }
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'peek') { ui.peek = !ui.peek; renderPhone(el.parentNode, v, { send, players }); }
    if (a === 'fire' && ui.aim != null) {
      send({ type: 'fire', r: Math.floor(ui.aim / SIZE), c: ui.aim % SIZE });
      ui.aim = null; ui.peek = false;
    }
    if (a === 'rematch') { ui.peek = false; send({ type: 'rematch' }); }
  });
}

function renderPlace(el, v, send) {
  const owner = new Map();
  for (const s of v.fleet) for (const [r, c] of s.cells) owner.set(key(r, c), s.id);
  const sel = v.fleet.find((s) => s.id === ui.sel);

  const cellFn = (r, c) => {
    const id = owner.get(key(r, c));
    if (!id) return { cls: 'sea' };
    return { cls: 'ship' + (id === ui.sel ? ' picked' : '') };
  };

  const help = v.ready
    ? 'Waiting for the other captain…'
    : sel ? `Tap a square to move the ${esc(sel.name)} there` : 'Tap a ship to move it, or shuffle';

  el = freshRoot(el);
  el.innerHTML = `<div class="bs-phone">
    <h2>${v.ready ? 'Fleet locked in' : 'Place your fleet'}</h2>
    <p class="muted">${help}</p>
    ${grid(cellFn, { cls: 'phone place' })}
    <div class="row">
      <button class="btn" data-a="rotate" ${sel && !v.ready ? '' : 'disabled'}>Rotate</button>
      <button class="btn" data-a="shuffle" ${v.ready ? 'disabled' : ''}>Shuffle</button>
    </div>
    <div class="foot"><button class="btn ${v.ready ? '' : 'primary'}" data-a="ready">${v.ready ? 'Change fleet' : 'Ready'}</button></div>
  </div>`;

  onTap(el, '.bs-c', (c) => {
    if (v.ready) return;
    const r = +c.dataset.r, col = +c.dataset.c;
    const id = owner.get(key(r, col));
    if (id && id !== ui.sel) { ui.sel = id; renderPlace(el.parentNode, v, send); return; }
    if (sel) {
      send({ type: 'move', ship: sel.id, r, c: col, dir: sel.dir });
      ui.sel = null;
    }
  });
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'shuffle') { ui.sel = null; send({ type: 'shuffle' }); }
    if (a === 'ready') { ui.sel = null; send({ type: 'ready' }); }
    if (a === 'rotate' && sel) send({ type: 'move', ship: sel.id, r: sel.r, c: sel.c, dir: sel.dir === 'h' ? 'v' : 'h' });
  });
}

export default {
  id: 'battleship',
  name: 'Battleship',
  blurb: 'Hide your fleet on your phone. Shots land on the TV.',
  players: [2, 2],
  setup,
  action,
  publicView,
  privateView,
  renderTV,
  renderPhone,
};
