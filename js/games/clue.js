// Clue renderers. The rules live in rust/games/clue (wasm).
// TV: Marrowby Hall with every token and weapon, the dice, the suggestion
// being asked around the table ("Ben showed Ann a card") and accusations.
// Phone: the dice, your cards, the suggestion and accusation pickers, the
// card you are shown, and your detective notebook.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const FOYER = 9;
const ROOM_ICON = ['🔭', '🖼️', '🌿', '🎻', '🏆', '🕯️', '🍷', '🧸', '⛵'];

// Weapon glyphs, 24×24, drawn with currentColor.
const WEAPON_SVG = [
  // letter opener
  '<path d="M19.5 3.5 L8.5 14.5 L9.5 15.5 L20.5 4.5 Z" fill="currentColor"/><path d="M6.5 13.5 L10.5 17.5 M8 16 L4 20" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" fill="none"/>',
  // poisoned teacup
  '<path d="M4 9 H16 V12 A6 6 0 0 1 4 12 Z" fill="currentColor"/><path d="M16 10 H18 A2 2 0 0 1 18 14 H15.5" stroke="currentColor" stroke-width="1.8" fill="none"/><path d="M2.5 19.5 H19.5" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><path d="M9 2.5 C7.5 4.5 10.5 5 9 7 M12.5 3 C11 5 14 5.5 12.5 7.2" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linecap="round"/>',
  // bronze bust
  '<circle cx="12" cy="7" r="4" fill="currentColor"/><path d="M5 17 C5 12.5 8 11.5 12 11.5 C16 11.5 19 12.5 19 17 Z" fill="currentColor"/><rect x="7" y="18" width="10" height="3.5" rx="1" fill="currentColor"/>',
  // garden shears
  '<path d="M20 3.5 L10 13 M4 3.5 L14 13" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/><circle cx="7.5" cy="17.5" r="3.2" stroke="currentColor" stroke-width="2" fill="none"/><circle cx="16.5" cy="17.5" r="3.2" stroke="currentColor" stroke-width="2" fill="none"/><path d="M10 13 L8.7 14.8 M14 13 L15.3 14.8" stroke="currentColor" stroke-width="2"/>',
  // fire poker
  '<path d="M6 21 L17 5" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/><path d="M17 5 L20 3 M17 5 L19.5 8" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><circle cx="5.5" cy="21" r="1.8" fill="currentColor"/>',
  // croquet mallet
  '<rect x="3" y="3.5" width="13" height="6" rx="2" fill="currentColor" transform="rotate(-30 9.5 6.5)"/><path d="M10.5 8 L17.5 20.5" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/>',
];

const weaponIcon = (w, cls = '') => `<svg class="cl-wsvg ${cls}" viewBox="0 0 24 24" aria-hidden="true">${WEAPON_SVG[w]}</svg>`;
const initials = (name) => name.replace(/\./g, '').split(/\s+/).map((x) => x[0]).join('').slice(0, 2).toUpperCase();

const cat = (c) => (c < 6 ? 0 : c < 12 ? 1 : 2);
function cardName(B, c) {
  return c < 6 ? B.suspects[c][0] : c < 12 ? B.weapons[c - 6] : B.rooms[c - 12];
}
/** For sentences: "Major Crane", "the fire poker", "the Chapel". */
function said(B, c) {
  return c < 6 ? B.suspects[c][0] : c < 12 ? `the ${B.weapons[c - 6].toLowerCase()}` : `the ${B.rooms[c - 12]}`;
}

/** A card face. size: '' | 'sm' | 'big'. */
function cardHtml(B, c, { size = '', cls = '', attrs = '' } = {}) {
  const k = cat(c);
  let art;
  if (k === 0) art = `<span class="cl-mono" style="--sc:${B.suspects[c][2]}">${esc(initials(B.suspects[c][0]))}</span>`;
  else if (k === 1) art = `<span class="cl-wart">${weaponIcon(c - 6)}</span>`;
  else art = `<span class="cl-rart">${ROOM_ICON[c - 12]}</span>`;
  const sub = k === 0 ? B.suspects[c][1] : k === 1 ? 'Weapon' : 'Room';
  return `<div class="cl-card k${k} ${size} ${cls}" ${attrs} style="${k === 0 ? `--sc:${B.suspects[c][2]}` : ''}">
    ${art}<b>${esc(cardName(B, c))}</b><small>${esc(sub)}</small></div>`;
}
const cardBack = (cls = '') => `<div class="cl-card back ${cls}"><span>?</span></div>`;

function dieSvg(n, cls = '', style = '') {
  const spots = { 1: [[1, 1]], 2: [[0, 0], [2, 2]], 3: [[0, 0], [1, 1], [2, 2]], 4: [[0, 0], [2, 0], [0, 2], [2, 2]], 5: [[0, 0], [2, 0], [1, 1], [0, 2], [2, 2]], 6: [[0, 0], [2, 0], [0, 1], [2, 1], [0, 2], [2, 2]] }[n] || [];
  return `<svg class="cl-die ${cls}" style="${style}" viewBox="0 0 40 40" aria-label="${n}">
    <rect x="1" y="1" width="38" height="38" rx="8"/>${spots.map(([c, r]) => `<circle cx="${10 + c * 10}" cy="${10 + r * 10}" r="3.6"/>`).join('')}</svg>`;
}

// Animation clock: when each event (by key + seq) was first drawn, so a
// redraw mid-animation continues it rather than replaying it.
function clock() {
  const seen = {};
  return (key, seq) => {
    if (seq == null) { if (!(key in seen)) seen[key] = { seq, at: -1e9 }; return Infinity; }
    const now = performance.now();
    if (!(key in seen)) { seen[key] = { seq, at: -1e9 }; return Infinity; }
    if (seen[key].seq !== seq) seen[key] = { seq, at: now };
    return now - seen[key].at;
  };
}
const delay = (t, d = 0) => `animation-delay:${Math.round(d - t)}ms`;

// --------------------------------------------------------------- the house

const RW = 190, RH = 124, GX = 120, GY = 92, M = 20;
const VBW = M * 2 + RW * 3 + GX * 2, VBH = M + RH * 3 + GY * 2 + 92;
const roomBox = (r) => ({ x: M + (r % 3) * (RW + GX), y: M + Math.floor(r / 3) * (RH + GY), w: RW, h: RH });
const FOYER_PT = [VBW / 2, VBH - 34];

/** The corridor of edge [a, b, len] as a polyline from a to b. */
function corridor([a, b]) {
  if (a === FOYER) {
    const R = roomBox(b);
    const x = R.x + R.w / 2, y = R.y + R.h, fy = FOYER_PT[1];
    if (Math.abs(x - FOYER_PT[0]) < 1) return [[x, fy - 16], [x, y]];
    const fx = FOYER_PT[0] + (x < FOYER_PT[0] ? -70 : 70);
    return [[fx, fy], [x, fy], [x, y]];
  }
  const A = roomBox(a), Bx = roomBox(b);
  if (b === a + 1) return [[A.x + A.w, A.y + A.h / 2], [Bx.x, Bx.y + Bx.h / 2]];
  return [[A.x + A.w / 2, A.y + A.h], [Bx.x + Bx.w / 2, Bx.y]];
}

function along(pts, f) {
  const segs = [];
  let total = 0;
  for (let i = 1; i < pts.length; i++) {
    const L = Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]);
    segs.push(L); total += L;
  }
  let d = f * total;
  for (let i = 0; i < segs.length; i++) {
    if (d <= segs[i] || i === segs.length - 1) {
      const t = segs[i] ? Math.min(1, d / segs[i]) : 0;
      return [pts[i][0] + (pts[i + 1][0] - pts[i][0]) * t, pts[i][1] + (pts[i + 1][1] - pts[i][1]) * t];
    }
    d -= segs[i];
  }
  return pts[0];
}

/** Where each token stands, in SVG units: { [suspect]: [x, y] }. */
function tokenSpots(v) {
  const spots = {};
  const byNode = {};
  const byHall = {};
  v.tokens.forEach((p, s) => {
    if (p.kind === 'node') (byNode[p.node] ||= []).push(s);
    else (byHall[`${p.edge}:${p.at}`] ||= []).push(s);
  });
  for (const [node, list] of Object.entries(byNode)) {
    const n = list.length;
    list.forEach((s, i) => {
      if (+node === FOYER) spots[s] = [FOYER_PT[0] - (n - 1) * 15 + i * 30, FOYER_PT[1]];
      else {
        const R = roomBox(+node);
        const gap = Math.min(30, (R.w - 30) / Math.max(1, n - 1));
        spots[s] = [R.x + R.w / 2 - (n - 1) * gap / 2 + i * gap, R.y + R.h - 22];
      }
    });
  }
  for (const [key, list] of Object.entries(byHall)) {
    const [e, at] = key.split(':').map(Number);
    const edge = v.board.edges[e];
    const [x, y] = along(corridor(edge), at / edge[2]);
    list.forEach((s, i) => { spots[s] = [x + i * 9, y - i * 9]; });
  }
  return spots;
}

const slide = { prev: {}, moves: {} };

function houseSvg(v, players, { now }) {
  const B = v.board;
  const seatOf = Object.fromEntries(v.seats.map((s) => [s.suspect, s]));
  const turnSeat = v.seats.find((s) => s.pid === v.turn);
  const hi = new Set(v.options.filter((o) => o.enters && o.to < FOYER).map((o) => o.to));
  const suggRoom = v.pending ? v.pending.room - 12 : null;
  let h = `<svg class="cl-house" viewBox="0 0 ${VBW} ${VBH}" preserveAspectRatio="xMidYMid meet" role="img" aria-label="Marrowby Hall">`;
  h += `<rect class="cl-grounds" x="4" y="4" width="${VBW - 8}" height="${VBH - 8}" rx="26"/>`;

  // corridors with their steps
  B.edges.forEach((edge, e) => {
    const pts = corridor(edge);
    const lit = v.options.some((o) => o.to === edge[0] || o.to === edge[1]) && v.step === 'move' && (() => {
      const p = v.tokens[turnSeat.suspect];
      return p.kind === 'hall' ? p.edge === e : p.node === edge[0] || p.node === edge[1];
    })();
    h += `<polyline class="cl-hall ${lit ? 'lit' : ''}" points="${pts.map((p) => p.join(',')).join(' ')}"/>`;
    for (let k = 1; k < edge[2]; k++) {
      const [x, y] = along(pts, k / edge[2]);
      h += `<circle class="cl-step" cx="${x.toFixed(1)}" cy="${y.toFixed(1)}" r="3.4"/>`;
    }
    const [mx, my] = along(pts, 0.5);
    h += `<g class="cl-len" transform="translate(${mx.toFixed(1)} ${my.toFixed(1)})"><rect x="-11" y="-9" width="22" height="18" rx="9"/><text y="4.5">${edge[2]}</text></g>`;
  });

  // the foyer
  h += `<g class="cl-foyer"><rect x="${FOYER_PT[0] - 110}" y="${FOYER_PT[1] - 22}" width="220" height="44" rx="22"/>
    <text x="${FOYER_PT[0]}" y="${FOYER_PT[1] + 38}">Foyer · everyone starts here</text></g>`;

  // rooms
  B.rooms.forEach((name, r) => {
    const R = roomBox(r);
    const pass = B.passages.find(([a, b]) => a === r || b === r);
    const to = pass ? (pass[0] === r ? pass[1] : pass[0]) : null;
    const cls = [hi.has(r) ? 'hi' : '', suggRoom === r ? 'sugg' : ''].join(' ');
    h += `<g class="cl-room ${cls}" style="--tc:${turnSeat ? colorById(players[turnSeat.pid]?.color).hex : 'transparent'}">
      <rect x="${R.x}" y="${R.y}" width="${R.w}" height="${R.h}" rx="14" class="cl-floor f${r}"/>
      <text class="cl-rname" x="${R.x + (r === 0 ? 34 : 12)}" y="${R.y + 26}">${esc(name)}</text>
      <text class="cl-ricon" x="${R.x + R.w - 14}" y="${R.y + 28}">${ROOM_ICON[r]}</text>`;
    if (to != null) {
      const left = r % 3 === 0, top = r < 3;
      const px = left ? R.x + 4 : R.x + R.w - 4, py = top ? R.y + 4 : R.y + R.h - 4;
      h += `<path class="cl-pass" d="M${px} ${py} l${left ? 26 : -26} 0 l${left ? -26 : 26} ${top ? 26 : -26} Z"/>
        <text class="cl-passtxt" x="${R.x + R.w / 2}" y="${top ? R.y - 6 : R.y + R.h + 16}">⇢ passage to ${esc(B.rooms[to])}</text>`;
    }
    // weapons kept here
    const ws = v.weapons.map((room, w) => (room === r ? w : -1)).filter((w) => w >= 0);
    ws.forEach((w, i) => {
      h += `<g class="cl-wtok" transform="translate(${R.x + 12 + i * 38} ${R.y + 38})"><rect width="34" height="34" rx="9"/><g transform="translate(5 5)">${WEAPON_SVG[w]}</g></g>`;
    });
    h += '</g>';
  });

  // tokens
  const spots = tokenSpots(v);
  for (let s = 0; s < 6; s++) {
    const [x, y] = spots[s];
    const prev = slide.prev[s];
    if (prev && (prev[0] !== x || prev[1] !== y)) slide.moves[s] = { fx: prev[0] - x, fy: prev[1] - y, at: now };
    slide.prev[s] = [x, y];
    const m = slide.moves[s];
    const t = m ? now - m.at : Infinity;
    const anim = t < 900 ? `style="--fx:${m.fx.toFixed(1)}px;--fy:${m.fy.toFixed(1)}px;${delay(t)}" class="cl-slide"` : '';
    const seat = seatOf[s];
    const sc = B.suspects[s][2];
    if (seat) {
      const P = players[seat.pid];
      const pc = colorById(P?.color).hex;
      const mine = seat.pid === v.turn && v.phase !== 'over';
      h += `<g transform="translate(${x.toFixed(1)} ${y.toFixed(1)})"><g ${anim}>
        ${mine ? `<circle r="19" class="cl-turnring" style="stroke:${pc}"/>` : ''}
        <circle r="14" class="cl-tok ${seat.out ? 'out' : ''}" style="fill:${pc};stroke:${sc}"/>
        <text class="cl-tokt" y="5">${P?.bot ? '🤖' : esc((P?.name || '?')[0].toUpperCase())}</text></g></g>`;
    } else {
      h += `<g transform="translate(${x.toFixed(1)} ${y.toFixed(1)})"><g ${anim}>
        <circle r="11" class="cl-npc" style="stroke:${sc}"/><text class="cl-npct" y="3.5" style="fill:${sc}">${esc(initials(B.suspects[s][0]))}</text></g></g>`;
    }
  }
  return h + '</svg>';
}

// --------------------------------------------------------------------- TV

const tvClock = clock();
const tvSeen = {};
function tvOnce(key, val, name) {
  if (val == null) { tvSeen[key] = val; return; }
  if (key in tvSeen && tvSeen[key] !== val) sound(name);
  tvSeen[key] = val;
}

const pc = (players, pid) => colorById(players[pid]?.color).hex;
const who = (players, pid) => `<b style="color:${pc(players, pid)}">${esc(players[pid]?.name || '?')}</b>`;
const plain = (players, pid) => esc(players[pid]?.name || '?');

function posText(B, p) {
  if (p.kind === 'node') return p.node === FOYER ? 'in the Foyer' : `in the ${esc(B.rooms[p.node])}`;
  const [a, b] = B.edges[p.edge];
  const nm = (n) => (n === FOYER ? 'Foyer' : B.rooms[n]);
  return `in the corridor between the ${esc(nm(a))} and the ${esc(nm(b))}`;
}

function statusLine(v, players) {
  const B = v.board;
  const w = who(players, v.turn);
  if (v.phase === 'over') return v.winner ? `${who(players, v.winner)} solved the murder!` : 'The murderer got away';
  if (v.phase === 'disprove') return `${who(players, v.pending.asking)} is choosing a card to show ${who(players, v.pending.by)}`;
  const seat = v.seats.find((s) => s.pid === v.turn);
  const where = posText(B, v.tokens[seat.suspect]);
  switch (v.step) {
    case 'roll': return seat.summoned ? `${w} was brought ${where} and may suggest without moving` : `${w} rolls the dice`;
    case 'move': return `${w} rolled <b>${v.roll.sum}</b> and picks a corridor`;
    case 'room': return `${w} is ${where}: a suggestion?`;
    default: return v.pending?.done ? `${w} considers the answer` : `${w} stopped ${where}`;
  }
}

function suggestionPanel(v, players, t) {
  const B = v.board;
  const P = v.pending;
  if (!P) return '';
  const fresh = t < 1200;
  const cards = [P.suspect, P.weapon, P.room].map((c, i) => cardHtml(B, c, { size: 'sm', cls: fresh ? 'deal' : '', attrs: fresh ? `style="${delay(t, i * 140)}"` : '' })).join('');
  const n = v.order.length;
  const start = v.order.indexOf(P.by);
  const chain = [];
  for (let k = 1; k < n; k++) {
    const pid = v.order[(start + k) % n];
    let state = 'wait', label = 'waiting';
    if (P.passed.includes(pid)) { state = 'pass'; label = 'no card'; }
    else if (P.asking === pid) { state = 'ask'; label = 'choosing…'; }
    else if (P.shown_by === pid) { state = 'show'; label = 'showed a card'; }
    else if (P.done) { state = 'skip'; label = '—'; }
    chain.push(`<div class="cl-ch ${state}" style="--pc:${pc(players, pid)}"><span class="cl-chav">${players[pid]?.bot ? '🤖' : esc((players[pid]?.name || '?')[0])}</span><b>${plain(players, pid)}</b><small>${label}</small></div>`);
  }
  const result = P.shown_by
    ? `<div class="cl-res show">${who(players, P.shown_by)} showed ${who(players, P.by)} a card</div>`
    : P.done ? '<div class="cl-res none">Nobody could disprove it!</div>' : '';
  return `<section class="cl-sugg">
    <div class="cl-kicker">${who(players, P.by)} suggests</div>
    <div class="cl-cards3">${cards}</div>
    <div class="cl-chain">${chain.join('')}</div>${result}</section>`;
}

function historyList(v, players) {
  const B = v.board;
  const items = v.history.slice(-4).reverse().map((e) => {
    const trio = `${esc(B.suspects[e.suspect][0])} · ${esc(B.weapons[e.weapon - 6])} · ${esc(B.rooms[e.room - 12])}`;
    if (e.type === 'accusation') return `<li class="acc ${e.correct ? 'right' : 'wrong'}">${who(players, e.by)} accused: ${trio} <em>${e.correct ? 'right' : 'wrong'}</em></li>`;
    const r = e.shown_by ? `${plain(players, e.shown_by)} showed` : 'nobody showed';
    return `<li>${who(players, e.by)}: ${trio} <em>${r}</em></li>`;
  });
  return items.length ? `<ul class="cl-hist">${items.join('')}</ul>` : '<p class="cl-hint">Suggestions will be noted here.</p>';
}

function moment(v, players, t, accT, showT) {
  const B = v.board;
  const acc = [...v.history].reverse().find((e) => e.type === 'accusation');
  if (acc && (accT < 6000 || (v.phase === 'over' && v.history.at(-1) === acc))) {
    const over = v.phase === 'over' && acc.correct;
    const trio = [acc.suspect, acc.weapon, acc.room].map((c, i) => cardHtml(B, c, { size: 'big', cls: accT < 6000 ? 'flip' : '', attrs: `style="${accT < 6000 ? delay(accT, 600 + i * 350) : ''}"` })).join('');
    return `<div class="cl-moment acc ${acc.correct ? 'right' : 'wrong'} ${accT < 6000 ? 'in' : ''}" style="${accT < 6000 ? delay(accT) : ''}">
      <div class="cl-kicker">${who(players, acc.by)} accuses</div>
      <div class="cl-env ${acc.correct ? 'open' : ''}">${trio}</div>
      <div class="cl-stamp" style="${accT < 6000 ? delay(accT, 1900) : ''}">${acc.correct ? 'Solved!' : `Wrong — ${plain(players, acc.by)} is out`}</div>
      ${over ? `<div class="cl-foot">${statsLine(v, players)} · Rematch from a phone</div>` : ''}</div>`;
  }
  if (v.phase === 'over' && v.solution) {
    return `<div class="cl-moment acc right"><div class="cl-kicker">${v.winner ? `${who(players, v.winner)} is the last detective standing` : 'Case closed'}</div>
      <div class="cl-env open">${v.solution.map((c) => cardHtml(B, c, { size: 'big' })).join('')}</div>
      <div class="cl-foot">It was ${esc(B.suspects[v.solution[0]][0])}, with ${said(B, v.solution[1])}, in ${said(B, v.solution[2])} · Rematch from a phone</div></div>`;
  }
  const P = v.pending;
  if (P && t < 2600) {
    return `<div class="cl-moment sugg in" style="${delay(t)}"><div class="cl-kicker">${who(players, P.by)} suggests</div>
      <div class="cl-say">“It was <b>${esc(B.suspects[P.suspect][0])}</b>, in <b>${said(B, P.room)}</b>, with <b>${said(B, P.weapon)}</b>.”</div></div>`;
  }
  if (P?.shown_by && showT < 2400) {
    return `<div class="cl-moment show in" style="${delay(showT)}">
      <div class="cl-pass-card">${cardBack('fly')}</div>
      <div class="cl-say">${who(players, P.shown_by)} showed ${who(players, P.by)} a card</div>
      <div class="cl-hint">Only ${plain(players, P.by)}'s phone sees which one.</div></div>`;
  }
  return '';
}

function statsLine(v, players) {
  const s = v.history.filter((e) => e.type === 'suggestion').length;
  return `${s} suggestion${s === 1 ? '' : 's'}, ${v.turns + 1} turns`;
}

function renderTV(el, v, { players }) {
  useGameCss('clue');
  const B = v.board;
  const now = performance.now();
  const sugT = tvClock('sugg', v.pending?.seq);
  const rollT = tvClock('roll', v.roll?.seq);
  const showT = tvClock('show', v.pending?.shown_by ? v.pending.seq : null);
  const accT = tvClock('acc', [...v.history].reverse().find((e) => e.type === 'accusation')?.seq);
  tvOnce('roll', v.roll?.seq, 'dice');
  tvOnce('sugg', v.pending?.seq, 'card');
  tvOnce('show', v.pending?.shown_by ? v.pending.seq : null, 'card');
  const lastAcc = [...v.history].reverse().find((e) => e.type === 'accusation');
  tvOnce('acc', lastAcc?.seq, lastAcc?.correct ? 'win' : 'alert');
  if (slide.round !== v.round) { slide.prev = {}; slide.moves = {}; slide.round = v.round; }

  const tumbling = rollT < 900;
  const dice = v.roll
    ? `<div class="cl-dice">${dieSvg(v.roll.dice[0], tumbling ? 'tumble' : '', tumbling ? delay(rollT) : '')}${dieSvg(v.roll.dice[1], tumbling ? 'tumble b' : '', tumbling ? delay(rollT, 80) : '')}
        <div class="cl-sum ${rollT < 1500 ? 'pop' : ''}" style="${rollT < 1500 ? delay(rollT, 650) : ''}"><small>rolled</small><b>${v.roll.sum}</b></div></div>`
    : `<div class="cl-dice idle">${dieSvg(5)}${dieSvg(2)}<div class="cl-sum"><small>${v.step === 'roll' ? 'to roll' : ''}</small><b>—</b></div></div>`;

  const seats = v.seats.map((s) => {
    const P = players[s.pid];
    const sus = B.suspects[s.suspect];
    return `<div class="cl-seat ${s.pid === v.turn && v.phase !== 'over' ? 'turn' : ''} ${s.out ? 'out' : ''} ${v.winner === s.pid ? 'won' : ''}" style="--pc:${pc(players, s.pid)};--sc:${sus[2]}">
      <span class="cl-av">${P?.bot ? '🤖' : esc((P?.name || '?')[0].toUpperCase())}</span>
      <span class="cl-seat-t"><b>${plain(players, s.pid)}</b><small><i></i>${esc(sus[0])}</small></span>
      <span class="cl-cnt" title="cards in hand">${s.out ? 'out' : `${s.cards} 🂠`}</span></div>`;
  }).join('');

  el.innerHTML = `<div class="cl-tv">
    <div class="cl-map">${houseSvg(v, players, { now })}${moment(v, players, sugT, accT, showT)}</div>
    <aside class="cl-side">
      <div class="cl-title"><span>Marrowby Hall</span><small>Who did it, with what, and where?</small></div>
      <div class="cl-status">${statusLine(v, players)}</div>
      ${dice}
      ${suggestionPanel(v, players, sugT) || `<section class="cl-sugg empty"><div class="cl-kicker">Casebook</div>${historyList(v, players)}</section>`}
      ${v.pending ? `<section class="cl-mini">${historyList(v, players)}</section>` : ''}
      <div class="cl-seats">${seats}</div>
    </aside></div>`;

  // Keep animations moving while they run.
  clearTimeout(renderTV.timer);
  const busy = [sugT < 2700, rollT < 1600, showT < 2500, accT < 6100, Object.values(slide.moves).some((m) => now - m.at < 900)];
  if (busy.some(Boolean)) renderTV.timer = setTimeout(() => { if (el.isConnected) renderTV(el, v, { players }); }, 120);
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { tab: 'play', key: null, sus: null, wpn: null, room: null, accusing: false, sure: false, pick: null, buzz: null, turnSeen: null, revealSeen: null, overSeen: undefined, flipSeq: null };
const MARKS = ['', '✗', '?', '✓'];

/** What this phone knows about each card, for the notebook. */
function knowledge(v) {
  const k = {};
  for (const c of v.hand) k[c] = { kind: 'hand' };
  for (const s of v.seen) k[s.card] = { kind: 'seen', from: s.from };
  return k;
}

function renderPhone(el, v, ctx) {
  useGameCss('clue');
  const { send, players } = ctx;
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this case on the main screen.</p>'; return; }
  const B = v.board;
  const me = v.me;
  const name = (pid) => plain(players, pid);
  const myTurn = v.phase === 'play' && v.turn === me;
  const asked = v.can.show.length > 0;
  const rerender = () => renderPhone(el, v, ctx);

  const key = `${v.round}:${v.turns}:${v.step}:${v.phase}`;
  if (ui.key !== key) { ui.key = key; ui.pick = null; ui.sure = false; if (!myTurn) ui.accusing = false; if (v.step !== 'room') { ui.sus = null; ui.wpn = null; } }

  // Haptics.
  if (ui.buzz != null && v.buzz > ui.buzz) vibrate([90, 50, 180]);
  ui.buzz = v.buzz;
  const turnKey = myTurn && v.step === 'roll' ? `${v.round}:${v.turns}` : null;
  if (turnKey && ui.turnSeen !== turnKey) { vibrate(50); ui.tab = 'play'; }
  ui.turnSeen = turnKey ?? ui.turnSeen;
  if (asked) ui.tab = 'play';
  if (v.reveal && ui.revealSeen !== v.reveal.seq) { if (ui.revealSeen !== null) { vibrate([40, 40, 120], { silent: true }); sound('card'); } ui.revealSeen = v.reveal.seq; }
  if (ui.revealSeen === null) ui.revealSeen = v.reveal?.seq ?? 0;
  const overKey = v.phase === 'over' ? `${v.round}` : null;
  if (overKey && ui.overSeen !== undefined && ui.overSeen !== overKey) sound(v.winner === me ? 'win' : 'lose');
  ui.overSeen = overKey;

  const sus = B.suspects[v.suspect];
  const know = knowledge(v);
  const head = `<div class="cl-me" style="--sc:${sus[2]}"><span class="cl-mono" style="--sc:${sus[2]}">${esc(initials(sus[0]))}</span>
    <span><small>You are</small><b>${esc(sus[0])}</b><small>${esc(sus[1])}</small></span>${v.out ? '<em class="cl-outtag">out</em>' : ''}</div>
    <div class="cl-tabs"><button class="${ui.tab === 'play' ? 'on' : ''}" data-tab="play">Play</button>
    <button class="${ui.tab === 'notes' ? 'on' : ''}" data-tab="notes">Notebook</button></div>`;

  let body = '';
  if (ui.tab === 'notes') body = notebook(v, players, know);
  else body = playScreen(v, players, know, { myTurn, asked, name });

  const root = freshRoot(el);
  root.innerHTML = `<div class="cl-phone">${head}${body}</div>`;

  onTap(root, '[data-tab]', (b) => { ui.tab = b.dataset.tab; rerender(); });
  onTap(root, '[data-mark]', (b) => {
    const c = +b.dataset.mark;
    send({ type: 'mark', card: c, mark: ((v.marks[c] || 0) + 1) % 4 });
  });
  onTap(root, '[data-pick]', (b) => {
    const c = +b.dataset.pick;
    if (asked) ui.pick = c;
    else if (cat(c) === 0) ui.sus = c;
    else if (cat(c) === 1) ui.wpn = c;
    else ui.room = c;
    ui.sure = false;
    rerender();
  });
  onTap(root, '[data-move]', (b) => send({ type: 'move', to: +b.dataset.move }));
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'roll') {
      b.classList.add('rolling');
      vibrate(25, { silent: true });
      sound('dice');
      setTimeout(() => send({ type: 'roll' }), 300);
    }
    if (a === 'passage') send({ type: 'passage' });
    if (a === 'end') send({ type: 'end_turn' });
    if (a === 'suggest' && ui.sus != null && ui.wpn != null) { send({ type: 'suggest', suspect: ui.sus, weapon: ui.wpn }); ui.sus = ui.wpn = null; }
    if (a === 'show' && ui.pick != null) { send({ type: 'show', card: ui.pick }); ui.pick = null; }
    if (a === 'accuse-open') { ui.accusing = true; ui.sus = ui.wpn = ui.room = null; ui.sure = false; rerender(); }
    if (a === 'accuse-cancel') { ui.accusing = false; ui.sure = false; ui.sus = ui.wpn = null; rerender(); }
    if (a === 'accuse') {
      if (ui.sus == null || ui.wpn == null || ui.room == null) return;
      if (!ui.sure) { ui.sure = true; rerender(); return; }
      send({ type: 'accuse', suspect: ui.sus, weapon: ui.wpn, room: ui.room });
      ui.accusing = false; ui.sure = false;
    }
    if (a === 'rematch') send({ type: 'rematch' });
  });
}

function handStrip(v) {
  const B = v.board;
  return `<section class="cl-hand"><div class="cl-h">Your cards · nobody else sees them</div>
    <div class="cl-hcards">${v.hand.map((c) => cardHtml(B, c, { size: 'sm' })).join('')}</div></section>`;
}

/** Card chips to choose from, with notebook hints. */
function picker(v, know, cards, chosen, { disabledFn } = {}) {
  const B = v.board;
  return `<div class="cl-pick">${cards.map((c) => {
    const k = know[c];
    const hint = k?.kind === 'hand' ? 'yours' : k?.kind === 'seen' ? 'seen' : MARKS[v.marks[c]] || '';
    const dis = disabledFn?.(c);
    return `<button class="cl-chip k${cat(c)} ${chosen === c ? 'on' : ''} ${k ? 'known' : ''}" data-pick="${c}" ${dis ? 'disabled' : ''} style="${cat(c) === 0 ? `--sc:${B.suspects[c][2]}` : ''}">
      ${cat(c) === 0 ? `<span class="cl-dot" style="--sc:${B.suspects[c][2]}"></span>` : cat(c) === 1 ? weaponIcon(c - 6, 'ic') : `<span class="ic">${ROOM_ICON[c - 12]}</span>`}
      <span class="nm">${esc(cardName(B, c))}</span>${hint ? `<em>${hint}</em>` : ''}</button>`;
  }).join('')}</div>`;
}
const range = (a, b) => Array.from({ length: b - a }, (_, i) => a + i);

function playScreen(v, players, know, { myTurn, asked, name }) {
  const B = v.board;
  const me = v.me;
  const P = v.pending;
  let h = '';
  const heading = (t, sub = '') => { h += `<h2 class="cl-h2">${t}</h2>${sub ? `<p class="cl-sub">${sub}</p>` : ''}`; };

  if (v.phase === 'over') {
    const won = v.winner === me;
    heading(won ? 'You solved it!' : v.winner ? `${name(v.winner)} solved it` : 'Case closed', 'The envelope held:');
    h += `<div class="cl-trio">${(v.solution || []).map((c) => cardHtml(B, c)).join('')}</div>`;
    h += `<div class="cl-foot"><button class="btn primary" data-a="rematch">New case</button></div>`;
    return h + handStrip(v);
  }

  if (asked) {
    heading(`Show ${name(P.by)} a card`, `${name(P.by)} suggests ${esc(B.suspects[P.suspect][0])}, with ${said(B, P.weapon)}, in ${said(B, P.room)}. Only ${name(P.by)} will see the card you pick.`);
    h += `<div class="cl-trio pickable">${v.can.show.map((c) => {
      const before = v.showed.some((x) => x.card === c && x.to === P.by);
      return `<button class="cl-cardbtn ${ui.pick === c ? 'on' : ''}" data-pick="${c}">${cardHtml(B, c)}${before ? `<small>shown to ${name(P.by)} before</small>` : ''}</button>`;
    }).join('')}</div>`;
    h += `<div class="cl-foot"><button class="btn primary" data-a="show" ${ui.pick == null ? 'disabled' : ''}>${ui.pick == null ? 'Tap a card to show' : `Show ${esc(cardName(B, ui.pick))}`}</button></div>`;
    return h + handStrip(v);
  }

  if (myTurn && ui.accusing) {
    heading('Make an accusation', 'Name the murderer, the weapon and the room. Right wins the game. Wrong puts you out (you still show cards).');
    h += `<div class="cl-h">Who</div>${picker(v, know, range(0, 6), ui.sus)}`;
    h += `<div class="cl-h">With</div>${picker(v, know, range(6, 12), ui.wpn)}`;
    h += `<div class="cl-h">Where</div>${picker(v, know, range(12, 21), ui.room)}`;
    const ready = ui.sus != null && ui.wpn != null && ui.room != null;
    h += `<div class="cl-foot"><button class="btn primary ${ui.sure ? 'danger' : ''}" data-a="accuse" ${ready ? '' : 'disabled'}>${!ready ? 'Pick all three' : ui.sure ? 'Sure? Tap again to accuse' : 'Accuse'}</button>
      <button class="btn ghost" data-a="accuse-cancel">Back</button></div>`;
    return h;
  }

  const accuseBtn = myTurn ? '<button class="btn ghost cl-accbtn" data-a="accuse-open">Make an accusation…</button>' : '';
  const where = posText(B, v.pos);
  if (myTurn && v.step === 'roll') {
    heading('Your turn', `You are ${where}.`);
    if (v.can.suggest) {
      h += `<div class="cl-note">You were brought to the ${esc(B.rooms[v.pos.node])} by a suggestion: you may suggest here without moving.</div>`;
      h += suggestBuilder(v, know);
    }
    h += `<button class="cl-roll" data-a="roll" aria-label="Roll the dice">${dieSvg(3)}${dieSvg(5)}<span>Tap to roll</span></button>`;
    if (v.can.passage != null) h += `<button class="btn cl-wide" data-a="passage">⇢ Take the secret passage to the ${esc(B.rooms[v.can.passage])}</button>`;
    h += accuseBtn;
  } else if (myTurn && v.step === 'move') {
    heading(`You rolled ${v.roll.sum}`, `You are ${where}. Pick a corridor: entering a room ends your move.`);
    h += `<div class="cl-dice ph">${dieSvg(v.roll.dice[0])}${dieSvg(v.roll.dice[1])}</div>`;
    h += `<div class="cl-moves">${v.options.map((o) => {
      const nm = o.to === FOYER ? 'the Foyer' : `the ${esc(B.rooms[o.to])}`;
      const icon = o.to === FOYER ? '🚪' : ROOM_ICON[o.to];
      return `<button class="cl-move ${o.enters ? 'enter' : 'part'}" data-move="${o.to}"><span class="ic">${icon}</span>
        <span><b>${o.enters ? `Enter ${nm}` : `Walk toward ${nm}`}</b><small>${o.enters ? `${o.dist} step${o.dist === 1 ? '' : 's'} away` : `${v.roll.sum} of ${o.dist} steps: you stop in the corridor`}</small></span></button>`;
    }).join('')}</div>`;
    h += accuseBtn;
  } else if (myTurn && v.step === 'room') {
    heading(`In the ${esc(B.rooms[v.pos.node])}`, 'Suggest who did it here, and with what. The suspect and weapon are brought to this room.');
    h += suggestBuilder(v, know);
    h += `<button class="btn ghost cl-wide" data-a="end">End turn without suggesting</button>${accuseBtn}`;
  } else if (v.phase === 'disprove' && P?.by === me) {
    heading('Asking around the table…', P.passed.length ? `${P.passed.map(name).join(', ')} could not disprove it.` : '');
    h += `<div class="cl-wait"><span class="cl-thinking">${cardBack()}</span><p>${name(P.asking)} is choosing a card to show you.</p></div>`;
  } else if (myTurn && v.step === 'end') {
    if (P?.done) {
      if (v.reveal) {
        const flip = ui.flipSeq !== v.reveal.seq;
        ui.flipSeq = v.reveal.seq;
        heading(`${name(v.reveal.from)} showed you`, 'So it is not this card. It is ticked off in your notebook.');
        h += `<div class="cl-reveal ${flip ? 'flip' : ''}">${cardHtml(B, v.reveal.card, { size: 'big' })}</div>`;
      } else {
        heading('Nobody could disprove it!', `Nobody else holds ${esc(B.suspects[P.suspect][0])}, ${said(B, P.weapon)} or ${said(B, P.room)}. Any of them you don't hold yourself is in the envelope.`);
      }
    } else {
      heading('You stopped in the corridor', `You are ${where}.`);
    }
    h += `<div class="cl-foot"><button class="btn primary" data-a="end">End turn</button></div>${accuseBtn}`;
  } else {
    if (v.out) h += '<div class="cl-note out">You accused wrongly and are out of the running. Keep showing cards when asked.</div>';
    const t = v.turn;
    let sub = 'Watch the main screen.';
    if (v.phase === 'disprove') sub = `${name(P.asking)} is choosing a card to show ${name(P.by)}.`;
    else if (P?.shown_by) sub = `${name(P.shown_by)} showed ${name(P.by)} a card.`;
    else if (P?.done) sub = `Nobody could disprove ${name(P.by)}'s suggestion.`;
    else if (v.step === 'move') sub = `${name(t)} rolled ${v.roll.sum}.`;
    heading(`${name(t)}'s turn`, sub);
    if (P) h += `<div class="cl-trio sm">${[P.suspect, P.weapon, P.room].map((c) => cardHtml(B, c, { size: 'sm', cls: know[c] ? 'dim' : '' })).join('')}</div>`;
    if (v.summoned) h += `<div class="cl-note">You were brought to the ${esc(B.rooms[v.pos.node])}: on your turn you may suggest there without moving.</div>`;
  }
  return h + handStrip(v);
}

function suggestBuilder(v, know) {
  let h = `<div class="cl-h">Who</div>${picker(v, know, range(0, 6), ui.sus)}`;
  h += `<div class="cl-h">With</div>${picker(v, know, range(6, 12), ui.wpn)}`;
  const ok = ui.sus != null && ui.wpn != null;
  h += `<div class="cl-foot"><button class="btn primary" data-a="suggest" ${ok ? '' : 'disabled'}>${ok ? `Suggest ${esc(cardName(v.board, ui.sus))} with the ${esc(cardName(v.board, ui.wpn).toLowerCase())}` : 'Pick a suspect and a weapon'}</button></div>`;
  return h;
}

function notebook(v, players, know) {
  const B = v.board;
  const name = (pid) => plain(players, pid);
  const section = (title, cards) => `<div class="cl-h">${title}</div><div class="cl-nb">${cards.map((c) => {
    const k = know[c];
    const auto = k?.kind === 'hand' ? '<span class="cl-tag mine">your card</span>' : k?.kind === 'seen' ? `<span class="cl-tag seen">shown by ${name(k.from)}</span>` : '';
    const m = k ? 1 : v.marks[c] || 0;
    const icon = cat(c) === 0 ? `<span class="cl-dot" style="--sc:${B.suspects[c][2]}"></span>` : cat(c) === 1 ? weaponIcon(c - 6, 'ic') : `<span class="ic">${ROOM_ICON[c - 12]}</span>`;
    return `<button class="cl-row m${m} ${k ? 'auto' : ''}" ${k ? 'disabled' : `data-mark="${c}"`}>${icon}<span class="nm">${esc(cardName(B, c))}</span>${auto}<span class="cl-mk">${MARKS[m]}</span></button>`;
  }).join('')}</div>`;
  const seenBy = Object.fromEntries(v.seen.map((s) => [s.seq, s]));
  const showedBy = Object.fromEntries(v.showed.map((s) => [s.seq, s]));
  const log = v.history.filter((e) => e.type === 'suggestion').slice(-8).reverse().map((e) => {
    const mineSeen = seenBy[e.seq], mineShowed = showedBy[e.seq];
    let out = e.shown_by ? `${name(e.shown_by)} showed a card` : 'nobody could disprove';
    if (mineSeen) out = `${name(mineSeen.from)} showed you <b>${esc(cardName(B, mineSeen.card))}</b>`;
    if (mineShowed) out = `you showed <b>${esc(cardName(B, mineShowed.card))}</b>`;
    const pass = e.passed.length ? ` · ${e.passed.map(name).join(', ')} passed` : '';
    return `<li><b>${name(e.by)}</b>: ${esc(B.suspects[e.suspect][0])}, ${esc(B.weapons[e.weapon - 6])}, ${esc(B.rooms[e.room - 12])}<small>${out}${pass}</small></li>`;
  });
  return `<p class="cl-sub">Cards you hold or were shown are crossed off for you. Tap any other card to mark it: ✗ cleared, ? maybe, ✓ suspect.</p>
    ${section('Suspects', range(0, 6))}${section('Weapons', range(6, 12))}${section('Rooms', range(12, 21))}
    <div class="cl-h">Suggestions so far</div>${log.length ? `<ul class="cl-log">${log.join('')}</ul>` : '<p class="cl-sub">None yet.</p>'}`;
}

export default {
  id: 'clue',
  name: 'Clue',
  blurb: 'A murder at Marrowby Hall. Roll on your phone, suggest, and keep your notebook secret.',
  players: [2, 6],
  botDelay: 1500,
  renderTV,
  renderPhone,
};
