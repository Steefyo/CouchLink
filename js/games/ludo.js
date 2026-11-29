// Ludo (Mensch ärgere dich nicht) renderers. The rules live in rust/games/ludo (wasm).
// The main screen is the board: four yards, the 40-square track, the home columns,
// every pawn, the die and what the roll allows. The phone is the die: tap
// to roll, it tumbles in step with the main screen, then the legal moves appear as
// big buttons (and on a small board). Knocking a pawn home is the big
// moment, and the knocked-out player's phone groans.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

// ------------------------------------------------------------- geometry

const C = 100; // one grid cell in SVG units; the board is 11 x 11
const TRACK_CELLS = (() => {
  const t = [];
  const run = (c0, r0, dc, dr, n) => { for (let k = 0; k < n; k++) t.push([c0 + dc * k, r0 + dr * k]); };
  run(0, 4, 1, 0, 5); run(4, 3, 0, -1, 4); run(5, 0, 1, 0, 2);
  run(6, 1, 0, 1, 4); run(7, 4, 1, 0, 4); run(10, 5, 0, 1, 2);
  run(9, 6, -1, 0, 4); run(6, 7, 0, 1, 4); run(5, 10, -1, 0, 2);
  run(4, 9, 0, -1, 4); run(3, 6, -1, 0, 4); run(0, 5, 0, -1, 1);
  return t;
})();
const HOME_CELLS = [
  [[1, 5], [2, 5], [3, 5], [4, 5]],
  [[5, 1], [5, 2], [5, 3], [5, 4]],
  [[9, 5], [8, 5], [7, 5], [6, 5]],
  [[5, 9], [5, 8], [5, 7], [5, 6]],
];
const YARD_CELLS = [
  [[0, 0], [1, 0], [0, 1], [1, 1]],
  [[9, 0], [10, 0], [9, 1], [10, 1]],
  [[9, 9], [10, 9], [9, 10], [10, 10]],
  [[0, 9], [1, 9], [0, 10], [1, 10]],
];

const xy = ([c, r]) => ({ x: c * C + C / 2, y: r * C + C / 2 });
/** Grid cell of a pawn of quarter `slot` with progress `p` (pawn index for the yard). */
function cellOf(slot, p, i) {
  if (p < 0) return YARD_CELLS[slot][i];
  if (p < 40) return TRACK_CELLS[(slot * 10 + p) % 40];
  return HOME_CELLS[slot][p - 40];
}
const spot = (slot, p, i) => xy(cellOf(slot, p, i));

// ------------------------------------------------------------- timeline

// Ms from when the main screen receives an event. The phone uses the same numbers to
// know when the table is free again.
const T = { tumble: 800, settle: 380, nomove: 1100, hop0: 120, hop: 210, out: 480, fly: 700, knock: 1500, home: 1000, finish: 1700, rest: 260 };

function moveTimes(e) {
  const steps = e.kind === 'out' ? 1 : e.to - e.from;
  const hop = e.kind === 'out' ? T.out : T.hop;
  const hopsEnd = T.hop0 + steps * hop;
  const after = e.capture ? T.knock : e.finish ? T.finish : e.kind === 'home' ? T.home : T.rest;
  return { steps, hop, hopsEnd, end: hopsEnd + after };
}
const rollEnd = (e) => T.tumble + T.settle + (e.moves ? 0 : T.nomove);
const duration = (e) => (e.type === 'roll' ? rollEnd(e) : moveTimes(e).end);

const ease = (f) => (f < 0.5 ? 2 * f * f : 1 - (-2 * f + 2) ** 2 / 2);

// ------------------------------------------------------------------ die

const PIPS = { 1: [4], 2: [0, 8], 3: [0, 4, 8], 4: [0, 2, 6, 8], 5: [0, 2, 4, 6, 8], 6: [0, 2, 3, 5, 6, 8] };
function dieFace(n) {
  const on = new Set(PIPS[n] || []);
  let h = '';
  for (let i = 0; i < 9; i++) h += `<i class="${on.has(i) ? 'on' : ''}"></i>`;
  return h;
}
const dieHTML = (n, cls = '') => `<div class="ld-die ${cls}">${n ? dieFace(n) : '<b>?</b>'}</div>`;

// ---------------------------------------------------------------- words

const ORD = (n) => `${n}${n === 1 ? 'st' : n === 2 ? 'nd' : n === 3 ? 'rd' : 'th'}`;
const NUM = ['zero', 'one', 'two', 'three', 'four', 'five', 'six'];

function moveWords(m, name) {
  if (m.kind === 'out') return m.capture ? `bring a pawn out, knocking out ${name(m.capture)}` : 'bring a new pawn out';
  let w = `move pawn ${m.pawn + 1}`;
  if (m.capture) w += `, knocking out ${name(m.capture)}`;
  else if (m.finish) w += ' home to finish';
  else if (m.kind === 'home') w += ' into the home column';
  return w;
}

function listOptions(moves, name) {
  const w = moves.map((m) => moveWords(m, name));
  if (w.length === 1) return `Only move: ${w[0]}.`;
  const outs = w.filter((x, i) => moves[i].kind === 'out');
  const rest = w.filter((x, i) => moves[i].kind !== 'out');
  const parts = [...outs, ...rest];
  const text = parts.length > 3 ? `${parts.slice(0, 2).join(', ')} or ${parts.length - 2} more` : parts.slice(0, -1).join(', ') + ' or ' + parts[parts.length - 1];
  return `Can ${text}.`;
}

function moveStory(e, name) {
  const pawn = `pawn ${e.pawn + 1}`;
  if (e.capture) return `${e.kind === 'out' ? 'A new pawn comes out and' : `Pawn ${e.pawn + 1}`} knocks out ${name(e.capture.pid)}!`;
  if (e.finish) return `All four pawns home: ${ORD(e.place || 1)} place!`;
  if (e.kind === 'out') return 'Brings a new pawn out';
  if (e.kind === 'home') return `Pawn ${e.pawn + 1} enters the home column`;
  if (e.kind === 'up') return `Pawn ${e.pawn + 1} moves up the home column`;
  return `Moves ${pawn} ${NUM[e.to - e.from]} space${e.to - e.from === 1 ? '' : 's'}`;
}

// ------------------------------------------------------------- board SVG

function boardSVG(v, colorOf, { targets = [], movable = new Set(), mine = null, small = false } = {}) {
  const bySlot = {};
  for (const p of v.order) bySlot[v.seats[p].slot] = p;
  const tint = (slot) => (bySlot[slot] ? colorOf(bySlot[slot]) : null);
  let h = '';
  // Quarter plates behind the yards.
  for (let s = 0; s < 4; s++) {
    const [c, r] = YARD_CELLS[s][0];
    const pc = tint(s);
    h += `<rect class="ld-yardplate ${pc ? '' : 'free'}" style="--pc:${pc || 'transparent'}" x="${c * C + 6}" y="${r * C + 6}" width="${2 * C - 12}" height="${2 * C - 12}" rx="34"/>`;
  }
  // Track.
  TRACK_CELLS.forEach((cell, k) => {
    const { x, y } = xy(cell);
    const start = k % 10 === 0 ? k / 10 : -1;
    const pc = start >= 0 ? tint(start) : null;
    h += `<circle class="ld-cell ${start >= 0 ? `start ${pc ? '' : 'free'}` : ''}" ${pc ? `style="--pc:${pc}"` : ''} cx="${x}" cy="${y}" r="39"/>`;
    if (start >= 0) {
      // A small arrow showing the way round.
      const next = xy(TRACK_CELLS[(k + 1) % 40]);
      const dx = (next.x - x) / C, dy = (next.y - y) / C;
      h += `<path class="ld-arrow" d="M ${x + dx * 14 - dy * 10} ${y + dy * 14 + dx * 10} L ${x + dx * 26} ${y + dy * 26} L ${x + dx * 14 + dy * 10} ${y + dy * 14 - dx * 10}"/>`;
    }
  });
  for (let s = 0; s < 4; s++) {
    const pc = tint(s);
    for (const cell of HOME_CELLS[s]) {
      const { x, y } = xy(cell);
      h += `<circle class="ld-cell home ${pc ? '' : 'free'}" ${pc ? `style="--pc:${pc}"` : ''} cx="${x}" cy="${y}" r="36"/>`;
    }
    for (const cell of YARD_CELLS[s]) {
      const { x, y } = xy(cell);
      h += `<circle class="ld-cell yard ${pc ? '' : 'free'}" ${pc ? `style="--pc:${pc}"` : ''} cx="${x}" cy="${y}" r="34"/>`;
    }
  }
  // The centre rosette: four triangles pointing at each home column.
  const cx = 550, cy = 550, R = 46;
  const tri = [[-1, 0], [0, -1], [1, 0], [0, 1]].map(([dx, dy], s) => {
    const pc = tint(s);
    return `<path class="ld-rose ${pc ? '' : 'free'}" ${pc ? `style="--pc:${pc}"` : ''} d="M ${cx} ${cy} L ${cx + dx * R - dy * R} ${cy + dy * R + dx * R} L ${cx + dx * R + dy * R} ${cy + dy * R - dx * R} Z"/>`;
  }).join('');
  h += `<g class="ld-rosette">${tri}</g>`;

  // Where the current roll could go.
  let marks = '';
  for (const t of targets) {
    const { x, y } = spot(t.slot, t.to, 0);
    marks += `<g class="ld-target ${t.capture ? 'cap' : ''}" ${t.pawn != null ? `data-pawn="${t.pawn}"` : ''} style="--pc:${t.color}" transform="translate(${x} ${y})">
      <circle class="ring" r="44"/>${t.capture ? '<path class="x" d="M -14 -14 L 14 14 M 14 -14 L -14 14"/>' : '<circle class="dot" r="9"/>'}</g>`;
  }

  // Pawns, placed by the caller (tick) or at rest.
  let pawns = '';
  for (const pid of v.order) {
    const seat = v.seats[pid];
    seat.pawns.forEach((p, i) => {
      const { x, y } = spot(seat.slot, p, i);
      const can = movable.has(`${pid}:${i}`);
      pawns += `<g class="ld-pawn ${can ? 'can' : ''} ${mine === pid ? 'mine' : ''}" id="ld-${small ? 's' : 't'}-${esc(pid)}-${i}" data-pid="${esc(pid)}" data-pawn="${i}" style="--pc:${colorOf(pid)}" transform="translate(${x} ${y})">
        <g class="lift"><ellipse class="shadow" cx="3" cy="22" rx="27" ry="10"/><circle class="halo" r="42"/>
        <circle class="base" r="31"/><circle class="head" cy="-6" r="19"/>${small ? '' : `<text y="2">${i + 1}</text>`}</g></g>`;
    });
  }
  return `<svg class="ld-svg ${small ? 'small' : ''}" viewBox="-14 -14 1128 1128">
    <rect class="ld-frame" x="-14" y="-14" width="1128" height="1128" rx="44"/>
    <rect class="ld-wood" x="0" y="0" width="1100" height="1100" rx="32"/>
    <g>${h}</g><g class="ld-marks">${marks}</g><g class="ld-pawns">${pawns}</g>
  </svg>`;
}

function targetsFor(v, moves, colorOf) {
  const slot = v.seats[v.turn]?.slot ?? 0;
  return moves.map((m) => ({ slot, to: m.to, capture: !!m.capture, color: colorOf(v.turn), pawn: m.pawn }));
}

// ------------------------------------------------------------------- TV

const tv = { seen: null, game: null, queue: [], el: null, args: null, looping: false, faceAt: 0, face: 1, rolled: null };

function queueEvents(v) {
  if (tv.game !== v.game || tv.seen === null || v.seq < tv.seen) {
    tv.game = v.game;
    tv.seen = v.seq; // a fresh screen does not replay history
    tv.queue = [];
    return;
  }
  const now = performance.now();
  let at = tv.queue.length ? tv.queue[tv.queue.length - 1].end : now;
  for (const e of v.log) {
    if (e.seq <= tv.seen) continue;
    const start = Math.max(now, at);
    tv.queue.push({ e, start, end: start + duration(e) });
    at = start + duration(e);
  }
  tv.seen = v.seq;
}

/** Where pawn i of pid is drawn at time `now`: {p} at rest, or {x, y} moving. */
function pawnSpot(v, pid, i, now) {
  const slot = v.seats[pid].slot;
  for (const q of tv.queue) {
    const e = q.e;
    if (e.type !== 'move' || now >= q.end) continue;
    const t = now - q.start;
    if (e.by === pid && e.pawn === i) {
      const tm = moveTimes(e);
      if (t < T.hop0) return { p: e.from };
      if (t >= tm.hopsEnd) return { p: e.to };
      const k = Math.min(tm.steps - 1, Math.floor((t - T.hop0) / tm.hop));
      const f = (t - T.hop0 - k * tm.hop) / tm.hop;
      const path = e.kind === 'out' ? [0] : Array.from({ length: tm.steps }, (_, j) => e.from + 1 + j);
      const a = spot(slot, k === 0 ? e.from : path[k - 1], i), b = spot(slot, path[k], i);
      const lift = e.kind === 'out' ? 90 : 42;
      return { x: a.x + (b.x - a.x) * ease(f), y: a.y + (b.y - a.y) * ease(f) - Math.sin(Math.PI * f) * lift, moving: true, lift: Math.sin(Math.PI * f) };
    }
    if (e.capture && e.capture.pid === pid && e.capture.pawn === i) {
      const tm = moveTimes(e);
      if (t < tm.hopsEnd) return { p: e.capture.from };
      if (t >= tm.hopsEnd + T.fly) return { p: -1 };
      const f = (t - tm.hopsEnd) / T.fly;
      const a = spot(slot, e.capture.from, i), b = spot(slot, -1, i);
      return { x: a.x + (b.x - a.x) * ease(f), y: a.y + (b.y - a.y) * ease(f) - Math.sin(Math.PI * f) * 160, moving: true, spin: f, lift: Math.sin(Math.PI * f) };
    }
  }
  return { p: v.seats[pid].pawns[i] };
}

function activeEvent(now) {
  return tv.queue.find((q) => now >= q.start && now < q.end) || null;
}

function story(v, now, name, isBot) {
  const q = activeEvent(now);
  if (q) {
    const e = q.e, t = now - q.start;
    if (e.type === 'roll') {
      if (t < T.tumble) return { title: `${name(e.by)} is rolling…`, sub: e.try ? `Needs a 6 to come out · try ${e.try} of 3` : 'The die is tumbling', die: 'tumble', by: e.by };
      let sub = 'Choosing a move…';
      if (!e.moves) sub = e.pass ? 'No move possible. Next player.' : e.try && e.roll !== 6 ? `No 6 · ${3 - e.try} ${3 - e.try === 1 ? 'try' : 'tries'} left` : 'A six, but no move: roll again';
      return { title: `${name(e.by)} rolled a ${e.roll}`, sub, die: e.roll, by: e.by, fresh: true };
    }
    let sub = moveStory(e, name);
    if (e.extra && t >= moveTimes(e).hopsEnd) sub += ' · six, rolls again';
    return { title: `${name(e.by)} rolled a ${e.roll}`, sub, die: e.roll, by: e.by };
  }
  const last = v.log[v.log.length - 1];
  if (v.phase === 'over') {
    return { title: `${name(v.winner)} wins!`, sub: `${v.turns} turns · ${v.finished.map((p, i) => `${ORD(i + 1)} ${name(p)}`).join(' · ')}`, die: last?.roll, by: v.winner };
  }
  if (v.rolled) {
    let sub = listOptions(v.moves, name);
    if (v.rolled === 6) sub += ' Then rolls again.';
    return { title: `${name(v.turn)} rolled a ${v.rolled}`, sub, die: v.rolled, by: v.turn };
  }
  const again = last && last.by === v.turn && (last.extra || last.again);
  let sub = isBot(v.turn) ? 'The bot is rolling…' : 'Tap the die on your phone to roll';
  if (v.three_tries) sub = `No pawns out: needs a 6 · try ${v.tries + 1} of 3`;
  return { title: again ? `${name(v.turn)} rolls again` : `${name(v.turn)}'s turn`, sub, die: last?.roll, by: v.turn, idle: true };
}

function moment(now, name) {
  const q = activeEvent(now);
  if (!q || q.e.type !== 'move') return null;
  const e = q.e, t = now - q.start, tm = moveTimes(e);
  if (t < tm.hopsEnd) return null;
  if (e.capture) return { kind: 'knock', big: '💥 Knocked out!', small: `${name(e.by)} sends ${name(e.capture.pid)}'s pawn home` };
  if (e.finish) return { kind: 'finish', big: `🏁 ${name(e.by)} is home!`, small: `${ORD(e.place || 1)} place${e.over ? '' : ' · the others play on'}` };
  if (e.kind === 'home') return { kind: 'home', big: '🏠 Home column!', small: `${name(e.by)}'s pawn ${e.pawn + 1} is safe` };
  return null;
}

function renderTV(el, v, ctx) {
  useGameCss('ludo');
  tv.el = el;
  tv.args = [el, v, ctx];
  queueEvents(v);
  draw();
  if (tv.queue.length && !tv.looping) {
    tv.looping = true;
    nextFrame();
  }
}

// rAF when the page is painted; a timer too, so a hidden or headless TV
// still keeps its timeline moving.
function nextFrame() {
  let done = false;
  const go = () => { if (!done) { done = true; clearTimeout(t); loop(); } };
  const t = setTimeout(go, 50);
  requestAnimationFrame(go);
}

function loop() {
  const now = performance.now();
  if (!tv.el?.isConnected) { tv.looping = false; tv.queue = []; return; }
  const before = tv.queue.length;
  tv.queue = tv.queue.filter((q) => now < q.end);
  if (tv.queue.length !== before) draw();
  else tick(now);
  if (tv.queue.length) nextFrame();
  else { tv.looping = false; draw(); }
}

function helpers(players) {
  const name = (pid) => esc(players[pid]?.name || '?');
  const colorOf = (pid) => colorById(players[pid]?.color).hex;
  const isBot = (pid) => !!players[pid]?.bot;
  return { name, colorOf, isBot };
}

function draw() {
  const [el, v, { players }] = tv.args;
  const now = performance.now();
  const { name, colorOf, isBot } = helpers(players);
  const busy = tv.queue.some((q) => now < q.end);
  const choosing = v.phase === 'play' && v.rolled && !busy;
  const targets = choosing ? targetsFor(v, v.moves, colorOf) : [];
  const movable = new Set(choosing ? v.moves.map((m) => `${v.turn}:${m.pawn}`) : []);
  const spotlight = activeEvent(now)?.e.by || (v.phase === 'play' ? v.turn : v.winner);

  const rows = v.order.map((p) => {
    const s = v.seats[p];
    const shown = s.pawns.map((_, i) => pawnSpot(v, p, i, now).p);
    const pips = shown.map((x) => `<i class="${x === undefined ? 'run' : x >= 40 ? 'home' : x >= 0 ? 'run' : ''}"></i>`).join('');
    const homeN = shown.filter((x) => x >= 40).length;
    const placed = s.place && !busy ? `<span class="ld-place p${s.place}">${ORD(s.place)}</span>` : `<span class="ld-homeN">${homeN}<small>/4</small></span>`;
    return `<div class="ld-row ${p === spotlight && v.phase === 'play' ? 'cur' : ''}" style="--pc:${colorOf(p)}">
      <i class="dot"></i><b>${name(p)}${isBot(p) ? ' <span class="ld-bot" title="Bot">🤖</span>' : ''}</b>
      <span class="ld-pips" title="Pawns home">${pips}</span>${placed}
    </div>`;
  }).join('');

  const seenLog = v.log.filter((e) => !tv.queue.some((q) => q.e.seq === e.seq));
  const logRows = seenLog.filter((e) => e.type === 'move' || !e.moves).slice(-4).reverse().map((e) => {
    const who = `<b style="color:${colorOf(e.by)}">${name(e.by)}</b>`;
    if (e.type === 'roll') return `<li>🎲 ${who} rolled ${e.roll}: ${e.pass ? 'no move' : 'roll again'}</li>`;
    const icon = e.capture ? '💥' : e.finish ? '🏁' : e.kind === 'home' ? '🏠' : e.kind === 'out' ? '✨' : '➜';
    return `<li>${icon} ${who} ${e.roll}: ${esc(moveStory(e, (p) => players[p]?.name || '?').replace(/^./, (c) => c.toLowerCase()))}</li>`;
  }).join('');

  const st = story(v, now, name, isBot);
  const over = v.phase === 'over' && !busy;

  el.innerHTML = `<div class="ld-tv">
    <div class="ld-boardwrap">
      ${boardSVG(v, colorOf, { targets, movable })}
      <div class="ld-moment" hidden><div class="big"></div><div class="small"></div></div>
      ${over ? `<div class="ld-winner" style="--pc:${colorOf(v.winner)}"><div class="trophy">🏆</div><div class="big">${name(v.winner)} wins!</div>
        <ol>${v.finished.map((p) => `<li style="--pc:${colorOf(p)}"><i></i>${name(p)}</li>`).join('')}</ol>
        <div class="small">Tap Rematch on any phone</div></div>` : ''}
    </div>
    <aside class="ld-panel">
      <div class="ld-turn" style="--pc:${st.by ? colorOf(st.by) : 'var(--line)'}">
        <div class="ld-dieslot">${dieHTML(st.die === 'tumble' ? 1 : st.die, st.die === 'tumble' ? 'tumble' : st.idle ? 'idle' : '')}</div>
        <div class="ld-story"><div class="title">${st.title}</div><div class="sub">${st.sub}</div></div>
      </div>
      <div class="ld-cap">Pawns home</div>
      <div class="ld-rows">${rows}</div>
      ${logRows ? `<ul class="ld-log">${logRows}</ul>` : '<div class="ld-log empty">Roll a 6 to bring a pawn out. Land on a pawn to knock it home. First with all four pawns home wins.</div>'}
    </aside>
  </div>`;
  tick(now);
}

function placePawns(v, now) {
  const layer = tv.el.querySelector('.ld-pawns');
  for (const pid of v.order) {
    v.seats[pid].pawns.forEach((_, i) => {
      const s = pawnSpot(v, pid, i, now);
      const pos = s.moving ? s : spot(v.seats[pid].slot, s.p, i);
      const g = tv.el.querySelector(`#ld-t-${CSS.escape(pid)}-${i}`);
      if (!g) return;
      const sc = s.moving ? 1 + 0.18 * (s.lift || 0) : 1;
      g.setAttribute('transform', `translate(${pos.x.toFixed(1)} ${pos.y.toFixed(1)}) scale(${sc.toFixed(3)})${s.spin != null ? ` rotate(${(s.spin * 540).toFixed(0)})` : ''}`);
      g.classList.toggle('moving', !!s.moving);
      if (s.moving && layer.lastElementChild !== g) layer.append(g);
    });
  }
}

/** Per-frame updates: pawns, the tumbling die, the story, the big moment. */
function tick(now) {
  const [, v, { players }] = tv.args;
  const { name, isBot } = helpers(players);
  placePawns(v, now);
  // The dice sound plays as a roll starts tumbling on the main screen, once per roll.
  const q = activeEvent(now);
  if (q?.e.type === 'roll' && tv.rolled !== q.e.seq) { tv.rolled = q.e.seq; sound('dice'); }
  const die = tv.el.querySelector('.ld-die.tumble');
  if (die && now - tv.faceAt > 90) {
    let f = 1 + Math.floor(Math.random() * 6);
    if (f === tv.face) f = (f % 6) + 1;
    tv.face = f; tv.faceAt = now;
    die.innerHTML = dieFace(f);
  }
  const st = story(v, now, name, isBot);
  const title = tv.el.querySelector('.ld-story .title');
  if (title && title.innerHTML !== st.title) {
    title.innerHTML = st.title;
    tv.el.querySelector('.ld-dieslot').innerHTML = dieHTML(st.die === 'tumble' ? 1 : st.die, st.die === 'tumble' ? 'tumble' : 'landed');
  }
  const sub = tv.el.querySelector('.ld-story .sub');
  if (sub && sub.innerHTML !== st.sub) sub.innerHTML = st.sub;
  const m = moment(now, name);
  const box = tv.el.querySelector('.ld-moment');
  if (box) {
    const k = m ? m.kind + m.big : '';
    if (box.dataset.k !== k) {
      box.dataset.k = k;
      box.hidden = !m;
      if (m) sound(m.kind === 'knock' ? 'alert' : m.kind === 'finish' ? 'win' : 'tick');
      if (m) {
        box.className = `ld-moment ${m.kind}`;
        box.querySelector('.big').innerHTML = m.big;
        box.querySelector('.small').innerHTML = m.small;
      }
    }
  }
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

// mine: my own last turn (a move, or a roll that could not move); hurt: the
// last time someone knocked my pawn home. Both stay until something newer.
const ph = { seen: null, game: null, busyUntil: 0, tapAt: 0, replyAt: 0, landAt: 0, turnSeen: null, timer: 0, args: null, shake: false, lastShake: 0, sentAt: 0, mine: null, hurt: null };

const GROAN = [380, 90, 260, 90, 700];

function trackPhone(v) {
  const now = performance.now();
  if (ph.game !== v.game || ph.seen === null || v.seq < ph.seen) {
    ph.game = v.game; ph.seen = v.seq; ph.busyUntil = 0; ph.mine = null; ph.hurt = null;
    return;
  }
  let at = Math.max(now, ph.busyUntil);
  for (const e of v.log) {
    if (e.seq <= ph.seen) continue;
    const lag = at - now;
    if (e.type === 'roll' && e.by === v.me) {
      ph.landAt = at + T.tumble;
      ph.replyAt = now;
    }
    if (e.by === v.me && (e.type === 'move' || (e.type === 'roll' && !e.moves))) ph.mine = e;
    if (e.type === 'move' && e.capture?.pid === v.me) ph.hurt = e;
    if (e.type === 'move') {
      const tm = moveTimes(e);
      if (e.capture?.pid === v.me) setTimeout(() => vibrate(GROAN), lag + tm.hopsEnd);
      else if (e.by === v.me && e.capture) setTimeout(() => vibrate([60, 40, 60]), lag + tm.hopsEnd);
      if (e.by === v.me && e.finish) setTimeout(() => { vibrate([120, 80, 120, 80, 400], { silent: true }); sound('win'); }, lag + tm.hopsEnd);
      else if (e.by === v.me && e.kind === 'home') setTimeout(() => vibrate([50, 60, 120]), lag + tm.hopsEnd);
    }
    at += duration(e);
  }
  ph.seen = v.seq;
  ph.busyUntil = at;
}

function rerenderPhone() {
  if (ph.args && ph.args[0].isConnected) renderPhone(...ph.args);
}

function scheduleRerender(at) {
  clearTimeout(ph.timer);
  const ms = at - performance.now();
  if (ms > 0) ph.timer = setTimeout(rerenderPhone, ms + 30);
}

function sendRoll(send) {
  ph.tapAt = performance.now();
  vibrate(25, { silent: true });
  sound('dice');
  send({ type: 'roll' });
  rerenderPhone();
}

function listenForShake() {
  if (ph.shake || typeof window === 'undefined' || !('DeviceMotionEvent' in window)) return;
  ph.shake = true;
  window.addEventListener('devicemotion', (e) => {
    const a = e.accelerationIncludingGravity;
    if (!a || !ph.args) return;
    const g = Math.hypot(a.x || 0, a.y || 0, a.z || 0);
    const now = performance.now();
    if (g < 24 || now - ph.lastShake < 1500) return;
    const [, v, { send }] = ph.args;
    if (v.can_roll && now >= ph.busyUntil && now - ph.tapAt > 1500) {
      ph.lastShake = now;
      sendRoll(send);
    }
  });
}

function choiceHTML(m, name, colorOf) {
  const icon = m.kind === 'out' ? '✨' : m.finish ? '🏁' : m.kind === 'home' || m.kind === 'up' ? '🏠' : '➜';
  const title = m.kind === 'out' ? 'Bring out a new pawn' : `Move pawn ${m.pawn + 1}`;
  let tag = '';
  if (m.capture) tag = `<span class="tag cap" style="--vc:${colorOf(m.capture)}">💥 knock out ${name(m.capture)}</span>`;
  else if (m.finish) tag = '<span class="tag gold">all four home!</span>';
  else if (m.kind === 'home') tag = '<span class="tag safe">into the home column</span>';
  else if (m.kind === 'up') tag = '<span class="tag safe">up the home column</span>';
  else if (m.kind === 'out') tag = '<span class="tag">onto your start square</span>';
  else tag = `<span class="tag">${m.to - m.from} space${m.to - m.from === 1 ? '' : 's'} · ${40 - m.to} to go</span>`;
  return `<button class="ld-choice ${m.capture ? 'cap' : ''}" data-move="${m.pawn}">
    <span class="ico">${icon}</span><span class="txt"><b>${title}</b>${tag}</span></button>`;
}

/** My last turn in words: "Your last roll, a 4: moves pawn 2 four spaces". */
function myTurnStory(e, name) {
  if (!e) return '';
  if (e.type === 'roll') return `Your last roll, a ${e.roll}: ${e.again ? 'no move, roll again' : 'no move'}`;
  const what = moveStory(e, name);
  return `Your last roll, a ${e.roll}: ${e.capture ? '💥 ' : ''}${what[0].toLowerCase()}${what.slice(1)}`;
}

function renderPhone(el, v, ctx) {
  useGameCss('ludo');
  ph.args = [el, v, ctx];
  const { send, players } = ctx;
  const { name, colorOf, isBot } = helpers(players);
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this game on the main screen.</p>'; return; }
  listenForShake();
  trackPhone(v);
  const now = performance.now();
  const me = v.seats[v.me];

  const busy = now < ph.busyUntil;
  const waitingReply = ph.tapAt > ph.replyAt && now - ph.tapAt < 2000;
  const tumbling = now < ph.landAt || waitingReply;
  const canRoll = v.can_roll && !busy && !tumbling;
  const choosing = v.must_move && !busy && !tumbling;
  const last = v.log[v.log.length - 1];

  if ((canRoll || choosing) && ph.turnSeen !== v.seq) vibrate(40);
  ph.turnSeen = canRoll || choosing ? v.seq : null;
  const nextAt = tumbling ? Math.max(ph.landAt, waitingReply ? ph.tapAt + 2000 : 0) : busy ? ph.busyUntil : 0;
  if (nextAt) scheduleRerender(nextAt);

  const colorName = colorById(players[v.me]?.color).id;
  const again = last && last.by === v.me && (last.extra || last.again);
  const homeN = me.pawns.filter((p) => p >= 40).length;

  let head, caption = '', body = '', foot = '';
  const dieN = tumbling ? 1 : choosing ? v.rolled : canRoll ? (again ? last.roll : null) : last?.roll;
  if (v.phase === 'over' && !busy) {
    const place = me.place;
    head = place === 1 ? '<h2>You win! 🏆</h2>' : `<h2>${ORD(place)} place</h2>`;
    caption = place === 1 ? `All four pawns home in ${v.turns} turns.` : `${name(v.winner)} won. You got ${homeN} of 4 pawns home.`;
    foot = '<button class="btn primary" data-a="rematch">Rematch</button>';
  } else if (tumbling) {
    head = '<h2>Rolling…</h2>';
    caption = 'Watch the main screen';
  } else if (choosing) {
    head = `<h2>You rolled a ${v.rolled}</h2>`;
    caption = v.rolled === 6 && !v.my_moves.every((m) => m.finish) ? 'A six: you roll again after moving' : v.my_moves.length === 1 ? 'One move possible' : 'Pick a pawn to move';
    body = `<div class="ld-choices">${v.my_moves.map((m) => choiceHTML(m, name, colorOf)).join('')}</div>`;
  } else if (canRoll) {
    head = `<h2>${again ? 'Roll again!' : 'Your turn'}</h2>`;
    caption = v.three_tries ? `Tap the die · you need a 6 · try ${v.tries + 1} of 3` : 'Tap the die to roll';
  } else if (busy && last) {
    head = last.by === v.me ? `<h2>You rolled a ${last.roll}</h2>` : `<h2>${name(last.by)} rolled a ${last.roll}</h2>`;
    const knocked = last.type === 'move' && last.capture?.pid === v.me;
    caption = knocked ? `💥 ${name(last.by)} knocked out your pawn!` : last.by === v.me ? myTurnStory(ph.mine, name) || 'Watch the main screen' : 'Watch the main screen';
  } else if (me.place) {
    head = `<h2>You're home · ${ORD(me.place)}</h2>`;
    caption = 'The others play on for the places';
  } else {
    head = `<h2>${name(v.turn)}${isBot(v.turn) ? ' 🤖' : ''}'s turn</h2>`;
    // What happened to me last: knocked home, or my own last turn.
    caption = ph.hurt && (!ph.mine || ph.hurt.seq > ph.mine.seq)
      ? `💥 ${name(ph.hurt.by)} knocked your pawn home`
      : myTurnStory(ph.mine, name) || 'Wait for your turn';
  }

  const showDie = !choosing && !(v.phase === 'over' && !busy);
  const targets = choosing ? v.my_moves.map((m) => ({ slot: me.slot, to: m.to, capture: !!m.capture, color: colorOf(v.me), pawn: m.pawn })) : [];
  const movable = new Set(choosing ? v.my_moves.map((m) => `${v.me}:${m.pawn}`) : []);
  // An "out" move can be picked by tapping any pawn in the yard.
  const outMove = choosing && v.my_moves.find((m) => m.kind === 'out');
  if (outMove) me.pawns.forEach((p, i) => { if (p < 0) movable.add(`${v.me}:${i}`); });

  el = freshRoot(el);
  el.innerHTML = `<div class="ld-phone ${canRoll ? 'go' : ''} ${choosing ? 'choosing' : ''}" style="--pc:${colorOf(v.me)}">
    <div class="ld-who"><i></i>${name(v.me)} · ${esc(colorName)}</div>
    ${head}
    ${showDie ? `<button class="ld-bigdie ${canRoll ? 'live' : ''}" data-a="${canRoll ? 'roll' : ''}" aria-label="Roll the die">
      ${dieHTML(dieN, tumbling ? 'tumble' : canRoll ? 'ready' : '')}</button>` : `<div class="ld-rolled">${dieHTML(v.phase === 'over' ? null : v.rolled, 'mini')}</div>`}
    <p class="ld-note">${caption}</p>
    ${body}
    <div class="ld-stats">
      <div><b>${homeN}<small>/4</small></b><span>home</span></div>
      <div><b>${me.pawns.filter((p) => p >= 0 && p < 40).length}</b><span>on the board</span></div>
      <div><b>${me.captures}</b><span>knocked out</span></div>
      <div><b>${me.knocked}</b><span>sent home</span></div>
    </div>
    ${foot ? `<div class="foot">${foot}</div>` : ''}
  </div>`;
  if (!showDie && v.phase === 'over') el.querySelector('.ld-rolled')?.remove();

  if (tumbling) {
    const d = el.querySelector('.ld-die.tumble');
    const spin = setInterval(() => {
      if (!d?.isConnected) { clearInterval(spin); return; }
      d.innerHTML = dieFace(1 + Math.floor(Math.random() * 6));
    }, 90);
  }

  const pick = (pawn) => {
    if (!choosing || performance.now() - ph.sentAt < 600) return;
    ph.sentAt = performance.now();
    vibrate(20, { silent: true });
    sound('tick');
    send({ type: 'move', pawn });
  };
  onTap(el, '[data-move]', (b) => pick(+b.dataset.move));
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'roll' && canRoll) sendRoll(send);
    if (a === 'rematch') send({ type: 'rematch' });
  });
}

export default {
  id: 'ludo',
  name: 'Ludo',
  blurb: 'Mensch ärgere dich nicht. Roll on your phone, knock your friends home.',
  players: [2, 4],
  renderTV,
  renderPhone,
};
