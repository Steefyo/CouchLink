// Backgammon renderers. The rules live in rust/games/backgammon (wasm).
// The main screen is the board: checkers slide point to point, hits fly to the bar,
// borne-off checkers stack in the trays, and the doubling cube sits beside
// the board. Each phone is its player's dice cup and move picker: tap to
// roll (the dice tumble on both screens), tap a checker to see where it can
// go, tap a destination, undo, confirm. The board on the phone is turned so
// its owner always moves up the left and down the right into the home board.

import { esc, onTap, vibrate, sound, colorById, avatar, useGameCss } from '../ui.js';

const SIDE = ['White', 'Black'];
const PIPS = { 1: [4], 2: [0, 8], 3: [0, 4, 8], 4: [0, 2, 6, 8], 5: [0, 2, 4, 6, 8], 6: [0, 2, 3, 5, 6, 8] };
const TUMBLE = 750;
const SLIDE = 480;

// A point in a seat's own numbering ↔ White's numbering (the main screen's).
const glob = (seat, p) => (seat === 0 ? p : 25 - p);
const doubles = (d) => d.length >= 2 && d[0] === d[1];
const seatOf = (v, pid) => v.order.indexOf(pid);

function dieHTML(n, cls = '') {
  const on = new Set(PIPS[n] || []);
  let h = '';
  for (let i = 0; i < 9; i++) h += `<i class="${on.has(i) ? 'on' : ''}"></i>`;
  return `<span class="bg-die ${cls}">${h}</span>`;
}

const pt = (p) => (p === 25 ? 'bar' : p === 0 ? 'off' : p);
const hits = (e) => e.steps.filter((s) => s.hit).length;

// "24/18*/15 13/10": one checker's steps chained together.
function notation(steps) {
  const chains = [];
  for (const s of steps) {
    const c = chains.find((x) => x.end === s.from && s.from !== 25 && !x.closed);
    if (c) { c.text += `/${pt(s.to)}${s.hit ? '*' : ''}`; c.end = s.to; }
    else chains.push({ text: `${pt(s.from)}/${pt(s.to)}${s.hit ? '*' : ''}`, end: s.to });
  }
  return chains.map((c) => c.text).join(' ');
}

const KIND = { single: 'wins the game', gammon: 'wins a gammon', backgammon: 'wins a backgammon', drop: 'wins: the cube was dropped' };
const matchLine = (v) => (v.match_to ? `Match to ${v.match_to}` : 'Single game');

/** The roll on the table: the current one, or the last one, dimmed. */
function shownRoll(v) {
  if (v.phase === 'move') return { seat: v.seat, dice: v.dice, left: v.left, live: true };
  if (v.phase === 'opening' || v.phase === 'setup') return null;
  const e = [...v.log].reverse().find((x) => x.type === 'roll' || x.type === 'start' || x.type === 'play');
  if (!e || v.phase === 'over') return null;
  return { seat: seatOf(v, e.by), dice: e.dice, left: [], live: false };
}

// ------------------------------------------------------------- TV board

const B = { W: 1062, H: 720, FX: 84, FR: 18, FY: 28, PW: 64, BAR: 72, R: 29, D: 58 };
const LEFT = B.FX + B.FR;
const BARX = LEFT + 6 * B.PW;
const RIGHT = BARX + B.BAR;
const TRAYX = RIGHT + 6 * B.PW + B.FR;
const TOP = B.FY;
const BOT = B.H - B.FY;
const MID = B.H / 2;
const STACK = 5 * B.D;

function pointX(g) {
  if (g <= 6) return RIGHT + (6 - g) * B.PW;
  if (g <= 12) return LEFT + (12 - g) * B.PW;
  if (g <= 18) return LEFT + (g - 13) * B.PW;
  return RIGHT + (g - 19) * B.PW;
}

function slot(g, i, n) {
  const step = n <= 5 ? B.D : (STACK - B.D) / (n - 1);
  const d = B.R + i * step;
  return { x: pointX(g) + B.PW / 2, y: g >= 13 ? TOP + d : BOT - d };
}

function barSlot(seat, i, n) {
  const room = MID - TOP - 44;
  const step = n <= 4 ? B.D : (room - B.D) / (n - 1);
  const d = 44 + B.R + i * step - B.R;
  return { x: BARX + B.BAR / 2, y: seat === 0 ? MID - d - B.R / 2 : MID + d + B.R / 2 };
}

const SLAB = 17;
function offSlot(seat, i) {
  const y = seat === 0 ? BOT - 6 - (i + 1) * SLAB : TOP + 6 + i * SLAB;
  return { x: TRAYX + 42, y: y + SLAB / 2, top: y };
}

/** Where a seat's checker at its own point p (25 bar, 0 off), index i, sits in view v. */
function spot(v, seat, p, i) {
  if (p === 25) return barSlot(seat, i, v.bar[seat]);
  if (p === 0) return offSlot(seat, i);
  const g = glob(seat, p);
  return slot(g, i, Math.abs(v.points[g - 1]));
}
const count = (v, seat, p) => (p === 25 ? v.bar[seat] : p === 0 ? v.off[seat] : Math.abs(v.points[glob(seat, p) - 1]));

/** The checkers that slide for a step (or its undo), from the old view to the new. */
function slides(prev, v, e) {
  const s = seatOf(v, e.by), o = 1 - s, st = e.step;
  const out = [];
  if (e.type === 'step') {
    out.push({ seat: s, p: st.to, i: count(v, s, st.to) - 1, from: spot(prev, s, st.from, count(prev, s, st.from) - 1), to: spot(v, s, st.to, count(v, s, st.to) - 1), off: st.to === 0 });
    if (st.hit) out.push({ seat: o, p: 25, i: v.bar[o] - 1, from: spot(prev, o, 25 - st.to, 0), to: spot(v, o, 25, v.bar[o] - 1), late: true });
  } else {
    out.push({ seat: s, p: st.from, i: count(v, s, st.from) - 1, from: spot(prev, s, st.to, count(prev, s, st.to) - 1), to: spot(v, s, st.from, count(v, s, st.from) - 1) });
    if (st.hit) out.push({ seat: o, p: 25 - st.to, i: 0, from: spot(prev, o, 25, prev.bar[o] - 1), to: spot(v, o, 25 - st.to, 0), late: true });
  }
  return out;
}

function checkerSVG(seat, x, y, cls = '', style = '') {
  return `<g class="bg-ck s${seat} ${cls}" ${style ? `style="${style}"` : `transform="translate(${x.toFixed(1)} ${y.toFixed(1)})"`}>
    <circle class="body" r="${B.R - 1}"/><circle class="ring" r="${B.R - 9}"/></g>`;
}

function svgDie(x, y, n, size, cls = '') {
  const on = PIPS[n] || [];
  const r = size * 0.09, pad = size * 0.24, gap = (size - 2 * pad) / 2;
  let pips = '';
  for (const k of on) pips += `<circle r="${r}" cx="${pad + (k % 3) * gap}" cy="${pad + Math.floor(k / 3) * gap}"/>`;
  return `<g class="bg-sdie ${cls}" transform="translate(${x - size / 2} ${y - size / 2})">
    <g class="spin" style="transform-origin:${size / 2}px ${size / 2}px"><rect width="${size}" height="${size}" rx="${size * 0.2}"/><g class="pips">${pips}</g></g></g>`;
}

function diceSVG(v, roll, tumbling) {
  if (v.phase === 'opening') {
    let h = '';
    for (const seat of [0, 1]) {
      const d = v.opening[seat];
      const tum = tumbling && tv.tumble.seat === seat;
      if (d || tum) h += svgDie(seat === 0 ? RIGHT + 3 * B.PW : LEFT + 3 * B.PW, MID, tum ? 1 + Math.floor(Math.random() * 6) : d, 62, `${tum ? 'tumble' : ''} s${seat}`);
    }
    return h;
  }
  if (!roll) return '';
  const cx = roll.seat === 0 ? RIGHT + 3 * B.PW : LEFT + 3 * B.PW;
  const four = doubles(roll.dice) && roll.live;
  const list = four ? [roll.dice[0], roll.dice[0], roll.dice[0], roll.dice[0]] : roll.dice;
  const size = four ? 52 : 62, gap = 14;
  const w = list.length * size + (list.length - 1) * gap;
  // Which dice are used up: compare what is left with what was rolled.
  const left = [...(roll.left || [])];
  const used = list.map((d) => { const k = left.indexOf(d); if (k >= 0) { left.splice(k, 1); return false; } return true; });
  if (four) used.reverse();
  return list.map((d, k) => svgDie(cx - w / 2 + size / 2 + k * (size + gap), MID,
    tumbling ? 1 + Math.floor(Math.random() * 6) : d, size,
    `s${roll.seat} ${tumbling ? 'tumble' : ''} ${roll.live && used[k] ? 'used' : ''} ${roll.live ? '' : 'old'}`)).join('');
}

function boardSVG(v, { anim, tumbling, persp }) {
  let h = '';
  // Frame, fields, bar and trays.
  h += `<rect class="bg-rail" x="6" y="${TOP}" width="${B.FX - 18}" height="${BOT - TOP}" rx="14"/>`;
  h += `<rect class="bg-frame" x="${B.FX}" y="0" width="${B.W - B.FX}" height="${B.H}" rx="18"/>`;
  h += `<rect class="bg-field" x="${LEFT}" y="${TOP}" width="${6 * B.PW}" height="${BOT - TOP}" rx="4"/>`;
  h += `<rect class="bg-field" x="${RIGHT}" y="${TOP}" width="${6 * B.PW}" height="${BOT - TOP}" rx="4"/>`;
  h += `<rect class="bg-barstrip" x="${BARX + 6}" y="${TOP}" width="${B.BAR - 12}" height="${BOT - TOP}" rx="6"/>`;
  h += `<rect class="bg-tray" x="${TRAYX}" y="${TOP}" width="${B.W - B.FR - TRAYX}" height="${MID - TOP - 8}" rx="6"/>`;
  h += `<rect class="bg-tray" x="${TRAYX}" y="${MID + 8}" width="${B.W - B.FR - TRAYX}" height="${BOT - MID - 8}" rx="6"/>`;
  // Points and their numbers (in the numbering of the player to move).
  for (let g = 1; g <= 24; g++) {
    const x = pointX(g), top = g >= 13;
    const base = top ? TOP : BOT, tip = top ? TOP + 272 : BOT - 272;
    h += `<polygon class="bg-pt ${g % 2 ? 'a' : 'b'}" points="${x + 3},${base} ${x + B.PW - 3},${base} ${x + B.PW / 2},${tip}"/>`;
    h += `<text class="bg-num" x="${x + B.PW / 2}" y="${top ? TOP - 8 : BOT + 20}">${glob(persp, g)}</text>`;
  }
  // Where this turn's checkers came from.
  if (v.phase === 'move') {
    for (const st of v.steps) {
      if (st.from === 25) continue;
      const g = glob(v.seat, st.from);
      const n = Math.abs(v.points[g - 1]);
      const p = slot(g, Math.min(n, 4), Math.max(n + 1, 1));
      h += `<circle class="bg-from" cx="${p.x}" cy="${p.y}" r="${B.R - 6}"/>`;
    }
  }
  // Checkers that are not sliding right now.
  const moving = new Set((anim?.slides || []).map((m) => `${m.seat}:${m.p}:${m.i}`));
  const skip = (seat, p, i) => moving.has(`${seat}:${p}:${i}`);
  const fresh = new Set();
  if (v.phase === 'move') for (const st of v.steps) if (st.to) fresh.add(glob(v.seat, st.to));
  for (let g = 1; g <= 24; g++) {
    const n = v.points[g - 1];
    if (!n) continue;
    const seat = n > 0 ? 0 : 1, k = Math.abs(n), p = glob(seat, g);
    for (let i = 0; i < k; i++) {
      if (skip(seat, p, i)) continue;
      const s = slot(g, i, k);
      h += checkerSVG(seat, s.x, s.y, i === k - 1 && fresh.has(g) && seat === v.seat ? 'moved' : '');
    }
    if (k > 5) {
      const s = slot(g, k - 1, k);
      h += `<text class="bg-count s${seat}" x="${s.x}" y="${s.y + 8}">${k}</text>`;
    }
  }
  for (const seat of [0, 1]) {
    for (let i = 0; i < v.bar[seat]; i++) {
      if (skip(seat, 25, i)) continue;
      const s = barSlot(seat, i, v.bar[seat]);
      h += checkerSVG(seat, s.x, s.y, 'onbar');
    }
    for (let i = 0; i < v.off[seat]; i++) {
      const s = offSlot(seat, i);
      const late = anim?.slides.some((m) => m.off && m.seat === seat && m.i === i);
      h += `<rect class="bg-slab s${seat} ${late ? 'late' : ''}" x="${TRAYX + 10}" y="${s.top + 1}" width="${B.W - B.FR - TRAYX - 20}" height="${SLAB - 3}" rx="4"/>`;
    }
  }
  // Sliding checkers start where they were; CSS carries them home.
  for (const m of anim?.slides || []) {
    h += checkerSVG(m.seat, 0, 0, `mv ${m.late ? 'late' : ''} ${m.off ? 'tooff' : ''}`, `transform:translate(${m.from.x}px,${m.from.y}px)`);
  }
  h += diceSVG(v, shownRoll(v), tumbling);
  // The cube, beside the board on its owner's side.
  const cy = v.cube_owner == null ? MID : v.cube_owner === 0 ? BOT - 44 : TOP + 44;
  h += `<g class="bg-cube ${v.phase === 'doubled' ? 'offer' : ''} ${v.cube > 1 ? 'up' : ''}" transform="translate(${B.FX / 2} ${cy})">
    <rect x="-29" y="-29" width="58" height="58" rx="10"/><text y="11">${v.cube === 1 ? 64 : v.cube}</text></g>`;
  return `<svg class="bg-svg" viewBox="0 0 ${B.W} ${B.H}" role="img" aria-label="Backgammon board">${h}</svg>`;
}

// -------------------------------------------------------------------- TV

const tv = { seen: null, game: null, prev: null, anim: null, tumble: { until: 0, seat: null }, moment: null, timer: 0, spin: 0, args: null };

function momentFor(e, v, name, color) {
  const pc = color(e.by || v.turn);
  if (e.type === 'step' && e.step.hit) return { kind: 'hit', big: 'Hit!', small: `${name(e.by)} sends a checker to the bar`, pc, delay: SLIDE * 0.6 };
  if ((e.type === 'roll' || e.type === 'start') && e.blocked) return { kind: 'block', big: 'No move', small: `${name(e.by)} rolled ${e.dice.join('–')} and cannot move`, pc, delay: TUMBLE };
  if ((e.type === 'roll' || e.type === 'start') && doubles(e.dice)) return { kind: 'doubles', big: `Double ${e.dice[0]}s!`, small: `${name(e.by)} moves four times`, pc, delay: TUMBLE };
  if (e.type === 'start') return { kind: 'start', big: `${name(e.by)} starts`, small: `Opening roll ${e.dice.join(' and ')}`, pc, delay: TUMBLE };
  if (e.type === 'tie') return { kind: 'block', big: 'Tie!', small: 'Both rolled the same. Roll again', pc: 'var(--muted)', delay: TUMBLE };
  if (e.type === 'take') return { kind: 'take', big: 'Taken', small: `${name(e.by)} owns the cube at ${e.cube}`, pc };
  return null;
}

function renderTV(el, v, ctx) {
  useGameCss('backgammon');
  const now = performance.now();
  const key = v.order.join(',');
  if (tv.seen === null || tv.game !== key || v.seq < tv.seen) {
    tv.game = key;
    tv.seen = v.seq; // a fresh screen does not replay history
    tv.prev = v;
    tv.anim = null;
    tv.moment = null;
  }
  const { players } = ctx;
  const name = (pid) => esc(players[pid]?.name || '?');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const fresh = v.log.filter((e) => e.seq > tv.seen);
  if (fresh.length) {
    const last = fresh[fresh.length - 1];
    tv.anim = null;
    if ((last.type === 'step' || last.type === 'undo') && last.seq === v.seq && tv.prev) {
      tv.anim = { at: now, slides: slides(tv.prev, v, last) };
    }
    let noise = null;
    for (const e of fresh) {
      if (e.type === 'opening') tv.tumble = { until: now + TUMBLE, seat: seatOf(v, e.by) };
      if (e.type === 'roll' || e.type === 'start') tv.tumble = { until: now + TUMBLE, seat: seatOf(v, e.by) };
      const m = momentFor(e, v, name, color);
      if (m) tv.moment = { ...m, at: now + (m.delay || 0) };
      // One sound per update: the game's end beats a hit beats the dice.
      if (e.type === 'win') noise = 'win';
      else if (e.type === 'step' && e.step.hit && noise !== 'win') noise = 'alert';
      else if (['opening', 'roll', 'start'].includes(e.type) && !noise) noise = 'dice';
    }
    if (noise === 'alert') setTimeout(() => sound('alert'), SLIDE * 0.6);
    else if (noise) sound(noise);
    tv.seen = v.seq;
  }
  tv.prev = v;
  tv.args = [el, v, ctx];
  drawTV();
}

function playerCard(v, seat, { players, name, color, active }) {
  const pid = v.order[seat];
  const p = players[pid] || {};
  let status = '';
  if (v.phase === 'opening') status = v.opening[seat] ? `Rolled ${v.opening[seat]}` : 'Rolls for the start';
  else if (v.phase === 'roll' && v.seat === seat) status = 'To roll';
  else if (v.phase === 'move' && v.seat === seat) status = `Moving ${v.dice.join('–')}`;
  else if (v.phase === 'doubled' && v.seat !== seat) status = 'Take or drop?';
  else if (v.phase === 'doubled') status = `Offers ${v.cube * 2}`;
  else if (v.phase === 'over' && v.result?.winner === seat) status = `+${v.result.points} point${v.result.points === 1 ? '' : 's'}`;
  return `<div class="bg-pcard ${active ? 'cur' : ''}" style="--pc:${color(pid)}">
    <div class="who">${avatar(p.name, p.color)}
      <div class="nm"><span class="nmrow"><b>${name(pid)}</b>${p.bot ? '<span class="bg-bot">Bot</span>' : ''}</span>
        <span class="side"><i class="bg-chip s${seat}"></i>${SIDE[seat]}</span></div>
      ${v.match_to ? `<div class="score"><b>${v.score[seat]}</b><span>of ${v.match_to}</span></div>` : ''}
    </div>
    <div class="stats">
      <div><b>${v.pips[seat]}</b><span>pips</span></div>
      <div><b>${v.off[seat]}</b><span>borne off</span></div>
      <div class="${v.bar[seat] ? 'warn' : ''}"><b>${v.bar[seat]}</b><span>on the bar</span></div>
    </div>
    ${status ? `<div class="status">${status}</div>` : ''}
  </div>`;
}

function story(v, name) {
  const last = (types) => [...v.log].reverse().find((e) => types.includes(e.type));
  switch (v.phase) {
    case 'setup': return { kick: matchLine(v), title: 'New match', sub: `${name(v.host)} picks the length on their phone` };
    case 'opening': {
      const tie = v.log[v.log.length - 1]?.type === 'tie';
      return { kick: 'Opening roll', title: tie ? 'Tie! Roll again' : 'One die each', sub: 'The higher die moves first, playing both dice' };
    }
    case 'roll': {
      const p = last(['play', 'roll', 'start']);
      const sub = p?.type === 'play' ? `${name(p.by)} played ${p.dice.join('–')}: ${notation(p.steps)}`
        : p?.blocked ? `${name(p.by)} rolled ${p.dice.join('–')}: no legal move` : 'Tap the dice on your phone';
      const take = v.log[v.log.length - 1]?.type === 'take';
      return { kick: take ? `Cube at ${v.cube}` : `${name(v.turn)} to roll`, title: `${name(v.turn)}'s turn`, sub, pc: v.turn };
    }
    case 'move': return {
      kick: `${name(v.turn)} rolled`,
      title: `${v.dice.join(' and ')}${doubles(v.dice) ? ' · doubles' : ''}`,
      sub: v.steps.length ? notation(v.steps) : 'Picking a move…', pc: v.turn,
    };
    case 'doubled': return { kick: 'The cube', title: `${name(v.turn)} doubles to ${v.cube * 2}`, sub: `${name(v.order[1 - v.seat])} takes or drops on their phone`, pc: v.turn };
    case 'over': {
      const w = v.order[v.result.winner];
      return { kick: v.match_winner != null ? 'Match over' : `Game ${v.game_no}`, title: `${name(w)} ${v.result.kind === 'drop' ? 'wins' : KIND[v.result.kind]}`, sub: `+${v.result.points} point${v.result.points === 1 ? '' : 's'}`, pc: w };
    }
    default: return { title: '', sub: '' };
  }
}

function logRows(v, name, color) {
  const plays = v.log.filter((e) => e.type === 'play' || (e.type === 'roll' && e.blocked) || e.type === 'double' || e.type === 'take' || e.type === 'drop').slice(-6).reverse();
  if (!plays.length) return '<div class="bg-log empty">Move every checker home and bear them all off first.</div>';
  return `<ul class="bg-log">${plays.map((e) => {
    const who = `<b style="color:${color(e.by)}">${name(e.by)}</b>`;
    if (e.type === 'play') return `<li><span class="d">${e.dice.join('')}</span>${who} ${notation(e.steps)}</li>`;
    if (e.type === 'roll') return `<li><span class="d">${e.dice.join('')}</span>${who} cannot move</li>`;
    if (e.type === 'double') return `<li><span class="d cube">${e.cube}</span>${who} doubles</li>`;
    if (e.type === 'take') return `<li><span class="d cube">${e.cube}</span>${who} takes</li>`;
    return `<li><span class="d cube">✕</span>${who} drops</li>`;
  }).join('')}</ul>`;
}

function drawTV() {
  const [el, v, { players }] = tv.args;
  if (!el.isConnected) return;
  const now = performance.now();
  const name = (pid) => esc(players[pid]?.name || '?');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const tumbling = now < tv.tumble.until;
  if (tv.anim && now - tv.anim.at > SLIDE + 500) tv.anim = null;
  const anim = tv.anim;
  const persp = v.phase === 'move' || v.phase === 'roll' || v.phase === 'doubled' ? v.seat : 0;
  const st = story(v, name);
  const active = (seat) => ['roll', 'move', 'doubled'].includes(v.phase) && v.seat === seat;

  let overlay = '';
  if (v.phase === 'doubled') {
    overlay = `<div class="bg-card offer" style="--pc:${color(v.turn)}"><div class="bg-bigcube">${v.cube * 2}</div>
      <div><div class="big">${name(v.turn)} doubles!</div><div class="small">${name(v.order[1 - v.seat])}: take and play for ${v.cube * 2}, or drop and lose ${v.cube}</div></div></div>`;
  } else if (v.phase === 'over') {
    const w = v.order[v.result.winner];
    const big = v.result.kind === 'gammon' ? 'Gammon!' : v.result.kind === 'backgammon' ? 'Backgammon!' : `${name(w)} wins`;
    const small = `${v.result.kind === 'gammon' || v.result.kind === 'backgammon' ? `${name(w)} ${KIND[v.result.kind]} · ` : v.result.kind === 'drop' ? 'Double dropped · ' : ''}+${v.result.points} point${v.result.points === 1 ? '' : 's'}`;
    const match = v.match_winner != null
      ? (v.match_to ? `<div class="match">${name(v.order[v.match_winner])} wins the match ${v.score[v.match_winner]}–${v.score[1 - v.match_winner]}</div>` : '')
      : `<div class="match">${name(v.order[0])} ${v.score[0]} – ${v.score[1]} ${name(v.order[1])}</div>`;
    overlay = `<div class="bg-card result ${v.result.kind}" style="--pc:${color(w)}"><div class="big">${big}</div><div class="small">${small}</div>${match}
      <div class="hint">${v.match_winner != null ? 'Rematch' : 'Next game'} on any phone</div></div>`;
  } else if (v.phase === 'setup') {
    overlay = `<div class="bg-card setup"><div class="big">${matchLine(v)}</div><div class="small">${name(v.host)} picks the match on their phone</div></div>`;
  }

  const m = tv.moment;
  let momentHTML = '';
  if (m && now < m.at + 1900) {
    const late = Math.max(0, m.at - now), into = Math.max(0, now - m.at);
    momentHTML = `<div class="bg-moment ${m.kind}" style="--pc:${m.pc};animation-delay:${late ? late : -into}ms"><div class="big">${m.big}</div><div class="small">${m.small}</div></div>`;
  }

  el.innerHTML = `<div class="bg-tv">
    <div class="bg-boardwrap">${boardSVG(v, { anim, tumbling, persp })}${overlay}${momentHTML}</div>
    <aside class="bg-side">
      ${playerCard(v, 1, { players, name, color, active: active(1) })}
      <div class="bg-story" style="--pc:${st.pc ? color(st.pc) : 'var(--line)'}">
        <div class="kick">${st.kick || ''}</div><div class="title">${st.title}</div><div class="sub">${st.sub}</div>
      </div>
      ${logRows(v, name, color)}
      <div class="bg-foot">${matchLine(v)}${v.game_no ? ` · game ${v.game_no}` : ''}${v.crawford ? ' · <b>Crawford</b>: no doubling' : ''}</div>
      ${playerCard(v, 0, { players, name, color, active: active(0) })}
    </aside>
  </div>`;

  // Start the slides on the next frame so the transition runs.
  if (anim) {
    const go = () => {
      const gs = el.querySelectorAll('.bg-ck.mv');
      anim.slides.forEach((s, k) => { if (gs[k]) gs[k].style.transform = `translate(${s.to.x}px,${s.to.y}px)`; });
    };
    if (now - anim.at > 40) go();
    else { requestAnimationFrame(() => requestAnimationFrame(go)); setTimeout(go, 60); }
  }
  // Tumbling dice change faces until they land.
  clearInterval(tv.spin);
  if (tumbling) {
    tv.spin = setInterval(() => {
      if (!el.isConnected || performance.now() >= tv.tumble.until) { clearInterval(tv.spin); return; }
      el.querySelectorAll('.bg-sdie.tumble').forEach((d) => {
        const n = 1 + Math.floor(Math.random() * 6);
        const size = +d.querySelector('rect').getAttribute('width');
        const tmp = document.createElementNS('http://www.w3.org/2000/svg', 'g');
        tmp.innerHTML = svgDie(0, 0, n, size);
        d.querySelector('.pips').replaceWith(tmp.querySelector('.pips'));
      });
    }, 90);
  }
  // Redraw when the dice land and when a moment or slide is over.
  clearTimeout(tv.timer);
  const next = [tv.tumble.until, m ? m.at + 1900 : 0, anim ? anim.at + SLIDE + 520 : 0].filter((t) => t > now);
  if (next.length) tv.timer = setTimeout(drawStatic, Math.min(...next) - now + 20);
}

// A redraw that does not restart slides that already finished.
function drawStatic() {
  if (!tv.args?.[0].isConnected) return;
  if (tv.anim && performance.now() - tv.anim.at > SLIDE + 400) tv.anim = null;
  drawTV();
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const P = { W: 360, PAD: 6, RH: 35, BH: 38, GUT: 8, TRAY: 44, R: 16 };
const COLW = (P.W - 2 * P.PAD - P.GUT) / 2;
const LX = P.PAD;
const RX0 = P.PAD + COLW + P.GUT;
const RX1 = P.W - P.PAD;
const BOARD_H = 2 * P.PAD + 12 * P.RH + P.BH;
const TRAY_Y = BOARD_H + 6;
const PH_H = TRAY_Y + P.TRAY;

/** Row and column of my point p on the phone: up the left, down the right. */
function cell(p) {
  if (p <= 6) return { right: true, row: 6 + (6 - p) };
  if (p <= 12) return { right: true, row: 12 - p };
  return { right: false, row: p - 13 };
}
const rowY = (r) => P.PAD + r * P.RH + (r >= 6 ? P.BH : 0);

function pslot(p, i, n) {
  const c = cell(p);
  const step = n <= 5 ? 2 * P.R + 1 : (COLW - 2 * P.R - 4) / (n - 1);
  const d = 2 + P.R + i * step;
  return { x: c.right ? RX1 - d : LX + d, y: rowY(c.row) + P.RH / 2 };
}

function pChecker(seat, x, y, cls = '') {
  return `<g class="bg-ck s${seat} ${cls}" transform="translate(${x.toFixed(1)} ${y.toFixed(1)})"><circle class="body" r="${P.R - 0.5}"/><circle class="ring" r="${P.R - 6}"/></g>`;
}

function phoneBoard(v, me, { sel, sources, dests }) {
  const opp = 1 - me;
  // My view of the board: mine[p], theirs[p] for my points 1..24.
  const mine = Array(25).fill(0), theirs = Array(25).fill(0);
  for (let g = 1; g <= 24; g++) {
    const n = v.points[g - 1];
    const p = glob(me, g);
    if ((n > 0 && me === 0) || (n < 0 && me === 1)) mine[p] = Math.abs(n);
    else if (n) theirs[p] = Math.abs(n);
  }
  let h = `<rect class="bg-frame" x="0" y="0" width="${P.W}" height="${BOARD_H}" rx="12"/>`;
  h += `<rect class="bg-field" x="${LX}" y="${P.PAD}" width="${COLW}" height="${BOARD_H - 2 * P.PAD}" rx="4"/>`;
  h += `<rect class="bg-field" x="${RX0}" y="${P.PAD}" width="${COLW}" height="${BOARD_H - 2 * P.PAD}" rx="4"/>`;
  const barY = rowY(6) - P.BH;
  h += `<rect class="bg-barstrip ${sources.has(25) ? 'src' : ''} ${sel === 25 ? 'sel' : ''}" x="${LX}" y="${barY + 4}" width="${P.W - 2 * P.PAD}" height="${P.BH - 8}" rx="8" data-p="25"/>`;
  h += `<text class="bg-barlabel" x="${P.W / 2}" y="${barY + P.BH / 2 + 4}">BAR</text>`;
  for (let p = 1; p <= 24; p++) {
    const c = cell(p), y = rowY(c.row);
    const base = c.right ? RX1 : LX, tip = c.right ? RX0 + 12 : LX + COLW - 12;
    const shade = (c.row + (c.right ? 1 : 0)) % 2 ? 'a' : 'b';
    const isDest = dests.get(p);
    h += `<g class="bg-row ${sel === p ? 'sel' : ''} ${sources.has(p) ? 'src' : ''} ${isDest ? 'dst' : ''}" data-p="${p}">
      <rect class="hit" x="${c.right ? RX0 : LX}" y="${y}" width="${COLW}" height="${P.RH}"/>
      <polygon class="bg-pt ${shade}" points="${base},${y + 2} ${base},${y + P.RH - 2} ${tip},${y + P.RH / 2}"/>
      <text class="bg-num" x="${c.right ? RX0 + 4 : LX + COLW - 4}" y="${y + P.RH / 2 + 4}" text-anchor="${c.right ? 'start' : 'end'}">${p}</text>`;
    const n = mine[p] || theirs[p];
    const seat = mine[p] ? me : opp;
    for (let i = 0; i < n; i++) {
      const s = pslot(p, i, n);
      h += pChecker(seat, s.x, s.y, i === n - 1 && sources.has(p) ? (sel === p ? 'lift' : 'can') : '');
    }
    if (n > 5) { const s = pslot(p, n - 1, n); h += `<text class="bg-count s${seat}" x="${s.x}" y="${s.y + 4.5}">${n}</text>`; }
    if (isDest) {
      const k = isDest.hit ? 0 : mine[p];
      const s = pslot(p, Math.min(k, 4), Math.max(k + 1, 5));
      h += `<circle class="bg-ghost ${isDest.hit ? 'hitme' : ''}" cx="${s.x}" cy="${s.y}" r="${P.R - 1}"/>`;
    }
    h += '</g>';
  }
  // The bar: mine on the left (I enter on the left), theirs on the right.
  for (const [seat, n] of [[me, v.bar[me]], [opp, v.bar[opp]]]) {
    for (let i = 0; i < n; i++) {
      const x = seat === me ? LX + 22 + i * 30 : RX1 - 22 - i * 30;
      h += pChecker(seat, x, barY + P.BH / 2, seat === me && i === n - 1 && sources.has(25) ? (sel === 25 ? 'lift' : 'can') : '');
    }
  }
  // My bear-off tray under the board.
  const offDest = dests.get(0);
  h += `<g class="bg-offtray ${offDest ? 'dst' : ''}" data-p="0">
    <rect x="0" y="${TRAY_Y}" width="${P.W}" height="${P.TRAY}" rx="12"/>
    <text class="lbl" x="14" y="${TRAY_Y + P.TRAY / 2 + 5}">${offDest ? 'Bear off here' : `Borne off · ${v.off[me]}`}</text>`;
  for (let i = 0; i < v.off[me]; i++) h += `<rect class="bg-slab s${me}" x="${RX1 - 12 - (i + 1) * 11}" y="${TRAY_Y + 7}" width="8" height="${P.TRAY - 14}" rx="3"/>`;
  h += '</g>';
  return `<svg class="bg-psvg" viewBox="0 0 ${P.W} ${PH_H}">${h}</svg>`;
}

const ph = { sel: null, buzz: null, tapAt: 0, replySeq: -1, rollSeen: null, answerSeen: null, turnSeen: null, args: null, timer: 0, game: null, doublesSeen: null, over: null };

function rerenderPhone() {
  if (ph.args && ph.args[0].isConnected) renderPhone(...ph.args);
}

function renderPhone(el, v, ctx) {
  useGameCss('backgammon');
  ph.args = [el, v, ctx];
  const { send, players } = ctx;
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this game on the main screen.</p>'; return; }
  const name = (pid) => esc(players[pid]?.name || '?');
  const me = v.my_seat, opp = 1 - me;
  const oppName = name(v.opp);
  const now = performance.now();
  const key = v.order.join(',');
  if (ph.game !== key) { ph.game = key; ph.buzz = v.buzz; ph.rollSeen = v.seq; ph.sel = null; ph.over = v.phase === 'over' ? v.game_no : null; }
  // The game's end: a win or lose sound, once.
  if (v.phase === 'over' && ph.over !== v.game_no) {
    ph.over = v.game_no;
    const won = v.result.winner === v.my_seat;
    vibrate(won ? 60 : [220, 90, 420], { silent: true });
    sound(won ? 'win' : 'lose');
  }

  // Buzzes: hit, a double offered to me, my turn, my doubles.
  if (v.buzz > ph.buzz) vibrate([220, 90, 420]);
  ph.buzz = v.buzz;
  if (v.answer && ph.answerSeen !== v.seq) vibrate([80, 60, 80, 60, 260]);
  ph.answerSeen = v.answer ? (ph.answerSeen ?? v.seq) : null;
  if (v.can_roll && ph.turnSeen === null) vibrate(40);
  ph.turnSeen = v.can_roll ? v.seq : null;

  // The roll I just made tumbles until the main screen's dice land.
  const myRoll = [...v.log].reverse().find((e) => (e.type === 'roll' || e.type === 'start' || e.type === 'opening') && e.by === v.me);
  if (myRoll && ph.rollSeen !== null && myRoll.seq > ph.rollSeen) {
    ph.rollSeen = myRoll.seq;
    ph.landAt = Math.max(now, ph.tapAt + TUMBLE);
    if (myRoll.dice && doubles(myRoll.dice) && !myRoll.blocked) setTimeout(() => vibrate([50, 40, 50, 40, 50]), ph.landAt - now);
  }
  const waiting = ph.tapAt && now - ph.tapAt < 2500 && !(myRoll && myRoll.seq === ph.rollSeen && ph.landAt);
  const tumbling = now < (ph.landAt || 0) || (waiting && v.can_roll);
  if (tumbling) { clearTimeout(ph.timer); ph.timer = setTimeout(rerenderPhone, Math.max(60, (ph.landAt || now + 300) - now + 30)); }

  if (v.phase === 'setup') return renderSetup(el, v, ctx);

  // Moves: sources, the selected checker and where it can go.
  const moves = tumbling ? [] : v.moves;
  const sources = new Set(moves.map((m) => m.from));
  if (ph.sel != null && !sources.has(ph.sel)) ph.sel = null;
  if (ph.sel == null && sources.size === 1) ph.sel = [...sources][0];
  const dests = new Map();
  for (const m of moves) {
    if (m.from !== ph.sel) continue;
    const cur = dests.get(m.to);
    if (!cur || m.die < cur.die) dests.set(m.to, m);
  }

  let head = '', cap = '', dice = '', foot = '', modal = '';
  const rollFace = (n) => (tumbling ? 1 + Math.floor(Math.random() * 6) : n);
  const lastEv = v.log[v.log.length - 1];
  const myTurn = v.seat === me;
  if (v.phase === 'opening') {
    const mine = v.opening[me], theirs = v.opening[opp];
    head = lastEv?.type === 'tie' ? 'Tie! Roll again' : 'Opening roll';
    cap = v.can_roll ? 'Tap the die. The higher die moves first.' : theirs ? '' : `You rolled ${mine}. Waiting for ${oppName}…`;
    dice = `<button class="bg-cup ${v.can_roll && !tumbling ? 'live' : ''}" data-a="${v.can_roll && !tumbling ? 'roll' : ''}" aria-label="Roll">
      ${dieHTML(v.can_roll || tumbling ? (tumbling ? rollFace(1) : 6) : mine, `s${me} big ${tumbling ? 'tumble' : v.can_roll ? 'idle' : ''}`)}</button>
      ${theirs ? `<div class="bg-theirs">${oppName}${dieHTML(theirs, `s${opp} mid`)}</div>` : ''}`;
    if (v.can_roll && !tumbling) foot = '<button class="btn primary" data-a="roll">Roll</button>';
  } else if (v.phase === 'roll' && myTurn) {
    head = 'Your roll';
    cap = tumbling ? 'Rolling…' : v.my_double ? 'Tap the dice to roll, or double first' : 'Tap the dice to roll';
    // They just hit me: say so above the cup.
    if (!tumbling && lastEv?.type === 'play' && lastEv.by === v.opp && hits(lastEv)) {
      cap = `<b class="bg-hitmsg">${oppName} hit you</b> (${notation(lastEv.steps)}) · ${cap.toLowerCase()}`;
    }
    dice = `<button class="bg-cup ${tumbling ? '' : 'live'}" data-a="${tumbling ? '' : 'roll'}" aria-label="Roll the dice">
      ${dieHTML(rollFace(5), `s${me} big ${tumbling ? 'tumble' : 'idle'}`)}${dieHTML(rollFace(2), `s${me} big ${tumbling ? 'tumble' : 'idle'}`)}</button>`;
    if (!tumbling) foot = `<button class="btn primary" data-a="roll">Roll</button>${v.my_double ? `<button class="btn" data-a="double">Double to ${v.cube * 2}</button>` : ''}`;
  } else if (v.phase === 'move' && myTurn) {
    const done = v.can_confirm;
    head = tumbling ? 'Rolling…' : done ? (v.need === 0 ? 'No move' : 'Turn complete') : 'Your move';
    cap = tumbling ? 'Watch the dice land' : done ? `${notation(v.steps)} · confirm or undo` : ph.sel == null ? 'Tap a checker to see where it can go' : `From ${pt(ph.sel)}: tap a lit point`;
    const list = doubles(v.dice) ? [v.dice[0], v.dice[0], v.dice[0], v.dice[0]] : v.dice;
    const left = [...v.left];
    let usedCount = list.length - left.length;
    dice = `<div class="bg-cup ${list.length === 4 ? 'four' : ''}">${list.map((d) => {
      let used;
      if (list.length === 4) used = usedCount-- > 0;
      else { const k = left.indexOf(d); used = k < 0; if (!used) left.splice(k, 1); }
      return dieHTML(rollFace(d), `s${me} ${list.length === 4 ? 'mid' : 'big'} ${used && !tumbling ? 'used' : ''} ${tumbling ? 'tumble' : ''}`);
    }).join('')}</div>`;
    foot = `<button class="btn" data-a="undo" ${v.can_undo ? '' : 'disabled'}>Undo</button>
      <button class="btn primary" data-a="confirm" ${done ? '' : 'disabled'}>Confirm</button>`;
  } else if (v.phase === 'doubled') {
    if (v.answer) {
      head = `${oppName} doubles`;
      cap = 'Decide here. Only you see this.';
      modal = `<div class="bg-offer-card"><div class="bg-bigcube">${v.cube * 2}</div>
        <p><b>Take</b> and play on for ${v.cube * 2} point${v.cube * 2 === 1 ? '' : 's'}; you will own the cube.</p>
        <p><b>Drop</b> and lose ${v.cube} point${v.cube === 1 ? '' : 's'} now.</p></div>`;
      foot = `<button class="btn" data-a="drop">Drop</button><button class="btn primary" data-a="take">Take</button>`;
    } else {
      head = `You doubled to ${v.cube * 2}`;
      cap = `Waiting for ${oppName} to take or drop…`;
    }
  } else if (v.phase === 'over') {
    const won = v.result.winner === me;
    const k = v.result.kind;
    head = won ? (k === 'gammon' ? 'Gammon! 🎉' : k === 'backgammon' ? 'Backgammon! 🎉' : 'You win! 🎉') : `${oppName} ${KIND[k]}`;
    cap = `${won ? '+' : '−'}${v.result.points} point${v.result.points === 1 ? '' : 's'}${v.match_to ? ` · ${v.score[me]}–${v.score[opp]} in a match to ${v.match_to}` : ''}`;
    if (v.match_winner != null && v.match_to) cap = v.match_winner === me ? `You win the match ${v.score[me]}–${v.score[opp]}!` : `${oppName} wins the match ${v.score[opp]}–${v.score[me]}`;
    foot = `<button class="btn primary" data-a="next">${v.match_winner != null ? 'Rematch' : 'Next game'}</button>
      ${v.match_winner != null && v.is_host ? '<button class="btn" data-a="settings">Change the match</button>' : ''}`;
  } else {
    // The other player's turn. Until they roll, my own last turn stays here.
    head = `${oppName}'s turn`;
    const rolled = v.phase === 'move' ? v.dice : null;
    const mine = lastEv?.type === 'play' && lastEv.by === v.me ? lastEv : null;
    cap = v.phase === 'move' ? (v.steps.length ? notation(v.steps) : `${oppName} is moving…`)
      : mine ? `You played ${mine.dice.join('–')}: ${notation(mine.steps)}${hits(mine) ? ` · <b>${hits(mine) > 1 ? `${hits(mine)} hits!` : 'Hit!'}</b>` : ''}`
        : `${oppName} is rolling…`;
    dice = rolled ? `<div class="bg-cup small">${rolled.map((d) => dieHTML(d, `s${opp} mid`)).join('')}</div>` : '';
  }
  const blocked = lastEv && (lastEv.type === 'roll') && lastEv.blocked && v.phase === 'roll';
  if (blocked && !tumbling) {
    cap = lastEv.by === v.me ? `You rolled ${lastEv.dice.join('–')}: no legal move` : `${oppName} rolled ${lastEv.dice.join('–')} and cannot move`;
  }

  const info = `<div class="bg-info">
    <div><b><i class="bg-chip s${me}"></i></b><span>${SIDE[me]}</span></div>
    <div><b>${v.pips[me]}</b><span>your pips</span></div>
    <div><b>${v.pips[opp]}</b><span>${oppName}</span></div>
    <div class="cube"><b>${v.cube}</b><span>${v.cube_owner == null ? 'cube' : v.cube_owner === me ? 'your cube' : 'their cube'}</span></div>
    ${v.match_to ? `<div><b>${v.score[me]}–${v.score[opp]}</b><span>to ${v.match_to}${v.crawford ? ' · Crawford' : ''}</span></div>` : ''}
  </div>`;

  const root = freshRoot(el);
  root.innerHTML = `<div class="bg-phone">
    <div class="bg-ph-head"><div class="txt"><h2>${head}</h2><p class="bg-cap">${cap}</p></div>${dice}</div>
    <div class="bg-pboard">${phoneBoard(v, me, { sel: ph.sel, sources, dests })}${modal}</div>
    ${info}
    ${foot ? `<div class="bg-foot2">${foot}</div>` : ''}
  </div>`;

  if (tumbling) {
    const spin = setInterval(() => {
      const ds = root.querySelectorAll('.bg-die.tumble');
      if (!root.isConnected || !ds.length) { clearInterval(spin); return; }
      ds.forEach((d) => { d.outerHTML = dieHTML(1 + Math.floor(Math.random() * 6), d.className.replace('bg-die', '')); });
    }, 90);
  }

  onTap(root, '[data-p]', (t) => {
    const p = +t.dataset.p;
    const go = dests.get(p);
    if (ph.sel != null && go) {
      vibrate(15, { silent: true });
      sound(go.hit ? 'alert' : 'tick');
      send({ type: 'move', from: go.from, die: go.die });
      ph.sel = go.to === 0 ? null : go.to;
      return;
    }
    ph.sel = sources.has(p) && ph.sel !== p ? p : null;
    rerenderPhone();
  });
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (!a) return;
    if (a === 'roll') {
      if (!v.can_roll || tumbling) return;
      ph.tapAt = performance.now();
      ph.landAt = 0;
      vibrate(25, { silent: true });
      sound('dice');
      send({ type: 'roll' });
      rerenderPhone();
      return;
    }
    if (a === 'undo') ph.sel = null;
    if (a === 'confirm') ph.sel = null;
    send({ type: a });
  });
}

function renderSetup(el, v, { send, players }) {
  const host = v.is_host;
  const hostName = esc(players[v.host]?.name || 'The host');
  const opts = [[0, 'Single game'], [3, '3 points'], [5, '5 points'], [7, '7 points'], [9, '9 points']];
  const root = freshRoot(el);
  root.innerHTML = `<div class="bg-phone setup">
    <h2>${host ? 'Set up the match' : 'A new match'}</h2>
    <p class="bg-cap">${host ? 'Play to a number of points, or one game where the cube sets the stakes.' : `${hostName} is choosing the match length.`}</p>
    <div class="bg-seg">${opts.map(([n, label]) => `<button class="${v.match_to === n ? 'on' : ''}" data-m="${n}" ${host ? '' : 'disabled'}>${label}</button>`).join('')}</div>
    <p class="bg-cap small">Gammons count double, backgammons triple. In a match, the Crawford rule applies.</p>
    <div class="bg-foot2">${host ? '<button class="btn primary" data-a="start">Start</button>' : `<div class="pill">${hostName} starts the match</div>`}</div>
  </div>`;
  if (!host) return;
  onTap(root, '[data-m]', (b) => send({ type: 'config', match_to: +b.dataset.m }));
  onTap(root, '[data-a]', () => send({ type: 'start' }));
}

export default {
  id: 'backgammon',
  name: 'Backgammon',
  blurb: 'Your phone is the dice cup. Race your fifteen checkers home on the main screen.',
  players: [2, 2],
  renderTV,
  renderPhone,
};
