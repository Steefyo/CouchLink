// Mahjong renderers. The rules live in rust/games/mahjong (wasm).
// Main screen: the table from above. The wall is a square ring of stacks that
// shrinks as tiles are drawn (the next draw and the replacement end marked);
// each seat shows its exposed sets, flowers, how many tiles it holds and its
// discards in a grid in front of it, the last discard lit. Claims play out as
// a big banner; a win turns into the hand reveal with its faan and payments.
// Phone: your hand (tap to pick, tap again to discard), the claim buttons with
// a countdown, kongs and Mahjong on your turn, and a Ready hint.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const WIND = ['East', 'South', 'West', 'North'];
const WIND_CH = ['東', '南', '西', '北'];
const WIND_L = ['E', 'S', 'W', 'N'];
const NUM_CH = ['', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
const SUIT = ['Dots', 'Bamboo', 'Characters'];
const DRAGON = ['Red', 'Green', 'White'];
const POS = ['b', 'r', 't', 'l']; // seat 0 at the bottom, then counterclockwise
const CLAIM_MS = 6000;

const isSuit = (k) => k < 27;
const tileName = (k) => {
  if (k == null) return 'a hidden tile';
  if (k < 27) return `${(k % 9) + 1} ${SUIT[Math.floor(k / 9)]}`;
  if (k < 31) return `${WIND[k - 27]} wind`;
  if (k < 34) return `${DRAGON[k - 31]} dragon`;
  if (k < 38) return `Flower ${k - 33}`;
  return `Season ${k - 37}`;
};

// ------------------------------------------------------------------ tile art
//
// Original faces drawn on a 60 × 80 grid. Classic: traditional patterns and
// glyphs, with small corner numbers. Easy-read: a big numeral or letter in
// the corner and the pattern a little smaller, dragons labelled in words.

const INK = '#1B2A55', RED = '#C42430', GRN = '#1E7A46', BLU = '#1F5FA8';

const DOTS = {
  1: [[30, 40]], 2: [[30, 21], [30, 59]], 3: [[15, 16], [30, 40], [45, 64]],
  4: [[18, 22], [42, 22], [18, 58], [42, 58]], 5: [[17, 18], [43, 18], [30, 40], [17, 62], [43, 62]],
  6: [[19, 15], [41, 15], [19, 40], [41, 40], [19, 65], [41, 65]],
  7: [[13, 11], [30, 20], [47, 29], [19, 50], [41, 50], [19, 68], [41, 68]],
  8: [[19, 11], [41, 11], [19, 30], [41, 30], [19, 50], [41, 50], [19, 69], [41, 69]],
  9: [[14, 15], [30, 15], [46, 15], [14, 40], [30, 40], [46, 40], [14, 65], [30, 65], [46, 65]],
};
const DOT_R = [0, 16, 11.5, 9.5, 9.5, 8.5, 8.6, 7.4, 7.8, 7.4];
const DOT_C = {
  1: [RED], 2: [GRN, BLU], 3: [BLU, RED, GRN], 4: [BLU, GRN, GRN, BLU], 5: [BLU, GRN, RED, GRN, BLU],
  6: [GRN, GRN, RED, RED, RED, RED], 7: [GRN, GRN, GRN, RED, RED, RED, RED], 8: Array(8).fill(BLU),
  9: [BLU, BLU, BLU, RED, RED, RED, GRN, GRN, GRN],
};

function dots(n) {
  return DOTS[n].map(([x, y], i) => {
    const r = DOT_R[n], c = DOT_C[n][i];
    const petals = n === 1 ? Array.from({ length: 8 }, (_, j) => {
      const a = (j / 8) * Math.PI * 2;
      return `<circle cx="${(x + Math.cos(a) * r * 0.78).toFixed(1)}" cy="${(y + Math.sin(a) * r * 0.78).toFixed(1)}" r="${(r * 0.16).toFixed(1)}" fill="#FBF7EC"/>`;
    }).join('') : '';
    return `<circle cx="${x}" cy="${y}" r="${r}" fill="${c}"/><circle cx="${x}" cy="${y}" r="${(r * 0.64).toFixed(1)}" fill="#FBF7EC"/>${petals}<circle cx="${x}" cy="${y}" r="${(r * 0.36).toFixed(1)}" fill="${c}"/>`;
  }).join('');
}

const STICKS = {
  2: [[30, 7, 31], [30, 43, 31]],
  3: [[30, 7, 31], [18, 43, 31], [42, 43, 31]],
  4: [[19, 7, 31], [41, 7, 31], [19, 43, 31], [41, 43, 31]],
  5: [[15, 7, 31], [45, 7, 31], [30, 25, 31, RED], [15, 43, 31], [45, 43, 31]],
  6: [[15, 7, 31], [30, 7, 31], [45, 7, 31], [15, 43, 31], [30, 43, 31], [45, 43, 31]],
  7: [[30, 4, 21, RED], [15, 30, 21], [30, 30, 21], [45, 30, 21], [15, 55, 21], [30, 55, 21], [45, 55, 21]],
  8: [[12, 7, 31], [24, 7, 31], [36, 7, 31], [48, 7, 31], [12, 43, 31], [24, 43, 31], [36, 43, 31], [48, 43, 31]],
  9: [[15, 4, 22], [30, 4, 22, RED], [45, 4, 22], [15, 29, 22], [30, 29, 22, RED], [45, 29, 22], [15, 54, 22], [30, 54, 22, RED], [45, 54, 22]],
};

function stick(x, y, h, c = GRN, w = 7) {
  return `<rect x="${x - w / 2}" y="${y}" width="${w}" height="${h}" rx="${w / 2}" fill="${c}"/>
    <rect x="${x - w / 2 - 0.8}" y="${y + h / 2 - 1.2}" width="${w + 1.6}" height="2.4" rx="1.2" fill="${c}"/>
    <line x1="${x}" y1="${y + 3}" x2="${x}" y2="${y + h - 3}" stroke="#FBF7EC" stroke-width="1.2" opacity=".55"/>`;
}

function bamboo(n) {
  if (n === 1) {
    // One tall stalk with a pair of leaves and a red bud.
    return `${stick(30, 14, 60, GRN, 10)}
      <path d="M30 34 C 16 30, 9 20, 10 9 C 21 13, 28 22, 30 34Z" fill="${GRN}"/>
      <path d="M30 46 C 44 42, 52 32, 51 21 C 40 25, 32 34, 30 46Z" fill="#2E9E5B"/>
      <circle cx="30" cy="10" r="5" fill="${RED}"/>`;
  }
  const w = n === 8 ? 6 : 7;
  return STICKS[n].map(([x, y, h, c]) => stick(x, y, h, c || GRN, w)).join('');
}

const txt = (x, y, size, fill, s, extra = '') => `<text x="${x}" y="${y}" font-size="${size}" fill="${fill}" text-anchor="middle" ${extra}>${s}</text>`;
const CJK = 'font-family="\'Noto Serif CJK SC\',\'Noto Sans CJK SC\',\'Microsoft YaHei\',\'PingFang SC\',\'Hiragino Sans\',serif" font-weight="700"';
const LAT = 'font-family="\'Space Grotesk\',system-ui,sans-serif" font-weight="800"';

function bonusArt(k) {
  const n = k < 38 ? k - 33 : k - 37;
  const col = ['#2E9E5B', '#C42430', '#D9822B', '#1F5FA8'][n - 1];
  if (k < 38) {
    const petals = Array.from({ length: 5 }, (_, j) => {
      const a = (j / 5) * Math.PI * 2 - Math.PI / 2;
      return `<ellipse cx="${(30 + Math.cos(a) * 10).toFixed(1)}" cy="${(44 + Math.sin(a) * 10).toFixed(1)}" rx="7.5" ry="10" transform="rotate(${(a * 180 / Math.PI + 90).toFixed(0)} ${(30 + Math.cos(a) * 10).toFixed(1)} ${(44 + Math.sin(a) * 10).toFixed(1)})" fill="${col}" opacity=".9"/>`;
    }).join('');
    return `<path d="M30 56 C 30 64, 26 70, 22 75" stroke="${GRN}" stroke-width="2.5" fill="none"/>${petals}<circle cx="30" cy="44" r="5" fill="#F2C230"/>`;
  }
  const rays = Array.from({ length: 8 }, (_, j) => {
    const a = (j / 8) * Math.PI * 2;
    return `<line x1="${(32 + Math.cos(a) * 13).toFixed(1)}" y1="${(46 + Math.sin(a) * 13).toFixed(1)}" x2="${(32 + Math.cos(a) * 20).toFixed(1)}" y2="${(46 + Math.sin(a) * 20).toFixed(1)}" stroke="${col}" stroke-width="3.5" stroke-linecap="round"/>`;
  }).join('');
  return `${rays}<circle cx="32" cy="46" r="10" fill="${col}"/>`;
}

const faceCache = new Map();

/** The SVG inside a tile, for kind k. */
function face(k, easy) {
  const key = `${k}:${easy ? 1 : 0}`;
  if (faceCache.has(key)) return faceCache.get(key);
  let s;
  if (k < 27) {
    const n = (k % 9) + 1, su = Math.floor(k / 9);
    if (su === 2) {
      s = easy
        ? `${txt(30, 46, 44, INK, n, LAT)}${txt(30, 72, 19, RED, '萬', CJK)}`
        : `${txt(30, 34, 27, INK, NUM_CH[n], CJK)}${txt(30, 70, 30, RED, '萬', CJK)}${txt(8, 11, 10, INK, n, LAT)}`;
    } else {
      const art = su === 0 ? dots(n) : bamboo(n);
      s = easy
        ? `<g transform="translate(16 18) scale(.73)">${art}</g>${txt(10, 21, 21, su === 0 ? BLU : GRN, n, LAT)}`
        : art;
    }
  } else if (k < 31) {
    const w = k - 27;
    s = easy
      ? `${txt(30, 49, 46, INK, WIND_L[w], LAT)}${txt(30, 72, 15, INK, WIND_CH[w], CJK)}`
      : `${txt(30, 54, 40, INK, WIND_CH[w], CJK)}${txt(8, 12, 10, INK, WIND_L[w], LAT)}`;
  } else if (k < 34) {
    const d = k - 31;
    const col = [RED, GRN, BLU][d];
    const glyph = (y, size) => (d === 2
      ? `<rect x="${30 - size * 0.42}" y="${y - size * 0.84}" width="${size * 0.84}" height="${size}" rx="3" fill="none" stroke="${BLU}" stroke-width="${size * 0.09}"/><rect x="${30 - size * 0.27}" y="${y - size * 0.66}" width="${size * 0.54}" height="${size * 0.64}" rx="2" fill="none" stroke="${BLU}" stroke-width="${size * 0.04}"/>`
      : txt(30, y, size, col, d === 0 ? '中' : '發', CJK));
    s = easy
      ? `${glyph(d === 2 ? 52 : 48, d === 2 ? 40 : 36)}${txt(30, 72, 12, col, DRAGON[d].toUpperCase(), LAT + ' letter-spacing=".5"')}`
      : glyph(d === 2 ? 64 : 56, d === 2 ? 52 : 42);
  } else {
    const n = k < 38 ? k - 33 : k - 37;
    s = `${bonusArt(k)}${txt(11, 22, easy ? 20 : 15, INK, n, LAT)}${easy ? txt(32, 77, 9, INK, k < 38 ? 'FLOWER' : 'SEASON', LAT) : ''}`;
  }
  faceCache.set(key, s);
  return s;
}

/** A face-up tile. */
function tile(k, easy, { cls = '', attrs = '' } = {}) {
  if (k == null) return back(cls);
  return `<span class="mj-t ${cls}" ${attrs} title="${tileName(k)}"><svg viewBox="0 0 60 80" aria-hidden="true">${face(k, easy)}</svg></span>`;
}
const back = (cls = '') => `<span class="mj-t mj-back ${cls}"></span>`;

/** An exposed set; a concealed kong (tile hidden) shows four backs. */
function meld(m, easy, cls = '') {
  let ts;
  if (m.kind === 'chow') ts = [m.tile, m.tile + 1, m.tile + 2];
  else if (m.kind === 'pung') ts = [m.tile, m.tile, m.tile];
  else ts = [m.tile, m.tile, m.tile, m.tile];
  const hidden = m.kind === 'concealed_kong';
  // A concealed kong known to its owner: the ends face down, the middle two up.
  const html = ts.map((t, i) => (hidden && (t == null || i === 0 || i === 3)) ? back(cls) : tile(t, easy, { cls: `${cls} ${m.claimed === t && i === ts.indexOf(m.claimed) ? 'claimed' : ''}` })).join('');
  return `<span class="mj-meld">${html}</span>`;
}

// ------------------------------------------------------------------ helpers

const pidAt = (v, seat) => v.order[seat];
const pl = (v, players, seat) => players[pidAt(v, seat)] || {};
const nameAt = (v, players, seat) => esc(pl(v, players, seat).name || WIND[seat]);
const hexAt = (v, players, seat) => colorById(pl(v, players, seat).color).hex;

function face2(v, players, seat, cls = '') {
  const p = pl(v, players, seat);
  const inner = p.bot ? '🤖' : esc((String(p.name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="av mj-av ${cls}" style="--pc:${colorById(p.color).hex}">${inner}</span>`;
}

const windBadge = (w, cls = '') => `<span class="mj-wind ${cls}" title="${WIND[w]} seat"><b>${WIND_CH[w]}</b><i>${WIND_L[w]}</i></span>`;

function eventText(e, v, players) {
  const who = nameAt(v, players, e.seat);
  switch (e.kind) {
    case 'discard': return `${who} discards ${tileName(e.tile)}`;
    case 'pung': return `${who} pungs ${tileName(e.tile)}`;
    case 'chow': return `${who} chows ${tileName(e.tile)}`;
    case 'kong': return `${who} kongs ${tileName(e.tile)}`;
    case 'concealed_kong': return `${who} declares a concealed kong`;
    case 'adding_kong': return `${who} adds ${tileName(e.tile)} to a pung…`;
    case 'added_kong': return `${who} makes a kong of ${tileName(e.tile)}`;
    case 'flower': return `${who} sets aside ${tileName(e.tile)}`;
    case 'win': return `${who} wins!`;
    case 'exhausted': return 'The wall is empty: a draw';
    case 'deal': return `${who} breaks the wall`;
    default: return '';
  }
}

const BANNER = { pung: 'PUNG!', chow: 'CHOW!', kong: 'KONG!', concealed_kong: 'KONG!', added_kong: 'KONG!', win: 'MAHJONG!', exhausted: 'DRAW' };

// ------------------------------------------------------------------ timing

const clock = { seen: new Map(), claim: new Map() };
function ageOf(seq) {
  const now = performance.now();
  if (!clock.seen.size) { clock.seen.set(seq, now - 99000); }
  if (!clock.seen.has(seq)) clock.seen.set(seq, now);
  if (clock.seen.size > 200) clock.seen.delete(clock.seen.keys().next().value);
  return (now - clock.seen.get(seq)) / 1000;
}
function claimAge(id) {
  const now = performance.now();
  if (!clock.claim.has(id)) clock.claim.set(id, now);
  if (clock.claim.size > 50) clock.claim.delete(clock.claim.keys().next().value);
  return (now - clock.claim.get(id)) / 1000;
}
const delay = (age, d = 0) => `animation-delay:${(d - age).toFixed(2)}s`;

// -------------------------------------------------------------------- main screen

function wallRing(v) {
  const w = v.wall;
  if (!w) return '';
  const out = [];
  for (let p = 0; p < 72; p++) {
    const side = Math.floor(p / 18), i = p % 18;
    const h = w.ring[p];
    const mark = p === w.next && w.left ? 'next' : p === w.back && w.left ? 'tail' : '';
    out.push(`<i class="mj-st s${side} h${h} ${mark}" style="--i:${i}"></i>`);
  }
  return `<div class="mj-ring">${out.join('')}</div>`;
}

// Whether the last discard has only just landed (it animates once).
let tvFresh = false;

function pool(v, seat, easy) {
  const s = v.seats[seat];
  const last = v.last && v.last[0] === seat ? s.discards.length - 1 : -1;
  const lit = v.phase === 'play' && last >= 0 && !s.discards[last]?.taken;
  return `<div class="mj-pool p-${POS[seat]}">${s.discards.map((d, i) => (d.taken ? ''
    : tile(d.tile, easy, { cls: `xs ${i === last && lit ? `last ${tvFresh ? 'fresh' : ''}` : ''}` }))).join('')}</div>`;
}

function seatPanel(v, players, seat, easy) {
  const s = v.seats[seat];
  const on = v.phase === 'play' && v.turn === seat && v.step === 'discard';
  const dealer = v.dealer === seat ? '<span class="mj-dealer">Dealer</span>' : '';
  const flowers = s.flowers.length ? `<span class="mj-flowers">${s.flowers.map((f) => tile(f, easy, { cls: 'xs' })).join('')}</span>` : '';
  const melds = s.melds.map((m) => meld(m, easy, 'sm')).join('');
  const count = v.phase === 'play' || v.phase === 'done' ? s.tiles : 0;
  const backs = Array.from({ length: count }, () => '<i></i>').join('');
  const score = `${s.score > 0 ? '+' : s.score < 0 ? '−' : ''}${Math.abs(s.score)}`;
  return `<div class="mj-plate at-${POS[seat]} ${on ? 'on' : ''}" style="--pc:${hexAt(v, players, seat)}">${dealer}
      <div class="mj-plate-row">${face2(v, players, seat)}${windBadge(s.wind)}</div>
      <div class="mj-plate-t"><b>${nameAt(v, players, seat)}</b><small>${WIND[s.wind]} · ${score}</small></div></div>
    <div class="mj-seat at-${POS[seat]} ${on ? 'on' : ''}">
      <div class="mj-sets">${melds}${flowers}</div>
      <div class="mj-backs" title="${count} tiles in hand">${backs}<small>${count ? `${count} tiles` : ''}</small></div>
    </div>`;
}

function dice(vals, age) {
  return `<div class="mj-dice ${age < 1.6 ? 'roll' : ''}" style="${age < 1.6 ? delay(age) : ''}">${vals.map((d) => `<span class="mj-die d${d}">${Array.from({ length: d }, () => '<i></i>').join('')}</span>`).join('')}</div>`;
}

function renderTV(el, v, { players }) {
  useGameCss('mahjong');
  const easy = v.opts.easy;
  const e = v.event;
  const age = e ? ageOf(e.seq) : 99;
  if (e && age < 0.3) {
    if (BANNER[e.kind]) sound(e.kind === 'win' ? 'win' : e.kind === 'exhausted' ? 'lose' : 'alert');
    else if (e.kind === 'discard') sound('card');
    else if (e.kind === 'deal') sound('dice');
  }

  tvFresh = e?.kind === 'discard' && age < 0.35;
  const dealAge = (() => {
    const d = (v.log || []).filter((x) => x.kind === 'deal').pop();
    return d ? ageOf(d.seq) : 99;
  })();

  let center = '';
  if (v.phase === 'play' || v.phase === 'done') {
    center = `<div class="mj-center">
      <div class="mj-prev"><b>${WIND_CH[v.prevailing]}</b><span>${WIND[v.prevailing]} round</span></div>
      <div class="mj-left"><b>${v.wall?.left ?? 0}</b><small>tiles left</small></div>
      ${v.wall ? dice(v.wall.dice, dealAge) : ''}
    </div>`;
  }

  let overlay = '';
  if (v.phase === 'setup') overlay = setupPanel(v, players);
  else if (v.phase === 'roll') overlay = rollPanel(v, players);
  else if (v.phase === 'done' && v.result) overlay = revealPanel(v, players, easy, age);
  else if (v.phase === 'over') overlay = overPanel(v, players);

  let banner = '';
  if (e && BANNER[e.kind] && age < 2.2 && v.phase !== 'over') {
    banner = `<div class="mj-banner k-${e.kind}" style="--pc:${hexAt(v, players, e.seat)};${delay(age)}"><b>${BANNER[e.kind]}</b><span>${e.kind === 'exhausted' ? 'The wall ran out' : nameAt(v, players, e.seat)}</span></div>`;
  }

  el.innerHTML = `<div class="mj-tv ${easy ? 'easy' : ''}">
    ${leftPanel(v, players)}
    <div class="mj-tablewrap"><div class="mj-table ${v.phase}">
      ${[0, 1, 2, 3].map((s) => seatPanel(v, players, s, easy)).join('')}
      <div class="mj-ringbox">${wallRing(v)}
        <div class="mj-inner">${v.phase === 'play' || v.phase === 'done' ? [0, 1, 2, 3].map((s) => pool(v, s, easy)).join('') : ''}${center}</div>
      </div>
      ${overlay}
      ${banner}
    </div></div>
    ${rightPanel(v, players, easy)}
  </div>`;
}

function leftPanel(v, players) {
  const rows = [0, 1, 2, 3].map((s) => {
    const x = v.seats[s];
    return `<li class="${v.dealer === s ? 'dealer' : ''}" style="--pc:${hexAt(v, players, s)}">${windBadge(x.wind, 'sm')}${face2(v, players, s, 'sm')}<span class="nm">${nameAt(v, players, s)}</span><b class="${x.score < 0 ? 'neg' : ''}">${x.score > 0 ? '+' : x.score < 0 ? '−' : ''}${Math.abs(x.score)}</b></li>`;
  }).join('');
  const rounds = v.rounds === 1 ? 'East round only' : 'Four winds';
  return `<aside class="mj-side">
    <div class="mj-box mj-round"><div class="mj-big">${WIND_CH[v.prevailing]}</div><div><b>${WIND[v.prevailing]} round</b><small>Hand ${v.hand_no}${v.repeat ? ` · dealer again ×${v.repeat}` : ''}</small><small>${rounds} · min ${v.opts.min_faan} faan</small></div></div>
    <div class="mj-box"><div class="mj-cap">Scores</div><ul class="mj-scores">${rows}</ul></div>
    <div class="mj-box mj-key"><div class="mj-cap">Dealer</div><b>${nameAt(v, players, v.dealer)}</b><small>East seat this hand</small></div>
  </aside>`;
}

function rightPanel(v, players, easy) {
  let now = '';
  if (v.phase === 'play') {
    if (v.claim) {
      const a = claimAge(v.claim.id);
      const left = Math.max(0, CLAIM_MS / 1000 - a);
      now = `<div class="mj-box mj-now claim"><div class="mj-cap">${v.claim.rob ? 'Rob the kong?' : 'Claims'}</div>
        ${tile(v.claim.tile, easy, { cls: 'lg' })}
        <p>${v.claim.rob ? `${nameAt(v, players, v.claim.from)} is adding a kong` : `${nameAt(v, players, v.claim.from)} discarded`} · waiting for calls</p>
        <div class="mj-bar" data-clock><i style="animation-duration:${CLAIM_MS}ms;${delay(a)}"></i></div>
        <small>${left > 0 ? '' : 'Waiting on a phone…'}</small></div>`;
    } else {
      const bot = pl(v, players, v.turn).bot;
      now = `<div class="mj-box mj-now" style="--pc:${hexAt(v, players, v.turn)}"><div class="mj-cap">Turn</div>
        <div class="mj-who">${face2(v, players, v.turn)}<b>${nameAt(v, players, v.turn)}</b></div>
        <p>${bot ? 'is thinking…' : 'picks a discard on their phone'}</p>
        ${v.last ? `<div class="mj-lastd"><small>Last discard · ${nameAt(v, players, v.last[0])}</small>${tile(v.last[1], easy, { cls: 'lg' })}</div>` : ''}</div>`;
    }
  }
  const log = (v.log || []).filter((x) => x.kind !== 'discard' || true).slice(-6).reverse()
    .map((x) => `<li style="--pc:${hexAt(v, players, x.seat)}">${eventText(x, v, players)}</li>`).join('');
  return `<aside class="mj-side right">${now}<div class="mj-box mj-log"><div class="mj-cap">At the table</div><ul>${log || '<li class="muted">The game is about to start</li>'}</ul></div></aside>`;
}

function setupPanel(v, players) {
  return `<div class="mj-over-panel"><div class="mj-cap">Hong Kong mahjong</div><h2>${nameAt(v, players, 0)} sets up the game</h2>
    <p>On their phone: the minimum faan to win and how long to play.</p>
    <div class="mj-chips"><span>Minimum <b>${v.opts.min_faan} faan</b></span><span><b>${v.opts.full ? 'Four winds' : 'East round only'}</b></span><span>Faces <b>${v.opts.easy ? 'Easy-read' : 'Classic'}</b></span></div></div>`;
}

function rollPanel(v, players) {
  const bot = pl(v, players, v.dealer).bot;
  return `<div class="mj-over-panel slim"><div class="mj-cap">Hand ${v.hand_no} · ${WIND[v.prevailing]} round</div>
    <h2>${nameAt(v, players, v.dealer)} deals</h2><p>${bot ? 'Rolling the dice…' : 'Roll the dice on your phone to break the wall.'}</p>
    <div class="mj-dice idle">${[3, 5, 1].map((d) => `<span class="mj-die d${d}">${Array.from({ length: d }, () => '<i></i>').join('')}</span>`).join('')}</div></div>`;
}

function payRow(v, players, r) {
  return `<ul class="mj-pay">${[0, 1, 2, 3].map((s) => `<li style="--pc:${hexAt(v, players, s)}">${face2(v, players, s, 'sm')}<span>${nameAt(v, players, s)}</span><b class="${r.pay[s] > 0 ? 'pos' : r.pay[s] < 0 ? 'neg' : ''}">${r.pay[s] > 0 ? '+' : r.pay[s] < 0 ? '−' : ''}${Math.abs(r.pay[s])}</b></li>`).join('')}</ul>`;
}

function revealPanel(v, players, easy, age) {
  const r = v.result;
  const waiting = [0, 1, 2, 3].filter((s) => !v.ready[s]).map((s) => nameAt(v, players, s));
  const next = `<p class="mj-next">${waiting.length ? `Next hand when everyone taps Next · ${waiting.join(', ')}` : 'Dealing…'}</p>`;
  const show = `animation-delay:${(r.winner == null ? 0.6 : 1.4) - age}s`;
  if (r.winner == null) {
    return `<div class="mj-over-panel reveal draw" style="${show}"><div class="mj-cap">Hand ${r.hand_no}</div><h2>A draw</h2><p>The wall ran out. Nobody pays.</p>${next}</div>`;
  }
  const w = r.winner;
  const how = r.how === 'self_drawn' ? 'self-drawn' : r.how === 'robbed' ? `robbing ${nameAt(v, players, r.from)}'s kong` : `on ${nameAt(v, players, r.from)}'s discard`;
  // The winning tile last and lit.
  const hand = [...r.hand];
  const wi = r.tile != null ? hand.lastIndexOf(r.tile) : -1;
  if (wi >= 0) hand.splice(wi, 1);
  const sc = r.score;
  return `<div class="mj-over-panel reveal" style="--pc:${hexAt(v, players, w)};${show}">
    <div class="mj-cap">Hand ${r.hand_no} · ${WIND[v.seats[w].wind]} seat</div>
    <h2>${face2(v, players, w)} ${nameAt(v, players, w)} wins ${how}</h2>
    <div class="mj-rhand">${hand.map((t) => tile(t, easy, { cls: 'md' })).join('')}${r.tile != null ? tile(r.tile, easy, { cls: 'md win' }) : ''}
      ${r.melds.map((m) => meld({ ...m, kind: m.kind === 'concealed_kong' ? 'kong' : m.kind }, easy, 'md')).join('')}
      ${r.flowers.map((f) => tile(f, easy, { cls: 'sm' })).join('')}</div>
    <div class="mj-rgrid">
      <ul class="mj-faan">${sc.lines.map((l) => `<li><span>${esc(l.name)}</span><b>${l.faan}</b></li>`).join('')}
        <li class="tot"><span>Total${sc.lines.reduce((a, l) => a + l.faan, 0) > sc.faan ? ' (limit)' : ''}</span><b>${sc.faan} faan</b></li></ul>
      ${payRow(v, players, r)}
    </div>${next}</div>`;
}

function overPanel(v, players) {
  const order = [0, 1, 2, 3].sort((a, b) => v.seats[b].score - v.seats[a].score);
  const top = v.seats[order[0]].score;
  return `<div class="mj-over-panel"><div class="mj-cap">${v.rounds === 1 ? 'East round' : 'Four winds'} · ${v.history.length} hands</div>
    <h2>${order.filter((s) => v.seats[s].score === top).map((s) => nameAt(v, players, s)).join(' & ')} win${order.filter((s) => v.seats[s].score === top).length > 1 ? '' : 's'}!</h2>
    <ol class="mj-final">${order.map((s) => `<li style="--pc:${hexAt(v, players, s)}">${face2(v, players, s)}<span>${nameAt(v, players, s)}</span><b>${v.seats[s].score > 0 ? '+' : v.seats[s].score < 0 ? '−' : ''}${Math.abs(v.seats[s].score)}</b></li>`).join('')}</ol>
    <p class="mj-next">Tap Rematch on a phone to play again</p></div>`;
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

let SORT = true;
try { SORT = localStorage.getItem('couchlink-mj-sort') !== 'off'; } catch { /* storage blocked */ }

const ui = { sel: null, order: [], turnKey: null, claimId: null, claimAt: 0, timer: 0, sentPass: null, evSeen: null, doneSeen: null };

/** Keeps the player's own order when auto-sort is off: tiles still held stay
 *  where they were, new ones go to the right. */
function arrange(hand, drawn) {
  if (SORT) {
    const h = [...hand];
    if (drawn != null) {
      const i = h.indexOf(drawn);
      if (i >= 0) h.splice(i, 1);
      return { tiles: h, drawn };
    }
    return { tiles: h, drawn: null };
  }
  const left = [...hand];
  const out = [];
  for (const t of ui.order) {
    const i = left.indexOf(t);
    if (i >= 0) { out.push(t); left.splice(i, 1); }
  }
  out.push(...left);
  ui.order = out;
  return { tiles: out, drawn: null };
}

function renderPhone(el, v, ctx) {
  useGameCss('mahjong');
  const { send, players } = ctx;
  const easy = v.opts.easy;
  if (v.spectator) {
    el.innerHTML = '<div class="mj-phone"><p class="muted center">Watching this game on the main screen.</p></div>';
    return;
  }
  const me = v.me;
  const rerender = () => renderPhone(el, v, ctx);

  // Buzz once per event that concerns this phone.
  const turnKey = v.my_turn ? `${v.hand_no}:${v.seq}` : null;
  if (v.my_turn && ui.turnKey == null) vibrate(40);
  ui.turnKey = v.my_turn ? (ui.turnKey || turnKey) : null;
  const claimId = v.claim && !v.claim.answered ? v.claim.id : null;
  if (claimId !== ui.claimId) {
    clearTimeout(ui.timer);
    ui.claimId = claimId;
    ui.claimAt = performance.now();
    if (claimId != null) {
      vibrate(v.claim.opts.win != null ? [60, 40, 60, 40, 120] : [30, 40, 30]);
      ui.timer = setTimeout(() => {
        if (ui.claimId === claimId && ui.sentPass !== claimId) { ui.sentPass = claimId; send({ type: 'pass', id: claimId }); }
      }, CLAIM_MS);
    }
  }
  if (v.event && v.event.seq !== ui.evSeen) {
    const first = ui.evSeen == null;
    ui.evSeen = v.event.seq;
    if (!first && v.event.kind === 'win') {
      const r = v.result;
      const mine = r && r.winner === me;
      vibrate(mine ? [80, 50, 80, 50, 200] : r && r.from === me ? [250] : [60]);
      sound(mine ? 'win' : 'lose');
    }
  }
  if (!v.my_turn) ui.sel = null;

  el = freshRoot(el);
  let body;
  if (v.phase === 'setup') body = setupPhone(v, players);
  else if (v.phase === 'roll') body = rollPhone(v, players);
  else if (v.phase === 'over') body = overPhone(v, players);
  else body = playPhone(v, players, easy);
  el.innerHTML = `<div class="mj-phone ${easy ? 'easy' : ''} ${v.my_turn ? 'turn' : ''}">${topStrip(v, players)}${body}
    <div class="mj-ph-tools">
      <button class="mj-tog" data-faces>${easy ? 'Faces: Easy-read' : 'Faces: Classic'}</button>
      ${v.phase === 'play' || v.phase === 'done' ? `<button class="mj-tog ${SORT ? 'on' : ''}" data-sort>Auto-sort ${SORT ? 'on' : 'off'}</button>` : ''}
    </div></div>`;

  onTap(el, '[data-faces]', () => send({ type: 'faces', easy: !easy }));
  onTap(el, '[data-sort]', () => {
    SORT = !SORT;
    try { localStorage.setItem('couchlink-mj-sort', SORT ? 'on' : 'off'); } catch { /* storage blocked */ }
    ui.sel = null;
    rerender();
  });
  onTap(el, '[data-min]', (b) => send({ type: 'settings', min_faan: +b.dataset.min, full: v.opts.full }));
  onTap(el, '[data-full]', (b) => send({ type: 'settings', min_faan: v.opts.min_faan, full: b.dataset.full === '1' }));
  onTap(el, '[data-a="start"]', () => send({ type: 'start' }));
  onTap(el, '[data-a="roll"]', () => { sound('dice'); vibrate(30, { silent: true }); send({ type: 'roll' }); });
  onTap(el, '[data-a="next"]', () => send({ type: 'next' }));
  onTap(el, '[data-a="rematch"]', () => send({ type: 'rematch' }));
  onTap(el, '[data-a="mahjong"]', () => { vibrate(20); send({ type: 'mahjong' }); });
  onTap(el, '[data-kong]', (b) => { vibrate(20); ui.sel = null; send({ type: 'kong', tile: +b.dataset.kong }); });
  onTap(el, '[data-call]', (b) => {
    const call = b.dataset.call;
    const id = v.claim?.id;
    clearTimeout(ui.timer);
    vibrate(15);
    if (call === 'pass') { ui.sentPass = id; send({ type: 'pass', id }); }
    else send({ type: 'claim', call, low: b.dataset.low != null ? +b.dataset.low : undefined, id });
  });
  onTap(el, '.mj-hand [data-i]', (b) => {
    if (!v.can_discard) return;
    const i = +b.dataset.i;
    if (ui.sel === i) {
      const t = +b.dataset.t;
      ui.sel = null;
      sound('card');
      vibrate(12, { silent: true });
      if (!SORT) { const k = ui.order.indexOf(t); if (k >= 0) ui.order.splice(k, 1); }
      send({ type: 'discard', tile: t });
      return;
    }
    ui.sel = i;
    vibrate(6, { silent: true });
    rerender();
  });
}

function topStrip(v, players) {
  const s = v.seats[v.me];
  return `<div class="mj-ph-top">${windBadge(s.wind)}<div><b>${WIND[s.wind]} seat${v.dealer === v.me ? ' · Dealer' : ''}</b>
    <small>${WIND[v.prevailing]} round · hand ${v.hand_no}${v.wall ? ` · ${v.wall.left} left` : ''}</small></div>
    <div class="mj-ph-score ${s.score < 0 ? 'neg' : ''}">${s.score > 0 ? '+' : s.score < 0 ? '−' : ''}${Math.abs(s.score)}<small>points</small></div></div>`;
}

function setupPhone(v, players) {
  if (!v.can_setup) {
    return `<div class="mj-ph-wait"><h2>Mahjong</h2><p>${nameAt(v, players, 0)} is choosing the rules…</p>
      <div class="pill">Minimum ${v.opts.min_faan} faan · ${v.opts.full ? 'four winds' : 'East round only'}</div></div>`;
  }
  const seg = (attr, val, label, on) => `<button class="${on ? 'on' : ''}" data-${attr}="${val}">${label}</button>`;
  return `<div class="mj-ph-setup"><h2>Set up the game</h2>
    <label>Minimum faan to win</label>
    <div class="mj-seg">${[0, 1, 3].map((m) => seg('min', m, `${m} faan`, v.opts.min_faan === m)).join('')}</div>
    <label>Length</label>
    <div class="mj-seg">${seg('full', 0, 'East round only', !v.opts.full)}${seg('full', 1, 'Four winds', v.opts.full)}</div>
    <p class="muted small">Four winds is a long game: at least sixteen hands.</p>
    <button class="btn primary big" data-a="start">Start</button></div>`;
}

function rollPhone(v, players) {
  if (!v.can_roll) {
    return `<div class="mj-ph-wait"><h2>Hand ${v.hand_no}</h2><p>${nameAt(v, players, v.dealer)} rolls the dice to break the wall…</p></div>`;
  }
  return `<div class="mj-ph-wait"><h2>You deal</h2><p>Roll the dice to break the wall.</p>
    <button class="mj-rollbtn" data-a="roll"><span class="mj-dice idle">${[4, 2, 6].map((d) => `<span class="mj-die d${d}">${Array.from({ length: d }, () => '<i></i>').join('')}</span>`).join('')}</span><b>Roll the dice</b></button></div>`;
}

function overPhone(v, players) {
  const order = [0, 1, 2, 3].sort((a, b) => v.seats[b].score - v.seats[a].score);
  const place = order.indexOf(v.me) + 1;
  return `<div class="mj-ph-wait"><h2>${place === 1 ? 'You win!' : `You finish ${['', '1st', '2nd', '3rd', '4th'][place]}`}</h2>
    <ol class="mj-final ph">${order.map((s) => `<li class="${s === v.me ? 'me' : ''}" style="--pc:${hexAt(v, players, s)}">${face2(v, players, s, 'sm')}<span>${nameAt(v, players, s)}</span><b>${v.seats[s].score}</b></li>`).join('')}</ol>
    <button class="btn primary big" data-a="rematch">Rematch</button></div>`;
}

function readyLine(v, easy, list, lead) {
  return `<div class="mj-ready"><span>${lead}</span><span class="mj-ready-t">${list}</span></div>`;
}

function playPhone(v, players, easy) {
  const me = v.me;
  const { tiles, drawn } = arrange(v.hand, v.drawn);
  const all = drawn != null ? [...tiles, drawn] : tiles;
  if (ui.sel != null && ui.sel >= all.length) ui.sel = null;
  const sel = ui.sel != null ? all[ui.sel] : null;
  const readyAfter = new Map((v.ready_after || []).map((r) => [r.discard, r.waits]));

  // ---- status / claim panel
  let status = '';
  if (v.phase === 'done' && v.result) {
    const r = v.result;
    const mine = r.pay[me];
    const head = r.winner == null ? 'A draw: the wall ran out' : r.winner === me ? `You win · ${r.score.faan} faan` : `${nameAt(v, players, r.winner)} wins · ${r.score.faan} faan`;
    status = `<div class="mj-ph-result ${r.winner === me ? 'win' : mine < 0 ? 'lose' : ''}"><b>${head}</b>
      <span>${mine > 0 ? `+${mine} for you` : mine < 0 ? `You pay ${-mine}` : 'Nothing changes hands for you'}</span>
      ${r.score ? `<small>${r.score.lines.map((l) => `${esc(l.name)} ${l.faan}`).join(' · ')}</small>` : ''}
      ${v.can_next ? '<button class="btn primary big" data-a="next">Next hand</button>' : '<div class="pill">Waiting for the others…</div>'}</div>`;
  } else if (v.claim && !v.claim.answered) {
    const c = v.claim, o = c.opts;
    const a = (performance.now() - ui.claimAt) / 1000;
    const btn = (call, label, extra = '', cls = '') => `<button class="mj-call ${cls}" data-call="${call}" ${extra}>${label}</button>`;
    const chows = (o.chows || []).map((low) => btn('chow', `<span>Chow</span><span class="mj-mini">${[low, low + 1, low + 2].map((t) => tile(t, easy, { cls: `xs ${t === c.tile ? 'claimed' : ''}` })).join('')}</span>`, `data-low="${low}"`, 'chow')).join('');
    status = `<div class="mj-claim"><div class="mj-claim-h">${tile(c.tile, easy, { cls: 'md' })}<div><b>${c.rob ? `${nameAt(v, players, c.from)} adds a kong` : `${nameAt(v, players, c.from)} discarded`}</b><small>${tileName(c.tile)}</small></div></div>
      <div class="mj-bar" data-clock><i style="animation-duration:${CLAIM_MS}ms;${delay(a)}"></i></div>
      <div class="mj-calls">${o.win != null ? btn('win', `Mahjong! <small>${o.win} faan</small>`, '', 'win') : ''}${o.kong ? btn('kong', 'Kong') : ''}${o.pung ? btn('pung', 'Pung') : ''}${chows}${btn('pass', 'Pass', '', 'pass')}</div></div>`;
  } else if (v.claim && v.claim.answered) {
    status = `<div class="mj-status">${v.claim.answered === 'pass' ? 'Passed' : `You called ${v.claim.answered}`} · waiting for the others…</div>`;
  } else if (v.my_turn) {
    const extra = [];
    if (v.mahjong != null) extra.push(`<button class="mj-call win" data-a="mahjong">Mahjong! <small>${v.mahjong} faan</small></button>`);
    for (const k of v.kongs || []) extra.push(`<button class="mj-call" data-kong="${k}">Kong <span class="mj-mini">${tile(k, easy, { cls: 'xs' })}</span></button>`);
    const tip = sel != null ? `Tap ${tileName(sel)} again to discard it` : 'Tap a tile, then tap it again to discard';
    status = `<div class="mj-status turn"><b>Your turn</b><span>${tip}</span></div>${extra.length ? `<div class="mj-calls own">${extra.join('')}</div>` : ''}`;
  } else if (v.phase === 'play') {
    const who = v.claim ? 'Waiting for calls…' : `${nameAt(v, players, v.turn)} ${pl(v, players, v.turn).bot ? 'is thinking…' : 'is choosing a discard…'}`;
    const last = v.last ? `<span class="mj-mini">${tile(v.last[1], easy, { cls: 'xs' })}</span>` : '';
    status = `<div class="mj-status"><span>${who}</span>${last ? `<small>Last discard ${last}</small>` : ''}</div>`;
  }

  // ---- ready hint
  let ready = '';
  if (v.phase === 'play') {
    if (v.my_turn && sel != null && readyAfter.has(sel)) {
      ready = readyLine(v, easy, readyAfter.get(sel).map((t) => tile(t, easy, { cls: 'xs' })).join(''), `Discard ${tileName(sel)} and you're ready on`);
    } else if (!v.my_turn && v.waits?.length) {
      const ok = v.waits.filter((w) => w.self_drawn >= v.opts.min_faan || w.discard >= v.opts.min_faan);
      const list = v.waits.map((w) => {
        const good = w.discard >= v.opts.min_faan ? 'ok' : w.self_drawn >= v.opts.min_faan ? 'self' : 'low';
        return `<span class="mj-wait ${good}">${tile(w.tile, easy, { cls: 'xs' })}<small>${w.left} left</small></span>`;
      }).join('');
      ready = readyLine(v, easy, list, ok.length ? 'Ready! You win on' : `Ready, but under ${v.opts.min_faan} faan on`);
    }
  }

  const melds = v.melds.map((m) => meld(m, easy, 'sm')).join('');
  const flowers = v.seats[me].flowers.map((f) => tile(f, easy, { cls: 'xs' })).join('');
  const handHtml = all.map((t, i) => {
    const isDrawn = drawn != null && i === all.length - 1;
    const cls = `hd ${i === ui.sel ? 'sel' : ''} ${isDrawn ? 'drawn' : ''} ${v.my_turn && readyAfter.has(t) ? 'rd' : ''}`;
    return tile(t, easy, { cls, attrs: `data-i="${i}" data-t="${t}"` });
  }).join('');

  return `${status}
    ${melds || flowers ? `<div class="mj-ph-sets">${melds}${flowers ? `<span class="mj-flowers">${flowers}</span>` : ''}</div>` : ''}
    <div class="mj-hand ${v.my_turn ? 'live' : ''} n${all.length}">${handHtml}</div>
    ${ready}
    ${v.my_turn && v.ready_after?.length && sel == null ? '<p class="mj-hint">A dot marks a discard that leaves you ready.</p>' : ''}
    ${v.phase === 'play' ? opponents(v, players, easy) : ''}`;
}

/** The other three seats in turn order: sets, flowers and tile count. */
function opponents(v, players, easy) {
  const rows = [1, 2, 3].map((d) => {
    const seat = (v.me + d) % 4;
    const x = v.seats[seat];
    const on = v.turn === seat && v.step === 'discard';
    const sets = x.melds.map((m) => meld(m, easy, 'xs')).join('') + x.flowers.map((f) => tile(f, easy, { cls: 'xs' })).join('');
    return `<div class="mj-opp ${on ? 'on' : ''}">${windBadge(x.wind)}<div class="mj-opp-n"><b>${nameAt(v, players, seat)}</b><small>${x.tiles} tiles · ${x.score}</small></div><div class="mj-opp-s">${sets || '<small class="muted">nothing exposed</small>'}</div></div>`;
  }).join('');
  return `<div class="mj-opps">${rows}</div>`;
}

export default {
  id: 'mahjong',
  name: 'Mahjong',
  blurb: 'Hong Kong mahjong for four: your tiles on your phone, the wall and discards on the main screen. Pung, chow, kong and Mahjong!',
  players: [4, 4],
  botDelay: 950,
  renderTV,
  renderPhone,
};
