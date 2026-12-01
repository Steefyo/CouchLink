// Battleship renderers. The rules live in rust/games/battleship (wasm).
// TV shows both oceans with shots only; ships appear once sunk.
// Each phone shows your own fleet and a targeting grid.

import { esc, onTap, vibrate, sound, cellName, COLS, colorById, useGameCss } from '../ui.js';

const SIZE = 10;

// ---------------------------------------------------------------- shared UI

/** Build a 10x10 grid. cellFn(r, c) -> { cls, label } */
/** hit: the colour of whoever shot at this grid. */
function grid(cellFn, { labels = true, cls = '', hit = '' } = {}) {
  let h = `<div class="bs-grid ${cls}"${hit ? ` style="--hit:${hit}"` : ''}>`;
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
  useGameCss('battleship');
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
      ${grid(oceanCellFn(b, { fresh }), { cls: 'tv', hit: color(v.order.find((p) => p !== pid)) })}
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

// tab: which grid the phone shows. It only changes when the player taps a tab.
const ui = { sel: null, dir: null, aim: null, buzz: 0, tab: 'target', turnSeen: null };

function renderPhone(el, v, { send, players }) {
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this round on the main screen.</p>'; return; }
  const oppName = esc(players[v.opp]?.name || 'Opponent');
  const myHex = colorById(players[v.me]?.color).hex;
  const oppHex = colorById(players[v.opp]?.color).hex;

  if (v.buzz > ui.buzz) vibrate([90, 50, 180]);
  ui.buzz = v.buzz;
  const myTurn = v.phase === 'fire' && v.turn === v.me;
  if (myTurn && ui.turnSeen !== v.last?.seq) vibrate(40);
  ui.turnSeen = myTurn ? v.last?.seq : null;

  if (v.phase === 'place') return renderPlace(el, v, send);

  const myBoard = { shots: v.incoming, sunk: v.fleet.map((s) => ({ name: s.name, cells: s.cells, sunk: s.sunk })) };
  const fleetLeft = v.fleet.filter((s) => !s.sunk).length;
  const showTarget = ui.tab === 'target';

  let head, body, foot = '';
  if (v.phase === 'over') {
    const won = v.winner === v.me;
    head = `<h2>${won ? 'Victory!' : 'Defeated'}</h2><p class="muted">${won ? `You sank ${oppName}'s fleet.` : `${oppName} sank your fleet.`}</p>`;
    foot = `<button class="btn primary" data-a="rematch">Rematch</button>`;
  } else if (myTurn) {
    head = `<h2>Your turn${showTarget ? ' — tap to aim' : ''}</h2>`;
    const can = ui.aim != null && !v.boards[v.opp].shots.some((s) => key(s.r, s.c) === ui.aim);
    foot = showTarget
      ? `<button class="btn primary" data-a="fire" ${can ? '' : 'disabled'}>
          ${can ? `Fire at ${cellName(Math.floor(ui.aim / SIZE), ui.aim % SIZE)}` : 'Pick a square'}</button>`
      : `<button class="btn primary" data-tab="target">Aim at ${oppName}'s waters</button>`;
  } else {
    const L = v.last;
    if (L && L.by === v.me) {
      // Your own shot's result stays on your phone while they aim.
      const res = L.sunk ? `You sank the ${esc(L.sunk)}!` : L.hit ? 'Hit!' : 'Miss';
      head = `<div class="bs-result-ph ${L.sunk ? 'sunk' : L.hit ? 'hit' : 'miss'}" style="--hit:${myHex}">
        <span>${cellName(L.r, L.c)}</span><b>${res}</b></div><p class="muted">${oppName} is aiming…</p>`;
      if (ui.shotSeen !== L.seq) { ui.shotSeen = L.seq; sound(L.hit ? 'alert' : 'tick'); }
    } else {
      head = L && L.target === v.me
        ? `<h2>${L.sunk ? `Your ${esc(L.sunk)} was sunk` : L.hit ? `Hit at ${cellName(L.r, L.c)}` : `${oppName} missed`}</h2>`
        : `<h2>${oppName} is aiming…</h2>`;
    }
    foot = `<div class="pill">Look at the main screen</div>`;
  }

  const tabs = `<div class="bs-tabs">
    <button class="${showTarget ? 'on' : ''}" data-tab="target" style="--tc:${oppHex}"><i></i>${oppName}'s waters</button>
    <button class="${showTarget ? '' : 'on'}" data-tab="fleet" style="--tc:${myHex}"><i></i>My fleet · ${fleetLeft}/${v.fleet.length}</button>
  </div>`;
  body = showTarget
    ? grid(oceanCellFn(v.boards[v.opp], { highlight: myTurn ? ui.aim : undefined }), { cls: `phone ${myTurn ? 'aim' : ''}`, hit: myHex })
    : `<div class="bs-mine" style="--tc:${myHex}">${grid(oceanCellFn(myBoard), { cls: 'phone mine', hit: oppHex })}</div>`;

  el = freshRoot(el);
  el.innerHTML = `<div class="bs-phone">${head}${tabs}${body}<div class="foot">${foot}</div></div>`;

  if (myTurn && showTarget) {
    onTap(el, '.bs-c', (c) => {
      ui.aim = key(+c.dataset.r, +c.dataset.c);
      renderPhone(el.parentNode, v, { send, players });
    });
  }
  onTap(el, '[data-tab]', (b) => { ui.tab = b.dataset.tab; renderPhone(el.parentNode, v, { send, players }); });
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'fire' && ui.aim != null) {
      send({ type: 'fire', r: Math.floor(ui.aim / SIZE), c: ui.aim % SIZE });
      ui.aim = null;
    }
    if (a === 'rematch') { ui.tab = 'target'; send({ type: 'rematch' }); }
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
  blurb: 'Hide your fleet on your phone. Shots land on the main screen.',
  players: [2, 2],
  renderTV,
  renderPhone,
};
