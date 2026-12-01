// The Game of Life renderers. The rules live in rust/games/game-of-life (wasm).
// TV: the winding life path with cars (pegs for the family), the spinner with
// its investment numbers, everyone's money and the big moments.
// Phone: your spinner (tap or flick), your money, career, house, family,
// cover, investments, your face-down action cards and every decision.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const W = 1000, H = 760;
const money = (n) => (n < 0 ? '−' : '') + '$' + Math.abs(Number(n || 0)).toLocaleString('en-US');
const signed = (n) => (n >= 0 ? '+' : '−') + '$' + Math.abs(n).toLocaleString('en-US');

const LANE_BLURB = {
  1: `Paid with student loans if needed. Then pick from three degree careers.`,
  2: `Start working sooner: pick one of two careers at the job fair.`,
  3: `Kids, a garden and steady paydays. Calm and cosy.`,
  4: `Travel, big wins and big bills. Spin your luck.`,
  5: `Small, safe steps to retirement.`,
  6: `Big gambles: fortunes made and lost.`,
};

const STOP_LABEL = { start: 'Start', jobfair: 'Job fair', graduation: 'Graduation', wedding: 'Wedding', house: 'Buy a house', retire: 'Retire' };

// Line icons (24x24, currentColor): drawn, so every screen renders them the same.
const ICON = {
  start: '<path d="M6 21V4"/><path d="M6 4h11l-2.5 4 2.5 4H6"/>',
  fork: '<path d="M12 21v-8M12 13L6 4M12 13l6-9"/>',
  kids: '<circle cx="8" cy="7" r="3"/><circle cx="17" cy="9" r="2.4"/><path d="M2.5 20c0-3.5 2.5-6 5.5-6s5.5 2.5 5.5 6M13.5 20c0-2.8 1.6-5 3.5-5s3.5 2.2 3.5 5"/>',
  baby: '<circle cx="12" cy="8" r="4.2"/><path d="M5 21c0-4 3.1-6.8 7-6.8s7 2.8 7 6.8"/>',
  card: '<rect x="5.5" y="3" width="13" height="18" rx="2"/><path d="M12 7.5l1.3 2.7 3 .4-2.2 2 .6 2.9-2.7-1.5-2.7 1.5.6-2.9-2.2-2 3-.4z" fill="currentColor" stroke="none"/>',
  shield: '<path d="M12 3l7.5 3v5.5c0 4.8-3.2 8-7.5 9.8-4.3-1.8-7.5-5-7.5-9.8V6z"/><path d="M8.5 12l2.5 2.5 4.5-5"/>',
  chart: '<path d="M3 20h18"/><path d="M5 16l5-5 3.5 3L20 7"/><path d="M15 7h5v5"/>',
  key: '<circle cx="8" cy="12" r="4.5"/><path d="M12.5 12H21M18 12v3.5M21 12v2.5"/>',
  warn: '<path d="M12 3.5L21.5 20h-19z"/><path d="M12 10v4.5M12 17.4v.2"/>',
  dice: '<rect x="4" y="4" width="16" height="16" rx="3.5"/><g fill="currentColor" stroke="none"><circle cx="8.5" cy="8.5" r="1.4"/><circle cx="15.5" cy="15.5" r="1.4"/><circle cx="12" cy="12" r="1.4"/><circle cx="15.5" cy="8.5" r="1.4"/><circle cx="8.5" cy="15.5" r="1.4"/></g>',
  raise: '<path d="M12 20V5M6 11l6-6 6 6"/>',
  job: '<rect x="3" y="7" width="18" height="13" rx="2"/><path d="M9 7V4.5h6V7M3 13h18"/>',
  cap: '<path d="M2 9.5l10-5 10 5-10 5z"/><path d="M6 11.5v5c3.5 2.3 8.5 2.3 12 0v-5M22 9.5v6"/>',
  ring: '<circle cx="12" cy="15" r="6"/><path d="M9.5 5.5l2.5 3 2.5-3L12 3z"/>',
  house: '<path d="M3 11.5l9-8 9 8"/><path d="M5.5 9.5V20h13V9.5"/><path d="M10 20v-5.5h4V20"/>',
  sun: '<circle cx="12" cy="12" r="4.2"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1L7 17M17 7l2.1-2.1"/>',
  car: '<path d="M3 16v-4l2.5-5h13l2.5 5v4z"/><circle cx="7.5" cy="17" r="2"/><circle cx="16.5" cy="17" r="2"/><path d="M5 12h14"/>',
  family: '<circle cx="8" cy="6.5" r="3"/><circle cx="16" cy="6.5" r="3"/><path d="M2.5 20c0-4 2.4-7 5.5-7s5.5 3 5.5 7M10.5 20c0-4 2.4-7 5.5-7s5.5 3 5.5 7"/>',
  bag: '<rect x="4" y="8" width="16" height="12" rx="2"/><path d="M9 8V5.5h6V8"/>',
};
const ico = (name, cls = '') => `<svg viewBox="0 0 24 24" class="gl-i ${cls}" aria-hidden="true">${ICON[name] || ''}</svg>`;

/** A space's mark: a character, or an icon name prefixed with '@'. */
function glyph(q) {
  switch (q.k) {
    case 'start': return '@start';
    case 'fork': return '@fork';
    case 'payday': return '$';
    case 'event': return q.amount >= 0 ? '+' : '−';
    case 'kids': return '@kids';
    case 'baby': return '@baby';
    case 'action': return '@card';
    case 'insure': return '@shield';
    case 'invest': return '@chart';
    case 'open': return '@key';
    case 'risk': return '@warn';
    case 'gamble': return '@dice';
    case 'raise': return '@raise';
    case 'jobfair': return '@job';
    case 'graduation': return '@cap';
    case 'wedding': return '@ring';
    case 'house': return '@house';
    case 'retire': return '@sun';
    default: return '';
  }
}

function cat(q) {
  switch (q.k) {
    case 'payday': return 'pay';
    case 'event': return q.amount >= 0 ? 'gain' : 'loss';
    case 'kids': return q.amount >= 0 ? 'gain' : 'loss';
    case 'raise': return 'gain';
    case 'baby': return 'baby';
    case 'action': return 'card';
    case 'insure': case 'invest': case 'open': return 'office';
    case 'risk': case 'gamble': return 'risk';
    case 'fork': return 'fork';
    default: return 'stop';
  }
}

function spaceText(q, R) {
  switch (q.k) {
    case 'payday': return 'Payday: collect your salary (passing counts too).';
    case 'event': return `${q.text}: ${signed(q.amount)}`;
    case 'kids': return `${q.text}: ${signed(q.amount)} per child`;
    case 'baby': return q.text;
    case 'action': return 'Draw a face-down action card.';
    case 'insure': return `Insurance office: car cover ${money(R.car_cover)}, home cover ${money(R.home_cover)}.`;
    case 'invest': return `Invest ${money(R.invest_price)} in a number: ${money(R.dividend)} whenever anyone spins it.`;
    case 'open': return 'Open house: you may buy a house.';
    case 'risk': return `${q.text}: −${money(q.amount)} unless you have ${q.cover} cover.`;
    case 'gamble': return `${q.text}: spin 6+ to win ${money(q.win)}, else lose ${money(q.lose)}.`;
    case 'raise': return `${q.text}: +${money(q.amount)} salary.`;
    default: return STOP_LABEL[q.k] || '';
  }
}

// ------------------------------------------------------------- timeline

const STEP = 230;
function evDur(e) {
  switch (e.t) {
    case 'spin': return 1500;
    case 'move': return e.path.length * STEP + 200;
    case 'route': return 900;
    case 'payday': return 1500;
    case 'money': return e.amount === 0 ? 1200 : Math.abs(e.amount) >= 20000 ? 2300 : 1800;
    case 'covered': return 1700;
    case 'loan': return 1400;
    case 'repay': return 700;
    case 'baby': return 2100;
    case 'wedding': return 2900;
    case 'career': return 2300;
    case 'house': return 2400;
    case 'sell': return 2000;
    case 'insure': return 1000;
    case 'invest': return 1100;
    case 'dividend': return 1400;
    case 'draw': return 900;
    case 'play': return 1800;
    case 'gamble': return 2300;
    case 'raise': return 1700;
    case 'retire': return 3200;
    default: return 0;
  }
}

function timeline(events, from = 0) {
  let t = from;
  const steps = events.map((e) => { const s = { e, t0: t, dur: evDur(e) }; t += s.dur; return s; });
  return { steps, total: t };
}

const lastN = (v) => (v.events.length ? v.events[v.events.length - 1].n : 0);

// --------------------------------------------------------------- shared

const PL = { players: {} };
const nm = (pid) => esc(PL.players[pid]?.name || '?');
const pc = (pid) => colorById(PL.players[pid]?.color).hex;
const isBot = (pid) => !!PL.players[pid]?.bot;

/** The spinner wheel: ten numbers, owners' colours on invested numbers. */
function wheelSvg(v, cls = '') {
  const segs = [];
  for (let k = 0; k < 10; k++) {
    const a0 = (k * 36 - 90 - 18) * Math.PI / 180, a1 = ((k + 1) * 36 - 90 - 18) * Math.PI / 180;
    const p = (a, r) => `${(50 + r * Math.cos(a)).toFixed(2)} ${(50 + r * Math.sin(a)).toFixed(2)}`;
    const am = (k * 36 - 90) * Math.PI / 180;
    const owner = v.invest?.[k];
    segs.push(`<path d="M50 50 L${p(a0, 48)} A48 48 0 0 1 ${p(a1, 48)} Z" class="gl-seg s${k % 5}"/>`);
    segs.push(`<text x="${(50 + 36 * Math.cos(am)).toFixed(2)}" y="${(50 + 36 * Math.sin(am)).toFixed(2)}" transform="rotate(${k * 36} ${(50 + 36 * Math.cos(am)).toFixed(2)} ${(50 + 36 * Math.sin(am)).toFixed(2)})" class="gl-num">${k + 1}</text>`);
    if (owner) segs.push(`<circle cx="${(50 + 22 * Math.cos(am)).toFixed(2)}" cy="${(50 + 22 * Math.sin(am)).toFixed(2)}" r="5" fill="${pc(owner)}" class="gl-inv"/>`);
  }
  return `<svg viewBox="0 0 100 100" class="gl-wheel-svg ${cls}"><circle cx="50" cy="50" r="49.5" class="gl-rim"/>${segs.join('')}<circle cx="50" cy="50" r="7" class="gl-hub"/></svg>`;
}

/** Angle that puts number `n` under the pointer at the top. */
const angleFor = (n) => -((n || 1) - 1) * 36;

function wheelHtml(v, d, cls = '') {
  // d: { value, spinning, k } — k = ms into the spin animation
  const to = angleFor(d.value);
  const style = d.spinning ? `--from:${to - 1080 - 137}deg;--to:${to}deg;animation-delay:-${Math.round(d.k)}ms` : `transform:rotate(${to}deg)`;
  return `<div class="gl-wheel ${cls}"><div class="gl-pointer"></div><div class="gl-rot ${d.spinning ? 'spin' : ''}" style="${style}">${wheelSvg(v)}</div></div>`;
}

function carSvg(p, color) {
  const pegs = [];
  const kids = p.kids || 0;
  // Seats: driver, partner, then up to five kids in the back rows.
  const seats = [[11, 9], [11, 17], [19, 9], [19, 17], [26, 9], [26, 17], [33, 13]];
  pegs.push(`<circle cx="${seats[0][0]}" cy="${seats[0][1]}" r="3.2" class="gl-peg me"/>`);
  if (p.married) pegs.push(`<circle cx="${seats[1][0]}" cy="${seats[1][1]}" r="3.2" class="gl-peg"/>`);
  for (let k = 0; k < kids; k++) pegs.push(`<circle cx="${seats[2 + k][0]}" cy="${seats[2 + k][1]}" r="2.4" class="gl-peg kid"/>`);
  return `<svg viewBox="0 0 40 26"><rect x="2" y="2" width="36" height="22" rx="8" fill="${color}" class="gl-body"/><rect x="5" y="5" width="28" height="16" rx="5" class="gl-cab"/>${pegs.join('')}</svg>`;
}

// ------------------------------------------------------------------ TV

const tv = { el: null, v: null, seen: -1, anim: null, raf: 0, keys: null };

function finalPos(v) {
  const pos = {};
  for (const p of v.players) pos[p.pid] = p.pos;
  return pos;
}

function displayAt(now) {
  const v = tv.v, a = tv.anim;
  const base = { pos: finalPos(v), spin: { value: v.spin, spinning: false, k: 0 }, banner: null, hop: null, done: true };
  if (!a) return base;
  const t = now - a.start;
  const pos = { ...a.base };
  let spin = { value: a.spin, spinning: false, k: 0 }, banner = null, hop = null;
  for (const s of a.steps) {
    if (s.t0 > t) break;
    const k = t - s.t0, live = k < s.dur, e = s.e;
    const who = e.pid ? `<i class="gl-bdot" style="background:${pc(e.pid)}"></i>${nm(e.pid)}` : '';
    switch (e.t) {
      case 'spin': spin = { value: e.value, spinning: k < 1300, k }; break;
      case 'move': {
        const n = Math.min(e.path.length, Math.floor(k / STEP) + 1);
        pos[e.pid] = e.path[n - 1];
        if (live) hop = e.pid;
        break;
      }
      case 'route': if (live) banner = { k, cls: 'small', html: `${who} takes the <b>${esc(v.lanes[e.lane])}</b> route` }; break;
      case 'payday': if (live) banner = { k, cls: 'pay', html: `<small>Payday</small><b>${signed(e.salary)}</b><span>${who}${e.interest ? ` · ${money(e.interest)} loan interest` : ''}</span>` }; break;
      case 'money':
        if (live) banner = { k, cls: e.amount > 0 ? 'good' : e.amount < 0 ? 'bad' : '', html: `<span>${esc(e.text)}</span><b>${e.amount ? signed(e.amount) : 'No kids, no bill'}</b><small>${who}</small>` };
        break;
      case 'covered': if (live) banner = { k, cls: 'good', html: `<span>${esc(e.text)}</span><b>Covered!</b><small>${who}</small>` }; break;
      case 'loan': if (live) banner = { k, cls: 'bad small', html: `${who} borrows <b>${money(e.count * v.rules.loan)}</b> from the bank` }; break;
      case 'repay': if (live) banner = { k, cls: 'small', html: `${who} repays a loan` }; break;
      case 'baby': if (live) banner = { k, cls: 'baby big', html: `<span class="gl-bemoji">${ico('baby').repeat(e.kids)}</span><b>${esc(e.text)}</b><small>${who}</small>` }; break;
      case 'wedding': if (live) banner = { k, cls: 'wed big', html: `<span class="gl-bemoji">${ico('ring')}</span><b>${nm(e.pid)} gets married!</b><span>Gifts of ${money(e.gift)} from everyone · ${signed(e.total)}</span>` }; break;
      case 'career': {
        const c = v.careers[e.career];
        if (live) banner = { k, cls: 'big', html: `<span class="gl-bemoji">${ico('job')}</span><b>${esc(c.name)}</b><span>${who} · salary ${money(c.salary)}</span>` };
        break;
      }
      case 'house': {
        const h = v.houses[e.house];
        if (live) banner = { k, cls: 'big', html: `<span class="gl-bemoji">${ico('house')}</span><b>${esc(h.name)}</b><span>${who} buys it for ${money(h.price)}</span>` };
        break;
      }
      case 'sell': {
        const h = v.houses[e.house];
        if (live) banner = { k, cls: 'good', html: `<span>${who} sells the ${esc(h.name)}</span><b>${money(e.price)}</b>` };
        break;
      }
      case 'insure': if (live) banner = { k, cls: 'small', html: `${who} buys <b>${e.cover} cover</b>` }; break;
      case 'invest': if (live) banner = { k, cls: 'small', html: `${who} invests in number <b>${e.number}</b>` }; break;
      case 'dividend': if (live) banner = { k, cls: 'good small', html: `${e.number} pays ${who} <b>${signed(v.rules.dividend)}</b>` }; break;
      case 'draw': if (live) banner = { k, cls: 'small', html: `${who} draws an <b>action card</b>` }; break;
      case 'play': if (live) banner = { k, cls: 'card', html: `<small>Action card</small><b>${esc(CARD_TITLE[e.card] || e.card)}</b><span>${who}</span>` }; break;
      case 'gamble': if (live) banner = { k, cls: e.win ? 'good big' : 'bad big', html: `<span>${esc(e.text)}</span><b>${signed(e.amount)}</b><small>${who} ${e.win ? 'wins' : 'loses'}</small>` }; break;
      case 'raise': if (live) banner = { k, cls: 'good', html: `<span>${esc(e.text)}</span><b>+${money(e.amount)} salary</b><small>${who}</small>` }; break;
      case 'retire': if (live) banner = { k, cls: 'wed big', html: `<span class="gl-bemoji">${ico('sun')}</span><b>${nm(e.pid)} retires ${ordinal(e.place)}</b><span>Bonus ${money(e.bonus)}${e.kids ? ` · kids ${signed(e.kids)}` : ''}${e.repaid ? ` · loans −${money(e.repaid)}` : ''}</span>` }; break;
      default: break;
    }
  }
  if (banner) banner.still = banner.k > 80;
  return { pos, spin, banner, hop, done: t >= a.total };
}

const CARD_TITLE = { tailwind: 'Tailwind', hustle: 'Side Hustle', raise: 'Pay Rise', windfall: 'Windfall', family: 'Family Fund', voucher: 'Cover Voucher', tip: 'Market Tip' };
const ordinal = (n) => n + (n === 1 ? 'st' : n === 2 ? 'nd' : n === 3 ? 'rd' : 'th');

const TV_SOUND = { spin: 'dice', payday: 'tick', baby: 'card', wedding: 'win', career: 'card', house: 'card', play: 'card', retire: 'win', loan: 'alert' };
function tvSounds(now) {
  const a = tv.anim;
  if (!a) return;
  const t = now - a.start;
  for (const s of a.steps) {
    if (s.t0 > t) break;
    if (s.played) continue;
    s.played = true;
    if (t - s.t0 > 600) continue;
    const e = s.e;
    const name = e.t === 'gamble' ? (e.win ? 'win' : 'lose') : TV_SOUND[e.t];
    if (name) sound(name);
  }
}

function markSvg(q, big) {
  const g = glyph(q);
  if (g.startsWith('@')) {
    const sz = big ? 32 : 22;
    return `<svg x="${q.x - sz / 2}" y="${q.y - sz / 2}" width="${sz}" height="${sz}" viewBox="0 0 24 24" class="gl-mark">${ICON[g.slice(1)]}</svg>`;
  }
  return `<text x="${q.x}" y="${q.y}" class="gl-gl ${big ? 'big' : ''}">${g}</text>`;
}
const markHtml = (q) => { const g = glyph(q); return g.startsWith('@') ? ico(g.slice(1)) : esc(g); };

function boardSvg(v) {
  const B = v.board;
  const roads = [], tint = [], spaces = [], labels = [];
  for (const q of B) {
    for (const n of q.next) {
      const r = B[n];
      roads.push(`<line x1="${q.x}" y1="${q.y}" x2="${r.x}" y2="${r.y}"/>`);
      tint.push(`<line x1="${q.x}" y1="${q.y}" x2="${r.x}" y2="${r.y}" class="l${r.lane}"/>`);
    }
  }
  const lanesDone = new Set();
  for (const q of B) {
    const c = cat(q);
    const big = c === 'stop';
    const r = big ? 27 : 18;
    spaces.push(`<g class="gl-sp ${c} k-${q.k}" data-sp="${q.i}"><circle cx="${q.x}" cy="${q.y}" r="${r}"/>${markSvg(q, big)}</g>`);
    if (STOP_LABEL[q.k]) {
      // Below the stop, unless another space sits there: then above, or to the left.
      const free = (x, y) => !B.some((o) => o.i !== q.i && Math.hypot(o.x - x, o.y - y) < 40);
      const [lx, ly, anchor] = [[q.x, q.y + 44, 'middle'], [q.x, q.y - 42, 'middle'], [q.x - 34, q.y, 'end']].find(([x, y]) => free(x, y)) || [q.x, q.y + 44, 'middle'];
      labels.push(`<text x="${lx}" y="${ly}" class="gl-stoplab" text-anchor="${anchor}">${STOP_LABEL[q.k]}</text>`);
    }
    if (q.lane && !lanesDone.has(q.lane)) {
      lanesDone.add(q.lane);
      const below = [2, 4, 6].includes(q.lane);
      // Kept inside the board, so a lane at the top or bottom edge keeps its whole label.
      const ly = Math.min(H - 8, Math.max(20, q.y + (below ? 36 : -28)));
      labels.push(`<text x="${q.x - 16}" y="${ly}" class="gl-lanelab l${q.lane}">${esc(v.lanes[q.lane])}</text>`);
    }
  }
  return `<svg viewBox="0 0 ${W} ${H}" class="gl-board-svg">
    <g class="gl-road">${roads.join('')}</g><g class="gl-tint">${tint.join('')}</g>
    ${labels.join('')}${spaces.join('')}</svg>`;
}

function tokensHtml(v) {
  return v.players.map((p) => `<div class="gl-car ${p.retired ? 'ret' : ''}" data-pid="${esc(p.pid)}">${carSvg(p, pc(p.pid))}</div>`).join('');
}

function placeTokens(root, pos, hop) {
  const B = tv.v.board;
  const groups = new Map();
  for (const p of tv.v.players) {
    const k = pos[p.pid];
    if (!groups.has(k)) groups.set(k, []);
    groups.get(k).push(p.pid);
  }
  for (const el of root.querySelectorAll('.gl-car')) {
    const pid = el.dataset.pid;
    const at = pos[pid];
    const q = B[at];
    if (!q) continue;
    const g = groups.get(at), k = g.indexOf(pid), n = g.length;
    const ang = (k / n) * Math.PI * 2 - Math.PI / 2;
    const off = n > 1 ? 20 : 0;
    el.style.left = `${((q.x + Math.cos(ang) * off) / W) * 100}%`;
    el.style.top = `${((q.y + Math.sin(ang) * off * 0.8) / H) * 100}%`;
    el.classList.toggle('hop', hop === pid);
    el.classList.toggle('cur', pid === tv.v.cur && !tv.anim && tv.v.phase.t !== 'over');
  }
}

function statusLine(v) {
  const ph = v.phase, cur = `<b>${nm(v.cur)}</b>`;
  switch (ph.t) {
    case 'spin': return `${cur} spins`;
    case 'route': return `${cur} picks a route: ${ph.lanes.map((l) => esc(v.lanes[l])).join(' or ')}`;
    case 'career': return `${cur} chooses a career`;
    case 'house': return ph.optional ? `${cur} looks at an open house` : `${cur} buys a house`;
    case 'insure': return `${cur} is at the insurance office`;
    case 'invest': return `${cur} may invest in a number`;
    case 'spinfor': return ph.why.t === 'wedding' ? `${cur} spins for wedding gifts` : ph.why.t === 'sell' ? `${cur} spins to sell the ${esc(v.houses[ph.why.house].name)}` : `${cur} spins: 6 or more wins`;
    case 'over': return `Everyone has retired`;
    default: return '';
  }
}

function centerParts(d) {
  return {
    wheel: wheelHtml(tv.v, d.spin, 'tv'),
    status: tv.anim ? `<div class="gl-status muted">${nm(tv.v.cur)}'s turn</div>` : `<div class="gl-status">${statusLine(tv.v)}</div>`,
    banner: d.banner ? `<div class="gl-banner ${d.banner.cls}${d.banner.still ? ' still' : ''}">${d.banner.html}</div>` : '',
  };
}
const SLOTS = ['wheel', 'status', 'banner'];
function slotKeys(d) {
  return {
    wheel: JSON.stringify([d.spin.value, d.spin.spinning, tv.v.invest]),
    status: tv.anim ? 'anim' : JSON.stringify(tv.v.phase) + tv.v.cur,
    banner: d.banner ? d.banner.html : '',
  };
}
function updateSlots(root, d) {
  const keys = slotKeys(d);
  let parts = null;
  for (const k of SLOTS) {
    if (tv.keys && tv.keys[k] === keys[k]) continue;
    parts = parts || centerParts(d);
    const slot = root.querySelector(`.gl-slot-${k}`);
    if (slot) slot.innerHTML = parts[k];
  }
  tv.keys = keys;
}

function playerRow(v, p) {
  const c = p.career != null ? v.careers[p.career] : null;
  const chips = [];
  if (p.college) chips.push(`<span title="College">${ico('cap')}</span>`);
  if (p.married) chips.push(`<span title="Married">${ico('ring')}</span>`);
  if (p.kids) chips.push(`<span title="Kids">${ico('baby')}${p.kids > 1 ? '×' + p.kids : ''}</span>`);
  for (const h of p.houses) chips.push(`<span title="${esc(v.houses[h].name)}">${ico('house')}</span>`);
  if (p.car || p.home) chips.push(`<span title="Insured">${ico('shield')}${p.car && p.home ? '×2' : ''}</span>`);
  if (p.cards) chips.push(`<span class="gl-cardchip" title="Action cards">${p.cards}</span>`);
  if (p.loans) chips.push(`<span class="gl-loan" title="Loans">${p.loans} loan${p.loans > 1 ? 's' : ''}</span>`);
  const over = v.phase.t === 'over';
  const win = over && v.phase.winners.includes(p.pid);
  return `<div class="gl-pl ${p.pid === v.cur && !over ? 'cur' : ''} ${win ? 'win' : ''}" style="--pc:${pc(p.pid)}">
    <span class="gl-dot">${nm(p.pid).slice(0, 1)}</span>
    <div class="gl-pl-n"><b>${nm(p.pid)}${isBot(p.pid) ? ' <span title="Bot">🤖</span>' : ''}${p.retired ? ` <em>${win ? 'wins!' : 'retired ' + ordinal(p.place)}</em>` : ''}</b>
      <small>${c ? `${esc(c.name)} · ${money(p.salary)}` : p.college ? 'At college' : 'No job yet'}</small>
      <div class="gl-chips">${chips.join('')}</div></div>
    <span class="gl-cash">${money(p.cash)}</span></div>`;
}

function sideHtml(v) {
  const rows = v.players.map((p) => playerRow(v, p)).join('');
  const log = v.log.slice(-3).reverse().map((l, k) => `<li class="${k ? '' : 'new'}">${esc(l)}</li>`).join('');
  return `<div class="gl-pls">${rows}</div><ul class="gl-log">${log}</ul>`;
}

/** The space the current player stands on, explained. */
function hereHtml(v) {
  const p = v.players.find((x) => x.pid === v.cur);
  if (!p || v.phase.t === 'over') return '';
  const q = v.board[p.pos];
  const t = spaceText(q, v.rules);
  return t ? `<div class="gl-here"><span class="gl-here-g ${cat(q)}">${markHtml(q)}</span><span>${esc(t)}</span></div>` : '';
}

function overHtml(v) {
  if (v.phase.t !== 'over') return '';
  const rank = [...v.players].sort((a, b) => b.cash - a.cash);
  return `<div class="gl-over"><small>Everyone has retired</small><b>${v.phase.winners.map(nm).join(' & ')} ${v.phase.winners.length > 1 ? 'win' : 'wins'}!</b>
    <ol>${rank.map((p) => `<li><i style="background:${pc(p.pid)}"></i>${nm(p.pid)}<span>${money(p.cash)}</span></li>`).join('')}</ol>
    <span class="muted">Tap New game on a phone to play again.</span></div>`;
}

function renderTV(el, v, { players }) {
  useGameCss('game-of-life');
  PL.players = players;
  const now = performance.now();
  const n = lastN(v);
  if (tv.seen < 0 || n < tv.seen || (tv.v && tv.v.round !== v.round)) { tv.seen = n; tv.anim = null; }
  const fresh = v.events.filter((e) => e.n > tv.seen);
  if (fresh.length) {
    const was = tv.v ? displayAt(now) : null;
    if (tv.anim && was && !was.done) {
      const tl = timeline(fresh, tv.anim.total);
      tv.anim.steps.push(...tl.steps);
      tv.anim.total = tl.total;
    } else {
      const tl = timeline(fresh);
      tv.anim = { start: now, steps: tl.steps, total: tl.total, base: was ? was.pos : finalPos(v), spin: was ? was.spin.value : v.spin };
    }
    tv.seen = n;
  }
  tv.v = v;
  tv.el = el;
  if (tv.anim && displayAt(now).done) tv.anim = null;
  tvSounds(now);
  const d = displayAt(now);
  const parts = centerParts(d);
  tv.keys = slotKeys(d);
  el.innerHTML = `<div class="gl-tv">
    <div class="gl-board-wrap"><div class="gl-board">${boardSvg(v)}${tokensHtml(v)}
      <div class="gl-slot gl-slot-banner">${parts.banner}</div></div></div>
    <aside class="gl-side">
      <div class="gl-spinbox"><div class="gl-slot gl-slot-wheel">${parts.wheel}</div>
        <div class="gl-spininfo"><div class="gl-slot gl-slot-status">${parts.status}</div>${hereHtml(v)}</div></div>
      ${overHtml(v)}${sideHtml(v)}
    </aside></div>`;
  placeTokens(el, d.pos, d.hop);
  if (tv.anim && !tv.raf) tv.raf = requestAnimationFrame(frame);
}

function frame() {
  tv.raf = 0;
  if (!tv.anim || !tv.el || !tv.el.isConnected) return;
  const now = performance.now();
  const d = displayAt(now);
  if (d.done) {
    tv.anim = null;
    renderTV(tv.el, tv.v, { players: PL.players });
    return;
  }
  tvSounds(now);
  placeTokens(tv.el, d.pos, d.hop);
  updateSlots(tv.el, d);
  tv.raf = requestAnimationFrame(frame);
}

// ---------------------------------------------------------------- phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { seen: -1, until: 0, timer: 0, buzz: null, turnKey: null, mySpin: null, last: null, overKey: undefined, info: null };

function rerenderPhone() {
  const L = ui.last;
  if (L && L.el.isConnected) renderPhone(L.el, L.v, L.ctx);
}

function renderPhone(el, v, ctx) {
  useGameCss('game-of-life');
  const { send, players } = ctx;
  PL.players = players;
  ui.last = { el, v, ctx };
  const root = freshRoot(el);
  if (v.spectator) {
    root.innerHTML = `<div class="gl-phone"><div class="gl-panel wait"><b>Watching this game</b><span class="muted">The board is on the main screen.</span></div></div>`;
    return;
  }
  const now = performance.now();
  const n = lastN(v);
  if (ui.seen < 0 || n < ui.seen) ui.seen = n;
  const fresh = v.events.filter((e) => e.n > ui.seen);
  if (fresh.length) {
    const tl = timeline(fresh);
    const sp = tl.steps.find((s) => s.e.t === 'spin' && s.e.pid === v.me);
    if (sp) { ui.mySpin = { value: sp.e.value, start: Math.max(ui.until, now) + sp.t0 }; sound('dice'); }
    ui.until = Math.max(ui.until, now) + Math.min(tl.total, 9000);
    ui.seen = n;
  }
  const busy = now < ui.until;
  clearTimeout(ui.timer);
  if (busy) ui.timer = setTimeout(rerenderPhone, ui.until - now + 30);

  if (ui.buzz != null && v.buzz > ui.buzz) setTimeout(() => vibrate([120, 60, 240]), Math.max(0, ui.until - now - 1200));
  ui.buzz = v.buzz;
  const o = v.opts;
  const myTurn = o.spin || o.route.length || o.careers.length || o.houses.length || o.done;
  const turnKey = myTurn ? `${v.round}-${v.turn}` : null;
  if (turnKey && ui.turnKey !== turnKey && !busy) { vibrate(40); ui.turnKey = turnKey; }
  const overKey = v.phase.t === 'over' ? `${v.round}` : null;
  if (ui.overKey === undefined) ui.overKey = overKey;
  if (overKey && ui.overKey !== overKey && !busy) { ui.overKey = overKey; sound(v.phase.winners.includes(v.me) ? 'win' : 'lose'); }

  const me = v.players.find((p) => p.pid === v.me);
  const wallet = `<div class="gl-wallet" style="--pc:${pc(v.me)}">
    <div><small>Cash</small><b class="gl-money">${money(me.cash)}</b></div>
    <div class="gl-wallet-r"><small>${me.career != null ? 'Salary' : me.college ? 'At college' : 'No job yet'}</small><b>${me.career != null ? money(me.salary) : '—'}</b>
      ${me.loans ? `<span class="gl-loan">${me.loans} loan${me.loans > 1 ? 's' : ''} · ${money(me.loans * v.rules.loan)}</span>` : ''}</div></div>`;
  const panel = busy ? busyPanel(v, now) : decisionPanel(v, me);
  root.innerHTML = `<div class="gl-phone">${wallet}${panel}${lifePanel(v, me, busy)}</div>`;
  bindPhone(root, v, send);
}

function phoneWheel(v, now) {
  const s = ui.mySpin;
  if (s && now < s.start + 1500) {
    const k = Math.max(0, now - s.start);
    return wheelHtml(v, { value: s.value, spinning: k < 1300, k }, 'ph');
  }
  return wheelHtml(v, { value: s ? s.value : v.spin || 1, spinning: false, k: 0 }, 'ph');
}

function busyPanel(v, now) {
  const mine = ui.mySpin && now < ui.mySpin.start + 4000;
  const landed = mine && now >= ui.mySpin.start + 1300;
  if (mine && !landed) setTimeout(rerenderPhone, ui.mySpin.start + 1320 - now);
  return `<div class="gl-panel busy">${mine ? phoneWheel(v, now) + `<b>${landed ? `You spun ${ui.mySpin.value}` : 'Spinning…'}</b>` : '<b>Watch the main screen</b>'}<span class="muted">${mine ? 'Your car is on its way…' : 'Something is happening on the board…'}</span></div>`;
}

function decisionPanel(v, me) {
  const o = v.opts, ph = v.phase, R = v.rules;
  if (ph.t === 'over') {
    const won = ph.winners.includes(v.me);
    const rank = [...v.players].sort((a, b) => b.cash - a.cash);
    return `<div class="gl-panel ${won ? 'win' : ''}"><h2>${won ? 'You win!' : `${ph.winners.map(nm).join(' & ')} ${ph.winners.length > 1 ? 'win' : 'wins'}`}</h2>
      <ol class="gl-rank">${rank.map((p) => `<li class="${p.pid === v.me ? 'me' : ''}"><i style="background:${pc(p.pid)}"></i>${nm(p.pid)}<span>${money(p.cash)}</span></li>`).join('')}</ol>
      <button class="btn primary gl-big" data-a="rematch">New game</button></div>`;
  }
  if (me.retired) return `<div class="gl-panel"><h2>Retired ${ordinal(me.place)}</h2><span class="muted">Your investments still pay while the others finish.</span></div>`;
  if (o.route.length) {
    const start = me.pos === 0;
    return `<div class="gl-panel"><small>${start ? 'Your life begins' : 'A fork in the road'}</small><h2>Which way?</h2>
      <div class="gl-choices">${o.route.map((l, k) => `<button class="gl-choice l${l}" data-a="route" data-k="${k}"><b>${esc(v.lanes[l])}</b>
        <span>${k === 0 && start ? `Tuition ${money(R.tuition)}. ` : ''}${esc(LANE_BLURB[l] || '')}</span></button>`).join('')}</div></div>`;
  }
  if (o.careers.length) {
    return `<div class="gl-panel"><small>${o.careers.length > 2 ? 'Graduation day' : 'The job fair'}</small><h2>Pick your career</h2>
      <div class="gl-choices">${o.careers.map((c, k) => { const x = v.careers[c]; return `<button class="gl-choice gl-job" data-a="career" data-k="${k}">
        <span class="gl-ico">${ico('job')}</span><b>${esc(x.name)}</b><span>Salary <b>${money(x.salary)}</b> every payday</span></button>`; }).join('')}</div></div>`;
  }
  if (o.houses.length) {
    return `<div class="gl-panel"><small>${o.optional ? 'Open house' : 'Time to buy a house'}</small><h2>${o.optional ? 'Buy another house?' : 'Pick your house'}</h2>
      <div class="gl-choices">${o.houses.map((h, k) => { const x = v.houses[h]; const short = Math.max(0, x.price - me.cash);
        return `<button class="gl-choice gl-home" data-a="buy" data-k="${k}"><span class="gl-ico">${ico('house')}</span><b>${esc(x.name)}</b>
        <span>Price <b>${money(x.price)}</b> · sells for ${money(x.low)}–${money(x.high)}</span>
        ${short ? `<span class="gl-warn">Needs ${Math.ceil(short / R.loan)} loan${Math.ceil(short / R.loan) > 1 ? 's' : ''}</span>` : ''}</button>`; }).join('')}</div>
      ${o.optional ? '<button class="btn gl-big" data-a="done">No thanks</button>' : ''}</div>`;
  }
  if (v.phase.t === 'insure' && o.done) {
    return `<div class="gl-panel"><small>Insurance office</small><h2>Get covered?</h2>
      <span class="muted">Cover protects you from matching disasters for the rest of the game.</span>
      <div class="gl-row">${o.car != null ? `<button class="btn primary" data-a="cover" data-c="car">${ico('car')} Car cover ${money(o.car)}</button>` : ''}
      ${o.home != null ? `<button class="btn primary" data-a="cover" data-c="home">${ico('house')} Home cover ${money(o.home)}</button>` : ''}</div>
      <button class="btn gl-big" data-a="done">Done</button></div>`;
  }
  if (v.phase.t === 'invest' && o.done) {
    return `<div class="gl-panel"><small>Investment desk · ${money(R.invest_price)}</small><h2>Pick a number</h2>
      <span class="muted">Whenever anyone spins it, you collect ${money(R.dividend)}.</span>
      <div class="gl-nums">${Array.from({ length: 10 }, (_, k) => { const own = v.invest[k];
        return `<button class="gl-numb" data-a="invest" data-k="${k + 1}" ${o.invest.includes(k + 1) ? '' : 'disabled'} ${own ? `style="--pc:${pc(own)}"` : ''}>${k + 1}</button>`; }).join('')}</div>
      <button class="btn gl-big" data-a="done">No thanks</button></div>`;
  }
  if (o.spin) {
    let what = 'Your turn';
    if (ph.t === 'spinfor') {
      if (ph.why.t === 'wedding') what = 'Wedding! Spin for gifts: everyone gives $1,000 per point';
      else if (ph.why.t === 'sell') { const h = v.houses[ph.why.house]; what = `Sell the ${esc(h.name)}: 1–5 ${money(h.low)}, 6–10 ${money(h.high)}`; }
      else { const q = v.board[ph.why.sq]; what = `${esc(q.text)}: 6+ wins ${money(q.win)}, 1–5 loses ${money(q.lose)}`; }
    } else if (me.boost) what = `Your turn · Tailwind +${me.boost}`;
    return `<div class="gl-panel spin"><small>${what}</small>
      <button class="gl-spinbtn" data-a="spin" aria-label="Spin">${phoneWheel(v, performance.now())}</button>
      <span class="gl-hint">Tap or flick the wheel to spin</span>
      ${o.repay ? `<button class="link" data-a="repay">Repay a loan (${money(R.loan)})</button>` : ''}</div>`;
  }
  return `<div class="gl-panel wait"><b>${statusLine(v)}</b><span class="muted">Look at the main screen</span></div>`;
}

function lifePanel(v, me, busy) {
  const c = me.career != null ? v.careers[me.career] : null;
  const mine = v.invest.map((o, k) => (o === v.me ? k + 1 : null)).filter(Boolean);
  const cards = v.hand.length
    ? v.hand.map((h, k) => `<div class="gl-acard"><div><b>${esc(h.title)}</b><span>${esc(h.text)}</span></div>
        ${h.playable && !busy ? `<button class="btn primary" data-a="play" data-k="${k}">Play</button>` : ''}</div>`).join('')
    : '<p class="muted small">None yet. Land on a purple card space to draw one. Unplayed cards pay ' + money(v.rules.card_bonus) + ' each at retirement.</p>';
  return `<div class="gl-sec"><div class="gl-sec-h">Your life</div>
    <div class="gl-tiles">
      <div class="gl-tile"><span class="gl-ico">${ico(c ? 'job' : me.college ? 'cap' : 'bag')}</span><div><small>Career</small><b>${c ? esc(c.name) : me.college ? 'Student' : 'Job hunting'}</b></div></div>
      <div class="gl-tile"><span class="gl-ico">${ico('family')}</span><div><small>Family</small><b>${me.married ? 'Married' : 'Single'}${me.kids ? ` · ${me.kids} kid${me.kids > 1 ? 's' : ''}` : ''}</b></div></div>
      ${me.houses.map((h) => `<div class="gl-tile"><span class="gl-ico">${ico('house')}</span><div><small>House</small><b>${esc(v.houses[h].name)}</b></div></div>`).join('') || `<div class="gl-tile"><span class="gl-ico">${ico('house')}</span><div><small>House</small><b>None yet</b></div></div>`}
      <div class="gl-tile"><span class="gl-ico">${ico('shield')}</span><div><small>Cover</small><b>${[me.car && 'Car', me.home && 'Home'].filter(Boolean).join(' + ') || 'None'}</b></div></div>
      <div class="gl-tile"><span class="gl-ico">${ico('chart')}</span><div><small>Investments</small><b>${mine.length ? mine.join(', ') : 'None'}</b></div></div>
    </div></div>
    <div class="gl-sec"><div class="gl-sec-h">Action cards <span class="muted">· only you can see these</span></div>${cards}</div>`;
}

function bindPhone(root, v, sendRaw) {
  const send = (m) => {
    if (root.dataset.sent) return;
    root.dataset.sent = '1';
    root.classList.add('gl-sent');
    sendRaw(m);
  };
  const spin = () => {
    const r = root.querySelector('.gl-spinbtn .gl-rot');
    if (r) r.classList.add('wild');
    send({ type: 'spin' });
  };
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a, k = +b.dataset.k;
    switch (a) {
      case 'spin': spin(); break;
      case 'route': send({ type: 'route', branch: k }); break;
      case 'career': send({ type: 'career', pick: k }); break;
      case 'buy': send({ type: 'buy', pick: k }); break;
      case 'cover': send({ type: 'cover', cover: b.dataset.c }); break;
      case 'invest': send({ type: 'invest', number: k }); break;
      case 'play': send({ type: 'play', card: k }); break;
      case 'done': case 'repay': case 'rematch': send({ type: a }); break;
      default: break;
    }
  });
  // A flick across the wheel spins it too.
  const wheel = root.querySelector('.gl-spinbtn');
  if (wheel) {
    let start = null;
    wheel.addEventListener('pointerdown', (e) => { start = { x: e.clientX, y: e.clientY }; });
    wheel.addEventListener('pointerup', (e) => {
      if (start && Math.hypot(e.clientX - start.x, e.clientY - start.y) > 25) spin();
      start = null;
    });
  }
}

export default {
  id: 'game-of-life',
  name: 'The Game of Life',
  blurb: 'Spin your way from college to retirement: careers, weddings, houses and a carful of kids.',
  players: [2, 6],
  botDelay: 1400,
  renderTV,
  renderPhone,
};
