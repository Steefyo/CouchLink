// Horse Race renderers. The rules live in rust/games/horse-race (wasm).
// The main screen is the racetrack: eleven lanes, 2 to 12, as long as the dice odds,
// the pot, the scratch board and every player's chips and ticket count. The
// phone is the dice and your secret tickets: tap to roll, the dice tumble on
// both screens, then a horse gallops a step, gets scratched, or the roller's
// coins drop into the pot. A win is a photo finish; the holders of the
// winning horse's tickets get a buzz and a fanfare.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

// Silks and coats for horses 2..12.
const SILK = {
  2: '#E0454B', 3: '#2F6FEB', 4: '#E8B32A', 5: '#2E9E5B', 6: '#8B5CF6', 7: '#E8742A',
  8: '#E0569B', 9: '#14A3A8', 10: '#A0522D', 11: '#5C6B7A', 12: '#9CC23A',
};
const SILK_INK = { 4: '#2A2108', 12: '#1E2A08' };
const COAT = {
  2: ['#8B5A2B', '#5E3A1A'], 3: ['#B9B4AD', '#8E8984'], 4: ['#3A3230', '#221C1B'], 5: ['#B5652B', '#7F4219'],
  6: ['#D9B36A', '#A88444'], 7: ['#5E3A22', '#3C2414'], 8: ['#8B5A2B', '#5E3A1A'], 9: ['#3A3230', '#221C1B'],
  10: ['#B9B4AD', '#8E8984'], 11: ['#B5652B', '#7F4219'], 12: ['#5E3A22', '#3C2414'],
};
const RANK = (h) => (h === 11 ? 'J' : h === 12 ? 'Q' : String(h));
const SUITS = ['♠', '♥', '♦', '♣'];
const ORD = ['', '1st', '2nd', '3rd', '4th'];

// Timeline of one event on the main screen (ms after it arrives). Phones use the same
// numbers so they know when the table is free again.
const T = { tumble: 800, gallop: 650, settle: 400, scratch: 1300, pay: 1300, photo: 4200, deal: 1500 };

function times(e) {
  if (e.type === 'deal') return { end: T.deal };
  let end = T.tumble;
  const t = { effect: T.tumble };
  if (e.effect === 'step') {
    end += T.gallop;
    if (e.win) { t.photo = end; t.payout = end + 1700; end += T.photo; } else end += T.settle;
  } else if (e.effect === 'scratch') end += T.scratch;
  else end += T.pay;
  // The pot shows the new chips once the coins have landed.
  t.land = e.effect === 'pay' ? T.tumble + 700 : 0;
  t.end = end;
  return t;
}
const duration = (e) => times(e).end;

const PIPS = { 1: [4], 2: [0, 8], 3: [0, 4, 8], 4: [0, 2, 6, 8], 5: [0, 2, 4, 6, 8], 6: [0, 2, 3, 5, 6, 8] };
function dieFace(n) {
  const on = new Set(PIPS[n] || []);
  let h = '';
  for (let i = 0; i < 9; i++) h += `<i class="${on.has(i) ? 'on' : ''}"></i>`;
  return h;
}
// A tumbling die cycles through three faces in CSS alone.
const TUMBLE = [[3, 5, 1], [6, 2, 4]];
const dieHTML = (n, cls = '', k = 0) => (cls === 'tumble'
  ? `<div class="hr-die tumble">${TUMBLE[k % 2].map((f) => `<span class="face">${dieFace(f)}</span>`).join('')}</div>`
  : `<div class="hr-die ${cls}">${n ? dieFace(n) : '<b>?</b>'}</div>`);
const diceHTML = (d, cls = '') => `<div class="hr-dice">${dieHTML(d?.[0], cls, 0)}${dieHTML(d?.[1], cls, 1)}</div>`;

const silkBadge = (h, cls = '') => `<span class="hr-silk ${cls}" style="--silk:${SILK[h]};--silk-ink:${SILK_INK[h] || '#fff'}">${h}</span>`;

// A galloping horse facing right, its jockey in the horse's silks.
function horseSVG(h) {
  const [coat, far] = COAT[h], silk = SILK[h], ink = SILK_INK[h] || '#fff';
  return `<svg class="hr-steed" viewBox="0 0 100 64" aria-hidden="true">
    <ellipse class="shadow" cx="48" cy="61" rx="30" ry="2.6"/>
    <g class="legs far" stroke="${far}"><path class="leg l1" d="M58 40 L54 51 L56 60"/><path class="leg l2" d="M34 40 L38 51 L36 60"/></g>
    <path class="tail" d="M23 29 C12 26 8 34 3 43 C9 40 14 37 22 34 Z" fill="${far}"/>
    <path class="coat" fill="${coat}" d="M22 30 C22 22 34 20 46 22 L58 22 C62 14 68 8 76 5 L79 1 L80.5 6 C86 8 92 12 95 17 C96.5 20 94 22.5 91 21.5 C86 20.5 81 19.5 77 20.5 C72 24 68 30 66 36 C64 42 56 44 48 43 C38 43 28 44 24 40 C20 37 20 33 22 30 Z"/>
    <path class="mane" d="M59 21 C63 13 69 8 76 5" stroke="${far}"/>
    <g class="legs near" stroke="${coat}"><path class="leg l3" d="M63 38 L67 50 L71 59"/><path class="leg l4" d="M28 37 L22 49 L26 59"/></g>
    <circle class="eye" cx="84.5" cy="11" r="1.5"/>
    <path class="rein" d="M61 15 L84 15.5"/>
    <rect x="35" y="22" width="19" height="16" rx="2.5" fill="${silk}"/>
    <text x="44.5" y="34.2" text-anchor="middle" fill="${ink}">${h}</text>
    <path class="breeches" d="M46 21 L52 27"/>
    <path class="torso" d="M45 20 L55 10" stroke="${silk}"/>
    <path class="arm" d="M53 12 L61 15.5" stroke="${silk}"/>
    <circle cx="58" cy="6.5" r="4.6" fill="${silk}"/>
    <path class="peak" d="M58 3 L63.5 5.5"/>
  </svg>`;
}

// ------------------------------------------------------------------- TV

const tv = { seen: null, game: null, queue: [], v: null, el: null, ctx: null, timer: 0, momentK: '' };

function queueEvents(v) {
  if (tv.game !== v.game || tv.seen === null || v.seq < tv.seen) {
    tv.game = v.game; tv.seen = v.seq; tv.queue = [];
    return;
  }
  const now = performance.now();
  let at = tv.queue.length ? tv.queue[tv.queue.length - 1].end : now;
  for (const e of v.log) {
    if (e.seq <= tv.seen) continue;
    const start = Math.max(now, at);
    tv.queue.push({ e, v, start, end: start + duration(e), tm: times(e) });
    at = start + duration(e);
  }
  tv.seen = v.seq;
}

const active = (now) => tv.queue.find((q) => now >= q.start && now < q.end) || null;

/** The table as it should look now: the playing event's snapshot, rewound to the moment. */
function shown(now) {
  const q = active(now);
  if (!q) return { v: tv.v, q: null, t: 0 };
  const e = q.e, t = now - q.start, tm = q.tm;
  const v = structuredClone(q.v);
  if (e.type === 'roll') {
    const h = v.horses[e.horse - 2];
    const credit = (pid, n) => { if (v.seats[pid]) v.seats[pid].chips += n; };
    if (e.effect === 'step' && t < T.tumble) h.pos = e.pos - 1;
    if (e.effect === 'scratch' && t < T.tumble) {
      h.scratch = 0;
      v.scratched = v.scratched.filter((x) => x !== e.horse);
      v.phase = 'scratch';
    }
    if (tm.land && t < tm.land) {
      v.pot = e.pot - e.paid;
      credit(e.by, e.paid);
    }
    if (e.win && t < tm.payout) {
      v.pot = e.win.pot;
      for (const p of e.win.payouts) credit(p.pid, -p.amount);
    }
    if (e.win && t < tm.photo) v.phase = 'race';
  }
  return { v, q, t };
}

function story(s, name) {
  const { v, q, t } = s;
  if (q && q.e.type === 'deal') return { title: `Race ${q.e.race} of ${v.races}`, sub: 'Fresh tickets are dealt to every phone', dice: null };
  if (q) {
    const e = q.e;
    if (t < T.tumble) return { title: `${name(e.by)} is rolling…`, sub: 'The dice are tumbling', dice: 'tumble', by: e.by };
    const title = `${name(e.by)} rolled ${e.dice[0]} + ${e.dice[1]} = ${e.horse}`;
    let sub;
    if (e.effect === 'scratch') sub = e.rank === 4 ? `No. ${e.horse} is scratched 4th: they're off!` : `No. ${e.horse} is scratched ${ORD[e.rank]}: it costs ${e.rank} from now on`;
    else if (e.effect === 'pay') sub = e.paid < e.owed ? `No. ${e.horse} is scratched: ${name(e.by)} is broke and pays ${e.paid} of ${e.owed}` : `No. ${e.horse} is scratched: ${name(e.by)} pays ${e.paid} into the pot`;
    else if (e.win) sub = `No. ${e.horse} crosses the line!`;
    else sub = `No. ${e.horse} gallops on: ${e.pos} of ${v.horses[e.horse - 2].len}`;
    return { title, sub, dice: e.dice, by: e.by };
  }
  const last = [...v.log].reverse().find((e) => e.type === 'roll');
  if (v.phase === 'setup') return { title: 'Place your bets', sub: `${name(v.host)} picks how many races`, dice: null };
  if (v.phase === 'result') { const r = v.history.at(-1); return { title: `No. ${r.horse} won race ${r.race}`, sub: 'Tap Next race on any phone', dice: last?.dice }; }
  if (v.phase === 'over') return { title: `${v.leaders.map(name).join(' & ')} ${v.leaders.length > 1 ? 'share the win' : 'wins the day'}`, sub: `${v.races} races run`, dice: last?.dice };
  return {
    title: `${name(v.turn)}'s roll`,
    sub: v.phase === 'scratch' ? `Scratching: ${v.scratched.length} of 4 horses out` : 'Tap the dice on your phone',
    dice: last?.dice, idle: true, by: v.turn,
  };
}

/** The last few rolls that have finished playing on the main screen. */
function logHTML(v, q, name, color) {
  const playing = new Set(tv.queue.map((x) => x.e.seq));
  const done = v.log.filter((e) => e.type === 'roll' && !playing.has(e.seq)).slice(-4).reverse();
  if (!done.length) return `<div class="hr-log empty">${v.phase === 'setup' ? 'Four horses get scratched, then the rest race. Hold the winning horse’s tickets to share the pot.' : 'Every roll moves the horse with that number.'}</div>`;
  const what = (e) => (e.effect === 'scratch' ? `scratches No. ${e.horse}` : e.effect === 'pay' ? `pays ${e.paid} for No. ${e.horse}` : e.win ? `No. ${e.horse} wins!` : `No. ${e.horse} steps to ${e.pos}`);
  return `<ul class="hr-log">${done.map((e) => `<li><b style="color:${color(e.by)}">${name(e.by)}</b> ${e.horse}: ${what(e)}</li>`).join('')}</ul>`;
}

/** A CSS animation that started `ms` ago, so a redraw resumes it in place. */
const ago = (ms) => `animation-delay:${-Math.round(ms)}ms`;

function trackHTML(s) {
  const { v, q, t } = s;
  const e = q?.e;
  const lanes = v.horses.map((h) => {
    const moving = e?.type === 'roll' && e.effect === 'step' && e.horse === h.n && t >= T.tumble && t < T.tumble + T.gallop;
    const justScr = e?.type === 'roll' && e.horse === h.n && e.effect !== 'step' && t >= T.tumble;
    const lead = !h.scratch && h.pos > 0 && h.len - h.pos <= 1 && v.phase === 'race';
    const won = (v.phase === 'result' || v.phase === 'over') && v.history.at(-1)?.horse === h.n && !q;
    const togo = h.len - h.pos;
    return `<div class="hr-lane ${h.scratch ? 'scr' : ''} ${won ? 'won' : ''}" style="--len:${h.len};--silk:${SILK[h.n]}">
      <div class="hr-gate">${silkBadge(h.n)}</div>
      <div class="hr-turf">
        <div class="hr-finish"></div>
        <div class="hr-togo">${h.scratch ? '' : togo === 0 ? '🏆' : togo}</div>
        <div class="hr-horse ${moving ? 'run' : ''} ${lead ? 'close' : ''}" style="--p:${h.pos};--p0:${Math.max(0, h.pos - 1)};${moving ? ago(t - T.tumble) : ''}">${horseSVG(h.n)}${moving ? '<i class="dust"></i><i class="dust d2"></i>' : ''}</div>
        ${h.scratch ? `<div class="hr-scrtag ${justScr ? 'pop' : ''}" style="${justScr ? ago(t - T.tumble) : ''}"><span class="coin">${h.scratch}</span>Scratched ${ORD[h.scratch]} · pays ${h.scratch}</div>` : ''}
      </div>
    </div>`;
  }).join('');
  return `<div class="hr-track">${lanes}</div>`;
}

function photoHTML(s, name, color) {
  const { v, q, t } = s;
  const e = q?.e;
  let win = null, live = false, elapsed = 0;
  if (e?.win && t >= q.tm.photo) { win = e.win; live = true; elapsed = t - q.tm.photo; }
  else if (!q && (v.phase === 'result' || v.phase === 'over') && v.history.length) {
    const r = v.history.at(-1);
    win = { horse: r.horse, pot: r.pot, share: Math.floor(r.pot / 4), carry: r.pot - r.payouts.reduce((a, p) => a + p.amount, 0), payouts: r.payouts, last: v.phase === 'over' };
  }
  if (!win) return '';
  if (!q && v.phase === 'over') return overHTML(v, name, color);
  const pays = win.payouts.map((p) => `<li style="--pc:${color(p.pid)}"><i></i><b>${name(p.pid)}</b><span>${p.tickets} ticket${p.tickets > 1 ? 's' : ''}</span><em>+${p.amount}</em></li>`).join('');
  return `<div class="hr-photo ${live ? 'live' : 'still'}" style="${live ? ago(elapsed) : ''}">
    ${live ? `<div class="flash" style="${ago(elapsed)}"></div>` : ''}
    <div class="card" style="--silk:${SILK[win.horse]};${live ? ago(elapsed) : ''}">
      <div class="stamp">Photo finish</div>
      <div class="pic"><div class="line"></div>${horseSVG(win.horse)}</div>
      <div class="big">No. ${win.horse} wins!</div>
      <div class="potline">Pot of ${win.pot}: ${win.share} per ticket${win.carry ? ` · ${win.carry} carried over` : ''}</div>
      <ul class="pays">${pays || '<li class="none">Nobody holds it</li>'}</ul>
      ${!live ? `<div class="hint">${win.last ? '' : 'Tap Next race on any phone'}</div>` : ''}
    </div>
  </div>`;
}

function overHTML(v, name, color) {
  const ranked = [...v.order].sort((a, b) => v.seats[b].chips - v.seats[a].chips);
  const rows = ranked.map((p, i) => `<li class="${v.leaders.includes(p) ? 'top' : ''}" style="--pc:${color(p)}"><span class="n">${i + 1}</span><i></i><b>${name(p)}</b><em>${v.seats[p].chips} 🪙</em></li>`).join('');
  return `<div class="hr-photo still"><div class="card final">
    <div class="stamp">Final standings</div>
    <div class="big">🏆 ${v.leaders.map(name).join(' & ')}</div>
    <ul class="pays">${rows}</ul>
    <div class="hint">Tap Rematch on any phone</div>
  </div></div>`;
}

function renderTV(el, v, ctx) {
  useGameCss('horse-race');
  tv.el = el; tv.v = v; tv.ctx = ctx;
  queueEvents(v);
  draw();
}

function draw() {
  clearTimeout(tv.timer);
  const el = tv.el;
  if (!el?.isConnected) { tv.queue = []; return; }
  const now = performance.now();
  tv.queue = tv.queue.filter((q) => now < q.end);
  const { players } = tv.ctx;
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const s = shown(now);
  const { v, q, t } = s;
  const st = story(s, name);
  const e = q?.e;

  const rows = v.order.map((p) => {
    const x = v.seats[p];
    const cur = p === st.by;
    return `<div class="hr-row ${cur ? 'cur' : ''} ${v.leaders.includes(p) ? 'lead' : ''}" data-pid="${esc(p)}" style="--pc:${color(p)}">
      <i class="dot"></i><b>${name(p)}</b>
      <span class="tk" title="Tickets">🎟 ${x.tickets}</span>
      <span class="ch">${x.chips}<small>🪙</small></span>
    </div>`;
  }).join('');

  const scr = [1, 2, 3, 4].map((r) => {
    const h = v.scratched[r - 1];
    return `<div class="hr-slot ${h ? 'on' : ''}"><span class="pen">${r}<small>🪙</small></span>${h ? silkBadge(h) : '<span class="hr-silk empty">?</span>'}</div>`;
  }).join('');

  let moment = '';
  if (e?.type === 'deal') moment = `<div class="hr-moment deal" style="${ago(t)}"><div class="big">Race ${e.race} of ${v.races}</div><div class="small">${esc(v.order.map((p) => `${players[p]?.name || '?'} ${v.seats[p].tickets}`).join(' · '))} tickets</div></div>`;
  else if (e?.type === 'roll' && e.effect === 'scratch' && e.rank === 4 && t >= T.tumble) moment = `<div class="hr-moment tix" style="${ago(t - T.tumble)}"><div class="big">And they're off!</div><div class="small">Scratched tickets go back to the deck</div></div>`;

  const dice = st.dice === 'tumble' ? diceHTML([1, 1], 'tumble') : diceHTML(st.dice, st.idle ? 'idle' : q && t >= T.tumble ? 'landed' : '');
  const phaseWord = { setup: 'Before the off', scratch: 'Scratching', race: 'Racing', result: 'Race over', over: 'Game over' }[v.phase];

  el.innerHTML = `<div class="hr-tv" style="${tv.dims || ''}">
    <div class="hr-trackwrap">
      ${trackHTML(s)}
      ${moment}
      ${photoHTML(s, name, color)}
    </div>
    <aside class="hr-panel">
      <div class="hr-turn" style="--pc:${st.by ? color(st.by) : 'var(--line)'}">
        ${dice}
        <div class="hr-story"><div class="title">${st.title}</div><div class="sub">${st.sub}</div></div>
      </div>
      <div class="hr-mid">
        <div class="hr-pot"><div class="pile"><i></i><i></i><i></i></div><div><span>Pot</span><b>${v.pot}</b></div></div>
        <div class="hr-scr"><span class="cap">Scratched</span><div class="slots">${scr}</div></div>
      </div>
      <div class="hr-rows">${rows}</div>
      ${logHTML(v, q, name, color)}
      <div class="hr-foot">${v.race ? `Race ${v.race} of ${v.races}` : `${v.races} races`} · ${phaseWord} · 20 chips each</div>
    </aside>
  </div>`;
  measure(el);
  flyCoins(el, s);
  tvSounds(now);
  // Redraw at the next moment the picture changes.
  const marks = [];
  for (const x of tv.queue) for (const m of [0, T.tumble, x.tm.land, x.tm.photo, x.tm.payout, x.end - x.start]) if (m != null) marks.push(x.start + m);
  const next = marks.filter((m) => m > now + 5).sort((a, b) => a - b)[0];
  if (next) tv.timer = setTimeout(draw, next - now + 10);
}

/** Track sizes in px from the track's box (kept so redraws don't jump). */
function measure(el) {
  const wrap = el.querySelector('.hr-trackwrap');
  if (!wrap) return;
  const w = wrap.clientWidth, h = wrap.clientHeight, em = parseFloat(getComputedStyle(wrap).fontSize) || 16;
  const pad = 0.7 * em, lh = (h - 2 * pad) / 11, hw = lh * 1.5, start = hw * 0.95;
  const cell = (w - 2 * pad - 3.4 * em - 3.2 * em - start) / 17;
  const dims = `--lh:${lh.toFixed(1)}px;--hw:${hw.toFixed(1)}px;--start:${start.toFixed(1)}px;--cell:${cell.toFixed(2)}px`;
  if (dims !== tv.dims) {
    tv.dims = dims;
    el.querySelector('.hr-tv').setAttribute('style', dims);
  }
}
if (typeof window !== 'undefined') addEventListener('resize', () => { if (tv.el?.isConnected) draw(); });

/** Coins flying from players' rows into the pot while a payment plays. */
function flyCoins(el, s) {
  const { q, t } = s;
  if (!q || q.e.type !== 'roll') return;
  const e = q.e, tm = q.tm;
  const flights = [];
  if (e.effect === 'pay' && e.paid && t >= T.tumble && t < tm.land) flights.push({ pid: e.by, n: e.paid, at: T.tumble });
  if (e.win && t >= tm.photo + 900 && t < tm.payout + 600) e.win.payouts.forEach((p, i) => flights.push({ pid: p.pid, n: p.amount, at: tm.photo + 900 + i * 160, out: true }));
  if (!flights.length) return;
  const root = el.querySelector('.hr-tv').getBoundingClientRect();
  const pot = el.querySelector('.hr-pot .pile')?.getBoundingClientRect();
  if (!pot) return;
  let html = '';
  for (const f of flights) {
    const row = el.querySelector(`.hr-row[data-pid="${CSS.escape(f.pid)}"]`)?.getBoundingClientRect();
    if (!row) continue;
    const a = { x: row.right - 40 - root.left, y: row.top + row.height / 2 - root.top };
    const b = { x: pot.left + pot.width / 2 - root.left, y: pot.top + pot.height / 2 - root.top };
    const [from, to] = f.out ? [b, a] : [a, b];
    for (let k = 0; k < Math.min(f.n, 6); k++) {
      html += `<i class="hr-coin" style="--x0:${from.x}px;--y0:${from.y}px;--x1:${to.x}px;--y1:${to.y}px;${ago(t - f.at - k * 90)}"></i>`;
    }
  }
  el.querySelector('.hr-tv').insertAdjacentHTML('beforeend', html);
}

function tvSounds(now) {
  const late = (at) => now - at > 700;
  for (const q of tv.queue) {
    if (now < q.start) break;
    const e = q.e, t = now - q.start, tm = q.tm;
    if (!q.s0) { q.s0 = true; if (!late(q.start)) sound(e.type === 'deal' ? 'card' : 'dice'); }
    if (e.type !== 'roll') continue;
    if (!q.s1 && t >= T.tumble) { q.s1 = true; if (!late(q.start + T.tumble)) sound(e.effect === 'step' ? 'tick' : e.effect === 'scratch' ? 'alert' : 'lose'); }
    if (e.win && !q.s3 && t >= tm.photo) { q.s3 = true; if (!late(q.start + tm.photo)) sound('win'); }
  }
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ph = { seen: null, game: null, busyUntil: 0, tapAt: 0, replyAt: 0, landAt: 0, turnSeen: null, timer: 0, args: null };

function trackPhone(v) {
  const now = performance.now();
  if (ph.game !== v.game || ph.seen === null || v.seq < ph.seen) {
    ph.game = v.game; ph.seen = v.seq; ph.busyUntil = 0;
    return;
  }
  let at = Math.max(now, ph.busyUntil);
  for (const e of v.log) {
    if (e.seq <= ph.seen) continue;
    const lag = at - now, tm = times(e);
    if (e.type === 'roll') {
      if (e.by === v.me) { ph.landAt = at + T.tumble; ph.replyAt = now; }
      if (e.by === v.me && e.effect === 'pay' && e.paid) setTimeout(() => { vibrate(220, { silent: true }); sound('lose'); }, lag + T.tumble);
      const won = e.win?.payouts.find((p) => p.pid === v.me);
      if (won) setTimeout(() => { vibrate([120, 80, 120, 80, 450], { silent: true }); sound('win'); }, lag + tm.photo);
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

function ticketsHTML(v) {
  const by = {};
  for (const c of v.tickets) (by[(c >> 2) + 2] ||= []).push(c);
  const back = {};
  for (const c of v.returned) (back[(c >> 2) + 2] ||= []).push(c);
  const card = (c) => { const s = c & 3; return `<span class="hr-card ${s === 1 || s === 2 ? 'red' : ''}">${RANK((c >> 2) + 2)}<small>${SUITS[s]}</small></span>`; };
  const rows = [];
  for (let h = 2; h <= 12; h++) {
    const horse = v.horses[h - 2];
    if (by[h]) {
      const pct = Math.round((horse.pos / horse.len) * 100);
      rows.push(`<div class="hr-tick" style="--silk:${SILK[h]}">${silkBadge(h)}<div class="cards">${by[h].map(card).join('')}</div>
        <div class="prog"><span class="bar"><span style="width:${pct}%"></span></span><small>${horse.len - horse.pos ? `${horse.len - horse.pos} to go` : 'home!'}</small></div></div>`);
    } else if (back[h]) {
      rows.push(`<div class="hr-tick gone">${silkBadge(h)}<div class="cards">${back[h].map(card).join('')}</div>
        <div class="prog"><small>scratched ${ORD[horse.scratch]}</small></div></div>`);
    }
  }
  return rows.join('') || '<p class="muted">No tickets this race.</p>';
}

function renderPhone(el, v, ctx) {
  useGameCss('horse-race');
  ph.args = [el, v, ctx];
  const { send, players } = ctx;
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this game on the main screen.</p>'; return; }
  trackPhone(v);
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');
  const color = (pid) => colorById(players[pid]?.color).hex;
  if (v.phase === 'setup') return renderSetup(el, v, ctx);

  const now = performance.now();
  const busy = now < ph.busyUntil;
  const waitingReply = ph.tapAt > ph.replyAt && now - ph.tapAt < 2000;
  const tumbling = now < ph.landAt || waitingReply;
  const canRoll = v.can_roll && !busy && !tumbling;
  if (canRoll && ph.turnSeen !== v.seq) vibrate(40);
  ph.turnSeen = canRoll ? v.seq : null;
  const nextAt = tumbling ? Math.max(ph.landAt, waitingReply ? ph.tapAt + 2000 : 0) : busy ? ph.busyUntil : 0;
  if (nextAt) scheduleRerender(nextAt);

  const lastRoll = [...v.log].reverse().find((e) => e.type === 'roll');
  const result = v.history.at(-1);
  const showResult = (v.phase === 'result' || v.phase === 'over') && !busy;
  let head, caption, foot = '';
  if (showResult && v.phase === 'over') {
    const won = v.leaders.includes(v.me);
    head = won ? '<h2>You win the day! 🏆</h2>' : `<h2>${v.leaders.map(name).join(' & ')} ${v.leaders.length > 1 ? 'win' : 'wins'}</h2>`;
    caption = `You finish with ${v.chips} chips.`;
    foot = `<button class="btn primary" data-a="rematch">Rematch</button>${v.is_host ? '<button class="btn" data-a="settings">Change options</button>' : ''}`;
  } else if (showResult) {
    const mine = result.payouts.find((p) => p.pid === v.me);
    head = mine ? `<h2>No. ${result.horse} wins: +${mine.amount}! 🏇</h2>` : `<h2>No. ${result.horse} wins</h2>`;
    caption = mine ? `Your ${mine.tickets} ticket${mine.tickets > 1 ? 's' : ''} share the pot.` : 'No winning ticket this time.';
    foot = `<button class="btn primary" data-a="next" ${v.can_next ? '' : 'disabled'}>Next race</button>`;
  } else if (tumbling) {
    head = '<h2>Rolling…</h2>';
    caption = 'Watch the main screen';
  } else if (busy) {
    head = `<h2>${lastRoll ? `${lastRoll.by === v.me ? 'You' : name(lastRoll.by)} rolled ${lastRoll.horse}` : 'Look at the main screen'}</h2>`;
    caption = 'Watch the main screen…';
  } else if (canRoll) {
    head = '<h2>Your roll</h2>';
    caption = v.phase === 'scratch' ? `Scratching: ${v.scratched.length} of 4 out. Tap the dice.` : 'Tap the dice to roll';
  } else {
    head = `<h2>${name(v.turn)}'s roll</h2>`;
    caption = v.phase === 'scratch' ? `Scratching: ${v.scratched.length} of 4 horses out` : 'Cheer for your horses';
  }
  if (!showResult && v.phase !== 'setup') {
    foot = `<button class="btn primary" data-a="roll" ${canRoll ? '' : 'disabled'}>${canRoll ? 'Roll the dice' : busy || tumbling ? 'Watch the main screen…' : `${name(v.turn)}'s roll`}</button>`;
  }

  const dice = tumbling ? [1, 1] : canRoll ? null : lastRoll?.dice;
  const scr = v.scratched.length ? v.scratched.map((h, i) => `<span>${silkBadge(h, 'sm')}<small>${i + 1}</small></span>`).join('') : '<small>none yet</small>';
  el = freshRoot(el);
  el.innerHTML = `<div class="hr-phone" style="--pc:${color(v.me)}">
    ${head}
    <button class="hr-bigdice ${canRoll ? 'live' : ''}" data-a="${canRoll ? 'roll' : ''}" aria-label="Roll the dice">${diceHTML(dice, tumbling ? 'tumble' : canRoll ? 'ready' : '')}</button>
    <p class="hr-cap">${caption}</p>
    <div class="hr-me">
      <div><b>${v.chips}</b><span>your chips</span></div>
      <div><b>${v.pot}</b><span>pot</span></div>
      <div><b>${v.race}/${v.races}</b><span>race</span></div>
    </div>
    <div class="hr-scrline"><span class="cap">Scratched (penalty)</span>${scr}</div>
    <div class="hr-tickets"><div class="cap">Your tickets <small>secret</small></div>${ticketsHTML(v)}</div>
    <div class="foot">${foot}</div>
  </div>`;

  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'roll' && canRoll) {
      ph.tapAt = performance.now();
      vibrate(25, { silent: true });
      sound('dice');
      send({ type: 'roll' });
      rerenderPhone();
    }
    if (a === 'next' || a === 'rematch' || a === 'settings') send({ type: a });
  });
}

function renderSetup(el, v, { send, players }) {
  const host = v.is_host;
  const hostName = esc(players[v.host]?.name || 'The host');
  el = freshRoot(el);
  el.innerHTML = `<div class="hr-phone setup">
    <h2>${host ? 'How many races?' : 'Horse Race'}</h2>
    <p class="hr-cap">${host ? 'Everyone starts with 20 chips. Most chips after the last race wins.' : `${hostName} is picking the number of races.`}</p>
    <div class="hr-seg">${[3, 5, 10].map((n) => `<button class="${n === v.races ? 'on' : ''}" data-races="${n}" ${host ? '' : 'disabled'}>${n} races</button>`).join('')}</div>
    <ul class="hr-rules">
      <li>Each race you get secret tickets: cards 2 to Q, one per horse number.</li>
      <li>The first four different rolls scratch horses, with penalties of 1, 2, 3 and 4 chips.</li>
      <li>Then every roll moves that horse a step. Roll a scratched horse and you pay its penalty into the pot.</li>
      <li>First horse home: its four tickets share the pot.</li>
    </ul>
    <div class="foot">${host ? '<button class="btn primary" data-a="start">Start</button>' : `<div class="pill">${hostName} starts the game</div>`}</div>
  </div>`;
  if (!host) return;
  onTap(el, '[data-races]', (b) => send({ type: 'config', races: +b.dataset.races }));
  onTap(el, '[data-a]', () => send({ type: 'start' }));
}

export default {
  id: 'horse-race',
  name: 'Horse Race',
  blurb: 'Roll the dice, scratch four horses, race the rest. Your tickets stay secret on your phone.',
  players: [2, 8],
  // A roll plays for about two seconds on the main screen; bots wait for it.
  botDelay: 2300,
  renderTV,
  renderPhone,
};
