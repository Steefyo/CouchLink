// Picture Poker renderers. The rules live in rust/games/picture-poker (wasm).
// TV: the dealer's hand, every player's seat (coins, bet, status) and the pay
// table. Hands stay face down until the showdown, when they flip one by one.
// Phone: your five cards (tap to swap), the bet and the Draw / Deal buttons.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

// Sounds play once per event: each cue has a key, and a key only ever
// sounds once (redraws, bots and other players' taps never repeat it).
const cued = new Set();
function cue(key, name, delay = 0) {
  if (cued.has(key)) return;
  if (cued.size > 400) cued.clear();
  cued.add(key);
  if (delay <= 0.02) sound(name);
  else setTimeout(() => sound(name), delay * 1000);
}

// ------------------------------------------------------------- card art
// The original game's pictures, inline SVG on a 100×100 box.

function starPts(cx, cy, R, r, n = 5) {
  const p = [];
  for (let i = 0; i < n * 2; i++) {
    const a = -Math.PI / 2 + i * Math.PI / n, rad = i % 2 ? r : R;
    p.push((cx + rad * Math.cos(a)).toFixed(1) + ',' + (cy + rad * Math.sin(a)).toFixed(1));
  }
  return p.join(' ');
}

const ART = [
  { name: 'Cloud', bg: 'linear-gradient(180deg,#8fd3ff,#4fa8e8)', svg:
    `<g fill="#fff" stroke="#9cc6e6" stroke-width="2"><circle cx="34" cy="56" r="17"/><circle cx="52" cy="44" r="21"/><circle cx="70" cy="57" r="15"/><rect x="22" y="56" width="58" height="16" rx="8"/></g>
     <g fill="#fff"><circle cx="34" cy="56" r="15"/><circle cx="52" cy="44" r="19"/><circle cx="70" cy="57" r="13"/><rect x="24" y="56" width="54" height="14" rx="7"/></g>
     <ellipse cx="45" cy="38" rx="7" ry="4" fill="#fff" opacity=".9"/>` },
  { name: 'Mushroom', bg: 'linear-gradient(180deg,#d9f2c4,#a5d98a)', svg:
    `<path d="M40 56 Q38 80 34 84 H66 Q62 80 60 56 Z" fill="#f5e6c8" stroke="#b89a6a" stroke-width="2.5"/>
     <path d="M14 58 Q16 20 50 18 Q84 20 86 58 Q50 66 14 58 Z" fill="#c8742c" stroke="#7a3f12" stroke-width="3"/>
     <path d="M24 46 Q36 30 52 27" stroke="#e8a560" stroke-width="5" fill="none" stroke-linecap="round"/>
     <path d="M20 58 Q50 64 80 58" stroke="#7a3f12" stroke-width="2" fill="none"/>` },
  { name: 'Flower', bg: 'linear-gradient(180deg,#ffe0ef,#ffb3d6)', svg:
    `<path d="M50 60 Q48 78 50 92" stroke="#3a9a3a" stroke-width="5" fill="none"/>
     <path d="M50 78 Q36 70 30 76 Q38 86 50 82" fill="#4cb84c"/>
     ${[0, 45, 90, 135, 180, 225, 270, 315].map((a) => `<ellipse cx="50" cy="24" rx="9" ry="16" fill="#fff" stroke="#e57aa8" stroke-width="2" transform="rotate(${a} 50 42)"/>`).join('')}
     <circle cx="50" cy="42" r="11" fill="#ffc72c" stroke="#d48a00" stroke-width="2.5"/>
     <circle cx="47" cy="39" r="3" fill="#fff3b0"/>` },
  { name: 'Clover', bg: 'linear-gradient(180deg,#fff6c9,#ffe27a)', svg:
    `<path d="M52 52 Q58 74 70 90" stroke="#2e7d32" stroke-width="5" fill="none" stroke-linecap="round"/>
     ${[0, 90, 180, 270].map((a) => `<path d="M50 50 C30 44 26 22 40 18 C48 16 52 24 50 30 C48 24 52 16 60 18 C74 22 70 44 50 50 Z" transform="rotate(${a} 50 50) translate(0 -4)" fill="#3fae49" stroke="#1f6b28" stroke-width="2.5"/>`).join('')}
     <circle cx="50" cy="50" r="4" fill="#1f6b28"/>` },
  { name: 'Crown', bg: 'linear-gradient(180deg,#e2d4ff,#b79bf5)', svg:
    `<path d="M16 72 L12 30 L32 50 L50 22 L68 50 L88 30 L84 72 Z" fill="#ffcc33" stroke="#a86f00" stroke-width="3" stroke-linejoin="round"/>
     <rect x="16" y="70" width="68" height="12" rx="3" fill="#ffb300" stroke="#a86f00" stroke-width="3"/>
     <circle cx="12" cy="28" r="5" fill="#ffcc33" stroke="#a86f00" stroke-width="2.5"/><circle cx="50" cy="20" r="5" fill="#ffcc33" stroke="#a86f00" stroke-width="2.5"/><circle cx="88" cy="28" r="5" fill="#ffcc33" stroke="#a86f00" stroke-width="2.5"/>
     <circle cx="50" cy="58" r="6" fill="#e8443a" stroke="#8a1f18" stroke-width="2"/><circle cx="32" cy="62" r="4" fill="#2f9cff" stroke="#1557a0" stroke-width="2"/><circle cx="68" cy="62" r="4" fill="#2f9cff" stroke="#1557a0" stroke-width="2"/>` },
  { name: 'Star', bg: 'linear-gradient(180deg,#3a2a78,#1b1240)', svg:
    `<circle cx="20" cy="20" r="1.6" fill="#fff"/><circle cx="82" cy="16" r="1.2" fill="#fff"/><circle cx="86" cy="80" r="1.6" fill="#fff"/><circle cx="14" cy="76" r="1.1" fill="#fff"/>
     <polygon points="${starPts(50, 53, 40, 17)}" fill="#ffd23f" stroke="#c98a00" stroke-width="3.5" stroke-linejoin="round"/>
     <polygon points="${starPts(50, 53, 26, 11)}" fill="#fff0a0" opacity=".55"/>` },
];

const art = (pic) => `<div class="pp-bg" style="background:${ART[pic].bg}"></div><svg viewBox="0 0 100 100" role="img" aria-label="${ART[pic].name}">${ART[pic].svg}</svg>`;

/**
 * One card. pic == null draws a face-down card with no face in the DOM at all,
 * so hidden cards can never leak. `flip` animates it turning face up after
 * --d seconds; `deal` slides it in.
 */
function card(pic, { cls = '', d = 0, i = null } = {}) {
  const face = pic == null ? '' : `<div class="pp-face">${art(pic)}</div>`;
  return `<div class="pp-card ${pic == null ? 'down' : ''} ${cls}" style="--d:${d.toFixed(2)}" ${i == null ? '' : `data-i="${i}"`}>
    <div class="pp-in">${face}<div class="pp-back"></div></div></div>`;
}

const coin = '<i class="pp-coin" aria-hidden="true"></i>';
const pips = (bet, max = 5) => `<span class="pp-pips">${Array.from({ length: max }, (_, k) => `<i class="${k < bet ? 'on' : ''}"></i>`).join('')}</span>`;

// ------------------------------------------------------------- timing
//
// The main screen redraws on every update, so animations are keyed to the moment a
// deal or a showdown was first seen: each render sets --t0 (seconds since
// then) and every animated element waits calc(--d - --t0). A redraw halfway
// through simply picks up where the animation was.

const DEALER_FLIP = 0.5;      // first dealer card turns
const CARD_STEP = 0.16;       // between cards in one hand
const SEAT_START = 2.2;       // first player's hand turns
const SEAT_STEP = 1.1;        // between players
const RESULT_AFTER = 0.75;    // badge after the hand flips

const seatFlip = (k) => SEAT_START + k * SEAT_STEP;

function clock(store, key) {
  if (store.key !== key) { store.key = key; store.at = performance.now(); }
  return (performance.now() - store.at) / 1000;
}

// -------------------------------------------------------------------- TV

const tvClock = { key: null, at: 0 };

function renderTV(el, v, { players }) {
  useGameCss('picture-poker');
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const t0 = clock(tvClock, `${v.phase}:${v.hand_no}`);
  const show = v.phase === 'showdown';
  const dealt = v.order.filter((p) => v.seats[p].in_hand);
  const hk = `tv:${v.hand_no}`;
  if (v.phase === 'choose') cue(`${hk}:deal`, 'card', 0.1 - t0);
  if (show) {
    cue(`${hk}:dealer`, 'card', DEALER_FLIP - t0);
    dealt.forEach((p, k) => cue(`${hk}:flip:${p}`, 'card', seatFlip(k) - t0));
    if (dealt.some((p) => v.seats[p].result?.outcome === 'win')) {
      cue(`${hk}:win`, 'win', seatFlip(Math.max(dealt.length - 1, 0)) + RESULT_AFTER - t0);
    }
  }

  // ---- dealer
  let dealerCards, dealerLabel = '';
  if (show && v.dealer) {
    const D = v.dealer;
    dealerCards = D.cards.map((c, i) => card(c, {
      cls: `flip ${D.combo[i] ? 'combo' : ''} ${D.swapped[i] ? 'new' : ''}`, d: DEALER_FLIP + i * CARD_STEP,
    })).join('');
    const nsw = D.swapped.filter(Boolean).length;
    dealerLabel = `<div class="pp-rank pop" style="--d:${(DEALER_FLIP + 5 * CARD_STEP + 0.1).toFixed(2)}">${esc(D.rank_name)}
      <small>${nsw ? `swapped ${nsw}` : 'stood pat'}</small></div>`;
  } else if (v.phase === 'choose') {
    dealerCards = [0, 1, 2, 3, 4].map((i) => card(null, { cls: 'deal', d: i * 0.12 })).join('');
    dealerLabel = `<div class="pp-rank quiet">Draws after everyone</div>`;
  } else {
    dealerCards = [0, 1, 2, 3, 4].map(() => card(null, { cls: 'ghost' })).join('');
  }

  // ---- banner
  const waiting = v.waiting.map(name);
  const list = (xs) => xs.length <= 1 ? xs.join('') : `${xs.slice(0, -1).join(', ')} and ${xs[xs.length - 1]}`;
  let banner;
  if (v.phase === 'ready') {
    banner = `<b>Tap Deal on your phones</b><span>Each hand costs 1 coin · beat the dealer</span>`;
  } else if (v.phase === 'choose') {
    banner = waiting.length
      ? `<b>Pick your swaps</b><span>Waiting for ${list(waiting)}</span>`
      : `<b>Dealer draws…</b>`;
  } else {
    const winners = dealt.filter((p) => v.seats[p].result?.outcome === 'win');
    const endAt = seatFlip(Math.max(dealt.length - 1, 0)) + RESULT_AFTER;
    const sum = winners.length
      ? `${list(winners.map(name))} beat${winners.length === 1 ? 's' : ''} the dealer`
      : 'The dealer takes it';
    banner = `<b class="pp-swap-a" style="--d:${endAt.toFixed(2)}">Showdown!</b>
      <b class="pp-swap-b" style="--d:${endAt.toFixed(2)}">${sum}</b>
      <span class="pop" style="--d:${endAt.toFixed(2)}">${waiting.length ? `Deal again on your phones · waiting for ${list(waiting)}` : 'Dealing…'}</span>`;
  }

  // ---- seats
  const seat = (pid) => {
    const s = v.seats[pid];
    const k = dealt.indexOf(pid);
    let status, cards = '', result = '';
    if (show && s.hand) {
      const at = seatFlip(k);
      cards = s.hand.cards.map((c, i) => card(c, {
        cls: `flip ${s.hand.combo[i] ? 'combo' : ''}`, d: at + i * 0.08,
      })).join('');
      const R = s.result;
      const txt = R.outcome === 'win' ? `+${R.net}` : R.outcome === 'lose' ? `${R.net}` : 'Push';
      result = `<div class="pp-result ${R.outcome}" style="--d:${(at + RESULT_AFTER).toFixed(2)}">${txt}</div>`;
      status = `<span class="pp-hand-name pop" style="--d:${(at + 0.5).toFixed(2)}">${esc(s.hand.rank_name)}${s.hand.mult && R.outcome === 'win' ? ` ×${s.hand.mult}` : ''}</span>`;
    } else if (v.phase === 'choose' && s.in_hand) {
      cards = [0, 1, 2, 3, 4].map((i) => card(null, { cls: 'deal', d: 0.6 + k * 0.1 + i * 0.12 })).join('');
      status = s.drawn ? `<span class="pp-ok">Drew ${s.drew === 0 ? 'none' : s.drew}</span>` : '<span class="pp-think">Choosing…</span>';
    } else if (s.coins === 0 && !s.in_hand) {
      status = '<span class="muted">Out of coins</span>';
    } else {
      status = s.ready ? '<span class="pp-ok">Dealt in ✓</span>' : '<span class="muted">Sitting out</span>';
      if (v.phase === 'showdown' && !s.in_hand && !s.ready) status = '<span class="muted">Sat out</span>';
      if (v.phase === 'ready' && !s.ready) status = '<span class="pp-think">Tap Deal…</span>';
    }
    const mood = show && s.result ? s.result.outcome : '';
    // The purse only changes once this hand has turned over.
    const R = show ? s.result : null;
    const before = !R ? s.coins : R.outcome === 'win' ? s.coins - R.bet - R.net : R.outcome === 'push' ? s.coins - R.bet : s.coins;
    const rd = (seatFlip(k) + RESULT_AFTER).toFixed(2);
    const purse = before === s.coins ? `${coin}${s.coins}`
      : `${coin}<span class="pp-tick"><span class="pp-was" style="--d:${rd}">${before}</span><span class="pp-now" style="--d:${rd}">${s.coins}</span></span>`;
    return `<div class="pp-seat ${mood} ${s.in_hand || v.phase !== 'choose' ? '' : 'out'}" style="--pc:${color(pid)}; --rd:${show && k >= 0 ? (seatFlip(k) + RESULT_AFTER).toFixed(2) : 0}">
      <div class="pp-seat-head"><i class="pp-dot"></i><b>${name(pid)}</b>
        <span class="pp-purse">${purse}</span></div>
      <div class="pp-mini-hand">${cards || [0, 1, 2, 3, 4].map(() => card(null, { cls: 'ghost' })).join('')}</div>
      <div class="pp-seat-foot">${status}${s.streak > 1 && !s.bet && !result ? `<span class="pp-streak">${s.streak} in a row</span>` : ''}${s.bet ? pips(s.bet, v.max_bet) : ''}${result}</div>
    </div>`;
  };

  const n = v.order.length;
  const cols = n <= 3 ? n : n === 4 ? 2 : 3;

  // ---- side panel: payouts and picture order
  const pay = v.hands.map((h, r) => [h, r]).slice(1).reverse().map(([h, r]) => {
    const k = show ? dealt.findIndex((p) => v.seats[p].hand?.rank === r && v.seats[p].result?.outcome === 'win') : -1;
    return `<tr class="${k >= 0 ? 'hit' : ''}" style="--d:${k >= 0 ? (seatFlip(k) + RESULT_AFTER).toFixed(2) : 0}"><td>${esc(h)}</td><td>×${v.mult[r]}</td></tr>`;
  }).join('');
  const ranks = [5, 4, 3, 2, 1, 0].map((p) => `<div class="pp-mini">${art(p)}</div>`).join('');

  el.innerHTML = `<div class="pp-tv ${n > 3 ? 'many' : ''}" style="--t0:${t0.toFixed(2)}; --cols:${cols}">
    <div class="pp-felt">
      <div class="pp-dealer">
        <div class="pp-label">Dealer</div>
        <div class="pp-dealer-hand">${dealerCards}</div>
        ${dealerLabel}
      </div>
      <div class="pp-banner ${show ? 'show' : ''}">${banner}</div>
      <div class="pp-seats n${n}">${v.order.map(seat).join('')}</div>
    </div>
    <aside class="pp-side">
      <div class="pp-panel"><h3>Payouts</h3><table class="pp-pay">${pay}</table>
        <p>Win: bet × multiplier, plus your bet back. Tie: bet back.</p></div>
      <div class="pp-panel"><h3>Pictures</h3><div class="pp-ranks">${ranks}</div>
        <div class="pp-ranks-cap"><span>High</span><span>Low</span></div>
        <p>Only matching pictures count. Same hand? The higher picture wins.</p></div>
      ${v.hand_no ? `<div class="pp-handno">Hand ${v.hand_no}</div>` : ''}
    </aside>
  </div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { buzz: null, clock: { key: null, at: 0 }, timer: 0, verdictFor: null };

function renderPhone(el, v, ctx) {
  useGameCss('picture-poker');
  const { send } = ctx;
  clearTimeout(ui.timer);
  if (v.spectator) {
    el.innerHTML = '<div class="pp-phone"><p class="muted center">Watching this hand on the main screen.</p></div>';
    return;
  }

  const show = v.phase === 'showdown' && v.in_hand && v.result;
  // Match the main screen: hold back your result until your hand turns over there.
  const t = clock(ui.clock, `${v.phase}:${v.hand_no}:${v.drawn}`);
  const k = v.order.filter((p) => v.seats[p].in_hand).indexOf(v.me);
  const revealAt = seatFlip(Math.max(k, 0)) + RESULT_AFTER;
  const pending = show && t < revealAt;
  if (pending) ui.timer = setTimeout(() => renderPhone(el, v, ctx), (revealAt - t) * 1000 + 30);

  if (ui.buzz == null) ui.buzz = v.buzz;
  if (!pending && v.buzz > ui.buzz) {
    vibrate(v.result?.outcome === 'win' ? [60, 40, 60, 40, 220] : [400], { silent: true });
  }
  if (!pending) ui.buzz = v.buzz;
  // Your own cards: dealt, then the swapped ones.
  if (v.phase === 'choose' && v.in_hand) cue(`ph:${v.hand_no}:${v.drawn ? 'draw' : 'deal'}`, 'card');
  if (show && !pending) {
    const o = v.result.outcome;
    cue(`ph:${v.hand_no}:result`, o === 'win' ? 'win' : o === 'lose' ? 'lose' : 'tick');
  }

  const H = v.hand;
  const stats = `<div class="pp-stats">
    <div><span>Coins</span><b>${coin}${v.coins}</b></div>
    <div><span>Bet</span>${pips(v.bet, v.max_bet)}</div>
    <div><span>Streak</span><b>${v.streak}</b></div>
  </div>`;

  let head = '', hand = '', foot = '', note = '';
  const nMarked = v.marked.filter(Boolean).length;
  const handCards = (opts) => `<div class="pp-row ${opts.live ? 'live' : ''}">${H.cards.map((c, i) => card(c, {
    i, cls: opts.cls(i), d: opts.d ? opts.d(i) : 0,
  })).join('')}</div>`;

  if (v.phase === 'choose' && v.in_hand && !v.drawn) {
    head = `<h2>${H.rank ? `${esc(H.rank_name)} <small>×${H.mult}</small>` : 'Junk'}</h2>
      <p class="muted">${nMarked ? `Swapping ${nMarked} card${nMarked > 1 ? 's' : ''}` : 'Tap cards to swap them'}</p>`;
    hand = handCards({
      live: true,
      cls: (i) => `${v.marked[i] ? 'marked' : ''} ${H.combo[i] && !v.marked[i] ? 'combo' : ''} flip`,
      d: (i) => 0.1 + i * 0.09,
    });
    foot = `<div class="pp-actions">
      <button class="btn pp-raise" data-a="raise" ${v.can_raise ? '' : 'disabled'}>Bet +1</button>
      <button class="btn primary" data-a="draw">${nMarked ? `Draw ${nMarked}` : 'Keep all'}</button></div>`;
    note = `<p class="muted small">Win pays your bet × the multiplier. Raise up to ${v.max_bet} before you draw.</p>`;
  } else if (v.phase === 'choose' && v.in_hand) {
    head = `<h2>${esc(H.rank_name)}${H.rank ? ` <small>×${H.mult}</small>` : ''}</h2><p class="muted">Locked in. Bet ${v.bet}.</p>`;
    hand = handCards({ cls: (i) => `${H.combo[i] ? 'combo' : ''} ${H.swapped[i] ? 'new flip' : ''}`, d: (i) => 0.1 + i * 0.09 });
    const others = v.waiting.filter((p) => p !== v.me).length;
    foot = `<div class="pill">${others ? 'Waiting for the others' : 'The dealer draws'} · watch the main screen</div>`;
  } else if (pending) {
    head = `<h2>Showdown!</h2><p class="muted">Your hand turns over on the main screen…</p>`;
    hand = handCards({ cls: (i) => `${H.combo[i] ? 'combo' : ''}` });
    foot = `<div class="pill">Eyes on the main screen</div>`;
  } else if (show) {
    const R = v.result;
    const D = v.dealer;
    const title = R.outcome === 'win' ? `You win! <em>+${R.net}</em>` : R.outcome === 'lose' ? `Dealer wins <em>${R.net}</em>` : 'Push — bet back';
    // Pop once per hand: later redraws (others dealing in, bots) keep it still.
    const calm = ui.verdictFor === v.hand_no ? 'calm' : '';
    ui.verdictFor = v.hand_no;
    head = `<div class="pp-verdict ${R.outcome} ${calm}">${title}</div>
      <p class="muted">${esc(H.rank_name)} vs the dealer's ${esc(D.rank_name)}</p>`;
    hand = handCards({ cls: (i) => `${H.combo[i] ? 'combo' : ''}` }) +
      `<div class="pp-cap">Dealer</div><div class="pp-row small">${D.cards.map((c, i) => card(c, { cls: D.combo[i] ? 'combo' : '' })).join('')}</div>`;
    foot = dealFoot(v);
  } else {
    // ready, sat out, or between hands without cards
    if (v.coins === 0) {
      head = `<h2>Out of coins</h2><p class="muted">Best this game: ${v.best} coins.</p>`;
    } else if (v.phase === 'choose') {
      head = `<h2>Sitting this one out</h2><p class="muted">You'll be dealt in next hand.</p>`;
    } else {
      head = `<h2>${v.ready ? 'Dealt in' : 'Picture Poker'}</h2><p class="muted">${v.ready ? 'Waiting for the others to deal in…' : 'Beat the dealer with matching pictures.'}</p>`;
    }
    hand = `<div class="pp-row">${[0, 1, 2, 3, 4].map(() => card(null)).join('')}</div>`;
    foot = v.phase === 'choose' ? '<div class="pill">Watch the main screen</div>' : dealFoot(v);
  }

  const payRows = v.hands.map((h, r) => [h, r]).slice(1).reverse()
    .map(([h, r]) => `<tr class="${H && H.rank === r ? 'you' : ''}"><td>${esc(h)}</td><td>×${v.mult[r]}</td></tr>`).join('');

  el = freshRoot(el);
  el.innerHTML = `<div class="pp-phone" style="--t0:${t.toFixed(2)}">${stats}<div class="pp-head">${head}</div>
    <div class="pp-felt-ph">${hand}</div>
    <div class="foot">${foot}</div>${note}
    <div class="pp-help"><table class="pp-pay">${payRows}</table>
      <div><div class="pp-ranks">${[5, 4, 3, 2, 1, 0].map((p) => `<div class="pp-mini">${art(p)}</div>`).join('')}</div>
      <div class="pp-ranks-cap"><span>High</span><span>Low</span></div></div></div>
  </div>`;

  if (v.can_toggle) {
    onTap(el, '.pp-row.live .pp-card', (c) => { vibrate(12, { silent: true }); sound('tick'); send({ type: 'toggle', i: +c.dataset.i }); });
  }
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (b.disabled) return;
    send({ type: a });
  });
}

function dealFoot(v) {
  if (v.can_newgame) return `<button class="btn primary" data-a="newgame">New game · 10 coins</button>`;
  if (v.can_deal) return `<button class="btn primary" data-a="deal">Deal · 1 coin</button>`;
  return `<div class="pill">Waiting for the others…</div>`;
}

export default {
  id: 'picture-poker',
  name: 'Picture Poker',
  blurb: 'Five secret cards each. Swap, raise, then beat the dealer on the main screen.',
  players: [1, 6],
  renderTV,
  renderPhone,
};
