// Bridge renderers. The rules live in rust/games/bridge (wasm).
// TV: the table with all four seats, the bidding history during the
// auction, then the tricks as they are played, dummy face up after the
// opening lead, the contract, trick counts and the Chicago score sheet.
// The big moments (the final contract, made or down) play out in the middle.
// Phone: your hand, the bidding box on your turn, and during play your
// cards (and dummy's, when you are declarer) with the legal ones lit.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const SEAT = ['North', 'East', 'South', 'West'];
const S1 = ['N', 'E', 'S', 'W'];
const SIDE = ['N–S', 'E–W'];
const suitOf = (c) => Math.floor(c / 13);
const rankOf = (c) => (c % 13) + 2;
const RANK = { 14: 'A', 13: 'K', 12: 'Q', 11: 'J' };
const rankTxt = (r) => RANK[r] || String(r);
const STRAIN = ['C', 'D', 'H', 'S', 'N'];
const SUIT_NAME = ['clubs', 'diamonds', 'hearts', 'spades'];
const red = (s) => s === 1 || s === 2;
// Display order: spades, hearts, clubs, diamonds.
const SHOW = [3, 2, 0, 1];

// ---------------------------------------------------------------- art

const SUIT_PATH = [
  // clubs: three leaves and a flared stem
  '<circle cx="12" cy="6.8" r="4.4"/><circle cx="6.6" cy="13.4" r="4.4"/><circle cx="17.4" cy="13.4" r="4.4"/><path d="M10.9 11h2.2c.2 4.6 1.2 8 3.3 10.6H7.6c2.1-2.6 3.1-6 3.3-10.6Z"/>',
  // diamonds: a softly curved lozenge
  '<path d="M12 1.8c1.9 3.9 4.6 7.2 7.8 10.2-3.2 3-5.9 6.3-7.8 10.2-1.9-3.9-4.6-7.2-7.8-10.2 3.2-3 5.9-6.3 7.8-10.2Z"/>',
  // hearts
  '<path d="M12 21.4C5.6 16.5 2 12.6 2 8.4 2 5.3 4.4 3 7.3 3c2 0 3.7 1 4.7 2.7C13 4 14.7 3 16.7 3 19.6 3 22 5.3 22 8.4c0 4.2-3.6 8.1-10 13Z"/>',
  // spades
  '<path d="M12 1.6c3 3.9 9.6 7.6 9.6 12.4 0 2.8-2.1 4.7-4.6 4.7-1.6 0-3-.7-3.8-1.9.2 2 1 3.7 2.4 5.2H8.4c1.4-1.5 2.2-3.2 2.4-5.2-.8 1.2-2.2 1.9-3.8 1.9-2.5 0-4.6-1.9-4.6-4.7 0-4.8 6.6-8.5 9.6-12.4Z"/>',
];
const suitSvg = (s, cls = '') => `<svg class="br-suit ${cls}" viewBox="0 0 24 24" aria-hidden="true">${SUIT_PATH[s]}</svg>`;
const strainHtml = (st) => (st === 'N' ? '<b class="br-nt">NT</b>' : `<span class="br-st ${red(STRAIN.indexOf(st)) ? 'br-red' : 'br-black'}">${suitSvg(STRAIN.indexOf(st))}</span>`);

/** A face-up card of our own design: a big corner index, and a single
 *  large suit (number cards) or a banded monogram (picture cards). */
function card(c, { cls = '', attrs = '' } = {}) {
  const s = suitOf(c), r = rankOf(c);
  const idx = `<span class="br-idx"><b>${rankTxt(r)}</b>${suitSvg(s)}</span>`;
  const mid = r >= 11 && r <= 13
    ? `<span class="br-face"><i class="br-band"></i><b>${rankTxt(r)}</b>${suitSvg(s, 'br-face-s')}</span>`
    : `<span class="br-mid">${suitSvg(s)}</span>`;
  return `<div class="br-card ${red(s) ? 'br-red' : 'br-black'} ${r === 14 ? 'ace' : ''} ${cls}" ${attrs} aria-label="${rankTxt(r)} of ${SUIT_NAME[s]}">${idx}${mid}<span class="br-idx br-idx2"><b>${rankTxt(r)}</b>${suitSvg(s)}</span></div>`;
}

/** A face-down card: arches on deep teal, no face in the DOM at all. */
const back = (cls = '', style = '') => `<div class="br-card br-back ${cls}" style="${style}"><i class="br-arches"></i></div>`;

function callHtml(c, { big = false } = {}) {
  if (!c) return '';
  if (c.type === 'pass') return `<span class="br-call pass">Pass</span>`;
  if (c.type === 'double') return `<span class="br-call x">X</span>`;
  if (c.type === 'redouble') return `<span class="br-call xx">XX</span>`;
  return `<span class="br-call bid ${big ? 'big' : ''}"><b>${c.level}</b>${strainHtml(c.strain)}</span>`;
}

function contractHtml(k, { by = true } = {}) {
  if (!k) return '';
  const x = k.dbl === 2 ? '<em class="br-dbl">XX</em>' : k.dbl === 1 ? '<em class="br-dbl">X</em>' : '';
  return `<span class="br-contract"><b>${k.level}</b>${strainHtml(k.strain)}${x}${by ? `<small>by ${SEAT[k.declarer]}</small>` : ''}</span>`;
}

const contractTxt = (k) => `${k.level}${k.strain === 'N' ? 'NT' : ['♣', '♦', '♥', '♠'][STRAIN.indexOf(k.strain)]}${k.dbl === 2 ? 'XX' : k.dbl === 1 ? 'X' : ''}`;

/** Cards grouped by suit in display order. */
function bySuit(cards) {
  const g = { 0: [], 1: [], 2: [], 3: [] };
  for (const c of cards) g[suitOf(c)].push(c);
  for (const s of SHOW) g[s].sort((a, b) => rankOf(b) - rankOf(a));
  return g;
}

/** A hand in text, one line per suit (deal diagrams). */
function suitLines(cards) {
  const g = bySuit(cards);
  return `<div class="br-lines">${SHOW.map((s) => `<div class="${red(s) ? 'br-red' : 'br-black'}">${suitSvg(s)}<span>${g[s].length ? g[s].map((c) => rankTxt(rankOf(c))).join(' ') : '—'}</span></div>`).join('')}</div>`;
}

/** Dummy as on a real table: a column per suit, cards cascading. */
function dummyColumns(cards, { lit = new Set(), live = false, attr = false, cls = '' } = {}) {
  const g = bySuit(cards);
  return `<div class="br-dummy ${live ? 'live' : ''} ${cls}">${SHOW.map((s) => `<div class="br-col">${g[s].map((c) => card(c, {
    cls: `sm ${lit.has(c) ? 'lit' : live ? 'dim' : ''}`,
    attrs: attr ? `data-card="${c}"` : '',
  })).join('') || '<div class="br-void">—</div>'}</div>`).join('')}</div>`;
}

const hcpOf = (cards) => cards.reduce((a, c) => a + Math.max(0, rankOf(c) - 10), 0);

// --------------------------------------------------------------- shared

const pidAt = (v, seat) => v.order[seat];
const nameAt = (v, players, seat) => esc(players[pidAt(v, seat)]?.name || SEAT[seat]);
const isBot = (v, players, seat) => !!players[pidAt(v, seat)]?.bot;

function face(v, players, seat, cls = '') {
  const p = players[pidAt(v, seat)];
  const c = colorById(p?.color).hex;
  const inner = p?.bot ? '🤖' : esc((String(p?.name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="av br-av ${cls}" style="--pc:${c}">${inner}</span>`;
}

/** Auction rows with columns N E S W; blanks before the dealer. */
function auctionRows(v, { limit = 0, live = true } = {}) {
  const cells = Array(v.dealer).fill(null).concat(v.auction.map((c) => ({ c })));
  if (live && v.phase === 'auction') cells.push({ now: true });
  const rows = [];
  for (let i = 0; i < cells.length; i += 4) rows.push(cells.slice(i, i + 4));
  const shown = limit ? rows.slice(-limit) : rows;
  return shown.map((r) => `<tr>${[0, 1, 2, 3].map((k) => {
    const x = r[k];
    if (!x) return '<td></td>';
    if (x.now) return '<td class="now"><i></i><i></i><i></i></td>';
    return `<td>${callHtml(x.c)}</td>`;
  }).join('')}</tr>`).join('');
}

function auctionTable(v, players, opts = {}) {
  const head = [0, 1, 2, 3].map((s) => `<th class="${v.phase === 'auction' && v.turn === s ? 'on' : ''} ${v.vul[s % 2] ? 'vul' : ''}">${S1[s]}${opts.names ? `<small>${nameAt(v, players, s)}</small>` : ''}</th>`).join('');
  return `<table class="br-auction ${opts.cls || ''}"><thead><tr>${head}</tr></thead><tbody>${auctionRows(v, opts)}</tbody></table>`;
}

/** Made / down text for a finished deal. */
function resultTxt(r) {
  if (!r.contract) return 'Passed out';
  if (!r.made) return `Down ${-r.diff}`;
  return r.diff > 0 ? `Made +${r.diff}` : 'Made';
}

// ------------------------------------------------------------- timing
//
// The main screen redraws on every update. A moment (the contract, the result) is
// stamped the first time it is seen and its animation is delayed by minus
// its age, so a redraw halfway through picks up where it was.

const clock = { seq: null, at: 0, cards: new Map(), deal: null };

function momentAge(v) {
  const m = v.moment;
  const now = performance.now();
  if (!m) return { m: null, age: 99 };
  if (clock.seq === null) { clock.seq = m.seq; clock.at = now - 99000; }
  if (m.seq !== clock.seq) {
    clock.seq = m.seq;
    clock.at = now;
    if (m.kind === 'result') sound(v.history.at(-1)?.made ? 'win' : 'lose');
    else if (m.kind === 'contract') sound('alert');
  }
  return { m, age: (now - clock.at) / 1000 };
}

/** How long ago a card first appeared on the table (s). */
function cardAge(c) {
  const now = performance.now();
  if (!clock.cards.has(c)) { clock.cards.set(c, now); sound('card'); }
  return (now - clock.cards.get(c)) / 1000;
}

const delay = (age, d = 0) => `animation-delay:${(d - age).toFixed(2)}s`;

// -------------------------------------------------------------------- TV

function renderTV(el, v, { players }) {
  useGameCss('bridge');
  const dealKey = `${v.round}:${v.deal}:${v.dealer}:${v.phase === 'auction' && !v.auction.length}`;
  if (v.tricks_played === 0 && v.trick.length === 0) clock.cards.clear();
  clock.deal = dealKey;
  const { m, age } = momentAge(v);
  const k = v.contract;
  const reveal = v.phase === 'done' && v.dealt;

  const seatCell = (seat) => {
    const pos = ['n', 'e', 's', 'w'][seat];
    const on = (v.phase === 'auction' || v.phase === 'play') && v.turn === seat;
    const roles = [];
    if (v.dealer === seat && v.phase === 'auction') roles.push('<span class="br-tag dealer">Dealer</span>');
    if (k && v.phase !== 'auction') {
      if (k.declarer === seat) roles.push('<span class="br-tag decl">Declarer</span>');
      if ((k.declarer + 2) % 4 === seat) roles.push('<span class="br-tag dummy">Dummy</span>');
    }
    if (v.phase === 'done' && v.ready[seat]) roles.push('<span class="br-tag ready">Next ✓</span>');
    const vul = v.vul[seat % 2] ? '<span class="br-vul">Vul</span>' : '';
    const plate = `<div class="br-plate ${on ? 'on' : ''}" style="--pc:${colorById(players[pidAt(v, seat)]?.color).hex}">
      ${face(v, players, seat)}<div class="br-plate-t"><b>${nameAt(v, players, seat)}</b><small>${SEAT[seat]} ${vul}</small></div>
      <div class="br-roles">${roles.join('')}</div></div>`;
    let body = '';
    if (reveal) {
      body = `<div class="br-diag">${suitLines(v.dealt[seat])}<span class="br-hcp">${hcpOf(v.dealt[seat])} HCP</span></div>`;
    } else if (v.dummy === seat) {
      body = dummyColumns(v.dummy_hand, { cls: pos });
    } else if (v.phase === 'auction' || v.phase === 'play') {
      const n = Math.min(v.counts[seat], 13);
      body = `<div class="br-backs">${Array.from({ length: n }, (_, i) => back('xs', `--i:${i - (n - 1) / 2}`)).join('')}</div>`;
    }
    return `<div class="br-seat br-at-${pos}">${plate}${body}</div>`;
  };

  // ---- the middle of the table
  let middle = '';
  if (v.phase === 'auction') {
    middle = `<div class="br-mid-auction"><div class="br-cap">Bidding · ${SEAT[v.dealer]} deals</div>${auctionTable(v, players, { names: true, cls: 'tv' })}
      <div class="br-wait">${nameAt(v, players, v.turn)} ${isBot(v, players, v.turn) ? 'is thinking…' : 'is bidding on their phone…'}</div></div>`;
  } else if (v.phase === 'play' || (v.phase === 'done' && !reveal && v.contract)) {
    const slots = [0, 1, 2, 3].map((seat) => {
      const p = v.trick.find((x) => x.seat === seat);
      if (!p) return `<div class="br-slot br-slot-${S1[seat].toLowerCase()} ${v.turn === seat && v.trick.length < 4 ? 'next' : ''}"></div>`;
      const a = cardAge(p.card);
      const won = v.trick_winner === seat;
      return `<div class="br-slot br-slot-${S1[seat].toLowerCase()}">${card(p.card, { cls: `${a < 0.6 ? 'land' : ''} ${won ? 'won' : ''} from-${S1[seat].toLowerCase()}`, attrs: a < 0.6 ? `style="${delay(a)}"` : '' })}</div>`;
    }).join('');
    const lead = v.tricks_played === 0 && v.trick.length === 0
      ? `<div class="br-hint">${nameAt(v, players, v.turn)} makes the opening lead</div>`
      : v.trick_winner != null ? `<div class="br-hint won">${nameAt(v, players, v.trick_winner)} wins the trick</div>` : '';
    middle = `<div class="br-trick">${slots}<div class="br-compass"><span>N</span><span>E</span><span>S</span><span>W</span></div></div>${lead}`;
  } else if (v.phase === 'done' && !v.contract) {
    middle = `<div class="br-passout"><h2>Passed out</h2><p>Nobody opened. ${SEAT[v.dealer]} deals again.</p>${auctionTable(v, players, { cls: 'tv' })}</div>`;
  } else if (reveal) {
    middle = resultPanel(v, players);
  } else if (v.phase === 'over') {
    middle = overPanel(v, players);
  }

  // ---- big moments
  let burst = '';
  if (m && age < 3.2 && m.kind === 'contract' && k) {
    burst = `<div class="br-burst contract" style="${delay(age)}"><small>The contract</small>${contractHtml(k, { by: false })}<span>${nameAt(v, players, k.declarer)} declares · ${6 + k.level} tricks to make</span></div>`;
  } else if (m && age < 3.6 && m.kind === 'result') {
    const r = v.history.at(-1);
    if (r) {
      const pts = r.pts[0] || r.pts[1];
      burst = `<div class="br-burst ${r.made ? 'made' : 'down'}" style="${delay(age)}"><small>${contractTxt(r.contract)} by ${SEAT[r.contract.declarer]}</small><b>${resultTxt(r)}</b><span>${SIDE[r.pts[0] ? 0 : 1]} +${pts}</span></div>`;
    }
  }

  el.innerHTML = `<div class="br-tv">
    <div class="br-felt ${v.phase}">
      ${[0, 1, 2, 3].map(seatCell).join('')}
      <div class="br-center">${middle}</div>
      ${burst}
    </div>
    ${sidePanel(v, players)}
  </div>`;
}

function sidePanel(v, players) {
  const k = v.contract;
  let box;
  if (k && (v.phase === 'play' || v.phase === 'done')) {
    const side = k.declarer % 2;
    const need = 6 + k.level;
    const got = v.won[side];
    const pips = Array.from({ length: 13 }, (_, i) => `<i class="${i < v.won[side] ? 'd' : i >= 13 - v.won[1 - side] ? 'o' : ''} ${i === need - 1 ? 'goal' : ''}"></i>`).join('');
    box = `<div class="br-box br-cbox">
      <div class="br-cap">Contract</div>
      <div class="br-cline">${contractHtml(k, { by: false })}<div><b>${SEAT[k.declarer]}</b><small>${nameAt(v, players, k.declarer)}</small></div></div>
      <div class="br-tricks"><div><span>${SIDE[side]}</span><b>${got}</b><small>of ${need}</small></div><div><span>${SIDE[1 - side]}</span><b>${v.won[1 - side]}</b><small>to set: ${14 - need}</small></div></div>
      <div class="br-pips">${pips}</div>
    </div>`;
  } else {
    box = `<div class="br-box br-cbox"><div class="br-cap">Contract</div><div class="br-none">${v.phase === 'auction' ? 'Bidding…' : '—'}</div></div>`;
  }
  const vul = (s) => `<span class="br-vbadge ${v.vul[s] ? 'on' : ''}">${SIDE[s]} ${v.vul[s] ? 'vulnerable' : 'not vul'}</span>`;
  const rows = v.history.map((r) => {
    const won = r.pts[0] ? 0 : 1;
    return `<tr><td>${r.deal}</td><td>${r.contract ? `${contractTxt(r.contract)} ${S1[r.contract.declarer]}` : '—'}</td><td class="res ${r.made ? 'ok' : 'bad'}">${resultTxt(r)}</td>
      <td class="${won === 0 ? 'pts' : ''}">${r.pts[0] || ''}</td><td class="${won === 1 ? 'pts' : ''}">${r.pts[1] || ''}</td></tr>`;
  }).join('');
  const blanks = Array.from({ length: Math.max(0, 4 - v.history.length) }, (_, i) => `<tr class="todo"><td>${v.history.length + i + 1}</td><td></td><td></td><td></td><td></td></tr>`).join('');
  const auction = v.phase === 'play' ? `<div class="br-box"><div class="br-cap">Bidding</div>${auctionTable(v, players, { cls: 'side', live: false, limit: 3 })}</div>` : '';
  return `<aside class="br-side">
    <div class="br-deal"><b>Deal ${Math.min(v.deal, 4)} of 4</b><span>Round ${v.round} · ${SEAT[v.dealer]} deals</span></div>
    <div class="br-vuls">${vul(0)}${vul(1)}</div>
    ${box}
    ${auction}
    <div class="br-box br-sheet"><div class="br-cap">Chicago score</div>
      <table><thead><tr><th>#</th><th>Contract</th><th></th><th>N–S</th><th>E–W</th></tr></thead><tbody>${rows}${blanks}</tbody>
      <tfoot><tr><td colspan="3">Total</td><td>${v.totals[0]}</td><td>${v.totals[1]}</td></tr>
      ${v.part[0] || v.part[1] ? `<tr class="part"><td colspan="3">Part score</td><td>${v.part[0] || ''}</td><td>${v.part[1] || ''}</td></tr>` : ''}</tfoot></table>
    </div>
  </aside>`;
}

function resultPanel(v, players) {
  const r = v.history.at(-1);
  if (!r) return '';
  const k = r.contract;
  const to = r.pts[0] ? 0 : 1;
  const waiting = [0, 1, 2, 3].filter((s) => !v.ready[s]).map((s) => nameAt(v, players, s));
  return `<div class="br-result ${r.made ? 'made' : 'down'}">
    <div class="br-cap">Deal ${r.deal} · ${contractTxt(k)} by ${SEAT[k.declarer]}</div>
    <h2>${resultTxt(r)}</h2>
    <p class="br-took">${SIDE[k.declarer % 2]} took ${r.tricks} trick${r.tricks === 1 ? '' : 's'}</p>
    <ul class="br-lines-score">${r.lines.map((l) => `<li><span>${esc(l.label)}</span><b>${l.pts}</b></li>`).join('')}
      <li class="tot"><span>${SIDE[to]}</span><b>+${r.pts[to]}</b></li></ul>
    <p class="br-next">${waiting.length ? `Next deal when everyone taps Next · ${waiting.join(', ')}` : 'Dealing…'}</p>
  </div>`;
}

function overPanel(v, players) {
  const t = v.totals;
  const win = t[0] === t[1] ? -1 : t[0] > t[1] ? 0 : 1;
  const names = (s) => `${nameAt(v, players, s)} &amp; ${nameAt(v, players, s + 2)}`;
  return `<div class="br-over">
    <div class="br-cap">Round ${v.round} · four deals played</div>
    <h2>${win < 0 ? 'A tie!' : `${names(win)} win`}</h2>
    <div class="br-final"><div class="${win === 0 ? 'w' : ''}"><span>${SIDE[0]}</span><b>${t[0]}</b></div><div class="${win === 1 ? 'w' : ''}"><span>${SIDE[1]}</span><b>${t[1]}</b></div></div>
    ${v.match_total[0] || v.match_total[1] ? `<p class="muted">Earlier rounds: ${SIDE[0]} ${v.match_total[0]} · ${SIDE[1]} ${v.match_total[1]}</p>` : ''}
    <p class="br-next">Tap New round on a phone to play four more deals</p>
  </div>`;
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { sel: null, pick: null, turn: false, moment: null, seen: false };

function renderPhone(el, v, ctx) {
  useGameCss('bridge');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = '<div class="br-phone"><p class="muted center">Watching this game on the main screen.</p></div>';
    return;
  }
  // Buzz when it becomes your turn and on the big moments that concern you.
  if (v.my_turn && !ui.turn) { vibrate(40); }
  ui.turn = !!v.my_turn;
  const mseq = v.moment?.seq ?? null;
  if (ui.seen && mseq !== ui.moment && v.moment) {
    const kk = v.contract;
    if (v.moment.kind === 'contract' && kk && (kk.declarer === v.me || (kk.declarer + 1) % 4 === v.me)) vibrate([60, 40, 120]);
    if (v.moment.kind === 'result') {
      const r = v.history.at(-1);
      const mine = r && (r.pts[v.me % 2] > 0);
      vibrate(mine ? [80, 50, 80, 50, 160] : [200]);
      sound(mine ? 'win' : 'lose');
    }
  }
  ui.moment = mseq;
  ui.seen = true;
  if (!v.my_turn || v.phase !== 'play' || !v.legal.includes(ui.pick)) ui.pick = null;
  if (!v.my_turn || v.phase !== 'auction') ui.sel = null;

  const rerender = () => renderPhone(el, v, ctx);
  el = freshRoot(el);
  if (v.phase === 'auction') return auctionPhone(el, v, players, send, rerender);
  if (v.phase === 'play') return playPhone(el, v, players, send, rerender);
  if (v.phase === 'done') return donePhone(el, v, players, send);
  return overPhone(el, v, players, send);
}

/** The phone's top strip: who you are, partner, vulnerability, contract. */
function topStrip(v, players) {
  const me = v.me;
  const vul = v.vul[me % 2] ? '<span class="br-vul">Vul</span>' : '<span class="br-vul off">Not vul</span>';
  const k = v.contract;
  const right = k && v.phase !== 'auction'
    ? `<div class="br-ph-k">${contractHtml(k, { by: false })}<small>${SEAT[k.declarer]}</small></div>`
    : `<div class="br-ph-k"><small>Deal ${Math.min(v.deal, 4)}/4</small><small>${S1[v.dealer]} deals</small></div>`;
  return `<div class="br-ph-top"><div><b>${SEAT[me]}</b> ${vul}<small>Partner: ${nameAt(v, players, (me + 2) % 4)} (${S1[(me + 2) % 4]})</small></div>${right}</div>`;
}

function handFan(cards, { lit = new Set(), live = false, pick = null, cls = '' } = {}) {
  const n = cards.length;
  return `<div class="br-hand ${live ? 'live' : ''} ${cls}" style="--n:${Math.max(n, 2)}">${cards.map((c) => card(c, {
    cls: `${lit.has(c) ? 'lit' : live ? 'dim' : ''} ${pick === c ? 'picked' : ''}`,
    attrs: `data-card="${c}"`,
  })).join('')}</div>`;
}

function auctionPhone(el, v, players, send, rerender) {
  const box = v.bidbox;
  let main;
  if (v.my_turn && box) {
    const sel = ui.sel;
    const grid = [1, 2, 3, 4, 5, 6, 7].map((level) => STRAIN.map((st, i) => {
      const r = (level - 1) * 5 + i;
      if (r < box.min) return '';
      const on = sel && sel.type === 'bid' && sel.level === level && sel.strain === st;
      return `<button class="br-bb ${on ? 'on' : ''} ${st === 'N' ? 'nt' : red(i) ? 'br-red' : 'br-black'}" data-level="${level}" data-strain="${st}"><b>${level}</b>${st === 'N' ? '<em>NT</em>' : suitSvg(i)}</button>`;
    }).join('')).join('');
    const isSel = (t) => sel && sel.type === t ? 'on' : '';
    const label = !sel ? 'Choose a call' : sel.type === 'pass' ? 'Pass' : sel.type === 'double' ? 'Double' : sel.type === 'redouble' ? 'Redouble'
      : `Bid ${sel.level}${sel.strain === 'N' ? 'NT' : ['♣', '♦', '♥', '♠'][STRAIN.indexOf(sel.strain)]}`;
    main = `<div class="br-bidbox">
      <div class="br-bb-grid">${grid}</div>
      <div class="br-bb-row">
        <button class="br-bb pass ${isSel('pass')}" data-call="pass">Pass</button>
        <button class="br-bb x ${isSel('double')}" data-call="double" ${box.double ? '' : 'disabled'}>X</button>
        <button class="br-bb xx ${isSel('redouble')}" data-call="redouble" ${box.redouble ? '' : 'disabled'}>XX</button>
      </div>
      <button class="btn primary big br-go" data-a="call" ${sel ? '' : 'disabled'}>${label}</button>
    </div>`;
  } else {
    main = `<div class="pill">${nameAt(v, players, v.turn)} ${isBot(v, players, v.turn) ? 'is thinking…' : 'is bidding…'}</div>`;
  }
  el.innerHTML = `<div class="br-phone ${v.my_turn ? 'turn' : ''}">
    ${topStrip(v, players)}
    <div class="br-ph-auction">${auctionTable(v, players, { cls: 'ph', limit: v.my_turn ? 3 : 5 })}</div>
    ${main}
    <div class="br-ph-cap">Your hand · ${v.hcp} HCP</div>
    ${handFan(v.hand)}
  </div>`;

  onTap(el, '[data-level]', (b) => { ui.sel = { type: 'bid', level: +b.dataset.level, strain: b.dataset.strain }; rerender(); });
  onTap(el, '[data-call]', (b) => { if (!b.disabled) { ui.sel = { type: b.dataset.call }; rerender(); } });
  onTap(el, '[data-a="call"]', () => {
    const s = ui.sel;
    if (!s) return;
    ui.sel = null;
    vibrate(12);
    send(s.type === 'bid' ? { type: 'bid', level: s.level, strain: s.strain } : { type: s.type });
  });
}

/** The trick on the table, small, as a compass. */
function miniTrick(v) {
  const slot = (seat) => {
    const p = v.trick.find((x) => x.seat === seat);
    const me = seat === v.me ? 'me' : '';
    return `<div class="br-mt br-mt-${S1[seat].toLowerCase()} ${me} ${v.trick_winner === seat ? 'won' : ''}">${p ? card(p.card, { cls: 'xs' }) : `<span>${S1[seat]}</span>`}</div>`;
  };
  return `<div class="br-mini-trick">${[0, 1, 2, 3].map(slot).join('')}</div>`;
}

function playPhone(el, v, players, send, rerender) {
  const k = v.contract;
  const side = v.me % 2;
  const declSide = k.declarer % 2;
  const lit = new Set(v.legal);
  const fromDummy = v.from_dummy;
  const dummySeat = (k.declarer + 2) % 4;
  let title, hint;
  if (v.role === 'dummy') {
    title = 'You are dummy';
    hint = `${nameAt(v, players, k.declarer)} plays your cards. Watch the main screen.`;
  } else if (v.my_turn) {
    title = fromDummy ? 'Play from dummy' : v.tricks_played === 0 && !v.trick.length ? 'Your opening lead' : 'Your turn';
    const led = v.trick.length && v.trick.length < 4 ? suitOf(v.trick[0].card) : null;
    hint = led == null ? 'Lead any card.' : [...lit].every((c) => suitOf(c) === led) ? `Follow suit: ${SUIT_NAME[led]}.` : `No ${SUIT_NAME[led]}: play anything.`;
  } else {
    const t = v.turn;
    const who = t === dummySeat ? `${nameAt(v, players, k.declarer)} (from dummy)` : nameAt(v, players, t);
    title = `${who} to play`;
    hint = v.trick_winner != null ? `${nameAt(v, players, v.trick_winner)} won the trick.` : 'Watch the main screen.';
  }
  const need = 6 + k.level;
  const ours = v.won[side], theirs = v.won[1 - side];
  const goal = side === declSide ? `need ${need}` : `need ${14 - need} to set`;
  const pickCard = ui.pick != null ? `${rankTxt(rankOf(ui.pick))}${['♣', '♦', '♥', '♠'][suitOf(ui.pick)]}` : '';

  const showDummy = v.dummy != null && v.role !== 'dummy';
  const dummyBlock = showDummy
    ? `<div class="br-ph-cap">${fromDummy ? 'Dummy · tap a lit card' : `Dummy (${S1[dummySeat]})`}</div>
       ${dummyColumns(v.dummy_hand, { lit: fromDummy ? lit : new Set(), live: fromDummy, attr: fromDummy, cls: 'ph' })}`
    : '';
  const myLive = v.my_turn && !fromDummy;
  el.innerHTML = `<div class="br-phone ${v.my_turn ? 'turn' : ''}">
    ${topStrip(v, players)}
    <div class="br-ph-play">
      ${miniTrick(v)}
      <div class="br-ph-text"><h2>${title}</h2><p>${hint}</p>
        <div class="br-ph-score"><span>Us <b>${ours}</b></span><span>Them <b>${theirs}</b></span><small>${goal}</small></div></div>
    </div>
    ${dummyBlock}
    <div class="br-ph-cap">${v.role === 'dummy' ? 'Your cards (on the table)' : 'Your hand'}</div>
    ${handFan(v.hand, { lit: myLive ? lit : new Set(), live: myLive, pick: myLive ? ui.pick : null })}
    ${v.my_turn ? `<button class="btn primary big br-go" data-a="play" ${ui.pick != null ? '' : 'disabled'}>${ui.pick != null ? `Play ${pickCard}` : 'Tap a card, then play it'}</button>` : ''}
  </div>`;

  const choose = (c) => {
    if (!lit.has(c)) return;
    if (ui.pick === c) { play(c); return; }
    ui.pick = c;
    vibrate(8, { silent: true });
    rerender();
  };
  const play = (c) => { ui.pick = null; vibrate(12); sound('card'); send({ type: 'play', card: c }); };
  if (myLive) onTap(el, '.br-hand.live .br-card.lit', (c) => choose(+c.dataset.card));
  if (fromDummy) onTap(el, '.br-dummy.live .br-card.lit', (c) => choose(+c.dataset.card));
  onTap(el, '[data-a="play"]', () => { if (ui.pick != null) play(ui.pick); });
  // When dummy is played, mark the picked dummy card.
  if (fromDummy && ui.pick != null) el.querySelector(`.br-dummy [data-card="${ui.pick}"]`)?.classList.add('picked');
}

function donePhone(el, v, players, send) {
  const r = v.history.at(-1);
  let head;
  if (!v.contract || !r) {
    head = `<div class="br-verdict"><b>Passed out</b><em>${SEAT[v.dealer]} deals again</em></div>`;
  } else {
    const mine = r.pts[v.me % 2] > 0;
    const to = r.pts[0] ? 0 : 1;
    head = `<div class="br-verdict ${mine ? 'win' : 'lose'}"><small>${contractTxt(r.contract)} by ${SEAT[r.contract.declarer]}</small><b>${resultTxt(r)}</b>
      <em>${to === v.me % 2 ? 'You' : 'They'} score +${r.pts[to]}</em></div>
      <ul class="br-lines-score ph">${r.lines.map((l) => `<li><span>${esc(l.label)}</span><b>${l.pts}</b></li>`).join('')}</ul>`;
  }
  const t = v.totals;
  el.innerHTML = `<div class="br-phone">
    ${topStrip(v, players)}
    ${head}
    <div class="br-ph-totals"><div class="${v.me % 2 === 0 ? 'me' : ''}"><span>${SIDE[0]}</span><b>${t[0]}</b></div><div class="${v.me % 2 === 1 ? 'me' : ''}"><span>${SIDE[1]}</span><b>${t[1]}</b></div></div>
    ${v.ready ? '<div class="pill">Ready · waiting for the others</div>' : `<button class="btn primary big br-go" data-a="next">${v.deal === 4 && v.contract ? 'See the final score' : 'Next deal'}</button>`}
  </div>`;
  onTap(el, '[data-a="next"]', () => send({ type: 'next' }));
}

function overPhone(el, v, players, send) {
  const t = v.totals;
  const mine = t[v.me % 2], theirs = t[1 - (v.me % 2)];
  const verdict = mine === theirs ? 'A tie' : mine > theirs ? 'You win the round!' : 'They win the round';
  el.innerHTML = `<div class="br-phone">
    ${topStrip(v, players)}
    <div class="br-verdict ${mine > theirs ? 'win' : mine < theirs ? 'lose' : ''}"><small>Round ${v.round} · four deals</small><b>${verdict}</b><em>${mine} – ${theirs}</em></div>
    <button class="btn primary big br-go" data-a="rematch">New round</button>
  </div>`;
  onTap(el, '[data-a="rematch"]', () => send({ type: 'rematch' }));
}

export default {
  id: 'bridge',
  name: 'Bridge',
  blurb: 'Contract bridge for four: bid on your phone, play the tricks on the main screen. Chicago scoring over four deals.',
  players: [4, 4],
  botDelay: 1200,
  renderTV,
  renderPhone,
};
