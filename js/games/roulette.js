// Roulette renderers. The rules live in rust/games/roulette (wasm).
// TV: the wheel with its ball, recent numbers, the felt with everyone's chips
// in their own colour, and every seat's stack. The spin is the big moment:
// the wheel turns, the ball drops and bounces into a pocket, the number
// lights up on the felt and winning chips pay out.
// Phone: your betting mat. Pick a chip, tap the felt to stack it, undo,
// clear or repeat, then Ready (or pass).

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

// Sounds play once per event: each cue has a key, and a key only ever
// sounds once (redraws, bots and other players' taps never repeat it).
const cued = new Set();
function cue(key, name, delay = 0) {
  if (cued.has(key)) return;
  if (cued.size > 400) cued.clear();
  cued.add(key);
  if (delay <= 0.02) sound(name);
  else setTimeout(() => sound(name), delay * 1000);
}

// When each chip first landed on the felt, so a redraw doesn't drop it again.
const chipBorn = new Map();
function chipDelay(k) {
  const now = performance.now() / 1000;
  if (!chipBorn.has(k)) { if (chipBorn.size > 600) chipBorn.clear(); chipBorn.set(k, now); }
  return (chipBorn.get(k) - now).toFixed(2);
}

/** CSS clock for the spin: --ss is ms since it started, --rs since the ball landed. */
const spinVars = (ago) => `--ss:${Math.round(ago)}ms;--rs:${Math.round(ago - SPIN_MS)}ms`;

// ------------------------------------------------------------------ rules
// Mirrors rust/games/roulette so the phone can draw and target spots. The
// TV's rules have the final say on every bet.

const WHEEL = [0, 32, 15, 19, 4, 21, 2, 25, 17, 34, 6, 27, 13, 36, 11, 30, 8, 23, 10, 5, 24, 16, 33, 1, 20, 14, 31, 9, 22, 18, 29, 7, 28, 12, 35, 3, 26];
const REDS = new Set([1, 3, 5, 7, 9, 12, 14, 16, 18, 19, 21, 23, 25, 27, 30, 32, 34, 36]);
const colorOf = (n) => (n === 0 ? 'green' : REDS.has(n) ? 'red' : 'black');
const PAYOUT = { straight: 35, split: 17, street: 11, corner: 8, line: 5, dozen: 2, column: 2 };
const DENOMS = [5, 25, 100, 500, 1000];

const SPOTS = (() => {
  const m = new Map();
  const add = (kind, nums, key = `${kind}:${[...nums].sort((a, b) => a - b).join('-')}`) => m.set(key, { key, kind, nums });
  for (let n = 0; n <= 36; n++) add('straight', [n]);
  for (const z of [1, 2, 3]) add('split', [0, z]);
  for (let n = 1; n <= 36; n++) {
    if ((n - 1) % 3 < 2) add('split', [n, n + 1]);
    if (n <= 33) add('split', [n, n + 3]);
  }
  add('street', [0, 1, 2]); add('street', [0, 2, 3]);
  for (let s = 0; s < 12; s++) add('street', [3 * s + 1, 3 * s + 2, 3 * s + 3]);
  add('corner', [0, 1, 2, 3]);
  for (let n = 1; n <= 32; n++) if ((n - 1) % 3 < 2) add('corner', [n, n + 1, n + 3, n + 4]);
  for (let s = 0; s < 11; s++) add('line', [1, 2, 3, 4, 5, 6].map((k) => 3 * s + k));
  const range = (a, b) => Array.from({ length: b - a + 1 }, (_, i) => a + i);
  for (const d of [1, 2, 3]) add('dozen', range(12 * d - 11, 12 * d), `dozen:${d}`);
  for (const c of [1, 2, 3]) add('column', range(0, 11).map((k) => 3 * k + c), `column:${c}`);
  const all = range(1, 36);
  add('red', all.filter((n) => REDS.has(n)), 'red');
  add('black', all.filter((n) => !REDS.has(n)), 'black');
  add('odd', all.filter((n) => n % 2), 'odd');
  add('even', all.filter((n) => !(n % 2)), 'even');
  add('low', range(1, 18), 'low');
  add('high', range(19, 36), 'high');
  return m;
})();

const OUTSIDE_NAMES = {
  'dozen:1': '1st 12', 'dozen:2': '2nd 12', 'dozen:3': '3rd 12',
  'column:1': 'Column 1', 'column:2': 'Column 2', 'column:3': 'Column 3',
  red: 'Red', black: 'Black', odd: 'Odd', even: 'Even', low: '1–18', high: '19–36',
};

/** A short name for a spot: "17", "17/20", "Street 13–15", "Red"… */
function spotName(key) {
  if (OUTSIDE_NAMES[key]) return OUTSIDE_NAMES[key];
  const s = SPOTS.get(key);
  if (!s) return key;
  const n = s.nums;
  switch (s.kind) {
    case 'straight': return String(n[0]);
    case 'split': return n.join('/');
    case 'street': return n[0] === 0 ? `Trio ${n.join('-')}` : `Street ${n[0]}–${n[2]}`;
    case 'corner': return n[0] === 0 ? 'First four' : `Corner ${n.join('-')}`;
    case 'line': return `Line ${n[0]}–${n[5]}`;
    default: return key;
  }
}
const payoutOf = (key) => PAYOUT[SPOTS.get(key)?.kind] ?? 1;

const fmt = (n) => Number(n).toLocaleString('en-US');
const chipLabel = (n) => (n >= 1000 ? `${+(n / 1000).toFixed(n % 1000 ? 1 : 0)}k` : String(n));
const signed = (n) => (n > 0 ? `+${fmt(n)}` : n < 0 ? `−${fmt(-n)}` : '±0');
const describe = (n) => n === 0 ? 'Zero' : `${REDS.has(n) ? 'Red' : 'Black'} · ${n % 2 ? 'odd' : 'even'} · ${n <= 18 ? 'low' : 'high'}`;
const list = (xs) => (xs.length <= 1 ? xs.join('') : `${xs.slice(0, -1).join(', ')} and ${xs[xs.length - 1]}`);

// --------------------------------------------------------------- timing
//
// The main screen and the phones redraw on every update, so the spin is keyed to the
// moment a new spin was first seen. Every render passes how long ago that was
// as a negative animation delay, so a redraw mid-spin picks up where it was.

const SPIN_MS = 6500;   // wheel and ball, until the ball rests
const BALL_AT = 0.8;    // the ball settles in its pocket at this share of the spin
const RESULT_MS = 5500; // the felt keeps the spin's chips and payouts this long

function clock(store, seq) {
  if (store.seq === undefined) { store.seq = seq; store.at = -1e9; } // first look: nothing to replay
  else if (store.seq !== seq) { store.seq = seq; store.at = performance.now(); }
  return performance.now() - store.at;
}

/** Redraws once at `ms` from now with the latest arguments, if still on screen. */
function later(store, ms, fn) {
  clearTimeout(store.timer);
  if (ms > 0 && ms < 60000) store.timer = setTimeout(fn, ms + 30);
}

// --------------------------------------------------------------- the felt
//
// One description per layout, in table units. The main screen lies the table on its
// side (zero on the left, three rows of twelve); the phone stands it up
// (zero on top, twelve rows of three) so every number is a finger wide.

const TV = {
  W: 14, H: 4.6, k: 1.22,
  num: (n) => [1 + Math.floor((n - 1) / 3) + 0.5, 2 - ((n - 1) % 3) + 0.5],
  zero: [0, 0, 1, 3], along: 0, zeroEdge: 1, outer: 1, edge: 3,
  boxes: {
    'column:3': [13, 0, 14, 1], 'column:2': [13, 1, 14, 2], 'column:1': [13, 2, 14, 3],
    'dozen:1': [1, 3, 5, 3.8], 'dozen:2': [5, 3, 9, 3.8], 'dozen:3': [9, 3, 13, 3.8],
    low: [1, 3.8, 3, 4.6], even: [3, 3.8, 5, 4.6], red: [5, 3.8, 7, 4.6],
    black: [7, 3.8, 9, 4.6], odd: [9, 3.8, 11, 4.6], high: [11, 3.8, 13, 4.6],
  },
};

const PH = {
  W: 4.5, H: 13.9, k: 0.47,
  num: (n) => [0.62 + ((n - 1) % 3) + 0.5, 1 + Math.floor((n - 1) / 3) + 0.5],
  zero: [0.62, 0, 3.62, 1], along: 1, zeroEdge: 1, outer: 0, edge: 0.62,
  boxes: {
    'dozen:1': [0, 1, 0.62, 5], 'dozen:2': [0, 5, 0.62, 9], 'dozen:3': [0, 9, 0.62, 13],
    'column:1': [0.62, 13, 1.62, 13.9], 'column:2': [1.62, 13, 2.62, 13.9], 'column:3': [2.62, 13, 3.62, 13.9],
    low: [3.62, 1, 4.5, 3], even: [3.62, 3, 4.5, 5], red: [3.62, 5, 4.5, 7],
    black: [3.62, 7, 4.5, 9], odd: [3.62, 9, 4.5, 11], high: [3.62, 11, 4.5, 13],
  },
};

/** Where a spot's chips sit, in table units. */
function spotPoint(key, G) {
  const box = G.boxes[key];
  if (box) return [(box[0] + box[2]) / 2, (box[1] + box[3]) / 2];
  const s = SPOTS.get(key);
  if (!s) return [0, 0];
  if (s.kind === 'straight' && s.nums[0] === 0) return [(G.zero[0] + G.zero[2]) / 2, (G.zero[1] + G.zero[3]) / 2];
  const pts = s.nums.filter((n) => n > 0).map(G.num);
  const p = [0, 1].map((i) => pts.reduce((a, q) => a + q[i], 0) / pts.length);
  if (s.nums.includes(0)) p[G.along] = G.zeroEdge;
  if (s.kind === 'street' || s.kind === 'line' || (s.kind === 'corner' && s.nums.includes(0))) p[G.outer] = G.edge;
  return p;
}

const pos = (G, x0, y0, x1, y1) =>
  `left:${(x0 / G.W) * 100}%;top:${(y0 / G.H) * 100}%;width:${((x1 - x0) / G.W) * 100}%;height:${((y1 - y0) / G.H) * 100}%`;

const OUT_LABEL = {
  'dozen:1': '1st 12', 'dozen:2': '2nd 12', 'dozen:3': '3rd 12', 'column:1': '2:1', 'column:2': '2:1', 'column:3': '2:1',
  low: '1–18', even: 'Even', odd: 'Odd', high: '19–36',
  red: '<svg class="ru-dia" viewBox="0 0 40 24"><polygon points="20,2 38,12 20,22 2,12" class="red"/></svg>',
  black: '<svg class="ru-dia" viewBox="0 0 40 24"><polygon points="20,2 38,12 20,22 2,12" class="black"/></svg>',
};

/**
 * The felt: number cells and outside boxes, plus a layer of chips.
 * opts.cell(n) / opts.box(key) add classes; chips is HTML for the chip layer.
 */
function felt(G, cls, { cell = () => '', box = () => '', chips = '' } = {}) {
  let h = `<div class="ru-felt ${cls}" style="aspect-ratio:${G.W} / ${(G.H * G.k).toFixed(3)}">`;
  h += `<button class="ru-cell green ${cell(0)}" data-n="0" style="${pos(G, ...G.zero)}"><b>0</b></button>`;
  for (let n = 1; n <= 36; n++) {
    const [x, y] = G.num(n);
    h += `<button class="ru-cell ${colorOf(n)} ${cell(n)}" data-n="${n}" style="${pos(G, x - 0.5, y - 0.5, x + 0.5, y + 0.5)}"><b>${n}</b></button>`;
  }
  for (const [key, r] of Object.entries(G.boxes)) {
    h += `<button class="ru-box ${key.split(':')[0]} ${box(key)}" data-spot="${key}" style="${pos(G, ...r)}"><span>${OUT_LABEL[key]}</span></button>`;
  }
  return h + `<div class="ru-chips">${chips}</div></div>`;
}

/**
 * Chips on the felt. stacks: [{ spot, pid, amount, cls?, tag? }]. Players
 * sharing a spot sit side by side, each stack in its owner's colour.
 */
function chipLayer(G, stacks, players, { size = '' } = {}) {
  const bySpot = new Map();
  for (const s of stacks) {
    if (!bySpot.has(s.spot)) bySpot.set(s.spot, []);
    bySpot.get(s.spot).push(s);
  }
  let h = '', tagHtml = '';
  for (const [spot, here] of bySpot) {
    const [x, y] = spotPoint(spot, G);
    const crowd = here.length > 4 ? 'lots' : here.length > 2 ? 'many' : '';
    h += `<div class="ru-stack ${size} ${crowd}" style="left:${(x / G.W) * 100}%;top:${(y / G.H) * 100}%;--n:${here.length}">`;
    here.forEach((s, i) => {
      const c = colorById(players[s.pid]?.color).hex;
      const label = chipLabel(s.amount);
      const len = label.length > 3 ? 'l4' : label.length > 2 ? 'l3' : '';
      h += `<i class="ru-chip ${len} ${s.cls || ''}" style="--pc:${c};--i:${i}${s.born ? `;--cd:${chipDelay(s.born)}s` : ''}">${label}</i>`;
    });
    h += '</div>';
    // Winnings ride above the whole stack, one tag per winner, in a layer over
    // every chip so no stack ever hides another's tags.
    const tags = here.filter((s) => s.tag).map((s) => `<em style="--pc:${colorById(players[s.pid]?.color).hex}">${s.tag}</em>`);
    const rows = Math.ceil(here.length / (crowd === 'lots' ? 3 : crowd === 'many' ? 2 : here.length));
    if (tags.length) tagHtml += `<div class="ru-tagsat" style="left:${(x / G.W) * 100}%;top:${(y / G.H) * 100}%;--rows:${rows}"><span class="ru-tags">${tags.join('')}</span></div>`;
  }
  return h + tagHtml;
}

// --------------------------------------------------------------- the wheel

const SEG = 360 / 37;
const pt = (r, a) => {
  const t = (a * Math.PI) / 180;
  return `${(200 + r * Math.sin(t)).toFixed(2)} ${(200 - r * Math.cos(t)).toFixed(2)}`;
};

const WHEEL_SVG = (() => {
  let pockets = '', labels = '', frets = '';
  WHEEL.forEach((n, i) => {
    const a0 = i * SEG - SEG / 2, a1 = a0 + SEG;
    pockets += `<path class="ru-pk ${colorOf(n)}" d="M${pt(178, a0)} A178 178 0 0 1 ${pt(178, a1)} L${pt(124, a1)} A124 124 0 0 0 ${pt(124, a0)} Z"/>`;
    frets += `<path d="M${pt(178, a0)} L${pt(124, a0)}"/>`;
    const [x, y] = pt(160, i * SEG).split(' ');
    labels += `<text x="${x}" y="${y}" transform="rotate(${(i * SEG).toFixed(2)} ${x} ${y})">${n}</text>`;
  });
  const spokes = [0, 45, 90, 135].map((a) => `<path d="M${pt(70, a)} L${pt(70, a + 180)}"/>`).join('');
  return `<svg viewBox="0 0 400 400" class="ru-wheel-svg" aria-hidden="true">
    <circle cx="200" cy="200" r="198" class="ru-rim"/>
    <circle cx="200" cy="200" r="186" class="ru-track"/>
    ${pockets}<g class="ru-frets">${frets}</g>
    <circle cx="200" cy="200" r="178" class="ru-ring"/><circle cx="200" cy="200" r="124" class="ru-ring"/>
    <g class="ru-nums">${labels}</g>
    <circle cx="200" cy="200" r="122" class="ru-cone"/>
    <circle cx="200" cy="200" r="88" class="ru-cone-in"/>
    <g class="ru-spokes">${spokes}</g>
    <circle cx="200" cy="200" r="18" class="ru-knob"/>
  </svg>`;
})();

/** The wheel at rest, or spinning `ago` ms into the spin. */
function wheel(v, ago, spinning) {
  const L = v.last;
  if (!L) {
    return `<div class="ru-wheel"><div class="ru-rot" style="--w1:0deg">${WHEEL_SVG}</div>
      <div class="ru-hub"><span class="ru-hub-k">Place your bets</span></div></div>`;
  }
  const idx = WHEEL.indexOf(L.number);
  const prev = v.history.length > 1 ? v.history[v.history.length - 2] : 0;
  const w0 = ((360 - WHEEL.indexOf(prev) * SEG) % 360);
  const target = (360 - idx * SEG) % 360;
  const w1 = w0 + 360 * 3 + ((target - w0 + 360) % 360);
  const b1 = idx * SEG;
  const b0 = b1 + 360 * 4 + 137;
  const style = `--w0:${w0.toFixed(2)}deg;--w1:${w1.toFixed(2)}deg;--b0:${b0.toFixed(2)}deg;--b1:${b1.toFixed(2)}deg;` +
    `--spin:${SPIN_MS}ms;--ball:${Math.round(SPIN_MS * BALL_AT)}ms;--ago:${-Math.round(ago)}ms`;
  const hub = spinning
    ? `<span class="ru-hub-k">No more bets</span>`
    : `<b class="ru-hub-n ${colorOf(L.number)}">${L.number}</b><span class="ru-hub-k">${esc(describe(L.number).split(' · ').slice(0, 2).join(' · '))}</span>`;
  return `<div class="ru-wheel ${spinning ? 'spinning' : ''}">
    <div class="ru-rot ${spinning ? 'go' : ''}" style="${style}">${WHEEL_SVG}
      <div class="ru-orbit ${spinning ? 'go' : ''}"><i class="ru-ball ${spinning ? 'go' : ''}"></i></div>
    </div>
    <div class="ru-hub ${spinning ? '' : 'pop'}">${hub}</div>
  </div>`;
}

// -------------------------------------------------------------------- TV

const tvClock = {};

function renderTV(el, v, ctx) {
  useGameCss('roulette');
  const { players } = ctx;
  const name = (pid) => esc(players[pid]?.name || '?');
  const bot = (pid) => (players[pid]?.bot ? ' <span class="ru-bot" title="Bot">🤖</span>' : '');
  const ago = clock(tvClock, v.last?.seq ?? 0);
  const spinning = !!v.last && ago < SPIN_MS;
  const showing = !!v.last && ago < SPIN_MS + RESULT_MS; // the spin's chips stay on the felt
  later(tvClock, spinning ? SPIN_MS - ago : showing ? SPIN_MS + RESULT_MS - ago : 0, () => {
    if (el.isConnected) renderTV(el, v, ctx);
  });
  const L = v.last;

  // ---- sounds: the ball goes round, rattles into a pocket, and lands
  if (showing) {
    const k = `tv:${L.seq}`;
    cue(`${k}:go`, 'tick', -ago / 1000);
    cue(`${k}:rattle`, 'dice', (SPIN_MS * BALL_AT * 0.62 - ago) / 1000);
    const anyWin = Object.values(L.results).some((r) => r.won && r.net > 0);
    cue(`${k}:land`, anyWin ? 'win' : 'tick', (SPIN_MS - ago) / 1000);
  }

  // ---- banner
  let banner;
  if (spinning) {
    banner = `<div class="ru-banner live"><b>No more bets</b><span>The ball is rolling…</span></div>`;
  } else if (showing) {
    const winners = Object.entries(L.results).filter(([, r]) => r.won && r.net > 0).sort((a, b) => b[1].net - a[1].net);
    const lines = winners.slice(0, 3).map(([pid, r]) =>
      `<span class="ru-win" style="--pc:${colorById(players[pid]?.color).hex}"><i></i>${name(pid)} wins ${fmt(r.net)}${r.best ? ` on ${esc(spotName(r.best.spot))}` : ''}</span>`);
    if (winners.length > 3) lines.push(`<span class="ru-win more">+${winners.length - 3} more</span>`);
    const anyBets = L.bets.length > 0;
    banner = `<div class="ru-banner result ${colorOf(L.number)}">
      <b>The ball landed on ${L.number}</b>
      <span class="ru-wins">${lines.join('') || `<span class="ru-win none">${anyBets ? 'The house takes it' : 'Nobody had chips down'}</span>`}</span></div>`;
  } else {
    const waiting = v.waiting.map(name);
    const everyoneBroke = v.order.every((p) => v.seats[p].broke);
    banner = `<div class="ru-banner"><b>${everyoneBroke ? 'Everyone is out of chips' : 'Place your bets'}</b>
      <span>${everyoneBroke ? 'Rebuy on your phone to play on' : waiting.length ? `Waiting for ${list(waiting)}` : 'Spinning…'}</span></div>`;
  }

  // ---- chips on the felt
  let stacks;
  if (showing) {
    stacks = L.bets.map((b) => ({
      spot: b.spot, pid: b.pid, amount: spinning || !b.returned ? b.amount : b.returned,
      cls: spinning ? 'still' : b.returned > b.amount ? 'won' : b.returned ? 'half' : 'lost',
      tag: !spinning && b.returned > b.amount ? `+${chipLabel(b.returned - b.amount)}` : '',
    }));
  } else {
    const round = v.last?.seq ?? 0;
    stacks = v.order.flatMap((pid) => v.seats[pid].bets.map((b) => ({ spot: b.spot, pid, amount: b.amount, born: `tv:${round}:${pid}:${b.spot}:${b.amount}` })));
  }
  const hit = L && !spinning ? L.number : null;
  const winSpot = (key) => hit != null && showing && SPOTS.get(key)?.nums.includes(hit);
  const table = felt(TV, 'tv', {
    cell: (n) => (n === hit ? (showing ? 'win' : 'last') : ''),
    box: (key) => (winSpot(key) ? 'win' : ''),
    chips: chipLayer(TV, stacks, players),
  });

  // ---- recent numbers, newest first
  const hist = [...v.history].reverse().slice(0, 12);
  const shownHist = spinning ? hist.slice(1) : hist;
  const recent = shownHist.length
    ? shownHist.map((n, i) => `<i class="ru-num ${colorOf(n)} ${i === 0 && !spinning ? 'new' : ''}">${n}</i>`).join('')
    : '<span class="ru-none">No spins yet</span>';

  // ---- seats
  const seats = v.order.map((pid) => {
    const s = v.seats[pid];
    const c = colorById(players[pid]?.color);
    const r = showing && !spinning ? L.results[pid] : null;
    let status;
    if (s.broke) status = '<span class="ru-st broke">Out of chips</span>';
    else if (s.status === 'ready') status = `<span class="ru-st ready">Ready · ${fmt(s.on_table)} down</span>`;
    else if (s.status === 'passed') status = '<span class="ru-st">Sitting out</span>';
    else status = s.on_table ? `<span class="ru-st">Betting · ${fmt(s.on_table)} down</span>` : '<span class="ru-st">Betting…</span>';
    const net = r ? `<span class="ru-net ${r.net > 0 ? 'up' : r.net < 0 ? 'down' : ''}">${signed(r.net)}</span>` : '';
    return `<div class="ru-seat ${r?.won ? 'won' : ''} ${s.broke ? 'out' : ''}" style="--pc:${c.hex}">
      <i class="ru-dot"></i>
      <div class="ru-seat-t"><b>${name(pid)}${bot(pid)}</b>${status}</div>
      <div class="ru-stack-n"><b>${fmt(spinning ? s.chips + s.on_table - (L.results[pid]?.returned ?? 0) : s.chips)}</b>${net}</div>
    </div>`;
  }).join('');

  el.innerHTML = `<div class="ru-tv" style="${spinVars(ago)}">
    <section class="ru-side">
      ${wheel(v, ago, spinning)}
      <div class="ru-recent"><span class="ru-cap">Recent numbers</span><div class="ru-hist">${recent}</div></div>
    </section>
    <section class="ru-main">
      ${banner}
      <div class="ru-rail">${table}</div>
      <div class="ru-seats" style="--cols:${v.order.length > 6 ? 4 : v.order.length > 2 ? 3 : v.order.length}">${seats}</div>
    </section>
  </div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const MODES = [
  { id: 'straight', label: 'Number', hint: 'Tap a number', pick: 'Tap a number' },
  { id: 'split', label: 'Split', hint: 'Tap two numbers side by side', pick: 'Now tap a glowing neighbour' },
  { id: 'street', label: 'Street', hint: 'Tap any number in a row of three', pick: 'Now tap 1, 2 or 3' },
  { id: 'corner', label: 'Corner', hint: 'Tap two numbers corner to corner', pick: 'Now tap a glowing corner' },
  { id: 'line', label: 'Six line', hint: 'Tap two rows next to each other', pick: 'Now tap the row above or below' },
];

const ui = { chip: 25, mode: 'straight', anchor: null, buzz: null, clock: {}, msg: '' };

/** Inside spots of `kind` a tap on `n` could mean. */
function candidates(kind, n) {
  return [...SPOTS.values()].filter((s) => s.kind === kind && s.nums.includes(n) &&
    // Trios and the first four are only reached from the zero.
    !(n !== 0 && s.nums.includes(0) && (kind === 'street' || kind === 'corner')));
}

function renderPhone(el, v, ctx) {
  useGameCss('roulette');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = '<div class="ru-phone"><p class="muted center">Watching this table on the main screen.</p></div>';
    return;
  }
  const ago = clock(ui.clock, v.last?.seq ?? 0);
  const spinning = !!v.last && ago < SPIN_MS;
  const fresh = !!v.last && ago < SPIN_MS + RESULT_MS;
  const host = el;
  const redraw = () => { if (host.isConnected) renderPhone(host, v, ctx); };
  later(ui.clock, spinning ? SPIN_MS - ago : fresh ? SPIN_MS + RESULT_MS - ago : 0, redraw);

  // Winners' phones buzz when the ball lands on the main screen; everyone with chips
  // down hears how their spin went.
  if (ui.buzz !== null && v.buzz > ui.buzz) {
    clearTimeout(ui.buzzTimer);
    ui.buzzTimer = setTimeout(() => vibrate([80, 60, 80, 60, 260], { silent: true }), Math.max(0, SPIN_MS - ago));
  }
  ui.buzz = v.buzz;
  const myRes = v.last?.results?.[v.me];
  if (fresh && myRes) cue(`ph:${v.last.seq}:land`, myRes.net > 0 ? 'win' : myRes.net < 0 ? 'lose' : 'tick', (SPIN_MS - ago) / 1000);
  if (spinning) { ui.anchor = null; }

  const me = colorById(players[v.me]?.color);
  const affordable = DENOMS.filter((d) => d <= v.chips);
  if (v.chips > 0 && !affordable.includes(ui.chip)) ui.chip = affordable[affordable.length - 1] || DENOMS[0];
  const stake = Math.min(ui.chip, v.chips);
  const mode = MODES.find((m) => m.id === ui.mode);
  const canBet = v.can_bet && !spinning;

  // ---- header and the last result
  const r = v.result;
  let top = `<div class="ru-ph-top" style="--pc:${me.hex}">
    <div><span class="ru-cap">Your chips</span><b class="ru-ph-chips">${fmt(spinning ? v.chips - (v.last.results[v.me]?.returned ?? 0) : v.chips)}</b></div>
    <div class="ru-ph-down"><span class="ru-cap">On the felt</span><b>${fmt(v.on_table)}</b></div>
  </div>`;
  let card = '';
  if (spinning) {
    card = `<div class="ru-ph-card spin"><i class="ru-ph-ball"></i><b>No more bets</b><span>Watch the wheel on the main screen</span></div>`;
  } else if (v.last && r && fresh && v.last.results[v.me]) {
    card = `<div class="ru-ph-card ${r.won ? 'won' : 'lost'}">
      <i class="ru-num big ${colorOf(v.last.number)}">${v.last.number}</i>
      <div><b>${r.won ? (r.net > 0 ? `You win ${fmt(r.net)}!` : `${fmt(r.returned)} back`) : 'No luck this time'}</b>
      <span>${r.won && r.best ? `${esc(spotName(r.best.spot))} paid ${fmt(r.best.amount)}` : `${signed(r.net)} on this spin`}</span></div></div>`;
  } else if (v.last) {
    card = `<div class="ru-ph-last"><span class="ru-cap">Last spin</span><i class="ru-num ${colorOf(v.last.number)}">${v.last.number}</i>
      ${r && v.last.results[v.me] ? `<span class="ru-net ${r.net > 0 ? 'up' : r.net < 0 ? 'down' : ''}">${signed(r.net)}</span>` : ''}
      <span class="ru-ph-hist">${[...v.history].reverse().slice(1, 7).map((n) => `<i class="ru-num sm ${colorOf(n)}">${n}</i>`).join('')}</span></div>`;
  }

  // ---- broke
  if (v.can_rebuy && !spinning) {
    el = freshRoot(el);
    el.innerHTML = `<div class="ru-phone" style="${spinVars(ago)}">${top}${card}
      <div class="ru-ph-broke"><b>You're out of chips</b><span>Take another ${fmt(v.start_chips)} and keep playing.</span>
      <button class="btn primary big" data-a="rebuy">Rebuy ${fmt(v.start_chips)}</button></div></div>`;
    onTap(el, '[data-a="rebuy"]', () => send({ type: 'rebuy' }));
    return;
  }

  // ---- the mat
  const anchorCands = ui.anchor != null ? candidates(ui.mode, ui.anchor) : [];
  const glow = new Set(anchorCands.flatMap((s) => s.nums));
  const mine = v.bets.map((b) => ({ spot: b.spot, pid: v.me, amount: b.amount, born: `ph:${v.last?.seq ?? 0}:${b.spot}:${b.amount}` }));
  const hit = v.last && !spinning && fresh ? v.last.number : null;
  const mat = felt(PH, `phone ${canBet ? 'live' : 'locked'}`, {
    cell: (n) => [n === ui.anchor ? 'anchor' : glow.has(n) ? 'glow' : '', n === hit ? 'win' : ''].join(' '),
    box: (key) => (hit != null && SPOTS.get(key).nums.includes(hit) ? 'win' : ''),
    chips: chipLayer(PH, mine, players, { size: 'sm' }),
  });

  const chips = DENOMS.map((d) => `<button class="ru-pick d${d} ${d === ui.chip ? 'on' : ''}" data-chip="${d}" ${d <= v.chips && canBet ? '' : 'disabled'}>${chipLabel(d)}</button>`).join('');
  const modes = MODES.map((m) => `<button class="ru-mode ${m.id === ui.mode ? 'on' : ''}" data-mode="${m.id}" ${canBet ? '' : 'disabled'}>${m.label}</button>`).join('');
  const others = v.waiting.filter((p) => p !== v.me).map((p) => esc(players[p]?.name || '?'));

  let help;
  if (spinning) help = 'Bets are locked while the ball rolls';
  else if (v.status === 'ready') help = others.length ? `You're in. Waiting for ${list(others)}` : 'You are in. Spinning…';
  else if (v.status === 'passed') help = others.length ? `Sitting this one out. Waiting for ${list(others)}` : 'Sitting this one out';
  else if (ui.msg) help = ui.msg;
  else help = ui.anchor != null ? mode.pick : `${mode.hint} · ${fmt(stake)} a tap`;

  let foot;
  if (v.status !== 'betting') {
    foot = `<button class="btn big ru-wide" data-a="unready" ${spinning ? 'disabled' : ''}>${v.status === 'ready' ? 'Change my bets' : 'Join this spin'}</button>`;
  } else {
    foot = `<div class="ru-tools">
        <button class="btn" data-a="undo" ${v.can_undo && !spinning ? '' : 'disabled'}>Undo</button>
        <button class="btn" data-a="clear" ${v.can_undo && !spinning ? '' : 'disabled'}>Clear</button>
        <button class="btn" data-a="repeat" ${v.can_repeat && !spinning ? '' : 'disabled'}>Repeat${v.prev_total ? ` ${chipLabel(v.prev_total)}` : ''}</button>
      </div>
      ${v.bets.length
        ? `<button class="btn primary big ru-wide" data-a="ready" ${v.can_ready && !spinning ? '' : 'disabled'}>Ready · ${fmt(v.on_table)} down</button>`
        : `<button class="btn big ru-wide" data-a="pass" ${v.can_pass && !spinning ? '' : 'disabled'}>Pass this spin</button>`}`;
  }

  const betList = v.bets.length
    ? `<div class="ru-bets">${v.bets.map((b) => `<span class="ru-bet"><b>${esc(spotName(b.spot))}</b> ${fmt(b.amount)}<small>pays ${payoutOf(b.spot)}:1</small></span>`).join('')}</div>`
    : '';

  el = freshRoot(el);
  el.innerHTML = `<div class="ru-phone" style="--pc:${me.hex};${spinVars(ago)}">
    ${top}${card}
    <div class="ru-ph-chipsrow">${chips}</div>
    <div class="ru-modes">${modes}</div>
    <p class="ru-help ${ui.anchor != null ? 'pick' : ''}">${help}</p>
    ${mat}
    ${betList}
    <div class="ru-foot">${foot}</div>
  </div>`;

  const place = (spot) => {
    if (!canBet || stake <= 0) return;
    vibrate(12, { silent: true });
    sound('tick');
    ui.anchor = null;
    ui.msg = '';
    send({ type: 'bet', spot, amount: stake });
  };
  onTap(el, '[data-chip]', (b) => { ui.chip = +b.dataset.chip; redraw(); });
  onTap(el, '[data-mode]', (b) => { ui.mode = b.dataset.mode; ui.anchor = null; ui.msg = ''; redraw(); });
  onTap(el, '.ru-box[data-spot]', (b) => place(b.dataset.spot));
  onTap(el, '.ru-cell[data-n]', (b) => {
    if (!canBet) return;
    const n = +b.dataset.n;
    if (ui.mode === 'straight') return place(`straight:${n}`);
    if (ui.anchor != null) {
      if (n === ui.anchor) { ui.anchor = null; redraw(); return; }
      const both = anchorCands.filter((s) => s.nums.includes(n));
      if (both.length) return place(both[0].key);
    }
    const c = candidates(ui.mode, n);
    if (!c.length) { ui.anchor = null; ui.msg = `No ${mode.label.toLowerCase()} bet with ${n}. Try another number`; redraw(); return; }
    if (c.length === 1) return place(c[0].key);
    ui.anchor = n;
    ui.msg = '';
    redraw();
  });
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    ui.anchor = null;
    ui.msg = '';
    send({ type: a });
  });
}

export default {
  id: 'roulette',
  name: 'Roulette',
  blurb: 'Bet from your phone. The ball drops on the main screen.',
  players: [1, 8],
  // Bots bet while the main screen still shows the last spin; a little quicker than
  // usual so a full table of bots doesn't keep people waiting.
  botDelay: 600,
  renderTV,
  renderPhone,
};
