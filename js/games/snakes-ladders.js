// Snakes & Ladders renderers. The rules live in rust/games/snakes-ladders (wasm).
// The main screen is the board: a random layout of snakes and ladders, every token,
// the die and the story of each roll. The phone is the die: the current
// player taps (or shakes) to roll, the die tumbles on both screens, then the
// token hops square by square on the main screen. Snakes and ladders are the big
// moments; a bitten player's phone gives a long buzz.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const SIZE = 100;
const rowOf = (s) => Math.floor((s - 1) / 10);
const colOf = (s) => { const r = rowOf(s), i = (s - 1) % 10; return r % 2 === 0 ? i : 9 - i; };
const center = (s) => ({ x: colOf(s) * 100 + 50, y: (9 - rowOf(s)) * 100 + 50 });
const LANE_Y = 1052; // the start lane under the board
const laneXY = (i) => ({ x: 70 + i * 92, y: LANE_Y });

// Timeline of one roll on the main screen (ms from when the main screen receives it). The
// phone uses the same numbers so it knows when the table is free again.
const T = { tumble: 800, hop0: 950, hop: 230, pause: 250, slide: 1100, tail: 900, settle: 450, stay: 900, win: 700, scramble: 1500, swap: 500 };

function rollTimes(e) {
  const hopsEnd = T.hop0 + e.path.length * T.hop;
  const slideStart = hopsEnd + T.pause;
  const slideEnd = slideStart + (e.jump ? T.slide : 0);
  let end = e.jump ? slideEnd + T.tail : hopsEnd + (e.stay ? T.stay : T.settle);
  if (e.win) end += T.win;
  if (e.extra) end += 200;
  return { hopsEnd, slideStart, slideEnd, end };
}
const duration = (e) => (e.type === 'scramble' ? T.scramble : rollTimes(e).end);

const PIPS = { 1: [4], 2: [0, 8], 3: [0, 4, 8], 4: [0, 2, 6, 8], 5: [0, 2, 4, 6, 8], 6: [0, 2, 3, 5, 6, 8] };
function dieFace(n) {
  const on = new Set(PIPS[n] || []);
  let h = '';
  for (let i = 0; i < 9; i++) h += `<i class="${on.has(i) ? 'on' : ''}"></i>`;
  return h;
}
const dieHTML = (n, cls = '') => `<div class="sl-die ${cls}" data-face="${n || 0}">${n ? dieFace(n) : '<b>?</b>'}</div>`;

const SNAKE_HUES = ['#D64545', '#2E9E5B', '#7B4FD6', '#D9822B', '#C7398E', '#2F7FD1', '#14A3A8', '#9A6B1F'];

function effectWord(e) {
  if (e.win) return 'reaches 100!';
  if (e.jump?.kind === 'snake') return `bitten! slides to ${e.to}`;
  if (e.jump?.kind === 'ladder') return `climbs to ${e.to}`;
  if (e.stay) return `needs an exact roll, stays on ${e.from}`;
  if (e.bounce) return `bounces back to ${e.landed}`;
  return `${e.from || 'start'} → ${e.landed}`;
}

// ------------------------------------------------------------------ board SVG

function ladderSVG(j) {
  const a = center(j.from), b = center(j.to);
  const dx = b.x - a.x, dy = b.y - a.y, len = Math.hypot(dx, dy);
  const nx = (-dy / len) * 17, ny = (dx / len) * 17;
  const rungs = Math.max(3, Math.round(len / 48));
  let h = `<g class="sl-ladder">`;
  for (let i = 1; i < rungs; i++) {
    const t = i / rungs, x = a.x + dx * t, y = a.y + dy * t;
    h += `<line class="rung" x1="${x - nx}" y1="${y - ny}" x2="${x + nx}" y2="${y + ny}"/>`;
  }
  for (const s of [1, -1]) h += `<line class="rail" x1="${a.x + nx * s}" y1="${a.y + ny * s}" x2="${b.x + nx * s}" y2="${b.y + ny * s}"/>`;
  return h + '</g>';
}

function snakePath(j) {
  const h = center(j.from), t = center(j.to);
  const dx = t.x - h.x, dy = t.y - h.y, len = Math.hypot(dx, dy), nx = -dy / len, ny = dx / len;
  const waves = Math.max(2, Math.round(len / 110)), amp = 24;
  let d = `M ${h.x} ${h.y}`;
  for (let k = 0; k < waves; k++) {
    const t0 = k / waves, t1 = (k + 1) / waves, sgn = k % 2 ? -1 : 1;
    const p = (f) => `${h.x + dx * f + nx * amp * sgn} ${h.y + dy * f + ny * amp * sgn}`;
    d += ` C ${p(t0 + (t1 - t0) / 3)} ${p(t0 + (2 * (t1 - t0)) / 3)} ${h.x + dx * t1} ${h.y + dy * t1}`;
  }
  return { d, h, nx, ny, ux: dx / len, uy: dy / len };
}

function snakeSVG(j, i) {
  const { d, h, nx, ny, ux, uy } = snakePath(j);
  const col = SNAKE_HUES[i % SNAKE_HUES.length];
  // Tongue points away from the body.
  const tx = h.x - ux * 26, ty = h.y - uy * 26;
  let g = `<g class="sl-snake" style="--hue:${col}">
    <path class="edge" d="${d}"/><path id="sl-sn-${j.from}" class="body" d="${d}"/><path class="scales" d="${d}"/>
    <path class="tongue" d="M ${h.x - ux * 16} ${h.y - uy * 16} L ${tx} ${ty} M ${tx} ${ty} l ${-ux * 8 + nx * 6} ${-uy * 8 + ny * 6} M ${tx} ${ty} l ${-ux * 8 - nx * 6} ${-uy * 8 - ny * 6}"/>
    <circle class="head" cx="${h.x}" cy="${h.y}" r="22"/>`;
  for (const s of [1, -1]) {
    g += `<circle class="eye" cx="${h.x + nx * 9 * s - ux * 4}" cy="${h.y + ny * 9 * s - uy * 4}" r="5.5"/>
      <circle class="pupil" cx="${h.x + nx * 9 * s - ux * 5}" cy="${h.y + ny * 9 * s - uy * 5}" r="2.6"/>`;
  }
  return g + '</g>';
}

function boardSVG({ jumps, fresh, reach, reachColor, tokens }) {
  let cells = '';
  for (let s = 1; s <= SIZE; s++) {
    const x = colOf(s) * 100, y = (9 - rowOf(s)) * 100;
    const alt = (rowOf(s) + colOf(s)) % 2 ? 'b' : 'a';
    cells += `<rect class="sl-cell ${alt} ${reach?.has(s) ? 'reach' : ''}" x="${x}" y="${y}" width="100" height="100"/>`;
    if (s === SIZE) cells += `<text class="sl-goal" x="${x + 50}" y="${y + 70}" text-anchor="middle">🏆</text>`;
    cells += `<text class="sl-num" x="${x + 9}" y="${y + 27}">${s}</text>`;
  }
  const ladders = jumps.filter((j) => j.kind === 'ladder').map(ladderSVG).join('');
  const snakes = jumps.filter((j) => j.kind === 'snake').map(snakeSVG).join('');
  return `<svg class="sl-svg" viewBox="-12 -12 1024 1124" style="--reach:${reachColor || 'transparent'}">
    <rect class="sl-frame" x="-12" y="-12" width="1024" height="1024" rx="22"/>
    <g>${cells}</g>
    <rect class="sl-lane" x="0" y="${LANE_Y - 44}" width="1000" height="88" rx="44"/>
    <text class="sl-lane-label" x="${1000 - 36}" y="${LANE_Y + 11}" text-anchor="end">START ▸ 1</text>
    <g class="sl-jumps ${fresh ? 'fresh' : ''}">${ladders}${snakes}</g>
    <g class="sl-toks">${tokens}</g>
  </svg>`;
}

function tokenSVG(pid, i, color, name, cur) {
  return `<g class="sl-tok ${cur ? 'cur' : ''}" id="sl-tok-${esc(pid)}" data-pid="${esc(pid)}" transform="translate(${laneXY(i).x} ${LANE_Y})">
    <g class="bob"><ellipse class="shadow" cx="0" cy="26" rx="26" ry="8"/>
    <circle class="ring" r="36" style="stroke:${color}"/>
    <circle class="disc" r="28" style="fill:${color}"/>
    <text y="10" text-anchor="middle">${esc((name || '?').trim().charAt(0).toUpperCase())}</text></g>
  </g>`;
}

// ------------------------------------------------------------------- TV

// Animation queue: events newer than `seen` play one after another.
const tv = { seen: null, game: null, queue: [], el: null, args: null, looping: false, faceAt: 0, face: 1, key: '' };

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

/** Where pid's token is drawn at time `now`: {sq} when resting, {x, y} while moving. */
function tokenSpot(pid, v, now) {
  const q = tv.queue.find((x) => x.e.type === 'roll' && x.e.by === pid && now < x.end);
  if (!q) return { sq: v.seats[pid].pos };
  const e = q.e, t = now - q.start, tm = rollTimes(e);
  if (t < T.hop0 || !e.path.length) return { sq: e.from };
  if (t < tm.hopsEnd) {
    const k = Math.min(e.path.length - 1, Math.floor((t - T.hop0) / T.hop));
    const f = (t - T.hop0 - k * T.hop) / T.hop;
    const a = spotXY(pid, v, k === 0 ? e.from : e.path[k - 1]), b = spotXY(pid, v, e.path[k], true);
    const ease = f < 0.5 ? 2 * f * f : 1 - (-2 * f + 2) ** 2 / 2;
    return { x: a.x + (b.x - a.x) * ease, y: a.y + (b.y - a.y) * ease - Math.sin(Math.PI * f) * 46, moving: true };
  }
  if (!e.jump || t < tm.slideStart) return { sq: e.landed };
  if (t >= tm.slideEnd) return { sq: e.to };
  const f = (t - tm.slideStart) / T.slide;
  const ease = f < 0.5 ? 4 * f * f * f : 1 - (-2 * f + 2) ** 3 / 2;
  if (e.jump.kind === 'snake') {
    const p = tv.el?.querySelector(`#sl-sn-${e.jump.from}`);
    if (p?.getTotalLength) {
      const pt = p.getPointAtLength(p.getTotalLength() * ease);
      return { x: pt.x, y: pt.y, moving: true };
    }
  }
  const a = center(e.jump.from), b = center(e.jump.to);
  return { x: a.x + (b.x - a.x) * ease, y: a.y + (b.y - a.y) * ease, moving: true };
}

function spotXY(pid, v, sq) {
  if (!sq) return laneXY(v.order.indexOf(pid));
  return center(sq);
}

function placeTokens(v, now) {
  const spots = Object.fromEntries(v.order.map((p) => [p, tokenSpot(p, v, now)]));
  const here = {};
  for (const p of v.order) if (spots[p].sq) (here[spots[p].sq] ||= []).push(p);
  const OFF = [[0, 0], [[-22, -14], [22, 14]], [[-24, -18], [24, -18], [0, 22]], [[-22, -20], [22, -20], [-22, 22], [22, 22]]];
  for (const p of v.order) {
    const s = spots[p];
    let xy;
    if (s.sq) {
      const group = here[s.sq], cnt = group.length, k = group.indexOf(p);
      const c = center(s.sq);
      const off = cnt <= 1 ? [0, 6] : cnt <= 4 ? OFF[cnt - 1][k] : [((k % 3) - 1) * 28, (Math.floor(k / 3) - 0.5) * 34];
      xy = { x: c.x + off[0], y: c.y + off[1] };
    } else if (s.sq === 0) {
      xy = laneXY(v.order.indexOf(p));
    } else xy = s;
    const g = tv.el.querySelector(`#sl-tok-${CSS.escape(p)}`);
    if (g) {
      g.setAttribute('transform', `translate(${xy.x.toFixed(1)} ${xy.y.toFixed(1)})${s.moving ? ' scale(1.12)' : (here[s.sq]?.length || 0) > 1 ? ' scale(.8)' : ''}`);
      g.classList.toggle('moving', !!s.moving);
    }
  }
  // Moving token on top.
  const toks = tv.el.querySelector('.sl-toks');
  const mover = v.order.find((p) => spots[p].moving);
  if (toks && mover) {
    const g = tv.el.querySelector(`#sl-tok-${CSS.escape(mover)}`);
    if (g && toks.lastElementChild !== g) toks.append(g);
  }
}

/** The event playing now (or the last one that played). */
function activeEvent(now) {
  return tv.queue.find((q) => now >= q.start && now < q.end) || null;
}

function story(v, now, name) {
  const q = activeEvent(now);
  if (q) {
    const e = q.e, t = now - q.start;
    if (e.type === 'scramble') {
      return { title: '🌀 Scramble!', sub: e.by ? `${name(e.by)} spends a scramble token. Every snake and ladder moves.` : `Round over: the board scrambles itself.`, die: null, by: e.by };
    }
    if (t < T.tumble) return { title: `${name(e.by)} is rolling…`, sub: 'The die is tumbling', die: 'tumble', by: e.by };
    const tm = rollTimes(e);
    let sub = effectWord(e).replace(/^./, (c) => c.toUpperCase());
    if (e.jump && t < tm.slideStart) sub = `${e.from || 'start'} → ${e.landed}`;
    if (e.extra && t >= tm.hopsEnd) sub += ' · six, rolls again!';
    return { title: `${name(e.by)} rolled a ${e.roll}`, sub, die: e.roll, by: e.by };
  }
  const lastRoll = [...v.log].reverse().find((e) => e.type === 'roll');
  if (v.phase === 'setup') return { title: 'A brand new board', sub: `${name(v.host)} is choosing the options on their phone`, die: null };
  if (v.phase === 'over') return { title: `${name(v.winner)} wins!`, sub: `Round ${v.round} · ${v.scrambles} scramble${v.scrambles === 1 ? '' : 's'}`, die: lastRoll?.roll, by: v.winner };
  const again = lastRoll && lastRoll.extra && lastRoll.by === v.turn;
  return {
    title: again ? `${name(v.turn)} rolls again` : `${name(v.turn)}'s turn`,
    sub: 'Tap the die on your phone to roll',
    die: lastRoll?.roll, by: v.turn, idle: true,
  };
}

function moment(v, now, name) {
  const q = activeEvent(now);
  if (!q) return null;
  const e = q.e, t = now - q.start;
  if (e.type === 'scramble') return t < T.scramble - 200 ? { kind: 'scramble', big: '🌀 Scramble!', small: 'New snakes, new ladders' } : null;
  const tm = rollTimes(e);
  if (e.win && t >= (e.jump ? tm.slideEnd : tm.hopsEnd)) return { kind: 'win', big: '🏆 100!', small: `${name(e.by)} reaches the top` };
  if (e.jump && t >= tm.slideStart) {
    const midY = (center(e.jump.from).y + center(e.jump.to).y) / 2;
    const at = midY > 500 ? 'top' : 'bottom';
    return e.jump.kind === 'snake'
      ? { at, kind: 'snake', big: '🐍 Bitten!', small: `${name(e.by)} slides ${e.jump.from} → ${e.jump.to}` }
      : { at, kind: 'ladder', big: '🪜 Up the ladder!', small: `${name(e.by)} climbs ${e.jump.from} → ${e.jump.to}` };
  }
  if (e.stay && t >= T.tumble) return { kind: 'stay', big: 'Exact roll needed', small: `${name(e.by)} stays on ${e.from}` };
  return null;
}

/** Board layout to show now: before a pending scramble swaps, its old jumps. */
function shownJumps(v, now) {
  const pending = tv.queue.find((q) => q.e.type === 'scramble' && now < q.start + T.swap);
  if (pending) return { jumps: pending.e.before, fresh: false, key: 'before' + pending.e.seq };
  const swapped = tv.queue.find((q) => q.e.type === 'scramble' && now < q.start + T.swap + 800);
  return { jumps: v.jumps, fresh: !!swapped, key: 'now' + (swapped ? swapped.e.seq : '') };
}

function renderTV(el, v, ctx) {
  useGameCss('snakes-ladders');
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
  const [, v] = tv.args;
  if (tv.queue.length !== before || shownJumps(v, now).key !== tv.key) draw();
  else tick(now);
  if (tv.queue.length) nextFrame();
  else { tv.looping = false; draw(); }
}

function draw() {
  const [el, v, { players }] = tv.args;
  const now = performance.now();
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const busy = tv.queue.some((q) => now < q.end);
  const shown = shownJumps(v, now);
  tv.key = shown.key;

  const idle = v.phase === 'play' && !busy;
  const cur = v.seats[v.turn];
  let reach = null;
  if (idle && cur) {
    reach = new Set();
    for (let d = 1; d <= 6; d++) if (cur.pos + d <= SIZE) reach.add(cur.pos + d);
  }
  // While a roll plays out, its player is the one in the spotlight.
  const playing = activeEvent(now)?.e.by;
  const spot = busy ? playing : v.phase === 'play' ? v.turn : null;
  const tokens = v.order.map((p, i) => tokenSVG(p, i, color(p), players[p]?.name, p === spot)).join('');

  // Positions in the side list follow the animation, so nothing is spoiled.
  const shownPos = (p) => {
    const s = tokenSpot(p, v, now);
    return s.sq ?? '…';
  };
  const ranked = [...v.order];
  const rows = ranked.map((p) => {
    const s = v.seats[p], pos = shownPos(p);
    const pct = typeof pos === 'number' ? pos : 0;
    const isTurn = p === spot;
    return `<div class="sl-row ${isTurn ? 'cur' : ''} ${v.winner === p && !busy ? 'won' : ''}" style="--pc:${color(p)}">
      <i class="dot"></i><b>${name(p)}</b>
      <span class="sl-tokens" title="Scramble tokens">${'🌀'.repeat(s.scr)}</span>
      <span class="sl-pos">${pos === 0 ? 'start' : pos}</span>
      <span class="sl-bar"><span style="width:${pct}%"></span></span>
    </div>`;
  }).join('');

  const seenLog = v.log.filter((e) => !tv.queue.some((q) => q.e.seq === e.seq));
  const logRows = seenLog.slice(-4).reverse().map((e) => {
    if (e.type === 'scramble') return `<li>🌀 ${e.by ? `<b style="color:${color(e.by)}">${name(e.by)}</b> scrambled the board` : 'Auto-scramble'}</li>`;
    const icon = e.win ? '🏆' : e.jump?.kind === 'snake' ? '🐍' : e.jump?.kind === 'ladder' ? '🪜' : '🎲';
    return `<li>${icon} <b style="color:${color(e.by)}">${name(e.by)}</b> rolled ${e.roll}: ${esc(effectWord(e))}</li>`;
  }).join('');

  const st = story(v, now, name);
  const S = v.settings;
  const opts = `${S.density} snakes · ${S.density} ladders · ${S.bounce ? 'bounce off 100' : 'exact finish'}${S.every ? ` · scramble every ${S.every} rounds` : ''}`;
  const over = v.phase === 'over' && !busy;
  const winKey = over ? `${v.game}:${v.round}:${v.winner}` : null;
  const winStill = winKey && tv.winKey === winKey;
  tv.winKey = winKey;

  el.innerHTML = `<div class="sl-tv">
    <div class="sl-boardwrap">
      ${boardSVG({ jumps: shown.jumps, fresh: shown.fresh, reach, reachColor: cur ? color(v.turn) : null, tokens })}
      <div class="sl-moment" hidden><div class="big"></div><div class="small"></div></div>
      ${over ? `<div class="sl-winner ${winStill ? 'still' : ''}" style="--pc:${color(v.winner)}"><div class="trophy">🏆</div><div class="big">${name(v.winner)} wins!</div>
        <div class="small">Tap Rematch on any phone</div></div>` : ''}
    </div>
    <aside class="sl-panel">
      <div class="sl-turn" style="--pc:${st.by ? color(st.by) : 'var(--line)'}">
        <div class="sl-dieslot">${dieHTML(st.die === 'tumble' ? 1 : st.die, st.die === 'tumble' ? 'tumble' : st.idle ? 'idle' : '')}</div>
        <div class="sl-story"><div class="title">${st.title}</div><div class="sub">${st.sub}</div></div>
      </div>
      <div class="sl-rows">${rows}</div>
      ${logRows ? `<ul class="sl-log">${logRows}</ul>` : '<div class="sl-log empty">Snakes slide you down, ladders lift you up. First to 100 wins.</div>'}
      <div class="sl-foot">${v.phase === 'setup' ? 'Options: ' : `Round ${v.round} · `}${opts}</div>
    </aside>
  </div>`;
  tick(now);
}

/** Each event's sounds play once, as the board reaches them. */
function tvSounds(now) {
  const late = (at) => now - at > 700; // the page was hidden: stay quiet
  for (const q of tv.queue) {
    if (now < q.start) break;
    const e = q.e, t = now - q.start;
    if (!q.sRoll) { q.sRoll = true; if (!late(q.start)) sound(e.type === 'scramble' ? 'alert' : 'dice'); }
    if (e.type !== 'roll') continue;
    const tm = rollTimes(e);
    if (e.jump && !q.sJump && t >= tm.slideStart) { q.sJump = true; if (!late(q.start + tm.slideStart)) sound(e.jump.kind === 'snake' ? 'lose' : 'tick'); }
    const winAt = e.jump ? tm.slideEnd : tm.hopsEnd;
    if (e.win && !q.sWin && t >= winAt) { q.sWin = true; if (!late(q.start + winAt)) sound('win'); }
  }
}

/** Per-frame updates: tokens, the tumbling die, the big-moment overlay. */
function tick(now) {
  const [, v, { players }] = tv.args;
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');
  placeTokens(v, now);
  tvSounds(now);
  const die = tv.el.querySelector('.sl-die.tumble');
  if (die && now - tv.faceAt > 90) {
    let f = 1 + Math.floor(Math.random() * 6);
    if (f === tv.face) f = (f % 6) + 1;
    tv.face = f; tv.faceAt = now;
    die.innerHTML = dieFace(f);
  }
  // The die stops tumbling exactly when the story says it has.
  const st = story(v, now, name);
  const title = tv.el.querySelector('.sl-story .title');
  if (title && title.innerHTML !== st.title) {
    title.innerHTML = st.title;
    tv.el.querySelector('.sl-story .sub').innerHTML = st.sub;
    tv.el.querySelector('.sl-dieslot').innerHTML = dieHTML(st.die === 'tumble' ? 1 : st.die, st.die === 'tumble' ? 'tumble' : 'sl-landed');
  } else {
    const sub = tv.el.querySelector('.sl-story .sub');
    if (sub && sub.innerHTML !== st.sub) sub.innerHTML = st.sub;
  }
  const m = moment(v, now, name);
  const box = tv.el.querySelector('.sl-moment');
  if (box) {
    const k = m ? m.kind + m.big : '';
    if (box.dataset.k !== k) {
      box.dataset.k = k;
      box.hidden = !m;
      if (m) {
        // A full redraw rebuilds the box: the same moment must not pop again.
        box.className = `sl-moment ${m.kind} ${m.at || ''}${k === tv.momentK ? ' still' : ''}`;
        box.querySelector('.big').textContent = m.big;
        box.querySelector('.small').innerHTML = m.small;
      }
      tv.momentK = k;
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

const ph = { seen: null, game: null, busyUntil: 0, tapAt: 0, replyAt: 0, landAt: 0, turnSeen: null, timer: 0, args: null, shake: false, lastShake: 0 };

function trackPhone(v) {
  const now = performance.now();
  if (ph.game !== v.game || ph.seen === null || v.seq < ph.seen) {
    ph.game = v.game; ph.seen = v.seq; ph.busyUntil = 0;
    return;
  }
  let at = Math.max(now, ph.busyUntil);
  for (const e of v.log) {
    if (e.seq <= ph.seen) continue;
    if (e.type === 'roll' && e.by === v.me) {
      const tm = rollTimes(e), lag = at - now;
      if (e.jump?.kind === 'snake') setTimeout(() => { vibrate(900, { silent: true }); sound('lose'); }, lag + tm.slideStart);
      else if (e.jump?.kind === 'ladder') setTimeout(() => { vibrate([60, 50, 60, 50, 160], { silent: true }); sound('tick'); }, lag + tm.slideStart);
      if (e.win) setTimeout(() => { vibrate([120, 80, 120, 80, 400], { silent: true }); sound('win'); }, lag + tm.end - T.win);
      ph.landAt = at + T.tumble;
      ph.replyAt = now;
    } else if (e.type === 'roll' && e.win) {
      setTimeout(() => sound('lose'), at - now + rollTimes(e).end - T.win); // someone else reached 100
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

function sendRoll(send, type) {
  ph.tapAt = performance.now();
  vibrate(25, { silent: true });
  sound('dice');
  send({ type });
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
      sendRoll(send, 'roll');
    }
  });
}

const EFFECT = {
  move: (c) => `${c.to}`, ladder: (c) => `🪜 ${c.to}`, snake: (c) => `🐍 ${c.to}`,
  bounce: (c) => `↩ ${c.to}`, stay: () => 'stay', win: () => '🏆',
};

function renderPhone(el, v, ctx) {
  useGameCss('snakes-ladders');
  ph.args = [el, v, ctx];
  const { send, players } = ctx;
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this game on the main screen.</p>'; return; }
  listenForShake();
  trackPhone(v);
  const now = performance.now();
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');
  const color = (pid) => colorById(players[pid]?.color).hex;

  if (v.phase === 'setup') return renderSetup(el, v, ctx);

  const busy = now < ph.busyUntil;
  // From the tap until the main screen's die settles, the phone's die tumbles too.
  const waitingReply = ph.tapAt > ph.replyAt && now - ph.tapAt < 2000;
  const tumbling = now < ph.landAt || waitingReply;
  const lastMine = [...v.log].reverse().find((e) => e.type === 'roll' && e.by === v.me);
  const lastAny = [...v.log].reverse().find((e) => e.type === 'roll');
  const canRoll = v.can_roll && !busy && !tumbling;

  if (canRoll && ph.turnSeen !== v.seq) vibrate(40);
  ph.turnSeen = canRoll ? v.seq : null;
  const nextAt = tumbling ? Math.max(ph.landAt, waitingReply ? ph.tapAt + 2000 : 0) : busy ? ph.busyUntil : 0;
  if (nextAt) scheduleRerender(nextAt);

  let head, caption, foot = '';
  const again = canRoll && lastAny?.extra && lastAny.by === v.me;
  const dieN = tumbling ? 1 : canRoll ? (again ? lastAny.roll : null) : lastAny?.roll;
  if (v.phase === 'over') {
    const won = v.winner === v.me;
    head = won ? '<h2>You win! 🏆</h2>' : `<h2>${name(v.winner)} wins</h2>`;
    caption = won ? `First to 100 in ${v.round} rounds.` : `You finished on square ${v.pos}.`;
    foot = `<button class="btn primary" data-a="rematch">Rematch</button>
      ${v.is_host ? '<button class="btn" data-a="settings">Change options</button>' : ''}`;
  } else if (tumbling) {
    head = '<h2>Rolling…</h2>';
    caption = 'Watch the main screen';
  } else if (busy) {
    const e = lastAny;
    head = e && e.by === v.me ? `<h2>You rolled a ${e.roll}</h2>` : `<h2>${e ? `${name(e.by)} rolled a ${e.roll}` : 'Look at the main screen'}</h2>`;
    caption = e ? esc(effectWord(e)) : '';
  } else if (canRoll) {
    head = `<h2>${again ? 'Six! Roll again' : 'Your turn'}</h2>`;
    caption = 'Tap the die to roll';
  } else {
    head = `<h2>${name(v.turn)}'s turn</h2>`;
    caption = lastMine ? `Your last roll: ${lastMine.roll}, ${esc(effectWord(lastMine))}` : 'Waiting for your turn';
  }

  const strip = v.phase === 'play' ? `<div class="sl-odds ${v.my_turn ? '' : 'dim'}">
      <div class="cap">${v.my_turn ? 'What each roll does' : 'Your next roll'}</div>
      <div class="sl-chips">${v.outcomes.map((c) => `<div class="sl-chip ${c.effect}"><span class="face">${dieHTML(c.roll, 'mini')}</span><span>${EFFECT[c.effect](c)}</span></div>`).join('')}</div>
    </div>` : '';

  if (v.phase === 'play') {
    foot = `<button class="btn primary" data-a="roll" ${canRoll ? '' : 'disabled'}>${canRoll ? 'Roll' : busy || tumbling ? 'Watch the main screen…' : `${name(v.turn)}'s turn`}</button>
      ${v.settings.tokens ? `<button class="btn" data-a="scramble" ${canRoll && v.scr > 0 ? '' : 'disabled'}>🌀 Scramble the board, then roll <small>(${v.scr} left)</small></button>` : ''}`;
  }

  const shownPos = busy && lastMine && ph.busyUntil - now > 0 ? null : v.pos;
  el = freshRoot(el);
  el.innerHTML = `<div class="sl-phone ${canRoll ? 'go' : ''}" style="--pc:${color(v.me)}">
    ${head}
    <button class="sl-bigdie ${canRoll ? 'live' : ''}" data-a="${canRoll ? 'roll' : ''}" aria-label="Roll the die">
      ${dieHTML(dieN, tumbling ? 'tumble' : canRoll ? 'ready' : '')}
    </button>
    <p class="sl-cap">${caption}</p>
    <div class="sl-me">
      <div><b>${shownPos == null ? '…' : shownPos || 'Start'}</b><span>square</span></div>
      <div><b>${v.climbs}</b><span>ladders</span></div>
      <div><b>${v.bites}</b><span>snakes</span></div>
      <div><b>${v.scr}</b><span>scrambles</span></div>
    </div>
    ${strip}
    <div class="foot">${foot}</div>
  </div>`;

  if (tumbling) {
    const d = el.querySelector('.sl-die.tumble');
    const spin = setInterval(() => {
      if (!d.isConnected) { clearInterval(spin); return; }
      d.innerHTML = dieFace(1 + Math.floor(Math.random() * 6));
    }, 90);
  }

  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if ((a === 'roll' || a === 'scramble') && canRoll) sendRoll(send, a);
    if (a === 'rematch') send({ type: 'rematch' });
    if (a === 'settings') send({ type: 'settings' });
  });
}

function seg(key, opts, cur, enabled) {
  return `<div class="sl-seg">${opts.map(([val, label]) => `<button class="${val === cur ? 'on' : ''}" data-k="${key}" data-v="${val}" ${enabled ? '' : 'disabled'}>${label}</button>`).join('')}</div>`;
}

function renderSetup(el, v, { send, players }) {
  const S = v.settings, host = v.is_host;
  const hostName = esc(players[v.host]?.name || 'The host');
  el = freshRoot(el);
  el.innerHTML = `<div class="sl-phone setup">
    <h2>${host ? 'Set up the board' : 'New board on the main screen'}</h2>
    <p class="sl-cap">${host ? 'Every game gets a random layout.' : `${hostName} is choosing the options.`}</p>
    <div class="sl-opts">
      <label>Snakes &amp; ladders</label>${seg('density', [[4, 'Few'], [6, 'Normal'], [8, 'Lots']], S.density, host)}
      <label>Overshoot 100</label>${seg('bounce', [[true, 'Bounce back'], [false, 'Exact roll']], S.bounce, host)}
      <label>Scramble tokens each</label>${seg('tokens', [[0, '0'], [1, '1'], [2, '2'], [3, '3']], S.tokens, host)}
      <label>Auto-scramble every</label>${seg('every', [[0, 'Off'], [2, '2'], [3, '3'], [5, '5 rounds']], S.every, host)}
    </div>
    <div class="foot">${host
      ? `<button class="btn" data-a="shuffle">Draw another board</button><button class="btn primary" data-a="start">Start</button>`
      : `<div class="pill">${hostName} starts the game</div>`}</div>
  </div>`;
  if (!host) return;
  onTap(el, '[data-k]', (b) => {
    const k = b.dataset.k, raw = b.dataset.v;
    const val = k === 'bounce' ? raw === 'true' : +raw;
    send({ type: 'config', [k]: val });
  });
  onTap(el, '[data-a]', (b) => send({ type: b.dataset.a }));
}

export default {
  id: 'snakes-ladders',
  name: 'Snakes & Ladders',
  blurb: 'A new random board every game. Your phone is the die.',
  players: [2, 6],
  // A roll animates for a couple of seconds on the main screen; bots wait for it.
  botDelay: 2600,
  renderTV,
  renderPhone,
};
