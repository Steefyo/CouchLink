// Monopoly renderers. The rules live in rust/games/monopoly (wasm).
// TV: the board, tokens hopping square by square, dice, cards, everyone's cash.
// Phone: your cash, your deeds and the decision in front of you. The phone is
// the dice: the current player taps to roll and the roll plays out on the main screen.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

// ------------------------------------------------------------------ shared

const SHORT = [
  'GO', 'Medi­ter­ra­nean', 'Comm. Chest', 'Baltic', 'Income Tax', 'Reading R.R.', 'Orien­tal', 'Chance',
  'Ver­mont', 'Connec­ticut', 'Jail', 'St. Charles', 'Electric Co.', 'States', 'Virginia', 'Penn. R.R.',
  'St. James', 'Comm. Chest', 'Tennes­see', 'New York', 'Free Parking', 'Ken­tucky', 'Chance', 'Indiana',
  'Illinois', 'B&O R.R.', 'Atlantic', 'Ventnor', 'Water Works', 'Marvin Gardens', 'Go to Jail', 'Pacific',
  'N. Caro­lina', 'Comm. Chest', 'Pennsyl­vania', 'Short Line', 'Chance', 'Park Place', 'Luxury Tax', 'Board­walk',
];

const money = (n) => '$' + Number(n || 0).toLocaleString('en-US');
const mod40 = (n) => ((n % 40) + 40) % 40;

const ICONS = {
  rail: '<svg viewBox="0 0 24 24"><rect x="5" y="3" width="14" height="13" rx="3" fill="currentColor"/><rect x="7.5" y="5.5" width="9" height="4" rx="1" fill="var(--mo-sq)"/><circle cx="9" cy="13" r="1.3" fill="var(--mo-sq)"/><circle cx="15" cy="13" r="1.3" fill="var(--mo-sq)"/><path d="M7 21l3-4M17 21l-3-4" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>',
  bulb: '<svg viewBox="0 0 24 24"><path d="M12 2a7 7 0 0 0-4 12.7V17h8v-2.3A7 7 0 0 0 12 2z" fill="currentColor"/><rect x="9" y="18.5" width="6" height="3" rx="1.2" fill="currentColor"/></svg>',
  water: '<svg viewBox="0 0 24 24"><path d="M12 2.5C9 7 6 10.4 6 14a6 6 0 0 0 12 0c0-3.6-3-7-6-11.5z" fill="currentColor"/></svg>',
  chance: '<svg viewBox="0 0 24 24"><text x="12" y="19" text-anchor="middle" font-size="20" font-weight="700" font-family="Space Grotesk, sans-serif" fill="currentColor">?</text></svg>',
  chest: '<svg viewBox="0 0 24 24"><path d="M3 10a5 5 0 0 1 5-5h8a5 5 0 0 1 5 5v1H3z" fill="currentColor"/><rect x="3" y="12" width="18" height="8" rx="1.5" fill="currentColor"/><rect x="10.5" y="10" width="3" height="5" rx="1" fill="var(--mo-sq)"/></svg>',
  tax: '<svg viewBox="0 0 24 24"><path d="M12 2l9 10-9 10-9-10z" fill="currentColor"/><text x="12" y="16.3" text-anchor="middle" font-size="11" font-weight="700" font-family="Inter, sans-serif" fill="var(--mo-sq)">$</text></svg>',
  go: '<svg viewBox="0 0 24 24"><path d="M21 12H5m5-6l-6 6 6 6" stroke="currentColor" stroke-width="3" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  park: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="10" fill="currentColor"/><text x="12" y="17" text-anchor="middle" font-size="14" font-weight="700" font-family="Space Grotesk, sans-serif" fill="var(--mo-sq)">P</text></svg>',
  police: '<svg viewBox="0 0 24 24"><path d="M12 2l8 3v6c0 5-3.4 9-8 11-4.6-2-8-6-8-11V5z" fill="currentColor"/><path d="M12 7l1.5 3 3.3.4-2.4 2.3.6 3.3-3-1.6-3 1.6.6-3.3L7.2 10.4l3.3-.4z" fill="var(--mo-sq)"/></svg>',
};

function sqIcon(q) {
  switch (q.kind) {
    case 'rail': return ICONS.rail;
    case 'util': return q.i === 12 ? ICONS.bulb : ICONS.water;
    case 'chance': return ICONS.chance;
    case 'chest': return ICONS.chest;
    case 'tax': return ICONS.tax;
    default: return '';
  }
}

const groupVar = (g) => (g < 8 ? `var(--mo-g${g})` : 'var(--mo-g-none)');
const PIPS = { 1: [4], 2: [0, 8], 3: [0, 4, 8], 4: [0, 2, 6, 8], 5: [0, 2, 4, 6, 8], 6: [0, 2, 3, 5, 6, 8] };
const die = (n, cls = '') => `<div class="mo-die ${cls}">${Array.from({ length: 9 }, (_, k) => `<i class="${(PIPS[n] || []).includes(k) ? 'on' : ''}"></i>`).join('')}</div>`;

// How long the main screen spends on each event; the phones wait the same time
// before showing the next decision, so the roll plays out on the main screen first.
const STEP = 190;
function evDur(e) {
  switch (e.t) {
    case 'roll': return 1000;
    case 'move': return Math.abs(e.steps) * STEP + 250;
    case 'go': return 0;
    case 'jail': return 1500;
    case 'free': return 700;
    case 'card': return 3200;
    case 'pay': return e.to ? (e.amount >= 100 ? 2200 : 1400) : 1200;
    case 'buy': return 1200;
    case 'auction': return 2800;
    case 'build': return 450;
    case 'trade': return 2600;
    case 'bankrupt': return 3400;
    default: return 0;
  }
}

function timeline(events, from = 0) {
  let t = from;
  const steps = events.map((e) => { const s = { e, t0: t, dur: evDur(e) }; t += s.dur; return s; });
  return { steps, total: t };
}

const lastN = (v) => (v.events.length ? v.events[v.events.length - 1].n : 0);

function finalPos(v) {
  const pos = {};
  for (const p of v.players) pos[p.pid] = p.bankrupt ? null : p.jail ? 'jail' : p.pos;
  return pos;
}

// ----------------------------------------------------------------- TV board

const UNIT = 100 / 12.2; // 9 squares + two 1.6-wide corners
const edge = (k) => (k === 0 ? 0 : 1.6 * UNIT + (k - 1) * UNIT); // start of column/row k (0..10)
const span = (k) => (k === 0 || k === 10 ? 1.6 * UNIT : UNIT);

function cell(i) {
  if (i <= 10) return { r: 10, c: 10 - i, side: 'b' };
  if (i <= 20) return { r: 10 - (i - 10), c: 0, side: 'l' };
  if (i <= 30) return { r: 0, c: i - 20, side: 't' };
  return { r: i - 30, c: 10, side: 'r' };
}

/** Centre of a square in % of the board, or of the jail cell. */
function spot(pos) {
  if (pos === 'jail') return { x: edge(0) + span(0) * 0.62, y: edge(10) + span(10) * 0.38 };
  const { r, c } = cell(pos);
  if (pos === 10) return { x: edge(0) + span(0) * 0.22, y: edge(10) + span(10) * 0.78 }; // just visiting
  return { x: edge(c) + span(c) / 2, y: edge(r) + span(r) / 2 };
}

function squareHtml(q, v, focus) {
  const { r, c, side } = cell(q.i);
  const corner = q.i % 10 === 0;
  const owner = q.owner ? colorById(PL.players[q.owner]?.color).hex : null;
  let inner = '';
  if (corner) {
    const ico = { 0: ICONS.go, 20: ICONS.park, 30: ICONS.police }[q.i] || '';
    if (q.i === 10) {
      inner = `<div class="mo-jail"><span>In jail</span></div><div class="mo-visit">Just visiting</div>`;
    } else {
      inner = `<div class="mo-ico">${ico}</div><div class="mo-nm">${q.i === 0 ? 'Collect $200' : esc(SHORT[q.i])}</div>`;
      if (q.i === 0) inner = `<div class="mo-go">GO</div>` + inner;
    }
  } else {
    if (q.kind === 'prop') {
      const b = q.houses === 5 ? '<b class="hotel"></b>' : '<b></b>'.repeat(q.houses);
      inner += `<div class="mo-band" style="background:${groupVar(q.group)}">${b}</div>`;
    } else {
      inner += `<div class="mo-ico">${sqIcon(q)}</div>`;
    }
    inner += `<div class="mo-nm">${esc(SHORT[q.i])}</div>`;
    if (q.kind === 'tax') inner += `<div class="mo-pr">pay ${money(q.price)}</div>`;
    else if (q.price) inner += `<div class="mo-pr">${money(q.price)}</div>`;
  }
  const style = `grid-row:${r + 1};grid-column:${c + 1};${owner ? `--own:${owner};` : ''}`;
  return `<div class="mo-sq ${corner ? 'corner' : side} ${owner ? 'owned' : ''} ${q.mortgaged ? 'mort' : ''} ${focus === q.i ? 'focus' : ''}"
    data-sq="${q.i}" style="${style}">${inner}</div>`;
}

// Module state for the main screen: the latest view and the animation in flight.
const PL = { players: {} };
const tv = { el: null, v: null, seen: -1, anim: null, shown: null, raf: 0, keys: null };

function tvName(pid) { return esc(PL.players[pid]?.name || '?'); }
function tvColor(pid) { return colorById(PL.players[pid]?.color).hex; }

/** What the board shows `t` ms into the animation. */
function displayAt(now) {
  const v = tv.v;
  const a = tv.anim;
  if (!a) return { pos: finalPos(v), dice: v.dice, rolling: false, card: null, banner: null, hop: null };
  const t = now - a.start;
  const pos = { ...a.base };
  let dice = a.dice, rolling = false, card = null, banner = null, hop = null;
  for (const s of a.steps) {
    if (s.t0 > t) break;
    const k = t - s.t0, live = k < s.dur, e = s.e;
    switch (e.t) {
      case 'roll': dice = e.dice; rolling = k < 750; break;
      case 'move': {
        const n = Math.min(Math.abs(e.steps), Math.floor(k / STEP) + 1);
        pos[e.pid] = mod40(e.from + Math.sign(e.steps) * n);
        if (live) hop = e.pid;
        break;
      }
      case 'go': if (t - s.t0 < 1400) banner = { k, cls: 'good small', html: `${tvName(e.pid)} passes GO <b>+$200</b>` }; break;
      case 'jail': pos[e.pid] = 'jail'; if (live) banner = { k, cls: 'jail', html: `${tvName(e.pid)} goes to <b>Jail!</b>` }; break;
      case 'free': pos[e.pid] = 10; if (live) banner = { k, cls: 'good small', html: `${tvName(e.pid)} is out of Jail` }; break;
      case 'card': if (live) card = { ...e, k }; break;
      case 'pay':
        if (live) {
          const to = e.to ? tvName(e.to) : 'the bank';
          const big = e.to && e.amount >= 100;
          banner = { k, cls: `pay ${big ? 'big' : ''}`, html: `<span>${tvName(e.from)} pays ${to}</span><b>${money(e.amount)}</b><small>${esc(e.why)}</small>` };
        }
        break;
      case 'buy': if (live) banner = { k, cls: 'good', html: `${tvName(e.pid)} buys <b>${esc(v.squares[e.sq].name)}</b>` }; break;
      case 'auction':
        if (live) {
          const bids = e.bids.slice().sort((x, y) => y[1] - x[1]).map(([p, b]) =>
            `<span class="${p === e.winner ? 'win' : ''}"><i style="background:${tvColor(p)}"></i>${tvName(p)} ${b ? money(b) : 'pass'}</span>`).join('');
          banner = {
            k,
            cls: 'auction',
            html: `<small>Sealed bids for ${esc(v.squares[e.sq].name)}</small>
              <b>${e.winner ? `${tvName(e.winner)} wins at ${money(e.price)}` : 'No bids: stays with the bank'}</b><div class="mo-bids">${bids}</div>`,
          };
        }
        break;
      case 'trade': if (live) banner = { k, cls: 'good', html: `<small>Deal done</small><span>${esc(e.text)}</span>` }; break;
      case 'bankrupt':
        pos[e.pid] = null;
        if (live) banner = { k, cls: 'bust', html: `<b>${tvName(e.pid)} is bankrupt!</b><small>${e.to ? `Everything goes to ${tvName(e.to)}` : 'Everything goes back to the bank'}</small>` };
        break;
      default: break;
    }
  }
  if (banner) banner.still = banner.k > 80; // a redraw must not pop it again
  return { pos, dice, rolling, card, banner, hop, done: t >= a.total };
}

const TV_SOUND = { roll: 'dice', card: 'card', bankrupt: 'lose', buy: 'tick', auction: 'tick', win: 'win' };
/** Each event's sound plays once, as its step starts on the board. */
function tvSounds(now) {
  const a = tv.anim;
  if (!a) return;
  const t = now - a.start;
  for (const s of a.steps) {
    if (s.t0 > t) break;
    if (s.played) continue;
    s.played = true;
    if (t - s.t0 > 600) continue; // long gone (the page was hidden)
    const e = s.e;
    const name = e.t === 'pay' ? (e.to && e.amount >= 100 ? 'alert' : null) : TV_SOUND[e.t];
    if (name) sound(name);
  }
}

function tokenHtml(v) {
  return v.players.map((p) => `<div class="mo-tok" data-pid="${esc(p.pid)}" style="--pc:${tvColor(p.pid)}">${tvName(p.pid).slice(0, 1)}</div>`).join('');
}

function placeTokens(root, pos, hop) {
  const groups = new Map();
  for (const p of tv.v.players) {
    const at = pos[p.pid];
    if (at == null) continue;
    const key = String(at);
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(p.pid);
  }
  for (const el of root.querySelectorAll('.mo-tok')) {
    const pid = el.dataset.pid;
    const at = pos[pid];
    if (at == null) { el.style.display = 'none'; continue; }
    el.style.display = '';
    const g = groups.get(String(at));
    const k = g.indexOf(pid), n = g.length;
    const { x, y } = spot(at);
    const off = n > 1 ? 1.5 : 0;
    const ang = (k / n) * Math.PI * 2 - Math.PI / 2;
    el.style.left = `${x + Math.cos(ang) * off}%`;
    el.style.top = `${y + Math.sin(ang) * off}%`;
    el.classList.toggle('hop', hop === pid);
    el.classList.toggle('cur', pid === tv.v.cur && !tv.anim);
  }
}

function centerParts(d) {
  const face = (k) => (d.rolling ? 1 + Math.floor(Math.random() * 6) : d.dice[k]);
  const dice = d.dice && d.dice[0]
    ? `<div class="mo-dice ${d.rolling ? 'rolling' : ''}">${die(face(0))}${die(face(1))}</div>`
    : `<div class="mo-dice idle">${die(5)}${die(3)}</div>`;
  let card = '';
  if (d.card) {
    const chance = d.card.deck === 'chance';
    const label = chance ? 'Chance' : 'Community Chest';
    // A negative delay resumes the flip where it was if the main screen re-renders.
    card = `<div class="mo-card ${chance ? 'chance' : 'chest'}" style="--k:-${Math.round(d.card.k)}ms"><div class="mo-card-in">
      <div class="mo-card-back">${chance ? ICONS.chance : ICONS.chest}<span>${label}</span></div>
      <div class="mo-card-face"><small>${label}</small><p>${esc(d.card.text)}</p><span>${tvName(d.card.pid)}</span></div></div></div>`;
  }
  return {
    dice,
    status: tv.anim ? '' : `<div class="mo-status">${statusLine(tv.v)}</div>`,
    card,
    banner: d.banner ? `<div class="mo-banner ${d.banner.cls}${d.banner.still ? ' still' : ''}">${d.banner.html}</div>` : '',
  };
}

const SLOTS = ['dice', 'status', 'card', 'banner'];
function slotKeys(d) {
  return {
    dice: JSON.stringify([d.dice, d.rolling ? Math.floor(performance.now() / 90) : 0]),
    status: tv.anim ? '' : JSON.stringify(tv.v.phase) + tv.v.cur,
    card: d.card ? String(d.card.n) : '',
    banner: d.banner ? d.banner.html : '',
  };
}

function centerHtml(d) {
  const parts = centerParts(d);
  tv.keys = slotKeys(d);
  return `<div class="mo-title">MONOPOLY</div>${SLOTS.map((k) => `<div class="mo-slot mo-slot-${k}">${parts[k]}</div>`).join('')}`;
}

/** Updates only the parts of the centre that changed, so animations keep running. */
function updateCenter(root, d) {
  const keys = slotKeys(d);
  let parts = null;
  for (const k of SLOTS) {
    if (tv.keys && tv.keys[k] === keys[k]) continue;
    parts = parts || centerParts(d);
    const slot = root.querySelector(`.mo-slot-${k}`);
    if (slot) slot.innerHTML = parts[k];
  }
  tv.keys = keys;
}

function statusLine(v) {
  const ph = v.phase;
  const cur = tvName(v.cur);
  const p = v.players.find((x) => x.pid === v.cur);
  switch (ph.t) {
    case 'roll':
      return ph.jail ? `<b>${cur}</b> is in Jail · roll for doubles or pay ${money(50)}`
        : `<b>${cur}</b>${v.again ? ' rolled doubles and' : ''} taps to roll`;
    case 'buy': { const q = v.squares[ph.sq]; return `<b>${cur}</b> → ${esc(q.name)}<small>Unowned · ${money(q.price)}</small>`; }
    case 'auction': { const q = v.squares[ph.sq]; return `Auction · <b>${esc(q.name)}</b><small>${ph.done.length} of ${v.players.filter((x) => !x.bankrupt).length} sealed bids in</small>`; }
    case 'debt': return `<b>${tvName(ph.from)}</b> owes ${money(ph.amount)}<small>${esc(ph.why)} · to ${ph.to ? tvName(ph.to) : 'the bank'}</small>`;
    case 'after': return `<b>${cur}</b> on ${esc(v.squares[p.pos].name)}<small>building, trading or ending the turn</small>`;
    case 'offer': return `<b>${tvName(ph.from)}</b> is negotiating with <b>${tvName(ph.to)}</b>…`;
    case 'over': return `<b>${tvName(ph.winner)}</b> wins the game!`;
    default: return '';
  }
}

function sideHtml(v) {
  const ph = v.phase;
  const rows = v.players.map((p) => {
    const tags = [];
    if (p.bankrupt) tags.push('bankrupt');
    else {
      tags.push(`${p.deeds} deed${p.deeds === 1 ? '' : 's'}`);
      if (p.jail) tags.push('in jail');
      if (p.cards) tags.push(`${p.cards} jail card${p.cards > 1 ? 's' : ''}`);
    }
    let state = '';
    if (ph.t === 'auction' && !p.bankrupt) state = ph.done.includes(p.pid) ? '<em class="ok">bid in</em>' : '<em>bidding…</em>';
    else if (ph.t !== 'over' && v.waiting.includes(p.pid)) state = '<em>on the phone…</em>';
    else if (ph.t === 'over' && ph.winner === p.pid) state = '<em class="ok">winner</em>';
    return `<div class="mo-pl ${p.pid === v.cur && ph.t !== 'over' ? 'cur' : ''} ${p.bankrupt ? 'out' : ''}" style="--pc:${tvColor(p.pid)}">
      <span class="mo-dot">${tvName(p.pid).slice(0, 1)}</span>
      <div class="mo-pl-n"><b>${tvName(p.pid)}${PL.players[p.pid]?.bot ? ' <span title="Bot">🤖</span>' : ''}</b><small>${tags.join(' · ')}</small></div>
      ${state}<span class="mo-cash">${p.bankrupt ? '—' : money(p.cash)}</span></div>`;
  }).join('');
  const log = v.log.slice(-4).reverse().map((l, k) => `<li class="${k ? '' : 'new'}">${esc(l)}</li>`).join('');
  const over = ph.t === 'over'
    ? `<div class="mo-over" style="--pc:${tvColor(ph.winner)}"><small>Game over</small><b>${tvName(ph.winner)} wins!</b><span>Tap New game on a phone to play again.</span></div>` : '';
  return `${over}<div class="mo-pls">${rows}</div>${ph.t === 'over' ? '' : tvDeed(v)}
    <div class="mo-side-h">Latest</div><ul class="mo-log">${log}</ul>
    <div class="mo-bank">Bank · ${v.house_supply} houses · ${v.hotel_supply} hotels · round ${v.turn}</div>`;
}

/** The deed in play: the one for sale, or the one the current player stands on. */
function tvDeed(v) {
  const ph = v.phase;
  const cur = v.players.find((p) => p.pid === v.cur);
  const i = ph.t === 'buy' || ph.t === 'auction' ? ph.sq : cur && !cur.jail ? cur.pos : null;
  const q = i == null ? null : v.squares[i];
  if (!q || !['prop', 'rail', 'util'].includes(q.kind)) return '';
  let line;
  if (q.kind === 'prop') {
    line = q.rent.map((r, h) => `<span class="${q.owner && (h === q.houses) ? 'on' : ''}">${h === 0 ? 'rent' : h === 5 ? 'hotel' : `${h}h`} ${money(r)}</span>`).join('');
  } else if (q.kind === 'rail') {
    line = [25, 50, 100, 200].map((r, k) => `<span>${k + 1} RR ${money(r)}</span>`).join('');
  } else {
    line = '<span>4× dice</span><span>both: 10× dice</span>';
  }
  const who = q.owner ? `<i style="background:${tvColor(q.owner)}"></i>${tvName(q.owner)}${q.mortgaged ? ' · mortgaged' : ` · rent ${q.kind === 'util' ? 'by dice' : money(q.now)}`}` : `For sale · ${money(q.price)}`;
  const head = q.kind === 'prop' ? `style="background:${groupVar(q.group)}"` : '';
  return `<div class="mo-tvdeed"><div class="mo-deed-h ${q.kind} g${q.group}" ${head}>${q.kind === 'prop' ? '' : `<span class="mo-deed-ico">${sqIcon(q)}</span>`}<b>${esc(q.name)}</b><small>${money(q.price)}</small></div>
    <div class="mo-tvdeed-b"><div class="mo-tvdeed-own">${who}</div><div class="mo-rents">${line}</div></div></div>`;
}

function renderTV(el, v, { players }) {
  useGameCss('monopoly');
  PL.players = players;
  const now = performance.now();
  const n = lastN(v);
  if (tv.seen < 0 || n < tv.seen) tv.seen = n; // fresh page or a new game: nothing to replay
  const fresh = v.events.filter((e) => e.n > tv.seen);
  if (fresh.length) {
    // Where the board is right now (the previous view, or mid-animation).
    const was = tv.v && tv.v.round === v.round ? displayAt(now) : null;
    if (tv.anim && was && !was.done) {
      // Queue behind what is already playing.
      const tl = timeline(fresh, tv.anim.total);
      tv.anim.steps.push(...tl.steps);
      tv.anim.total = tl.total;
    } else {
      const tl = timeline(fresh);
      tv.anim = { start: now, steps: tl.steps, total: tl.total, base: was ? was.pos : finalPos(v), dice: was ? was.dice : v.dice };
    }
    tv.seen = n;
  }
  tv.v = v;
  tv.el = el;
  // An animation that ran out while the page was hidden is over.
  if (tv.anim && displayAt(now).done) tv.anim = null;

  tvSounds(now);
  const d = displayAt(now);
  const focus = v.phase.t === 'buy' || v.phase.t === 'auction' ? v.phase.sq : null;
  el.innerHTML = `<div class="mo-tv">
    <div class="mo-board-wrap"><div class="mo-board">
      ${v.squares.map((q) => squareHtml(q, v, focus)).join('')}
      <div class="mo-center">${centerHtml(d)}</div>
      ${tokenHtml(v)}
    </div></div>
    <aside class="mo-side">${sideHtml(v)}</aside>
  </div>`;
  placeTokens(el, d.pos, d.hop);
  if (!tv.anim) tv.shown = d.pos;
  if (tv.anim && !tv.raf) tv.raf = requestAnimationFrame(frame);
}

function frame() {
  tv.raf = 0;
  if (!tv.anim || !tv.el) return;
  const root = tv.el;
  let d = displayAt(performance.now());
  if (d.done) {
    tv.anim = null;
    d = displayAt(performance.now());
    // Owners, houses and the focus square may have changed: redraw once.
    renderTV(root, tv.v, { players: PL.players });
    return;
  }
  tvSounds(performance.now());
  placeTokens(root, d.pos, d.hop);
  tv.shown = d.pos;
  updateCenter(root, d);
  tv.raf = requestAnimationFrame(frame);
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = {
  seen: -1, until: 0, timer: 0, buzz: null, turnKey: null, offerKey: null,
  open: null, bid: null, bidFor: null, trade: null, confirmBust: false, tab: 'deeds', last: null,
};

function deedCard(q, v) {
  const owner = q.owner ? (PL.players[q.owner]?.name || '?') : null;
  let rows = '';
  if (q.kind === 'prop') {
    rows = `<tr><td>Rent</td><td>${money(q.rent[0])}</td></tr><tr><td>With the set</td><td>${money(q.rent[0] * 2)}</td></tr>` +
      [1, 2, 3, 4].map((h) => `<tr><td>With ${h} house${h > 1 ? 's' : ''}</td><td>${money(q.rent[h])}</td></tr>`).join('') +
      `<tr><td>With a hotel</td><td>${money(q.rent[5])}</td></tr><tr class="sub"><td>Houses</td><td>${money(q.house)} each</td></tr>`;
  } else if (q.kind === 'rail') {
    rows = [25, 50, 100, 200].map((r, k) => `<tr><td>${k + 1} railroad${k ? 's' : ''} owned</td><td>${money(r)}</td></tr>`).join('');
  } else if (q.kind === 'util') {
    rows = '<tr><td>One utility owned</td><td>4× dice</td></tr><tr><td>Both owned</td><td>10× dice</td></tr>';
  }
  const head = q.kind === 'prop' ? `style="background:${groupVar(q.group)}"` : '';
  return `<div class="mo-deed"><div class="mo-deed-h ${q.kind} g${q.group}" ${head}>
      ${q.kind === 'prop' ? '' : `<span class="mo-deed-ico">${sqIcon(q)}</span>`}<b>${esc(q.name)}</b><small>${money(q.price)}</small></div>
    <table>${rows}<tr class="sub"><td>Mortgage value</td><td>${money(q.price / 2)}</td></tr></table>
    ${owner ? `<div class="mo-deed-own">Owned by ${esc(owner)}${q.mortgaged ? ' · mortgaged' : ''}</div>` : ''}</div>`;
}

function rerenderPhone() {
  const L = ui.last;
  if (L && L.el.isConnected) renderPhone(L.el, L.v, L.ctx);
}

function renderPhone(el, v, ctx) {
  useGameCss('monopoly');
  const { send, players } = ctx;
  PL.players = players;
  ui.last = { el, v, ctx };
  const root = freshRoot(el);
  if (v.spectator) {
    root.innerHTML = `<div class="mo-phone"><div class="mo-wait"><b>Watching this game</b><span class="muted">The board is on the main screen.</span></div></div>`;
    return;
  }
  const name = (pid) => esc(players[pid]?.name || '?');
  const now = performance.now();

  // Let the main screen play out the latest roll before showing the next decision.
  const n = lastN(v);
  if (ui.seen < 0 || n < ui.seen) ui.seen = n;
  const fresh = v.events.filter((e) => e.n > ui.seen);
  if (fresh.length) {
    // Your own roll rattles on your phone as it lands on the main screen.
    if (ui.seen >= 0 && fresh.some((e) => e.t === 'roll' && e.pid === v.me)) sound('dice');
    ui.until = Math.max(ui.until, now) + Math.min(timeline(fresh).total, 9000);
    ui.seen = n;
    ui.bid = null;
  }
  const busy = now < ui.until;
  clearTimeout(ui.timer);
  if (busy) ui.timer = setTimeout(rerenderPhone, ui.until - now + 30);

  // Vibrate on big moments (timed to land with the main screen), on your turn, on offers.
  if (ui.buzz != null && v.buzz > ui.buzz) setTimeout(() => vibrate([120, 60, 240]), Math.max(0, ui.until - now - 900));
  ui.buzz = v.buzz;
  const o = v.opts;
  const turnKey = o.roll ? `roll${v.turn}${v.cur}${n}` : null;
  if (turnKey && ui.turnKey !== turnKey && !busy) { vibrate(40); ui.turnKey = turnKey; }
  const offerKey = v.offer && o.accept ? v.offer.text : null;
  if (offerKey && ui.offerKey !== offerKey) vibrate([50, 40, 50]);
  ui.offerKey = offerKey;
  if (!o.propose) ui.trade = null;
  // Game over: a fanfare or a sigh, once.
  const overKey = v.phase.t === 'over' ? `${v.round}` : null;
  if (ui.overKey === undefined) ui.overKey = overKey; // nothing to celebrate on a fresh page
  if (overKey && ui.overKey !== overKey && !busy) {
    ui.overKey = overKey;
    sound(v.phase.winner === v.me ? 'win' : 'lose');
  }

  const me = v.players.find((p) => p.pid === v.me);
  const here = v.squares[me.pos];
  const wallet = `<div class="mo-wallet">
    <div><small>Cash</small><b class="mo-money">${money(v.cash)}</b></div>
    <div class="mo-wallet-r"><small>${me.bankrupt ? 'Bankrupt' : me.jail ? 'In Jail' : `On ${esc(here.name)}`}</small>
      ${v.cards ? `<span class="mo-chip">Jail card ×${v.cards}</span>` : ''}<span class="mo-chip">${v.deeds.length} deed${v.deeds.length === 1 ? '' : 's'}</span></div></div>`;

  const panel = busy ? busyPanel(v, name) : myRoll(v, name) + decisionPanel(v, name);
  const below = ui.trade ? tradePanel(v, name) : deedsPanel(v);

  root.innerHTML = `<div class="mo-phone">${wallet}${panel}${below}</div>`;
  bindPhone(root, v, send);
}

function busyPanel(v, name) {
  const roll = [...v.events].reverse().find((e) => e.t === 'roll');
  const dice = roll ? `<div class="mo-dice small">${die(roll.dice[0])}${die(roll.dice[1])}</div>` : '';
  return `<div class="mo-panel busy">${dice}<b>Watch the main screen</b><span class="muted">${roll ? `${name(roll.pid)} rolled ${roll.dice[0] + roll.dice[1]}` : 'Something is happening…'}</span></div>`;
}

/** What your latest roll did: where you landed, what you paid or collected.
 *  It stays on your phone until your next roll. */
function myRoll(v, name) {
  let k = -1;
  for (let i = v.events.length - 1; i >= 0; i--) if (v.events[i].t === 'roll' && v.events[i].pid === v.me) { k = i; break; }
  if (k < 0) return '';
  const roll = v.events[k];
  const lines = [];
  let land = null;
  for (const e of v.events.slice(k + 1)) {
    if (e.t === 'roll') break; // the next roll (yours again on doubles, or theirs)
    switch (e.t) {
      case 'move': if (e.pid === v.me) land = e.to; break;
      case 'go': if (e.pid === v.me) lines.push('<li class="good">Passed GO · <b>+$200</b></li>'); break;
      case 'jail': if (e.pid === v.me) { land = null; lines.push('<li class="bad">Sent to <b>Jail</b></li>'); } break;
      case 'free': if (e.pid === v.me) lines.push('<li class="good">Out of Jail</li>'); break;
      case 'card': if (e.pid === v.me) lines.push(`<li><small>${e.deck === 'chance' ? 'Chance' : 'Community Chest'}</small> ${esc(e.text)}</li>`); break;
      case 'pay':
        if (e.from === v.me) lines.push(`<li class="bad">Paid ${e.to ? name(e.to) : 'the bank'} <b>${money(e.amount)}</b> <small>${esc(e.why)}</small></li>`);
        else if (e.to === v.me) lines.push(`<li class="good">Collected <b>${money(e.amount)}</b> from ${name(e.from)} <small>${esc(e.why)}</small></li>`);
        break;
      case 'buy': if (e.pid === v.me) lines.push(`<li class="good">Bought <b>${esc(v.squares[e.sq].name)}</b> for ${money(e.price)}</li>`); break;
      case 'auction':
        if (e.winner === v.me) lines.push(`<li class="good">Won the auction for <b>${esc(v.squares[e.sq].name)}</b> at ${money(e.price)}</li>`);
        else lines.push(`<li>${esc(v.squares[e.sq].name)} went to ${e.winner ? `${name(e.winner)} at ${money(e.price)}` : 'nobody'}</li>`);
        break;
      case 'bankrupt': if (e.pid === v.me) lines.push('<li class="bad"><b>Bankrupt</b></li>'); break;
      default: break;
    }
  }
  if (land != null) lines.unshift(`<li>Landed on <b>${esc(v.squares[land].name)}</b></li>`);
  const [a, b] = roll.dice;
  return `<div class="mo-myroll"><div class="mo-dice small">${die(a)}${die(b)}</div>
    <div><small>Your roll · ${a + b}${a === b ? ' · doubles' : ''}</small><ul>${lines.join('') || `<li class="muted">${v.players.find((p) => p.pid === v.me)?.jail ? 'No doubles: still in Jail' : 'Nothing happened'}</li>`}</ul></div></div>`;
}

function decisionPanel(v, name) {
  const o = v.opts, ph = v.phase;
  const me = v.players.find((p) => p.pid === v.me);
  if (ph.t === 'over') {
    const won = ph.winner === v.me;
    return `<div class="mo-panel ${won ? 'win' : ''}"><h2>${won ? 'You win!' : `${name(ph.winner)} wins`}</h2>
      <span class="muted">${won ? 'Everyone else went bankrupt.' : 'Better luck next game.'}</span>
      <button class="btn primary mo-big" data-a="rematch">New game</button></div>`;
  }
  if (me.bankrupt) return `<div class="mo-panel"><h2>You're bankrupt</h2><span class="muted">Watch the rest of the game on the main screen.</span></div>`;

  if (o.pay) {
    const p = o.pay;
    const to = p.to ? name(p.to) : 'the bank';
    const bust = ui.confirmBust
      ? `<button class="btn mo-danger" data-a="bankrupt">Yes, I'm bankrupt</button><button class="btn" data-a="nobust">Keep playing</button>`
      : `<button class="btn mo-ghost-danger" data-a="askbust">Declare bankruptcy</button>`;
    return `<div class="mo-panel debt"><small>You owe ${to}</small><b class="mo-money big">${money(p.amount)}</b>
      <span class="muted">${esc(p.why)} · you have ${money(v.cash)}</span>
      ${p.can_pay ? `<button class="btn primary mo-big" data-a="pay">Pay ${money(p.amount)}</button>`
        : p.can_raise ? `<button class="btn primary mo-big" data-a="raise">Sell &amp; mortgage, then pay</button><span class="muted small">Or sell and mortgage yourself below.</span>`
          : '<span class="mo-warn">Even selling everything won\'t cover it.</span>'}
      <div class="mo-row">${bust}</div></div>`;
  }
  if (o.accept || (v.offer && o.reject)) {
    const f = v.offer;
    const mine = f.to === v.me;
    const list = (sqs, cash) => [...sqs.map((i) => `<li><i style="background:${groupVar(v.squares[i].group)}"></i>${esc(v.squares[i].name)}</li>`),
      cash ? `<li><i class="cash"></i>${money(cash)}</li>` : ''].join('') || '<li class="muted">nothing</li>';
    const youGet = mine ? list(f.give, f.give_cash) : list(f.get, f.get_cash);
    const youGive = mine ? list(f.get, f.get_cash) : list(f.give, f.give_cash);
    return `<div class="mo-panel offer"><small>${mine ? `Private offer from ${name(f.from)}` : `Your offer to ${name(f.to)}`}</small>
      <div class="mo-swap"><div><h4>You get</h4><ul>${youGet}</ul></div><div><h4>You give</h4><ul>${youGive}</ul></div></div>
      <div class="mo-row">${mine ? '<button class="btn primary" data-a="accept">Accept</button><button class="btn" data-a="reject">Decline</button>'
        : `<span class="muted">Waiting for ${name(f.to)}…</span><button class="btn" data-a="reject">Withdraw</button>`}</div></div>`;
  }
  if (o.bid != null) {
    const q = v.squares[ph.sq];
    if (ui.bidFor !== ph.sq || ui.bid == null) { ui.bidFor = ph.sq; ui.bid = Math.min(o.bid, Math.round((q.price * 0.5) / 10) * 10); }
    const b = ui.bid;
    return `<div class="mo-panel"><small>Sealed-bid auction · nobody sees your bid</small>${deedCard(q, v)}
      <div class="mo-bid"><button class="btn" data-bid="-50">−50</button><button class="btn" data-bid="-10">−10</button>
        <b class="mo-money">${money(b)}</b><button class="btn" data-bid="10">+10</button><button class="btn" data-bid="50">+50</button></div>
      <div class="mo-row"><button class="btn primary" data-a="bid" ${b > 0 ? '' : 'disabled'}>Bid ${money(b)}</button><button class="btn" data-a="pass">Pass</button></div>
      <span class="muted small">You can bid up to ${money(o.bid)}.</span></div>`;
  }
  if (o.my_bid != null) {
    const q = v.squares[ph.sq];
    return `<div class="mo-panel"><small>Auction · ${esc(q.name)}</small><b>${o.my_bid ? `Your sealed bid: ${money(o.my_bid)}` : 'You passed'}</b>
      <span class="muted">Waiting for ${ph.done.length === v.players.filter((p) => !p.bankrupt).length ? 'the result' : 'the other bids'}…</span></div>`;
  }
  if (o.buy) {
    const q = v.squares[o.buy.sq];
    return `<div class="mo-panel"><h2>Buy ${esc(q.name)}?</h2>${deedCard(q, v)}
      <div class="mo-row"><button class="btn primary" data-a="buy" ${o.buy.afford ? '' : 'disabled'}>Buy ${money(o.buy.price)}</button><button class="btn" data-a="decline">Auction</button></div>
      ${o.buy.afford ? '' : '<span class="muted small">Not enough cash: mortgage something below, or send it to auction.</span>'}</div>`;
  }
  if (o.roll) {
    const jail = me.jail;
    return `<div class="mo-panel roll">
      ${jail ? `<small>In Jail · try ${me.jail_turns + 1} of 3</small>` : `<small>${v.again ? 'Doubles! Roll again' : 'Your turn'}</small>`}
      <button class="mo-roll" data-a="roll" aria-label="Roll the dice">${die(Math.max(1, v.dice[0] || 5))}${die(Math.max(1, v.dice[1] || 3))}<span>${jail ? 'Roll for doubles' : 'Tap to roll'}</span></button>
      ${jail ? `<div class="mo-row">${o.bail ? '<button class="btn" data-a="bail">Pay $50</button>' : ''}${o.card ? '<button class="btn" data-a="card">Use jail card</button>' : ''}</div>` : ''}
      ${o.propose ? '<button class="link" data-a="trade">Propose a trade</button>' : ''}</div>`;
  }
  if (o.end) {
    return `<div class="mo-panel"><small>Your turn · on ${esc(v.squares[me.pos].name)}</small>
      <span class="muted">Build, mortgage or trade below, then</span>
      <button class="btn primary mo-big" data-a="end">End turn</button>
      ${o.propose ? '<button class="link" data-a="trade">Propose a trade</button>' : ''}</div>`;
  }
  // Someone else's move.
  let what;
  switch (ph.t) {
    case 'roll': what = `${name(v.cur)} is rolling…`; break;
    case 'buy': what = `${name(v.cur)} is deciding on ${esc(v.squares[ph.sq].name)}`; break;
    case 'debt': what = `${name(ph.from)} is raising ${money(ph.amount)}`; break;
    case 'offer': what = `${name(ph.from)} is negotiating with ${name(ph.to)}…`; break;
    default: what = `${name(v.cur)}'s turn`;
  }
  return `<div class="mo-panel wait"><b>${what}</b><span class="muted">Look at the main screen</span></div>`;
}

function deedsPanel(v) {
  const deeds = v.deeds;
  if (!deeds.length) return `<div class="mo-sec"><div class="mo-sec-h">Your deeds</div><p class="muted small">No deeds yet. Land on one and buy it.</p></div>`;
  const rows = deeds.map((d) => {
    const q = v.squares[d.sq];
    const st = [q.mortgaged ? 'mortgaged' : '', q.houses === 5 ? 'hotel' : q.houses ? `${q.houses} house${q.houses > 1 ? 's' : ''}` : '', d.full_set && q.kind === 'prop' ? 'full set' : '']
      .filter(Boolean).join(' · ');
    const open = ui.open === d.sq;
    const btns = [
      d.build != null ? `<button class="btn primary" data-m="build" data-sq="${d.sq}">${q.houses === 4 ? 'Hotel' : 'House'} ${money(d.build)}</button>` : '',
      d.sell != null ? `<button class="btn" data-m="sell" data-sq="${d.sq}">Sell +${money(d.sell)}</button>` : '',
      d.mortgage != null ? `<button class="btn" data-m="mortgage" data-sq="${d.sq}">Mortgage +${money(d.mortgage)}</button>` : '',
      d.unmortgage != null ? `<button class="btn" data-m="unmortgage" data-sq="${d.sq}" ${v.cash >= d.unmortgage ? '' : 'disabled'}>Lift −${money(d.unmortgage)}</button>` : '',
    ].join('');
    const can = d.build != null || d.sell != null || d.mortgage != null || d.unmortgage != null;
    const houses = q.kind === 'prop' && q.houses ? `<span class="mo-hs">${q.houses === 5 ? '<b class="hotel"></b>' : '<b></b>'.repeat(q.houses)}</span>` : '';
    return `<div class="mo-dr ${q.mortgaged ? 'mort' : ''} ${open ? 'open' : ''}" data-open="${d.sq}">
      <i class="mo-chip-c" style="background:${groupVar(q.group)}"></i>
      <div class="mo-dr-n"><b>${esc(q.name)}</b><small>${st || (q.kind === 'prop' ? 'rent ' + money(q.now) : q.kind === 'rail' ? 'rent ' + money(q.now) : 'utility')}</small></div>
      ${houses}${can ? '<span class="mo-more">⋯</span>' : ''}</div>
      ${open ? `<div class="mo-dr-acts">${btns || '<span class="muted small">Nothing to do with this deed right now.</span>'}</div>` : ''}`;
  }).join('');
  return `<div class="mo-sec"><div class="mo-sec-h">Your deeds <span class="muted">· tap to build or mortgage</span></div>${rows}</div>`;
}

function tradePanel(v, name) {
  const t = ui.trade;
  const others = v.players.filter((p) => p.pid !== v.me && !p.bankrupt);
  if (!others.some((p) => p.pid === t.to)) t.to = others[0]?.pid;
  const them = v.players.find((p) => p.pid === t.to);
  const list = (pid, set, side) => {
    const qs = v.squares.filter((q) => q.owner === pid && q.tradeable);
    if (!qs.length) return '<p class="muted small">Nothing tradeable.</p>';
    return qs.map((q) => `<button class="mo-tg ${set.has(q.i) ? 'on' : ''}" data-tg="${side}" data-sq="${q.i}">
      <i style="background:${groupVar(q.group)}"></i>${esc(q.name)}${q.mortgaged ? ' <small>(mortgaged)</small>' : ''}</button>`).join('');
  };
  const stepper = (side, val, max) => `<div class="mo-cashstep"><button class="btn" data-tc="${side}" data-d="-50">−50</button>
    <b>${money(val)}</b><button class="btn" data-tc="${side}" data-d="50">+50</button><small>max ${money(max)}</small></div>`;
  const ok = (t.give.size || t.get.size) && t.giveCash <= v.cash && t.getCash <= (them?.cash || 0);
  return `<div class="mo-sec trade"><div class="mo-sec-h">Propose a trade <button class="link" data-a="untrade">Cancel</button></div>
    <div class="mo-who">${others.map((p) => `<button class="mo-whob ${p.pid === t.to ? 'on' : ''}" data-to="${esc(p.pid)}" style="--pc:${colorById(PL.players[p.pid]?.color).hex}">${name(p.pid)}</button>`).join('')}</div>
    <h4>You give</h4>${list(v.me, t.give, 'give')}${stepper('give', t.giveCash, v.cash)}
    <h4>You get from ${name(t.to)}</h4>${list(t.to, t.get, 'get')}${stepper('get', t.getCash, them?.cash || 0)}
    <button class="btn primary mo-big" data-a="propose" ${ok ? '' : 'disabled'}>Send private offer</button></div>`;
}

function bindPhone(root, v, sendRaw) {
  // One action per state: a double tap must not roll twice.
  const send = (m) => {
    if (root.dataset.sent) return;
    root.dataset.sent = '1';
    root.classList.add('mo-sent');
    sendRaw(m);
  };
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a;
    switch (a) {
      case 'roll': case 'bail': case 'card': case 'buy': case 'decline': case 'pay': case 'raise':
      case 'end': case 'accept': case 'reject': case 'rematch':
        ui.confirmBust = false; send({ type: a }); break;
      case 'bid': send({ type: 'bid', amount: ui.bid }); break;
      case 'pass': send({ type: 'bid', amount: 0 }); break;
      case 'askbust': ui.confirmBust = true; rerenderPhone(); break;
      case 'nobust': ui.confirmBust = false; rerenderPhone(); break;
      case 'bankrupt': ui.confirmBust = false; send({ type: 'bankrupt' }); break;
      case 'trade': ui.trade = { to: null, give: new Set(), get: new Set(), giveCash: 0, getCash: 0 }; rerenderPhone(); break;
      case 'untrade': ui.trade = null; rerenderPhone(); break;
      case 'propose': {
        const t = ui.trade;
        send({ type: 'propose', to: t.to, give: [...t.give], get: [...t.get], give_cash: t.giveCash, get_cash: t.getCash });
        ui.trade = null;
        break;
      }
      default: break;
    }
  });
  onTap(root, '[data-bid]', (b) => {
    ui.bid = Math.max(0, Math.min(v.opts.bid ?? 0, (ui.bid || 0) + +b.dataset.bid));
    rerenderPhone();
  });
  onTap(root, '[data-open]', (r) => { const sq = +r.dataset.open; ui.open = ui.open === sq ? null : sq; rerenderPhone(); });
  onTap(root, '[data-m]', (b) => send({ type: b.dataset.m, sq: +b.dataset.sq }));
  onTap(root, '[data-to]', (b) => { ui.trade.to = b.dataset.to; ui.trade.get.clear(); ui.trade.getCash = 0; rerenderPhone(); });
  onTap(root, '[data-tg]', (b) => {
    const set = ui.trade[b.dataset.tg];
    const sq = +b.dataset.sq;
    if (set.has(sq)) set.delete(sq); else set.add(sq);
    rerenderPhone();
  });
  onTap(root, '[data-tc]', (b) => {
    const t = ui.trade;
    const them = v.players.find((p) => p.pid === t.to);
    const k = b.dataset.tc === 'give' ? 'giveCash' : 'getCash';
    const max = b.dataset.tc === 'give' ? v.cash : (them?.cash || 0);
    t[k] = Math.max(0, Math.min(max, t[k] + +b.dataset.d));
    rerenderPhone();
  });
}

export default {
  id: 'monopoly',
  name: 'Monopoly',
  blurb: 'Your phone is the dice and your wallet. Deals are whispered phone to phone.',
  players: [2, 6],
  renderTV,
  renderPhone,
};
