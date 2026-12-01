// Solitaire (Klondike) renderers. The rules live in rust/games/solitaire (wasm).
// Everyone plays the same deal on their own phone. The main screen is the
// race: a mini board per player (face-up cards and counts only), a big
// foundations bar, cards still to uncover, moves and time, and the
// standings. Alone, the main screen shows the whole board big. A finished
// game gets the classic cascade of bouncing cards, on the main screen and on
// that phone.
// Phone: the board. Tap a card or run, then where it goes (legal places
// light up), or drag it; double-tap sends a card home; tap the stock to draw.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const STOCK = 12, WASTE = 7, FOUND = 8;
const SUITS = 'CDHS';
const SUIT_PATH = {
  H: 'M12 21.2C6.4 16.6 1.8 12.9 1.8 8.1 1.8 5 4.2 2.7 7 2.7c2.1 0 3.9 1.2 5 3 1.1-1.8 2.9-3 5-3 2.8 0 5.2 2.3 5.2 5.4 0 4.8-4.6 8.5-10.2 13.1Z',
  D: 'M12 1.6 20.4 12 12 22.4 3.6 12Z',
  S: 'M12 1.8C9.3 5.6 2.6 9.4 2.6 14.1c0 2.7 2.1 4.6 4.6 4.6 1.6 0 2.9-.7 3.7-1.8-.3 2.1-1 3.7-2.3 5.1h6.8c-1.3-1.4-2-3-2.3-5.1.8 1.1 2.1 1.8 3.7 1.8 2.5 0 4.6-1.9 4.6-4.6 0-4.7-6.7-8.5-9.4-12.3Z',
  C: 'M12 2a4.7 4.7 0 0 1 4.4 6.4 4.7 4.7 0 1 1-3 8.2c.3 2.4 1.1 4.1 2.6 5.6H8c1.5-1.5 2.3-3.2 2.6-5.6a4.7 4.7 0 1 1-3-8.2A4.7 4.7 0 0 1 12 2Z',
};
const isRed = (code) => code[1] === 'D' || code[1] === 'H';
const rankTxt = (code) => (code[0] === 'T' ? '10' : code[0]);
const RANK_NAME = { A: 'Ace', T: '10', J: 'Jack', Q: 'Queen', K: 'King' };
const SUIT_NAME = { C: 'clubs', D: 'diamonds', H: 'hearts', S: 'spades' };
const cardName = (code) => `${RANK_NAME[code[0]] || code[0]} of ${SUIT_NAME[code[1]]}`;
const suitSvg = (s, cls = '') => `<svg class="so-su ${cls}" viewBox="0 0 24 24" aria-hidden="true"><path d="${SUIT_PATH[s]}"/></svg>`;
const ord = (n) => `${n}${[, 'st', 'nd', 'rd'][n % 100 > 10 && n % 100 < 14 ? 0 : n % 10] || 'th'}`;

function clock(ms) {
  const s = Math.max(0, Math.floor((ms || 0) / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

function av(players, pid, cls = '') {
  const p = players[pid] || {};
  const initial = p.bot ? '🤖' : esc((String(p.name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="so-av ${cls} ${p.bot ? 'bot' : ''}" style="--pc:${colorById(p.color).hex}">${initial}</span>`;
}
const nameOf = (players, pid) => esc(players[pid]?.name || '?');

function cardHtml(code, { cls = '', attrs = '', style = '' } = {}) {
  return `<div class="so-card ${isRed(code) ? 'so-red' : 'so-blk'} ${cls}" data-c="${code}" ${attrs} style="${style}" aria-label="${cardName(code)}">
    <span class="so-ix"><b>${rankTxt(code)}</b>${suitSvg(code[1])}</span>${suitSvg(code[1], 'so-pip')}</div>`;
}
const backHtml = (style = '', cls = '') => `<div class="so-card so-back ${cls}" style="${style}"></div>`;

const settingsLine = (s) => [
  s.draw === 3 ? 'Draw 3' : 'Draw 1',
  s.redeals < 0 ? 'unlimited redeals' : `${s.redeals} redeal${s.redeals === 1 ? '' : 's'}`,
  s.limit ? `${s.limit} min limit` : 'no time limit',
].join(' · ');

const STATUS = { won: 'Solved', out: 'Gave up', time: 'Time up' };

// ------------------------------------------------------------ the clock
//
// The rules only know the time of the latest action. Between actions each
// screen counts on by itself, never backwards.

function clockFor(store, v) {
  const now = performance.now();
  if (store.deal !== v.deal || store.phase !== v.phase) {
    store.deal = v.deal; store.phase = v.phase; store.e = v.elapsed; store.at = now;
  } else if (v.elapsed > store.e + (now - store.at)) {
    store.e = v.elapsed; store.at = now;
  }
  return store;
}
function elapsedNow(store, v) {
  if (v.phase !== 'play') return v.elapsed;
  let e = store.e + (performance.now() - store.at);
  if (v.limit_ms) e = Math.min(e, v.limit_ms);
  return e;
}
const timeOf = (store, v, b) => (b && b.status !== 'playing' ? b.end_ms || 0 : elapsedNow(store, v));

/** Text for a [data-clock] element: a board's time, or the deal clock. */
function clockText(store, v, pid) {
  const b = pid ? v.boards[pid] : null;
  const t = timeOf(store, v, b);
  if (!pid && v.limit_ms) return clock(Math.max(0, v.limit_ms - t));
  return clock(t);
}

function tickClocks(root, store, v) {
  for (const c of root.querySelectorAll('[data-clock]')) c.textContent = clockText(store, v, c.dataset.clock);
}

// ---------------------------------------------------------------- board
//
// One board, sized by the card width cw (px). Columns overlap their cards;
// long runs squeeze so the tallest column fits in hmax card widths.

function layoutColumn(col, hmax, dg, ug) {
  const d = col.down, u = col.up.length;
  let g = ug;
  if (u > 1 && d * dg + (u - 1) * ug + 1.4 > hmax) g = Math.max(0.2, (hmax - 1.4 - d * dg) / (u - 1));
  let dgap = dg;
  if (u > 1 && d * dgap + (u - 1) * g + 1.4 > hmax) dgap = Math.max(0.05, (hmax - 1.4 - (u - 1) * g) / Math.max(1, d));
  const tops = [];
  let y = 0;
  for (let i = 0; i < d; i++) { tops.push(y); y += dgap; }
  for (let i = 0; i < u; i++) { tops.push(y); y += g; }
  return { tops, height: (tops[tops.length - 1] ?? 0) + 1.4 };
}

/**
 * o: { cw, gap, hmax, dg, ug, draw3, live (taps), sel: {from,n}, targets: Set(to), lift: {from,n}, fresh: Set(codes), mini }
 */
function boardHtml(b, o) {
  const { cw, gap } = o;
  const px = (x) => `${(x * cw).toFixed(1)}px`;
  const slotX = (i) => `${(i * (cw + gap)).toFixed(1)}px`;
  const inSel = (from, n, k) => o.sel && o.sel.from === from && k >= 0 && k < o.sel.n && o.sel.n >= n;
  const lifted = (from, k) => o.lift && o.lift.from === from && k < o.lift.n;
  const tgt = (to) => (o.targets?.has(to) ? 'so-target' : '');

  // Top row: stock, waste, foundations.
  let top = '';
  const stockLabel = b.stock ? `${b.stock}` : b.redeals_left !== 0 && b.waste ? '↻' : '';
  top += `<div class="so-slot so-stock ${b.stock ? '' : 'empty'}" style="left:${slotX(0)}" ${o.live ? 'data-stock' : ''}>
    ${b.stock ? backHtml('', 'so-stack') : `<span class="so-again">${b.redeals_left !== 0 && b.waste ? '↻' : '✕'}</span>`}
    ${b.stock ? `<i class="so-count">${stockLabel}</i>` : ''}</div>`;
  const wt = b.waste_top || [];
  const fanStep = o.draw3 ? 0.3 : 0;
  top += `<div class="so-slot so-waste" style="left:${slotX(1)}">${wt.map((code, i) => {
    const isTop = i === wt.length - 1;
    const attrs = isTop && o.live ? `data-from="${WASTE}" data-n="1"` : '';
    const cls = [isTop && inSel(WASTE, 1, 0) ? 'so-sel' : '', isTop && lifted(WASTE, 0) ? 'so-lift' : '', isTop ? 'so-wtop' : 'so-wunder'].join(' ');
    return cardHtml(code, { cls, attrs, style: `left:${px(i * fanStep)}` });
  }).join('')}${b.waste > wt.length && !o.mini ? '' : ''}</div>`;
  for (let s = 0; s < 4; s++) {
    const n = b.found[s];
    const to = FOUND + s;
    const code = n ? `${'A23456789TJQK'[n - 1]}${SUITS[s]}` : null;
    const attrs = o.live ? `data-to="${to}" ${n ? `data-from="${to}" data-n="1"` : ''}` : '';
    top += `<div class="so-slot so-found ${tgt(to)}" style="left:${slotX(3 + s)}" ${attrs} data-suit="${SUITS[s]}">
      ${code ? cardHtml(code, { cls: `${inSel(to, 1, 0) ? 'so-sel' : ''} ${lifted(to, 0) ? 'so-lift' : ''}` }) : `<span class="so-ghost ${SUITS[s] === 'D' || SUITS[s] === 'H' ? 'so-red' : 'so-blk'}">${suitSvg(SUITS[s])}</span>`}</div>`;
  }

  // Tableau.
  let cols = '';
  let tallest = 1.4;
  b.cols.forEach((col, c) => {
    const { tops, height } = layoutColumn(col, o.hmax, o.dg, o.ug);
    tallest = Math.max(tallest, height);
    const len = col.down + col.up.length;
    let h = '';
    for (let i = 0; i < col.down; i++) h += backHtml(`top:${px(tops[i])}`);
    col.up.forEach((code, j) => {
      const i = col.down + j;
      const n = len - i;
      const attrs = o.live ? `data-from="${c}" data-n="${n}"` : '';
      const k = o.sel && o.sel.from === c ? o.sel.n - n : -1;
      const cls = [
        k >= 0 && k < o.sel.n ? 'so-sel' : '',
        o.lift && o.lift.from === c && n <= o.lift.n ? 'so-lift' : '',
        o.fresh?.has(code) ? 'so-flip' : '',
      ].join(' ');
      h += cardHtml(code, { cls, attrs, style: `top:${px(tops[i])}` });
    });
    if (!len) h = '<div class="so-empty"></div>';
    cols += `<div class="so-col ${tgt(c)}" style="left:${slotX(c)};height:${px(height)}" ${o.live ? `data-to="${c}"` : ''}>${h}</div>`;
  });

  const width = 7 * cw + 6 * gap;
  return `<div class="so-board ${o.mini ? 'mini' : ''}" style="--cw:${cw.toFixed(1)}px;width:${width.toFixed(1)}px">
    <div class="so-row" style="height:${px(1.4)}">${top}</div>
    <div class="so-tab" style="height:${px(Math.max(tallest, o.minRows || 1.4))};margin-top:${(gap * 2.2).toFixed(1)}px">${cols}</div>
  </div>`;
}

/** The newly face-up cards on a board since the last render (they flip in). */
function freshCards(store, key, b) {
  const up = new Set(b.cols.flatMap((c) => c.up));
  const prev = store.get(key);
  store.set(key, up);
  if (!prev) return new Set();
  return new Set([...up].filter((c) => !prev.has(c) && !(b.waste_top || []).includes(c)));
}

// ------------------------------------------------------- the win cascade
//
// Cards leave the foundations one by one, bounce along the bottom and leave
// a trail, drawn on a canvas over everything (outside the re-rendered DOM).

function cascade(rects, { cw, banner = '', ms = 8000 } = {}) {
  if (!rects.length || typeof document === 'undefined') return;
  const cv = document.createElement('canvas');
  cv.className = 'so-cascade';
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  const W = window.innerWidth, H = window.innerHeight;
  cv.width = W * dpr; cv.height = H * dpr;
  document.body.append(cv);
  let tag = null;
  if (banner) {
    tag = document.createElement('div');
    tag.className = 'so-winbanner';
    tag.innerHTML = banner;
    document.body.append(tag);
  }
  const g = cv.getContext('2d');
  g.scale(dpr, dpr);
  const paths = Object.fromEntries(Object.entries(SUIT_PATH).map(([k, d]) => [k, new Path2D(d)]));
  const w = cw, h = cw * 1.4;
  const order = [];
  for (let r = 13; r >= 1; r--) for (let s = 0; s < 4; s++) order.push({ r, s });
  let i = 0, cur = null;
  const t0 = performance.now();
  const launch = () => {
    const { r, s } = order[i++ % order.length];
    const rc = rects[s] || rects[0];
    cur = { x: rc.left, y: rc.top, vx: (Math.random() < 0.5 ? -1 : 1) * (2 + Math.random() * 4) * (cw / 40), vy: -(Math.random() * 6) * (cw / 40), r, s };
  };
  const draw = (c) => {
    const code = `${'A23456789TJQK'[c.r - 1]}${SUITS[c.s]}`;
    const red = c.s === 1 || c.s === 2;
    g.save();
    g.translate(c.x, c.y);
    g.fillStyle = '#FFFDF8';
    g.strokeStyle = 'rgba(0,0,0,.35)';
    g.lineWidth = 1;
    g.beginPath();
    g.roundRect ? g.roundRect(0, 0, w, h, w * 0.09) : g.rect(0, 0, w, h);
    g.fill(); g.stroke();
    g.fillStyle = red ? '#C8262E' : '#1B1B1F';
    g.font = `700 ${Math.round(w * 0.34)}px Georgia, serif`;
    g.textBaseline = 'top';
    g.fillText(rankTxt(code), w * 0.08, w * 0.07);
    g.translate(w * 0.28, h * 0.42);
    g.scale(w * 0.019, w * 0.019);
    g.fill(paths[SUITS[c.s]]);
    g.restore();
  };
  const grav = 0.35 * (cw / 40);
  const step = (now) => {
    if (!cv.isConnected) return;
    const age = now - t0;
    if (age > ms) {
      cv.classList.add('out');
      tag?.classList.add('out');
      setTimeout(() => { cv.remove(); tag?.remove(); }, 700);
      return;
    }
    for (let k = 0; k < 2; k++) {
      if (!cur || cur.x < -w || cur.x > W + 2) launch();
      cur.vy += grav;
      cur.x += cur.vx;
      cur.y += cur.vy;
      if (cur.y + h > H) { cur.y = H - h; cur.vy = -cur.vy * 0.78; }
      draw(cur);
    }
    requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

const rectsIn = (root) => [...root.querySelectorAll('.so-found')].map((e) => e.getBoundingClientRect());

// ------------------------------------------------------------------- TV

const tv = { clock: {}, up: new Map(), won: new Set(), init: false, deal: null, timer: 0, active: 0, phase: null, overSeen: null };

function standings(v, players, compact = false) {
  const list = [...v.order].sort((a, b) => v.boards[a].rank - v.boards[b].rank);
  return `<ol class="so-stand ${compact ? 'compact' : ''}">${list.map((p) => {
    const b = v.boards[p];
    const st = b.status === 'playing' ? (b.stuck ? 'Stuck' : `${b.home}/52`) : b.status === 'won' ? `<span data-clock="${p}">${clock(b.end_ms)}</span>` : STATUS[b.status];
    return `<li class="${b.status}" style="--pc:${colorById(players[p]?.color).hex}"><span class="so-rk">${b.status === 'won' && b.rank === 1 ? '🏆' : b.rank}</span>${av(players, p)}<b>${nameOf(players, p)}</b><span class="so-st">${st}</span></li>`;
  }).join('')}</ol>`;
}

function homeBar(b) {
  return `<div class="so-bar ${b.status}"><div class="so-bar-in" style="width:${(b.home / 52 * 100).toFixed(1)}%"></div><span>${b.home}<small>/52 home</small></span></div>`;
}

function miniCard(v, pid, players, size) {
  const b = v.boards[pid];
  const fresh = freshCards(tv.up, `${v.deal}:${pid}`, b);
  const badge = b.status === 'won' ? `<span class="so-badge won">${b.rank === 1 ? '🏆 ' : ''}Solved</span>`
    : b.status !== 'playing' ? `<span class="so-badge out">${STATUS[b.status]}</span>`
      : b.stuck ? '<span class="so-badge stuck">No moves left</span>' : `<span class="so-badge rank">${ord(b.rank)}</span>`;
  return `<div class="so-mini ${b.status} ${b.stuck ? 'stuck' : ''}" data-pid="${esc(pid)}" style="--pc:${colorById(players[pid]?.color).hex}">
    <div class="so-mhead">${av(players, pid)}<b>${nameOf(players, pid)}</b>${badge}</div>
    ${homeBar(b)}
    <div class="so-mstats"><span title="Cards to uncover"><i class="so-dn"></i>${b.left_down}<em> to uncover</em></span><span>${b.moves}<em> moves</em></span><span data-clock="${esc(pid)}">${clock(timeOf(tv.clock, v, b))}</span></div>
    <div class="so-mboard">${boardHtml(b, { ...size, draw3: v.settings.draw === 3, fresh, mini: true })}</div>
  </div>`;
}

function renderTV(el, v, ctx) {
  useGameCss('solitaire');
  const { players } = ctx;
  tv.phase = v.phase;
  clockFor(tv.clock, v);
  if (tv.deal !== v.deal) { tv.deal = v.deal; tv.up = new Map(); }
  // Sizes below are in 720p pixels; u scales them with the main screen's rem.
  const u = (parseFloat(getComputedStyle(document.documentElement).fontSize) || 16) / 16;
  const W = el.clientWidth || 1280 * u, H = el.clientHeight || 660 * u;
  let html;

  if (v.phase === 'setup') {
    const s = v.settings;
    const hostName = nameOf(players, v.host);
    html = `<div class="so-tv so-center"><div class="so-title">
      <div class="so-hero">${['KS', 'QH', 'JC', 'AD'].map((c, i) => cardHtml(c, { style: `--i:${i}` })).join('')}</div>
      <h2>Solitaire</h2>
      <p class="so-lead">Everyone plays the same deal on their phone. First to get all 52 cards home wins.</p>
      <div class="so-opts">
        <div><small>Draw</small><b>${s.draw}</b></div>
        <div><small>Redeals</small><b>${s.redeals < 0 ? '∞' : s.redeals}</b></div>
        <div><small>Deals</small><b>${s.winnable ? 'Winnable' : 'Any'}</b></div>
        <div><small>Time limit</small><b>${s.limit ? `${s.limit} min` : 'None'}</b></div>
        <div><small>Auto home</small><b>${s.auto ? 'On' : 'Off'}</b></div>
      </div>
      <div class="so-seats">${v.order.map((p) => `<span class="so-seat">${av(players, p)}<b>${nameOf(players, p)}</b></span>`).join('')}</div>
      <p class="so-wait">${players[v.host]?.bot ? 'Dealing…' : `<b>${hostName}</b> sets up the game on their phone`}</p>
    </div></div>`;
  } else if (v.phase === 'over' && !(v.order.length === 1)) {
    const list = [...v.order].sort((a, b) => v.boards[a].rank - v.boards[b].rank);
    const first = list[0];
    const fb = v.boards[first];
    const title = fb.status === 'won' ? `${nameOf(players, first)} wins the deal!` : 'Nobody solved this one';
    const rows = list.map((p, i) => {
      const b = v.boards[p];
      const t = v.tally[p] || {};
      return `<li class="${b.status}" style="--pc:${colorById(players[p]?.color).hex};--k:${i}">
        <span class="so-rk">${b.status === 'won' && b.rank === 1 ? '🏆' : b.rank}</span>${av(players, p)}<b>${nameOf(players, p)}</b>
        <span class="so-res">${b.status === 'won' ? `Solved in <b>${clock(b.end_ms)}</b>` : `${STATUS[b.status] || ''} · <b>${b.home}</b>/52 home`}</span>
        <span class="so-mv">${b.moves} moves</span>
        <span class="so-tal">${t.solved || 0}/${t.played || 0} solved${t.firsts ? ` · ${t.firsts} 🏆` : ''}</span></li>`;
    }).join('');
    html = `<div class="so-tv so-center"><div class="so-over">
      <div class="so-hero small">${['AS', 'AH', 'AC', 'AD'].map((c, i) => cardHtml(c, { style: `--i:${i}` })).join('')}</div>
      <h2>${title}</h2>
      <p class="so-lead">Deal ${v.deal} · ${settingsLine(v.settings)}</p>
      <ol class="so-final">${rows}</ol>
      <p class="so-wait">Next deal on any phone</p>
    </div></div>`;
  } else if (v.order.length === 1) {
    // Alone: the board big, mirroring the phone.
    const p = v.order[0];
    const b = v.boards[p];
    const fresh = freshCards(tv.up, `${v.deal}:${p}`, b);
    const sideW = Math.min(300 * u, W * 0.24);
    const cw = Math.min((W - sideW - 80 * u) / 7.6, (H - 60 * u) / 6.2, 120 * u);
    const hmax = (H - 60 * u) / cw - 1.4 - 0.3;
    const over = v.phase === 'over';
    const note = b.status === 'won' ? `<div class="so-note won">Solved in ${clock(b.end_ms)}! 🎉</div>`
      : b.status !== 'playing' ? `<div class="so-note out">${STATUS[b.status]} · ${b.home}/52 home</div>`
        : b.stuck ? '<div class="so-note stuck">No moves left</div>' : '';
    html = `<div class="so-tv so-solo">
      <div class="so-felt">${boardHtml(b, { cw, gap: cw * 0.12, hmax, dg: 0.14, ug: 0.44, draw3: v.settings.draw === 3, fresh })}</div>
      <aside class="so-panel" style="width:${sideW}px">
        <div class="so-who">${av(players, p, 'big')}<b>${nameOf(players, p)}</b></div>
        <div class="so-big" data-clock="${esc(p)}">${clock(timeOf(tv.clock, v, b))}</div>
        ${v.limit_ms && !over && b.status === 'playing' ? `<div class="so-limit">of ${clock(v.limit_ms)}</div>` : ''}
        ${homeBar(b)}
        <dl class="so-facts"><dt>Moves</dt><dd>${b.moves}</dd><dt>To uncover</dt><dd>${b.left_down}</dd><dt>Redeals left</dt><dd>${b.redeals_left < 0 ? '∞' : b.redeals_left}</dd></dl>
        ${note}
        <p class="so-dealinfo">Deal ${v.deal} · ${settingsLine(v.settings)}${v.fallback ? '<br><em>No winnable deal was found quickly, so this one is random.</em>' : v.verified ? '<br>A winnable deal' : ''}</p>
        ${over ? '<p class="so-wait">Next deal on the phone</p>' : ''}
      </aside>
    </div>`;
  } else {
    const n = v.order.length;
    const rows = n <= 3 ? 1 : 2;
    const cols = Math.ceil(n / rows);
    const sideW = Math.min(260 * u, W * 0.2);
    const gridW = W - sideW - 48 * u, gridH = H - 70 * u;
    const boxW = (gridW - (cols - 1) * 14 * u) / cols - 20 * u;
    const boxH = (gridH - (rows - 1) * 14 * u) / rows - 20 * u;
    const chrome = 7.4 * 16 * u; // head, home bar, stats, gaps and padding of a mini card
    let cw = Math.min(boxW / 7.7, (boxH - chrome) / 5.2, 70 * u);
    const hmax = (boxH - chrome) / cw - 1.4 - 0.25;
    const size = { cw, gap: cw * 0.1, hmax, dg: 0.12, ug: 0.44 };
    const ongoing = v.order.filter((p) => v.boards[p].status === 'playing').length;
    const lim = v.limit_ms ? `<span class="so-lim">left</span>` : '';
    html = `<div class="so-tv so-race">
      <header class="so-top">
        <span class="so-deal">Deal <b>${v.deal}</b> · ${settingsLine(v.settings)}</span>
        <span class="so-timer"><b data-clock="">${clockText(tv.clock, v, '')}</b>${lim}</span>
        <span class="so-sum">${v.fallback ? '<em>Random deal (no winnable one found quickly)</em> · ' : v.verified ? 'Winnable deal · ' : ''}${ongoing} playing</span>
      </header>
      <div class="so-main">
        <div class="so-grid ${cols >= 4 ? 'dense' : ''}" style="grid-template-columns:repeat(${cols}, minmax(0, 1fr));grid-template-rows:repeat(${rows}, minmax(0, 1fr))">${v.order.map((p) => miniCard(v, p, players, size)).join('')}</div>
        <aside class="so-side" style="width:${sideW}px"><h3>Standings</h3>${standings(v, players)}</aside>
      </div>
    </div>`;
  }
  el.innerHTML = html;
  tv.active = v.phase === 'play' ? v.order.filter((p) => players[p]?.bot && v.boards[p]?.status === 'playing').length : 0;

  // Celebrate each finished game once (not the ones already done when the
  // main screen first drew this deal).
  if (v.phase !== 'setup') {
    for (const p of v.order) {
      const k = `${v.deal}:${p}`;
      if (v.boards[p]?.status !== 'won' || tv.won.has(k)) continue;
      tv.won.add(k);
      if (!tv.init) continue;
      const box = v.order.length === 1 ? el : el.querySelector(`[data-pid="${CSS.escape(p)}"]`);
      const card = box?.querySelector('.so-found .so-card') || box?.querySelector('.so-found');
      const cw = card ? card.getBoundingClientRect().width : 40;
      cascade(rectsIn(box || el), { cw: Math.max(cw, 46), banner: `${av(players, p)}<b>${nameOf(players, p)}</b> solved it in ${clock(v.boards[p].end_ms)}`, ms: v.order.length === 1 ? 9000 : 6500 });
      sound('win');
    }
  }
  tv.init = true;

  clearInterval(tv.timer);
  if (v.phase === 'play') {
    tv.timer = setInterval(() => {
      if (!el.isConnected) { clearInterval(tv.timer); return; }
      tickClocks(el, tv.clock, v);
    }, 500);
  }
}

// ---------------------------------------------------------------- phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ph = {
  deal: null, sel: null, selAt: 0, seq: null, clock: {}, up: new Map(), last: null, timer: 0, tickAt: 0,
  confirm: 0, won: new Set(), init: false, drag: null, noClick: 0, shake: null, shakeAt: 0, phase: null, sentAt: 0,
};

const legalMap = (v) => {
  const m = new Map();
  for (const [from, n, to] of v.moves || []) {
    const k = `${from}:${n}`;
    if (!m.has(k)) m.set(k, []);
    m.get(k).push(to);
  }
  return m;
};

function phoneSize() {
  const W = Math.min(window.innerWidth || 390, 560) - 12;
  const gap = 4;
  const cw = Math.min((W - 6 * gap) / 7, 72);
  const head = document.querySelector('.ph-head')?.offsetHeight || 56;
  const avail = (window.innerHeight || 844) - head - 16 - 44 - 66 - (1.4 * cw + 10) - 18;
  return { cw, gap, hmax: Math.max(3, avail / cw), dg: 0.16, ug: 0.5 };
}

function rerender() {
  if (ph.last) renderPhone(ph.last.el, ph.last.v, ph.last.ctx);
}

function renderPhone(el, v, ctx) {
  useGameCss('solitaire');
  ph.last = { el, v, ctx };
  const { players, send } = ctx;
  if (v.spectator) {
    el.innerHTML = `<div class="so-phone"><div class="so-card1"><h2>Watching</h2><p class="muted">This game is under way. You can join the next one from the lobby.</p></div></div>`;
    return;
  }
  const b = v.boards[v.me];
  clockFor(ph.clock, v);
  if (ph.deal !== v.deal || ph.phase !== v.phase) {
    if (ph.deal !== v.deal) { ph.up = new Map(); ph.sel = null; }
    ph.deal = v.deal; ph.phase = v.phase;
  }
  // My board changed: forget the selection, play a sound for the move.
  if (b && ph.seq !== b.seq) {
    if (ph.seq != null && ph.init && b.seq > ph.seq) {
      const k = b.last;
      if (k === 'won') { /* the cascade below */ } else if (k === 'undo') sound('tick');
      else if (k === 'out' || k === 'time') vibrate(250);
      else sound('card');
      if (k === 'flip') vibrate(15, { silent: true });
    }
    ph.seq = b.seq; ph.sel = null;
  }
  const act = (a) => send({ ...a, deal: v.deal, t: Date.now() });
  const legal = legalMap(v);
  let body = '';

  if (v.phase === 'setup') {
    const s = v.settings;
    if (v.can_config) {
      const seg = (key, opts, cur, label) => `<div class="so-seg">${opts.map((o) => `<button class="${o === cur ? 'on' : ''}" data-cfg="${key}" data-val="${o}">${label(o)}</button>`).join('')}</div>`;
      body = `<div class="so-card1">
        <h2>Set up the deal</h2>
        <div class="so-field"><small>Draw</small>${seg('draw', v.draw_options, s.draw, (o) => `Draw ${o}`)}</div>
        <div class="so-field"><small>Redeals</small>${seg('redeals', v.redeal_options, s.redeals, (o) => (o < 0 ? 'Unlimited' : o))}</div>
        <div class="so-field"><small>Time limit</small>${seg('limit', v.limit_options, s.limit, (o) => (o ? `${o} min` : 'None'))}</div>
        <div class="so-field"><small>Deals</small>${seg('winnable', [true, false], s.winnable, (o) => (o ? 'Winnable only' : 'Any deal'))}</div>
        <div class="so-field"><small>Safe cards home by themselves</small>${seg('auto', [true, false], s.auto, (o) => (o ? 'On' : 'Off'))}</div>
        <p class="muted so-small">Everyone gets the same deal. Fastest to finish wins; the rest rank by cards home.</p>
      </div>
      <button class="btn primary big so-go" data-a="start">Deal</button>`;
    } else {
      body = `<div class="so-card1"><h2>Get ready</h2><p class="muted"><b>${nameOf(players, v.host)}</b> is setting up: ${settingsLine(s)}.</p>
        <p class="muted so-small">You all play the same deal on your phones. The main screen shows how everyone is doing.</p></div>`;
    }
  } else {
    const live = v.phase === 'play' && b.status === 'playing';
    // Selection: legal places for it.
    if (ph.sel && !legal.has(`${ph.sel.from}:${ph.sel.n}`)) ph.sel = null;
    const targets = new Set(ph.sel ? legal.get(`${ph.sel.from}:${ph.sel.n}`) : []);
    const fresh = freshCards(ph.up, `${v.deal}`, b);
    const size = phoneSize();
    const board = boardHtml(b, {
      ...size, draw3: v.settings.draw === 3, live, sel: ph.sel, targets, fresh,
      lift: ph.drag?.on ? ph.drag.src : null, minRows: 4,
    });
    const multi = v.order.length > 1;
    const t = timeOf(ph.clock, v, b);
    const status = `<div class="so-status">
      <span class="so-time"><b data-clock="${esc(v.me)}">${clock(t)}</b>${v.limit_ms && live ? `<small> / ${clock(v.limit_ms)}</small>` : ''}</span>
      <span>${b.moves} moves</span><span>${b.home}/52 home</span>
      ${multi ? `<span class="so-place">${ord(b.rank)} of ${v.order.length}</span>` : ''}</div>`;
    let note = '';
    if (v.phase === 'over' || !live) {
      const won = b.status === 'won';
      const left = v.order.filter((p) => v.boards[p].status === 'playing').length;
      const head = won ? (multi && b.rank === 1 ? 'You win the deal! 🏆' : 'Solved! 🎉') : STATUS[b.status] || 'Done';
      const sub = won ? `${clock(b.end_ms)} · ${b.moves} moves${multi ? ` · ${ord(b.rank)}` : ''}` : `${b.home} of 52 home${multi ? ` · ${ord(b.rank)} so far` : ''}`;
      note = `<div class="so-result ${won ? 'good' : 'none'}"><b>${head}</b><span>${sub}</span>
        ${v.phase === 'play' && left ? `<span class="muted">Waiting for ${left} more…</span>` : ''}</div>`;
      if (v.phase === 'over') {
        note += `<div class="so-btns"><button class="btn primary big" data-a="next">Next deal</button>${v.host === v.me ? '<button class="btn" data-a="settings">Settings</button>' : ''}</div>`;
      } else if (v.host === v.me) {
        note += `<div class="so-btns"><button class="btn" data-a="end">${ph.confirm > performance.now() ? 'Tap again to end the deal' : 'End the deal for everyone'}</button></div>`;
      }
    } else if (b.stuck) {
      note = `<div class="so-stuck"><b>No moves left</b><span>Nothing can go home or turn a card up. Undo, or give up.</span></div>`;
    }
    const giveArmed = ph.confirm > performance.now();
    const bar = live ? `<div class="so-bar2">
      <button class="btn" data-a="undo" ${v.can_undo ? '' : 'disabled'}>↶ Undo</button>
      <span class="so-hint">${ph.sel ? 'Tap where it goes' : v.settings.draw === 3 ? 'Draw 3' : 'Draw 1'}${b.redeals_left >= 0 ? ` · ${b.redeals_left} redeal${b.redeals_left === 1 ? '' : 's'} left` : ''}</span>
      <button class="btn ${b.stuck ? 'primary' : ''} ${giveArmed ? 'armed' : ''}" data-a="giveup">${giveArmed ? 'Sure?' : 'Give up'}</button>
    </div>` : '';
    body = `${status}<div class="so-felt ${live ? 'live' : 'done'}">${board}</div>${note}${bar}`;
  }

  el = freshRoot(el);
  el.innerHTML = `<div class="so-phone ${v.phase}">${body}</div>`;

  // My win: the cascade from my foundations.
  if (b && b.status === 'won') {
    const k = `${v.deal}`;
    if (!ph.won.has(k)) {
      ph.won.add(k);
      if (ph.init) {
        vibrate([60, 50, 60, 50, 160], { silent: true });
        sound('win');
        const card = el.querySelector('.so-found .so-card');
        cascade(rectsIn(el), { cw: card ? card.getBoundingClientRect().width : 48, ms: 6000 });
      }
    }
  }
  ph.init = true;

  // Shake a card that cannot move.
  if (ph.shake && performance.now() - ph.shakeAt < 500) {
    el.querySelector(`.so-board [data-c="${ph.shake}"]`)?.classList.add('so-no');
  }

  clearInterval(ph.timer);
  if (v.phase === 'play') {
    ph.timer = setInterval(() => {
      if (!el.isConnected) { clearInterval(ph.timer); return; }
      tickClocks(el, ph.clock, v);
      // The time limit ran out here: tell the main screen.
      if (v.limit_ms && elapsedNow(ph.clock, v) >= v.limit_ms && performance.now() - ph.tickAt > 3000) {
        ph.tickAt = performance.now();
        send({ type: 'tick', t: Date.now() });
      }
    }, 500);
  }

  // -------- taps
  const sendMove = (from, n, to) => { ph.sel = null; act({ type: 'move', from, n, to }); };
  const homeOf = (from, n) => (legal.get(`${from}:${n}`) || []).find((t) => t >= FOUND);

  onTap(el, '[data-cfg]', (btn) => {
    const key = btn.dataset.cfg;
    let val = btn.dataset.val;
    val = key === 'winnable' || key === 'auto' ? val === 'true' : +val;
    send({ type: 'config', [key]: val });
  });
  onTap(el, '[data-a]', (btn) => {
    const a = btn.dataset.a;
    if (a === 'start') send({ type: 'start', t: Date.now() });
    if (a === 'undo') { ph.sel = null; act({ type: 'undo' }); }
    if (a === 'next') act({ type: 'next' });
    if (a === 'settings') send({ type: 'settings' });
    if (a === 'giveup' || a === 'end') {
      if (ph.confirm > performance.now()) { ph.confirm = 0; act({ type: a }); }
      else { ph.confirm = performance.now() + 3000; vibrate(20, { silent: true }); rerender(); setTimeout(rerender, 3100); }
    }
  });
  onTap(el, '[data-stock]', () => {
    if (performance.now() < ph.noClick) return;
    ph.sel = null;
    if (v.can_draw) act({ type: 'draw' });
    else rerender();
  });
  onTap(el, '.so-board', (node, e) => {
    if (performance.now() < ph.noClick) return;
    if (e.target.closest('[data-stock]')) return;
    const card = e.target.closest('[data-from]');
    const place = e.target.closest('[data-to]');
    const now = performance.now();
    // A place for the selection: move there.
    if (ph.sel && place) {
      const to = +place.dataset.to;
      if ((legal.get(`${ph.sel.from}:${ph.sel.n}`) || []).includes(to)) { sendMove(ph.sel.from, ph.sel.n, to); return; }
    }
    if (card) {
      const from = +card.dataset.from, n = +card.dataset.n;
      // Double tap: home if it can go.
      if (ph.sel && ph.sel.from === from && ph.sel.n === n) {
        const h = now - ph.selAt < 450 ? homeOf(from, n) : undefined;
        if (h != null) { sendMove(from, n, h); return; }
        ph.sel = null; rerender(); return;
      }
      if (legal.has(`${from}:${n}`)) {
        ph.sel = { from, n }; ph.selAt = now; vibrate(8, { silent: true });
      } else {
        ph.sel = null; ph.shake = card.dataset.c; ph.shakeAt = now;
      }
      rerender();
      return;
    }
    if (ph.sel) { ph.sel = null; rerender(); }
  });

  // -------- drag and drop (pointer events; the listeners live on window, so
  // re-renders from other players do not break a drag)
  if (v.phase === 'play' && b?.status === 'playing') {
    el.querySelector('.so-board')?.addEventListener('pointerdown', (e) => {
      const card = e.target.closest('[data-from]');
      if (!card || e.button > 0) return;
      const src = { from: +card.dataset.from, n: +card.dataset.n };
      if (!legal.has(`${src.from}:${src.n}`)) return;
      startDrag(e, src, card);
    });
  }
}

function startDrag(e, src, card) {
  const d = { src, x0: e.clientX, y0: e.clientY, on: false, ghost: null, dx: 0, dy: 0, id: e.pointerId };
  ph.drag = d;
  const move = (ev) => {
    if (ev.pointerId !== d.id) return;
    if (!d.on) {
      if (Math.hypot(ev.clientX - d.x0, ev.clientY - d.y0) < 9) return;
      d.on = true;
      // The ghost: copies of the moving cards, following the finger.
      const r = card.getBoundingClientRect();
      d.dx = d.x0 - r.left; d.dy = d.y0 - r.top;
      const col = card.parentElement;
      const cards = src.from < 7 ? [...col.querySelectorAll('.so-card[data-from]')].filter((c) => +c.dataset.n <= src.n) : [card];
      const g = document.createElement('div');
      g.className = 'so-ghost-drag';
      g.style.setProperty('--cw', `${r.width}px`);
      const t0 = r.top;
      g.innerHTML = cards.map((c) => {
        const cr = c.getBoundingClientRect();
        const k = c.cloneNode(true);
        k.style.top = `${cr.top - t0}px`; k.style.left = '0px';
        k.classList.remove('so-sel', 'so-flip');
        return k.outerHTML;
      }).join('');
      document.body.append(g);
      d.ghost = g;
      ph.sel = src;
      rerender();
    }
    ev.preventDefault?.();
    d.ghost.style.transform = `translate(${ev.clientX - d.dx}px, ${ev.clientY - d.dy}px)`;
  };
  const up = (ev) => {
    if (ev.pointerId !== d.id) return;
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', up);
    window.removeEventListener('pointercancel', up);
    ph.drag = null;
    if (!d.on) return;
    d.ghost?.remove();
    ph.noClick = performance.now() + 350;
    const hit = document.elementFromPoint(ev.clientX, ev.clientY)?.closest('[data-to]');
    const L = ph.last;
    ph.sel = null;
    if (hit && L) {
      const to = +hit.dataset.to;
      const ok = (L.v.moves || []).some(([f, n, t]) => f === src.from && n === src.n && t === to);
      if (ok) { L.ctx.send({ type: 'move', from: src.from, n: src.n, to, deal: L.v.deal, t: Date.now() }); return; }
    }
    rerender();
  };
  window.addEventListener('pointermove', move, { passive: false });
  window.addEventListener('pointerup', up);
  window.addEventListener('pointercancel', up);
}

export default {
  id: 'solitaire',
  name: 'Solitaire',
  blurb: 'Klondike as a race: everyone plays the same deal on their phone, the main screen shows who is getting there first.',
  players: [1, 10],
  renderTV,
  renderPhone,
  // The main screen asks one bot per pause: with several bots still playing,
  // shorter pauses keep each of them at about one move a second.
  get botDelay() {
    if (tv.phase === 'setup') return 1500;
    if (tv.phase !== 'play') return 1100;
    return Math.max(300, Math.round(1100 / Math.max(1, tv.active)));
  },
};
