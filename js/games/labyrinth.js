// Labyrinth renderers. The rules live in rust/games/labyrinth (wasm).
// The main screen is the maze: every tile, every token, the spare tile and
// how many treasures each player has found. Pushes slide a whole row or
// column across the board (tokens riding the pushed-out tile wrap round),
// walks hop square by square, and a found treasure pops up big.
// The phone holds your secret: the treasure you are hunting. On your turn
// you turn the spare, pick an arrow (the phone previews the shifted maze and
// where you could walk), push, then tap a highlighted square to walk there.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const N = 7;
const NB = 1, EB = 2, SB = 4, WB = 8;

// ------------------------------------------------------------ treasures

// Our own set of 24 treasures, drawn in a 24 x 24 box centred on 0,0.
const INK = '#2B2118';
const O = `stroke="${INK}" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round"`;
/** A line with an ink outline: drawn twice, thick ink under the colour. */
const ln = (d, color, w = 2.6) => `<path d="${d}" fill="none" stroke="${INK}" stroke-width="${w + 2.4}" stroke-linecap="round" stroke-linejoin="round"/><path d="${d}" fill="none" stroke="${color}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round"/>`;

export const TREASURES = [
  { name: 'Lantern', svg: `<path d="M-3 -8 a3 3 0 0 1 6 0" fill="none" ${O}/><rect x="-6" y="-8" width="12" height="15" rx="2.5" fill="#F4C542" ${O}/><path d="M-2 -8 V7 M2 -8 V7" ${O}/><rect x="-7.5" y="6.5" width="15" height="3.5" rx="1.2" fill="#6B4A2E" ${O}/><rect x="-4.5" y="-10.5" width="9" height="3" rx="1" fill="#6B4A2E" ${O}/>` },
  { name: 'Compass', svg: `<circle r="10" fill="#EDE5D2" ${O}/><circle r="7.2" fill="none" stroke="${INK}" stroke-width=".8" opacity=".5"/><path d="M0 -7.5 L2.8 0 H-2.8 Z" fill="#D8443A" ${O}/><path d="M0 7.5 L2.8 0 H-2.8 Z" fill="#3D5A80" ${O}/><circle r="1.3" fill="${INK}"/>` },
  { name: 'Anchor', svg: `${ln('M0 -6 V9 M-5 -3 H5 M-9 2 C-8 8 -4 9.5 0 9.5 C4 9.5 8 8 9 2', '#4A79B8', 2.4)}<circle cy="-8.5" r="2.6" fill="none" stroke="${INK}" stroke-width="4.4"/><circle cy="-8.5" r="2.6" fill="none" stroke="#4A79B8" stroke-width="2"/>` },
  { name: 'Bell', svg: `<circle cy="-9.5" r="1.8" fill="#E3A72F" ${O}/><path d="M-7 5 C-7 -2 -6 -8 0 -8 C6 -8 7 -2 7 5 L9.5 7.5 H-9.5 Z" fill="#E3A72F" ${O}/><circle cy="9.3" r="2.2" fill="#6B4A2E" ${O}/><path d="M-3.5 -4.5 C-4.5 -1 -4.5 2 -4.5 4" fill="none" stroke="#FFF3C4" stroke-width="1.6" stroke-linecap="round"/>` },
  { name: 'Teapot', svg: `<path d="M-6.5 -1 C-12 -2 -12 6 -6 5" fill="none" stroke="${INK}" stroke-width="4"/><path d="M-6.5 -1 C-12 -2 -12 6 -6 5" fill="none" stroke="#4FA3A5" stroke-width="2"/><path d="M6 1 L11.5 -4 L10.5 0 L7 5 Z" fill="#4FA3A5" ${O}/><ellipse cy="2" rx="7.5" ry="6" fill="#4FA3A5" ${O}/><path d="M-4.5 -3.2 Q0 -7.5 4.5 -3.2 Z" fill="#3B8486" ${O}/><circle cy="-6.6" r="1.4" fill="#F4C542" ${O}/><path d="M-4 2 H4" stroke="#BFE6E4" stroke-width="1.6" stroke-linecap="round"/>` },
  { name: 'Telescope', svg: `${ln('M-1 2 L-6 10.5 M-1 2 L4 10.5 M-1 2 V10.5', '#6B4A2E', 1.6)}<g transform="rotate(-28)"><rect x="-11" y="-3" width="15" height="6" rx="1.2" fill="#8A5A3C" ${O}/><rect x="3.5" y="-4.2" width="7" height="8.4" rx="1.4" fill="#D4A94F" ${O}/><rect x="-12.5" y="-2" width="2.5" height="4" rx=".8" fill="#D4A94F" ${O}/></g>` },
  { name: 'Acorn', svg: `<path d="M0 -7 C0 -9 1 -10.5 2.5 -11" fill="none" stroke="${INK}" stroke-width="2.2" stroke-linecap="round"/><path d="M-6.5 -2 C-6.5 6 -2.5 9 0 10.5 C2.5 9 6.5 6 6.5 -2 Z" fill="#D39A57" ${O}/><path d="M-8 -1.5 C-8 -8 8 -8 8 -1.5 Z" fill="#7A4E2D" ${O}/><path d="M-4 -4 H4 M-5 -2 H5" stroke="#9C6A42" stroke-width="1"/>` },
  { name: 'Moon', svg: `<path d="M2 -10 A10 10 0 1 0 10 4 A7.5 7.5 0 1 1 2 -10 Z" fill="#F2D86B" ${O}/><circle cx="-4" cy="3" r="1.4" fill="#D9BC4C"/><circle cx="-1" cy="7" r="1" fill="#D9BC4C"/>` },
  { name: 'Hourglass', svg: `<path d="M-5.5 -8.5 C-5.5 -2 -1.2 -1 -1.2 0 C-1.2 1 -5.5 2 -5.5 8.5 H5.5 C5.5 2 1.2 1 1.2 0 C1.2 -1 5.5 -2 5.5 -8.5 Z" fill="#EEF4F7" ${O}/><path d="M-3.6 -5 H3.6 C3 -3 .6 -2 0 -.8 C-.6 -2 -3 -3 -3.6 -5 Z" fill="#E0A43A"/><path d="M-4.4 8 Q0 3.2 4.4 8 Z" fill="#E0A43A"/><rect x="-7.5" y="-11" width="15" height="2.8" rx="1" fill="#7A4E2D" ${O}/><rect x="-7.5" y="8.2" width="15" height="2.8" rx="1" fill="#7A4E2D" ${O}/>` },
  { name: 'Feather', svg: `<path d="M8.5 -10.5 C-2 -9 -8 -1 -8 8 C1 7 9 -1 8.5 -10.5 Z" fill="#6BA8D8" ${O}/><path d="M-10 10.5 L6 -7" fill="none" stroke="${INK}" stroke-width="1.5" stroke-linecap="round"/><path d="M-3 2 L-6 0 M0 -1 L-3 -4 M1 3 L5 3" stroke="#3F7DB0" stroke-width="1.1" stroke-linecap="round"/>` },
  { name: 'Shell', svg: `<path d="M0 9 L-10 -1 C-8 -10 8 -10 10 -1 Z" fill="#F0A58A" ${O}/><path d="M0 9 L-5.5 -7.5 M0 9 L0 -8.6 M0 9 L5.5 -7.5 M0 9 L-9 -3 M0 9 L9 -3" stroke="${INK}" stroke-width="1" stroke-linecap="round" opacity=".7"/><path d="M-3.5 7 H3.5 L2.5 10.5 H-2.5 Z" fill="#E88468" ${O}/>` },
  { name: 'Mushroom', svg: `<path d="M-3 0 L-4 10 H4 L3 0 Z" fill="#F1E6D0" ${O}/><path d="M-10.5 1 C-10.5 -9 10.5 -9 10.5 1 Z" fill="#D8443A" ${O}/><circle cx="-5" cy="-3" r="1.8" fill="#FFF"/><circle cx="2" cy="-5.5" r="1.6" fill="#FFF"/><circle cx="6" cy="-1.5" r="1.3" fill="#FFF"/>` },
  { name: 'Kite', svg: `${ln('M0 7 C-3 9 3 10 0 12', '#E3A72F', 1.4)}<path d="M0 -11 L7.5 -2 L0 7.5 L-7.5 -2 Z" fill="#8E6BD0" ${O}/><path d="M0 -11 L0 7.5 M-7.5 -2 L7.5 -2" stroke="${INK}" stroke-width="1"/><path d="M0 -11 L7.5 -2 L0 -2 Z M0 -2 L-7.5 -2 L0 7.5 Z" fill="#B69BF0"/>` },
  { name: 'Apple', svg: `<path d="M0 -5 C-4 -8 -10 -6 -9.5 1 C-9 7 -4.5 10.5 0 8.5 C4.5 10.5 9 7 9.5 1 C10 -6 4 -8 0 -5 Z" fill="#D9433B" ${O}/><path d="M0 -5 L1 -9.5" stroke="${INK}" stroke-width="1.8" stroke-linecap="round"/><path d="M1.2 -8.5 C4 -11.5 7.5 -10 6.5 -8.5 C4.5 -6.5 2.5 -7 1.2 -8.5 Z" fill="#4E9F4B" ${O}/><path d="M-5.5 -2 C-6.5 0 -6.5 2 -5.5 4" stroke="#F29A93" stroke-width="1.6" fill="none" stroke-linecap="round"/>` },
  { name: 'Umbrella', svg: `${ln('M0 0 V7 C0 10.5 -4.5 10.5 -4.5 7', '#6B4A2E', 1.8)}<path d="M-11 1 C-11 -9 11 -9 11 1 C9 -1.5 6.5 -1.5 5.5 1 C4 -1.5 1.5 -1.5 0 1 C-1.5 -1.5 -4 -1.5 -5.5 1 C-6.5 -1.5 -9 -1.5 -11 1 Z" fill="#3E9E8A" ${O}/><path d="M0 -8 C-2.5 -5 -3.5 -2 -3 1 M0 -8 C2.5 -5 3.5 -2 3 1" fill="none" stroke="${INK}" stroke-width=".9"/>` },
  { name: 'Drum', svg: `${ln('M3 -6.5 L9.5 -11.5 M-3 -6.5 L-9.5 -11.5', '#D4A94F', 1.6)}<path d="M-8.5 -4 V6 C-8.5 10 8.5 10 8.5 6 V-4 Z" fill="#C94F3D" ${O}/><path d="M-8.5 -2 L-4.5 6.5 L0 -2 L4.5 6.5 L8.5 -2" fill="none" stroke="#F1E6D0" stroke-width="1.3" stroke-linejoin="round"/><ellipse cy="-4" rx="8.5" ry="3.2" fill="#F1E6D0" ${O}/>` },
  { name: 'Cactus', svg: `${ln('M0 7 V-8.5 M0 2.5 H-5.5 V-3.5 M0 -1 H5.5 V-6', '#4E9F4B', 4)}<path d="M-5.5 6 H5.5 L4.3 11 H-4.3 Z" fill="#C97B4B" ${O}/><circle cx="0" cy="-10" r="1.5" fill="#E86FA8" ${O}/>` },
  { name: 'Snowflake', svg: `${[0, 60, 120].map((a) => `<g transform="rotate(${a})">${ln('M0 -10 V10 M-3 -7.5 L0 -5 L3 -7.5 M-3 7.5 L0 5 L3 7.5', '#7FC3F0', 1.8)}</g>`).join('')}` },
  { name: 'Leaf', svg: `<path d="M-9.5 9.5 C-10 -2 -2 -10 10 -10 C10 2 2 10 -9.5 9.5 Z" fill="#6DB04F" ${O}/><path d="M-9.5 9.5 L5.5 -5.5 M-2 2 L-2 -4 M1.5 -1.5 L1.5 -7 M-2 2 L4 2 M1.5 -1.5 L7 -1.5" fill="none" stroke="#3F7D2E" stroke-width="1.2" stroke-linecap="round"/>` },
  { name: 'Cherries', svg: `${ln('M-4 3 C-3 -3 0 -8 3 -10.5 M5 3.5 C5 -2 4 -7 3 -10.5', '#4E7D33', 1.4)}<path d="M3 -10.5 C6 -12 9.5 -10 9 -8 C6.5 -7 4.5 -8 3 -10.5 Z" fill="#4E9F4B" ${O}/><circle cx="-4.5" cy="6" r="4.3" fill="#C9283E" ${O}/><circle cx="5" cy="6.5" r="4.3" fill="#C9283E" ${O}/><circle cx="-6" cy="4.5" r="1.1" fill="#F7A1AE"/><circle cx="3.5" cy="5" r="1.1" fill="#F7A1AE"/>` },
  { name: 'Sun', svg: `${[0, 45, 90, 135, 180, 225, 270, 315].map((a) => `<g transform="rotate(${a})">${ln('M0 -7.5 V-10.5', '#F2B632', 2)}</g>`).join('')}<circle r="5.8" fill="#F2B632" ${O}/>` },
  { name: 'Fish', svg: `<path d="M-6.5 0 L-11.5 -5.5 V5.5 Z" fill="#E98A3A" ${O}/><path d="M-8 0 C-4 -7.5 5 -7.5 9.5 0 C5 7.5 -4 7.5 -8 0 Z" fill="#E98A3A" ${O}/><circle cx="4.5" cy="-1.2" r="1.4" fill="${INK}"/><path d="M-1 -4 C1 -1.5 1 1.5 -1 4" fill="none" stroke="${INK}" stroke-width="1.1"/>` },
  { name: 'Flower', svg: `${ln('M0 4 V11', '#4E9F4B', 1.8)}<g transform="translate(0 -1.5)">${[0, 72, 144, 216, 288].map((a) => `<circle transform="rotate(${a}) translate(0 -5.2)" r="3.8" fill="#E86FA8" ${O}/>`).join('')}<circle r="3" fill="#F2C230" ${O}/></g>` },
  { name: 'Lightning', svg: `<path d="M2.5 -11.5 L-6.5 1.5 H-1 L-3.5 11.5 L6.5 -2 H1 Z" fill="#F2C230" ${O}/>` },
];
export const treasureName = (id) => TREASURES[id]?.name || 'Treasure';
const iconSVG = (id, cls = '') => `<svg class="lab-icon ${cls}" viewBox="-13 -13 26 26" aria-hidden="true">${TREASURES[id]?.svg || ''}</svg>`;

// ------------------------------------------------------------- geometry

const rotate = (open, k) => { k %= 4; return ((open << k) | (open >> ((4 - k) % 4))) & 15; };
const DIR = { n: [1, 0], s: [-1, 0], w: [0, 1], e: [0, -1] }; // [dr, dc] the line moves in
const ARROW = { n: '↓', s: '↑', w: '→', e: '←' };

function lineCells(side, line) {
  const out = [];
  for (let i = 0; i < N; i++) {
    out.push(side === 'n' ? i * N + line : side === 's' ? (N - 1 - i) * N + line : side === 'w' ? line * N + i : line * N + (N - 1 - i));
  }
  return out;
}

/** The board after pushing `tile` in (the phone's preview). */
function shifted(board, tile, side, line) {
  const b = board.slice();
  const cells = lineCells(side, line);
  for (let i = N - 1; i > 0; i--) b[cells[i]] = board[cells[i - 1]];
  b[cells[0]] = tile;
  return b;
}
function shiftedPos(pos, side, line) {
  const cells = lineCells(side, line);
  const i = cells.indexOf(pos);
  return i < 0 ? pos : i === N - 1 ? cells[0] : cells[i + 1];
}

function lineName(side, line) {
  const what = side === 'n' || side === 's' ? 'column' : 'row';
  return `${what} ${line + 1} ${ARROW[side]}`;
}

// ---------------------------------------------------------------- tiles

/** One tile as SVG (0..100). opts: { home: colour, medal: treasure state }. */
function tileSVG(t, { home = null, dim = false, target = false } = {}) {
  const arms = [[NB, 'M50 50 V-2'], [EB, 'M50 50 H102'], [SB, 'M50 50 V102'], [WB, 'M50 50 H-2']].filter(([b]) => t.open & b).map(([, d]) => d).join(' ');
  let h = `<rect class="w" x="0" y="0" width="100" height="100" rx="9"/>`;
  h += `<path class="pe" d="${arms}"/><rect class="pe" x="27" y="27" width="46" height="46" rx="4"/>`;
  h += `<path class="p" d="${arms}"/><rect class="p" x="31" y="31" width="38" height="38" rx="2"/>`;
  if (t.fixed) h += '<g class="stud"><circle cx="13" cy="13" r="4.5"/><circle cx="87" cy="13" r="4.5"/><circle cx="13" cy="87" r="4.5"/><circle cx="87" cy="87" r="4.5"/></g>';
  if (target && t.t == null) h += '<circle class="goalring" cx="50" cy="50" r="27"/>';
  if (home) h += `<circle class="home" style="--pc:${home}" cx="50" cy="50" r="17"/><path class="homeroof" style="--pc:${home}" d="M40 52 L50 42 L60 52 M43 50 V59 H57 V50"/>`;
  if (t.t != null) {
    h += `<g class="tr ${dim ? 'dim' : ''} ${target ? 'goal' : ''}">${target ? '<circle class="goalring" cx="50" cy="50" r="27"/>' : ''}<circle class="medal" cx="50" cy="50" r="21"/>
      <g transform="translate(50 50) scale(1.45)">${TREASURES[t.t]?.svg || ''}</g></g>`;
  }
  return `<svg viewBox="0 0 100 100" aria-hidden="true">${h}</svg>`;
}

const at = (cell) => `--r:${Math.floor(cell / N)};--c:${cell % N}`;

/** Token positions inside a shared square: up to four, never on top of each other. */
const SPOTS = { 1: [[0, 0]], 2: [[-20, 0], [20, 0]], 3: [[-20, -16], [20, -16], [0, 18]], 4: [[-20, -20], [20, -20], [-20, 20], [20, 20]] };

/**
 * The maze: tiles and tokens.
 * opts: board, tokens [{pid, cell, color, label, me, anim:{cls, style}}],
 *       reach (Set), pick, goalCell (my goal, phone only), found (Set of ids),
 *       homes (cell -> colour), slide {side, line, delay, out}, cls
 */
function mazeHTML(o) {
  const slideCells = o.slide ? lineCells(o.slide.side, o.slide.line) : [];
  const [dr, dc] = o.slide ? DIR[o.slide.side] : [0, 0];
  let tiles = '';
  o.board.forEach((t, i) => {
    const sliding = slideCells.includes(i);
    const cls = [
      'lab-t',
      sliding ? 'slide' : '',
      o.reach?.has(i) ? 'reach' : '',
      o.pick === i ? 'pick' : '',
      o.reach && !o.reach.has(i) ? 'far' : '',
      o.goalCell === i ? 'goalt' : '',
    ].join(' ');
    const style = `${at(i)}${sliding ? `;--dx:${-dc};--dy:${-dr};animation-delay:${o.slide.delay}ms` : ''}`;
    tiles += `<div class="${cls}" style="${style}" data-cell="${i}">${tileSVG(t, { home: o.homes?.[i], dim: o.found?.has(t.t), target: o.goalCell === i })}</div>`;
  });
  if (o.slide?.out) {
    const far = slideCells[N - 1];
    tiles += `<div class="lab-t ghost" style="${at(far)};--dx:${dc};--dy:${dr};animation-delay:${o.slide.delay}ms">${tileSVG(o.slide.out)}</div>`;
  }
  const byCell = {};
  for (const k of o.tokens) (byCell[k.cell] ||= []).push(k);
  let toks = '';
  for (const list of Object.values(byCell)) {
    list.forEach((k, j) => {
      const [x, y] = SPOTS[Math.min(4, list.length)][j] || [0, 0];
      toks += `<div class="lab-tok ${k.me ? 'me' : ''} ${k.anim?.cls || ''}" style="${at(k.cell)};${k.anim?.style || ''}" data-pid="${esc(k.pid)}">
        <i style="--pc:${k.color};--x:${x}%;--y:${y}%">${esc(k.label)}</i></div>`;
    });
  }
  return `<div class="lab-maze ${o.cls || ''}"><div class="lab-tiles">${tiles}</div><div class="lab-toks">${toks}</div></div>`;
}

function helpers(players) {
  const name = (pid) => esc(players[pid]?.name || '?');
  const colorOf = (pid) => colorById(players[pid]?.color).hex;
  const isBot = (pid) => !!players[pid]?.bot;
  const initial = (pid) => (String(players[pid]?.name || '?').trim()[0] || '?').toUpperCase();
  const bot = (pid) => (isBot(pid) ? ' <span class="lab-bot" title="Bot">🤖</span>' : '');
  return { name, colorOf, isBot, initial, bot };
}

const homesOf = (v, colorOf) => Object.fromEntries(v.order.map((p) => [v.seats[p].home, colorOf(p)]));

// ------------------------------------------------------------- timeline

const T = { push: 850, wrap: 1700, step: 150, maxWalk: 1500, found: 2300 };
const walkMs = (e) => Math.min(T.maxWalk, T.step * Math.max(0, e.path.length - 1));

/** Keyframes that walk a token along `path`, relative to where it ends. */
function walkKeyframes(name, path) {
  const end = path[path.length - 1];
  const er = Math.floor(end / N), ec = end % N;
  const n = path.length - 1;
  const frames = path.map((c, i) => {
    const x = (c % N - ec) * 100, y = (Math.floor(c / N) - er) * 100;
    return `${((i / n) * 100).toFixed(2)}% { transform: translate(${x}%, ${y}%); }`;
  }).join(' ');
  return `@keyframes ${name} { ${frames} }`;
}

// ------------------------------------------------------------------- TV

const tv = { game: null, seen: null, start: {}, timer: 0, args: null, sounds: new Set() };

function trackTV(v) {
  const now = performance.now();
  if (tv.game !== v.game || tv.seen === null || v.seq < tv.seen) {
    // A fresh screen (or a new game) does not replay history.
    tv.game = v.game; tv.seen = v.seq; tv.start = {};
    return;
  }
  for (const e of v.log) if (e.seq > tv.seen) tv.start[e.seq] = now;
  tv.seen = v.seq;
}

function rerenderTV() {
  if (tv.args && tv.args[0].isConnected) renderTV(...tv.args);
}

function renderTV(el, v, ctx) {
  useGameCss('labyrinth');
  tv.args = [el, v, ctx];
  trackTV(v);
  const { players } = ctx;
  const { name, colorOf, initial, bot } = helpers(players);
  const now = performance.now();
  const since = (e) => (tv.start[e.seq] == null ? Infinity : now - tv.start[e.seq]);
  let wake = Infinity;
  const until = (ms) => { if (ms > 0) wake = Math.min(wake, ms); };

  const lastPush = [...v.log].reverse().find((e) => e.type === 'push');
  const lastMove = [...v.log].reverse().find((e) => e.type === 'move');
  const pushT = lastPush ? since(lastPush) : Infinity;
  const moveT = lastMove ? since(lastMove) : Infinity;
  const sliding = pushT < T.push;
  const walking = lastMove && moveT < walkMs(lastMove);
  until(T.push - pushT);
  until(T.wrap - pushT);
  if (lastMove) { until(walkMs(lastMove) - moveT); until(walkMs(lastMove) + T.found - moveT); }

  // Tokens, with the push slide or the walk replayed from where it is now.
  let css = '';
  const tokens = v.order.map((p) => {
    const s = v.seats[p];
    let anim = null;
    if (walking && lastMove.by === p && lastMove.path.length > 1) {
      const kf = `lab-walk-${v.game}-${lastMove.seq}`;
      css += walkKeyframes(kf, lastMove.path);
      anim = { cls: 'walk', style: `animation:${kf} ${walkMs(lastMove)}ms linear both;animation-delay:${-moveT}ms` };
    } else if (sliding) {
      const cells = lineCells(lastPush.side, lastPush.line);
      const [dr, dc] = DIR[lastPush.side];
      if (lastPush.wrapped.includes(p) && s.pos === cells[0]) anim = { cls: 'wrap', style: `--dx:${dc};--dy:${dr};animation-delay:${-pushT}ms` };
      else if (cells.includes(s.pos)) anim = { cls: 'slide', style: `--dx:${-dc};--dy:${-dr};animation-delay:${-pushT}ms` };
    }
    return { pid: p, cell: s.pos, color: colorOf(p), label: initial(p), anim, me: p === v.turn && v.phase !== 'over' };
  });

  const found = new Set(v.order.flatMap((p) => v.seats[p].found));
  const maze = mazeHTML({
    board: v.board, tokens, found, homes: homesOf(v, colorOf), cls: 'tv',
    slide: sliding ? { side: lastPush.side, line: lastPush.line, delay: -pushT, out: lastPush.out } : null,
  });

  // The 12 entry points around the board; the one that would undo the last push is shut.
  let marks = '';
  for (const side of ['n', 'e', 's', 'w']) {
    for (const line of [1, 3, 5]) {
      const shut = v.forbidden && v.forbidden.side === side && v.forbidden.line === line;
      const hot = sliding && lastPush.side === side && lastPush.line === line;
      marks += `<div class="lab-mark ${side} ${shut ? 'shut' : ''} ${hot ? 'hot' : ''}" style="--l:${line}${hot ? `;--pc:${colorOf(lastPush.by)}` : ''}">${shut ? '✕' : ARROW[side]}</div>`;
    }
  }

  // The big moment over the board.
  let moment = '';
  if (lastMove?.found != null && moveT >= walkMs(lastMove) && moveT < walkMs(lastMove) + T.found) {
    const e = lastMove;
    const tot = v.seats[e.by].total;
    moment = `<div class="lab-moment found" style="--pc:${colorOf(e.by)};animation-delay:${-(moveT - walkMs(e))}ms">
      ${iconSVG(e.found, 'big')}<div class="big">${name(e.by)} found the ${esc(treasureName(e.found))}!</div>
      <div class="small">${e.last ? `All ${tot} found · now back to the start corner 🏠` : `${e.count} of ${tot} treasures`}</div></div>`;
    if (!tv.sounds.has(`f${e.seq}`)) { tv.sounds.add(`f${e.seq}`); sound('win'); }
  } else if (lastPush && pushT < T.wrap && lastPush.wrapped.length) {
    const who = lastPush.wrapped.map((p) => name(p)).join(' and ');
    moment = `<div class="lab-moment wrap" style="--pc:${colorOf(lastPush.wrapped[0])};animation-delay:${-pushT}ms">
      <div class="big">🌀 ${who} ${lastPush.wrapped.length > 1 ? 'ride' : 'rides'} round!</div>
      <div class="small">Pushed off the edge, back in on the other side</div></div>`;
    if (!tv.sounds.has(`w${lastPush.seq}`)) { tv.sounds.add(`w${lastPush.seq}`); sound('alert'); }
  }
  if (sliding && !tv.sounds.has(`p${lastPush.seq}`)) { tv.sounds.add(`p${lastPush.seq}`); sound('card'); }
  const over = v.phase === 'over' && !walking;
  if (over) {
    const w = v.winner;
    moment = `<div class="lab-winner" style="--pc:${colorOf(w)}"><div class="trophy">🏆</div><div class="big">${name(w)} wins!</div>
      <div class="small">All ${v.seats[w].total} treasures found and back home in ${v.turns} turns</div>
      <div class="hint">Tap Rematch on any phone</div></div>`;
  }

  // The story at the top of the panel.
  let title, sub;
  if (over) { title = `${name(v.winner)} wins!`; sub = 'Every treasure found, and home again'; }
  else {
    title = `<i class="dot" style="--pc:${colorOf(v.turn)}"></i>${name(v.turn)}${bot(v.turn)}'s turn`;
    const goingHome = v.seats[v.turn]?.going_home;
    if (v.phase === 'push') sub = players[v.turn]?.bot ? 'Turning the spare tile…' : 'Turn the spare tile and push it in from your phone';
    else if (walking) sub = 'Walking through the maze…';
    else sub = lastPush && lastPush.by === v.turn ? `Pushed ${lineName(lastPush.side, lastPush.line)} · now walking${goingHome ? ' home' : ''}` : 'Walking…';
    if (goingHome) sub += ' · <b>heading home!</b>';
  }

  const rows = v.order.map((p) => {
    const s = v.seats[p];
    let pips = s.found.map((t) => `<span class="lab-got" title="${esc(treasureName(t))}">${iconSVG(t)}</span>`).join('');
    for (let i = s.found.length; i < s.total; i++) pips += '<span class="lab-left"></span>';
    return `<div class="lab-row ${p === v.turn && v.phase !== 'over' ? 'cur' : ''} ${p === v.winner ? 'won' : ''}" style="--pc:${colorOf(p)}">
      <div class="who"><i class="dot"></i><b>${name(p)}${bot(p)}</b><span class="n">${s.going_home ? '🏠 heading home' : `${s.found.length}<small>/${s.total}</small>`}</span></div>
      <div class="pips">${pips}</div></div>`;
  }).join('');

  const logRows = v.log.filter((e) => since(e) >= (e.type === 'move' ? walkMs(e) : T.push)).slice(-4).reverse().map((e) => {
    const who = `<b style="color:${colorOf(e.by)}">${name(e.by)}</b>`;
    if (e.type === 'push') return `<li><span class="ic">${ARROW[e.side]}</span>${who} pushed ${lineName(e.side, e.line).replace(/ .$/, '')}${e.wrapped.length ? ` · ${e.wrapped.map(name).join(', ')} rode round` : ''}</li>`;
    if (e.won) return `<li><span class="ic">🏆</span>${who} made it home and wins</li>`;
    if (e.found != null) return `<li><span class="ic">${iconSVG(e.found)}</span>${who} found the ${esc(treasureName(e.found))}</li>`;
    const steps = e.path.length - 1;
    return `<li><span class="ic">👣</span>${who} ${steps ? `walked ${steps} step${steps === 1 ? '' : 's'}` : 'stayed put'}</li>`;
  }).join('');

  el.innerHTML = `<div class="lab-tv">
    ${css ? `<style>${css}</style>` : ''}
    <div class="lab-boardwrap"><div class="lab-frame">${marks}${maze}</div>${moment}</div>
    <aside class="lab-panel">
      <div class="lab-story"><div class="title">${title}</div><div class="sub">${sub}</div></div>
      <div class="lab-sparebox">
        <div class="lab-spare">${tileSVG(v.spare)}</div>
        <div class="txt"><b>Spare tile</b><span>${v.phase === 'push' && !over ? 'Goes in next, at any arrow' : 'Pushed out last turn'}</span></div>
      </div>
      <div class="lab-cap">Treasures found</div>
      <div class="lab-rows">${rows}</div>
      ${logRows ? `<ul class="lab-log">${logRows}</ul>` : '<div class="lab-log empty">Each phone hides its own treasure hunt. Push the maze, walk the corridors, find your treasures, then race back to your corner.</div>'}
    </aside>
  </div>`;

  clearTimeout(tv.timer);
  if (wake < Infinity) tv.timer = setTimeout(rerenderTV, wake + 30);
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

// Local choices for this turn (reset when the turn moves on).
const ph = { key: null, rot: 0, entry: null, pick: null, seen: null, game: null, turnBuzz: null, args: null, sentAt: 0, sentKey: null };

function trackPhone(v) {
  if (ph.game !== v.game || ph.seen === null || v.seq < ph.seen) {
    ph.game = v.game; ph.seen = v.seq;
    return;
  }
  for (const e of v.log) {
    if (e.seq <= ph.seen) continue;
    if (e.type === 'push' && e.wrapped.includes(v.me) && e.by !== v.me) setTimeout(() => vibrate([60, 40, 60]), 500);
    if (e.type === 'move' && e.by === v.me && e.won) setTimeout(() => { vibrate([120, 80, 120, 80, 400], { silent: true }); sound('win'); }, walkMs(e));
    else if (e.type === 'move' && e.by === v.me && e.found != null) setTimeout(() => { vibrate([80, 50, 200], { silent: true }); sound('win'); }, walkMs(e));
    else if (e.type === 'move' && e.won) setTimeout(() => sound('lose'), walkMs(e));
  }
  ph.seen = v.seq;
}

function rerenderPhone() {
  if (ph.args && ph.args[0].isConnected) renderPhone(...ph.args);
}

function renderPhone(el, v, ctx) {
  useGameCss('labyrinth');
  ph.args = [el, v, ctx];
  const { send, players } = ctx;
  const { name, colorOf, initial, bot } = helpers(players);
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this game on the main screen.</p>'; return; }
  trackPhone(v);

  const me = v.seats[v.me];
  const myTurn = v.turn === v.me && v.phase !== 'over';
  const key = `${v.game}:${v.turns}:${v.phase}`;
  if (ph.key !== key) { ph.key = key; ph.entry = null; ph.pick = null; if (v.phase === 'push') ph.rot = 0; }
  const turnKey = `${v.game}:${v.turns}`;
  if (myTurn && v.phase === 'push' && ph.turnBuzz !== turnKey) { ph.turnBuzz = turnKey; vibrate(40); }

  // What the board shows: now, or the preview of the chosen push.
  const pushing = myTurn && v.phase === 'push';
  const moving = myTurn && v.phase === 'move';
  const preview = pushing && ph.entry ? v.previews.find((p) => p.side === ph.entry.side && p.line === ph.entry.line && p.rot === ph.rot % 4) : null;
  const spare = { ...v.spare, open: rotate(v.spare.open, ph.rot) };
  let board = v.board;
  let pos = (p) => v.seats[p].pos;
  if (preview) {
    board = shifted(v.board, spare, ph.entry.side, ph.entry.line);
    pos = (p) => shiftedPos(v.seats[p].pos, ph.entry.side, ph.entry.line);
  }
  const reach = preview ? new Set(preview.reach) : moving ? new Set(v.reach) : null;
  const goalCell = v.target != null ? board.findIndex((t) => t.t === v.target) : me.home;
  const goalOnSpare = v.target != null && goalCell < 0;
  const canReachGoal = reach && goalCell >= 0 && reach.has(goalCell);

  const tokens = v.order.map((p) => ({ pid: p, cell: pos(p), color: colorOf(p), label: initial(p), me: p === v.me }));
  const homes = homesOf(v, colorOf);
  const found = new Set(v.order.flatMap((p) => v.seats[p].found));
  const maze = mazeHTML({ board, tokens, reach, pick: ph.pick, goalCell, found, homes, cls: 'phone' });

  // Arrows round the board (only live while pushing).
  let arrows = '';
  for (const side of ['n', 'e', 's', 'w']) {
    for (const line of [1, 3, 5]) {
      const shut = v.forbidden && v.forbidden.side === side && v.forbidden.line === line;
      const on = ph.entry && ph.entry.side === side && ph.entry.line === line;
      arrows += `<button class="lab-arrow ${side} ${on ? 'on' : ''}" style="--l:${line}" data-side="${side}" data-line="${line}" ${pushing && !shut ? '' : 'disabled'} aria-label="Push ${lineName(side, line)}">${shut ? '✕' : ARROW[side]}</button>`;
    }
  }

  // The secret card.
  const card = v.target != null
    ? `<div class="lab-card"><div class="medal">${iconSVG(v.target)}</div><div class="txt"><small>Your treasure · ${me.found.length} of ${me.total} found</small><b>${esc(treasureName(v.target))}</b>
        <span>${goalOnSpare ? 'It is on the spare tile: push it in!' : canReachGoal ? 'In reach: walk there!' : `${v.left - 1} more after this one`}</span></div></div>`
    : `<div class="lab-card home"><div class="medal">🏠</div><div class="txt"><small>All ${me.total} treasures found</small><b>Back to your corner</b><span>${canReachGoal ? 'Home is in reach!' : 'Get home first to win'}</span></div></div>`;

  let head, controls = '';
  if (v.phase === 'over') {
    const won = v.winner === v.me;
    head = won ? '<h2>You win! 🏆</h2>' : `<h2>${name(v.winner)}${bot(v.winner)} wins</h2>`;
    controls = `<p class="lab-note">${won ? `Every treasure and home in ${v.turns} turns.` : `You found ${me.found.length} of ${me.total}.`}</p>
      <div class="foot"><button class="btn primary" data-a="rematch">Rematch</button></div>`;
  } else if (pushing) {
    head = '<h2>Your turn: push the maze</h2>';
    controls = `<div class="lab-pushbar">
        <button class="lab-rot" data-a="ccw" aria-label="Turn left">⟲</button>
        <button class="lab-spare ph" data-a="cw" aria-label="Turn the spare tile">${tileSVG(spare)}</button>
        <button class="lab-rot" data-a="cw" aria-label="Turn right">⟳</button>
      </div>
      <p class="lab-note">${preview ? `Pushing ${lineName(ph.entry.side, ph.entry.line)} · highlighted: where you could walk` : 'Tap the tile to turn it, then an arrow to preview the push'}</p>
      <div class="foot"><button class="btn primary" data-a="push" ${preview ? '' : 'disabled'}>${preview ? `Push ${lineName(ph.entry.side, ph.entry.line)}` : 'Pick an arrow'}</button></div>`;
  } else if (moving) {
    head = '<h2>Your turn: walk</h2>';
    const stay = ph.pick == null || ph.pick === me.pos;
    controls = `<p class="lab-note">${ph.pick != null && ph.pick === goalCell ? 'That is your goal!' : 'Tap a highlighted square, or stay where you are'}</p>
      <div class="foot row"><button class="btn" data-a="stay">Stay here</button>
      <button class="btn primary" data-a="walk" ${stay ? 'disabled' : ''}>${stay ? 'Pick a square' : 'Walk there'}</button></div>`;
  } else {
    head = `<h2>${name(v.turn)}${bot(v.turn)} is ${v.phase === 'push' ? 'pushing' : 'walking'}…</h2>`;
    controls = '<div class="pill">Watch the main screen</div>';
  }

  const others = v.order.filter((p) => p !== v.me).map((p) => {
    const s = v.seats[p];
    return `<span style="--pc:${colorOf(p)}"><i></i>${name(p)} ${s.going_home ? '🏠' : `${s.found.length}/${s.total}`}</span>`;
  }).join('');

  el = freshRoot(el);
  el.innerHTML = `<div class="lab-phone ${pushing ? 'pushing' : ''} ${moving ? 'moving' : ''}" style="--pc:${colorOf(v.me)}">
    ${card}
    ${head}
    <div class="lab-pboard">${arrows}<div class="lab-pmaze">${maze}</div></div>
    ${controls}
    <div class="lab-others">${others}</div>
  </div>`;

  onTap(el, '[data-side]', (b) => {
    if (!pushing) return;
    ph.entry = { side: b.dataset.side, line: +b.dataset.line };
    vibrate(15, { silent: true });
    rerenderPhone();
  });
  onTap(el, '.lab-maze .lab-t', (t) => {
    if (!moving) return;
    const c = +t.dataset.cell;
    if (!v.reach.includes(c)) return;
    ph.pick = c;
    rerenderPhone();
  });
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    const now = performance.now();
    if (a === 'cw' || a === 'ccw') { ph.rot = (ph.rot + (a === 'cw' ? 1 : 3)) % 4; sound('tick'); rerenderPhone(); return; }
    // One send per step (a double tap must not walk twice).
    if (ph.sentKey === ph.key && now - ph.sentAt < 1500) return;
    const sent = () => { ph.sentAt = now; ph.sentKey = ph.key; };
    if (a === 'push' && preview) { sent(); send({ type: 'push', side: ph.entry.side, line: ph.entry.line, rot: ph.rot % 4 }); }
    if (a === 'stay' && moving) { sent(); send({ type: 'move', cell: me.pos }); }
    if (a === 'walk' && moving && ph.pick != null) { sent(); send({ type: 'move', cell: ph.pick }); }
    if (a === 'rematch') send({ type: 'rematch' });
  });
}

export default {
  id: 'labyrinth',
  name: 'Labyrinth',
  blurb: 'Push the maze around, then race through it to your secret treasures.',
  players: [2, 4],
  botDelay: 1600,
  renderTV,
  renderPhone,
};
