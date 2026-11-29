// Baccarat (Punto Banco) renderers. The rules live in rust/games/baccarat (wasm).
// TV: the shoe, the Player and Banker hands squeezed open one card at a time,
// the third-card draws, totals, every seat's bets and payouts, and the bead road.
// Phone: your chip rack and betting mat (Player, Banker, Tie, the two Pairs),
// with Clear, Pass and Confirm, and your result once the main screen has turned the cards.
//
// The "no more bets" countdown cannot live in the rules (they have no clock),
// so every device runs it locally: it starts once someone has confirmed and
// the last coup has finished playing out. When it runs out, a phone with chips
// down confirms, one without passes, and a confirmed phone calls the deal.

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

const COUNTDOWN = 15;          // seconds of "no more bets" once a bet is in
const BOT_PACE = 1400;         // ms between bot moves
const RESULT_PAUSE = 2500;     // ms the result stays up before bots complete the table
const BOT_WAIT_MAX = 6000;     // longest single bot wait (the demo moves on after 7 s idle)
const RANKS = ['A', '2', '3', '4', '5', '6', '7', '8', '9', '10', 'J', 'Q', 'K'];
const SUITS = ['♠', '♥', '♦', '♣'];
const SPOTS = {
  player: { name: 'Player', short: 'P', pays: '1 : 1' },
  banker: { name: 'Banker', short: 'B', pays: '0.95 : 1' },
  tie: { name: 'Tie', short: 'T', pays: '8 : 1' },
  ppair: { name: 'Player Pair', short: 'PP', pays: '11 : 1' },
  bpair: { name: 'Banker Pair', short: 'BP', pays: '11 : 1' },
};
const SPOT_IDS = Object.keys(SPOTS);
const fmt = (n) => Number(n).toLocaleString('en-US');
const signed = (n) => (n > 0 ? `+${fmt(n)}` : n < 0 ? `−${fmt(-n)}` : '±0');
const value = (c) => (c % 13 >= 9 ? 0 : (c % 13) + 1);
const totalOf = (cards) => cards.reduce((s, c) => s + value(c), 0) % 10;

// ------------------------------------------------------------- timing
//
// The main screen redraws on every update, so the deal is keyed to the moment a coup
// was first seen: each render sets --t0 (seconds since then) and every
// animated element waits calc(--d - --t0). A redraw halfway through resumes.

const DEAL_STEP = 0.28;   // face-down cards slide out of the shoe
const SQUEEZE = 0.95;     // one card being squeezed open
const GAP = 0.25;

/** When each part of a coup plays out, in seconds after it is first seen. */
function timeline(c) {
  const deal = [0.15, 0.15 + DEAL_STEP, 0.15 + 2 * DEAL_STEP, 0.15 + 3 * DEAL_STEP]; // P1 B1 P2 B2
  let t = deal[3] + 0.6;
  const pFlip = [t, t + SQUEEZE];
  t += 2 * SQUEEZE;
  const pTwo = t;
  t += GAP;
  const bFlip = [t, t + SQUEEZE];
  t += 2 * SQUEEZE;
  const bTwo = t;
  t += c.natural ? 0.7 : GAP + 0.2;
  let p3 = null, b3 = null;
  if (c.player.length === 3) { p3 = { deal: t, flip: t + 0.45 }; t += 0.45 + SQUEEZE + GAP; }
  if (c.banker.length === 3) { b3 = { deal: t, flip: t + 0.45 }; t += 0.45 + SQUEEZE + GAP; }
  const result = t + 0.15;
  return { deal, pFlip, bFlip, pTwo, bTwo, p3, b3, result, paid: result + 0.6, settle: result + 6 };
}

function clock(store, key) {
  if (store.key !== key) { store.key = key; store.at = performance.now(); }
  return (performance.now() - store.at) / 1000;
}

/**
 * Seconds left on the "no more bets" clock, or null when it is not running.
 * It starts when this device first sees a confirmed bet in this round, but
 * never before the last coup has finished playing out.
 */
function countdown(store, v, revealLeft) {
  if (!v.any_confirmed || !v.waiting.length) { store.round = null; return null; }
  if (store.round !== v.round) { store.round = v.round; store.at = performance.now() + Math.max(0, revealLeft) * 1000; }
  return Math.max(0, COUNTDOWN - Math.max(0, (performance.now() - store.at) / 1000));
}

// -------------------------------------------------------------- pieces

const d = (x) => `--d:${x.toFixed(2)}`;

/** One playing card. c == null draws an empty slot. */
function card(c, { cls = '', style = '' } = {}) {
  if (c == null) return `<div class="bc-card bc-slot ${cls}" style="${style}"></div>`;
  const r = RANKS[c % 13], s = SUITS[Math.floor(c / 13) % 4];
  const red = s === '♥' || s === '♦';
  return `<div class="bc-card ${red ? 'red' : ''} ${cls}" style="${style}"><div class="bc-in">
    <div class="bc-face"><span class="bc-ix">${r}<i>${s}</i></span><span class="bc-pip">${s}</span><span class="bc-ix bc-ix2">${r}<i>${s}</i></span></div>
    <div class="bc-back"></div></div></div>`;
}

const chip = (spot, amount, cls = '') => `<span class="bc-bet ${spot} ${cls}"><i></i>${SPOTS[spot].short} ${fmt(amount)}</span>`;

function bead(b, cls = '', style = '') {
  const L = b.w === 'player' ? 'P' : b.w === 'banker' ? 'B' : 'T';
  return `<span class="bc-bead ${b.w} ${cls}" style="${style}" title="${b.p}–${b.b}">${L}${b.bp ? '<i class="bp"></i>' : ''}${b.pp ? '<i class="pp"></i>' : ''}</span>`;
}

function verdictText(c) {
  if (c.winner === 'tie') return `Tie · ${c.player_total} all`;
  const w = c.winner === 'player' ? 'Player' : 'Banker';
  const [a, b] = c.winner === 'player' ? [c.player_total, c.banker_total] : [c.banker_total, c.player_total];
  return `${w} wins · ${a} over ${b}`;
}

const list = (xs) => (xs.length <= 1 ? xs.join('') : `${xs.slice(0, -1).join(', ')} and ${xs[xs.length - 1]}`);

// -------------------------------------------------------------------- TV

const tv = { clock: { key: null, at: 0 }, cd: { round: null, at: 0 }, timer: 0, args: null, shownAt: 0 };

function renderTV(el, v, ctx) {
  useGameCss('baccarat');
  clearTimeout(tv.timer);
  tv.args = [el, v, ctx];
  const { players } = ctx;
  const name = (pid) => esc(players[pid]?.name || '?');
  const bot = (pid) => (players[pid]?.bot ? '<span class="bc-bot" title="Bot">🤖</span>' : '');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const C = v.last;
  const t0 = C ? clock(tv.clock, C.no) : 0;
  const T = C ? timeline(C) : null;
  const revealing = C && t0 < T.settle;
  // When this coup's result is up on the main screen (performance.now() ms); bots wait for it.
  tv.shownAt = C ? tv.clock.at + T.result * 1000 : 0;
  const cd = countdown(tv.cd, v, T ? T.result - t0 : 0);
  // Redraw for the countdown and when the coup's payouts give way to the next round.
  const wake = [];
  if (cd != null && cd > 0) wake.push(Math.min(1, cd));
  if (revealing) wake.push(T.settle - t0);
  if (C && cd == null && v.any_confirmed && t0 < T.result) wake.push(T.result - t0);
  if (wake.length) tv.timer = setTimeout(() => tv.args && renderTV(...tv.args), Math.max(50, Math.min(...wake) * 1000 + 30));

  // ---- sounds: each card out of the shoe and each squeeze, once per coup
  if (C) {
    const k = `tv:${C.no}`;
    T.deal.forEach((at, i) => cue(`${k}:deal${i}`, 'card', at - t0));
    [...T.pFlip, ...T.bFlip].forEach((at, i) => cue(`${k}:flip${i}`, 'card', at - t0));
    for (const [j, th] of [T.p3, T.b3].entries()) if (th) {
      cue(`${k}:third${j}`, 'card', th.deal - t0);
      cue(`${k}:third${j}:flip`, 'card', th.flip - t0);
    }
  }
  if (cd != null && cd > 0 && cd <= 5) cue(`tv:cd:${v.round}:${Math.ceil(cd)}`, 'tick');

  // ---- the two hands
  const hand = (side) => {
    const isP = side === 'player';
    const label = isP ? 'Player' : 'Banker';
    if (!C) {
      return `<div class="bc-hand ${side}"><div class="bc-hand-label">${label}</div>
        <div class="bc-cards">${card(null)}${card(null)}</div><div class="bc-total quiet">–</div></div>`;
    }
    const cards = isP ? C.player : C.banker;
    const flips = isP ? T.pFlip : T.bFlip;
    const deals = isP ? [T.deal[0], T.deal[2]] : [T.deal[1], T.deal[3]];
    const third = isP ? T.p3 : T.b3;
    const html = cards.map((c, i) => {
      if (i < 2) return card(c, { cls: 'deal squeeze', style: `--dd:${deals[i].toFixed(2)}; ${d(flips[i])}` });
      return card(c, { cls: 'deal squeeze third', style: `--dd:${third.deal.toFixed(2)}; ${d(third.flip)}` });
    });
    const two = isP ? C.player_two : C.banker_two;
    const fin = isP ? C.player_total : C.banker_total;
    const at2 = isP ? T.pTwo : T.bTwo;
    const atF = third ? third.flip + SQUEEZE : at2;
    const won = C.winner === side;
    const tot = third
      ? `<span class="bc-tick"><span class="bc-was" style="${d(at2)}; --e:${atF.toFixed(2)}">${two}</span><span class="bc-now" style="${d(atF)}">${fin}</span></span>`
      : `<span class="bc-now" style="${d(at2)}">${fin}</span>`;
    const nat = C.natural && two >= 8 ? `<div class="bc-tag pop" style="${d(at2 + 0.2)}">Natural ${two}</div>` : '';
    const drew = third ? `<div class="bc-tag soft pop" style="${d(third.deal)}">Draws a third card</div>` : '';
    const pair = (isP ? C.player_pair : C.banker_pair) ? `<div class="bc-tag gold pop" style="${d(at2 + 0.2)}">Pair</div>` : '';
    return `<div class="bc-hand ${side} ${won ? 'won' : ''} ${C.winner === 'tie' ? 'tied' : ''}" style="--rd:${T.result.toFixed(2)}">
      <div class="bc-hand-label">${label}</div>
      <div class="bc-cards n${cards.length}">${html.join('')}</div>
      <div class="bc-total">${tot}</div>
      <div class="bc-tags">${nat}${pair}${drew}</div></div>`;
  };

  // ---- banner
  const waiting = v.waiting.map(name);
  let banner;
  const betLine = cd != null
    ? `<span class="bc-cd ${cd <= 5 ? 'hot' : ''}">No more bets in <b>${Math.ceil(cd)}</b>s</span>`
    : v.any_confirmed ? '<span>Dealing…</span>' : '<span>Place your bets on your phones</span>';
  const next = `<span class="bc-next">${betLine}${waiting.length ? `<span class="bc-wait">Waiting for ${list(waiting)}</span>` : ''}</span>`;
  if (!C) {
    banner = `<b>Punto Banco</b>${next}`;
  } else if (revealing) {
    banner = `<b class="bc-swap-a" style="${d(T.result)}">${C.new_shoe ? `New shoe · ${C.burned} burned` : `Coup ${C.no}`}</b>
      <b class="bc-swap-b bc-verdict ${C.winner}" style="${d(T.result)}">${verdictText(C)}</b>
      <span class="pop" style="${d(T.result + 0.3)}">${next}</span>`;
  } else {
    banner = `<b class="bc-verdict ${C.winner} still">${verdictText(C)}</b>${next}`;
  }

  // ---- seats
  const seat = (pid) => {
    const s = v.seats[pid];
    const R = C?.seats?.[pid];
    const showCoup = revealing && R;
    let bets, status = '', badge = '';
    if (showCoup) {
      bets = SPOT_IDS.filter((k) => R.bets[k]).map((k) => chip(k, R.bets[k], R.paid[k] > R.bets[k] ? 'win' : R.paid[k] === R.bets[k] ? 'push' : 'lose')).join('');
      badge = `<span class="bc-net ${R.net > 0 ? 'win' : R.net < 0 ? 'lose' : 'push'}" style="${d(T.paid)}">${signed(R.net)}</span>`;
    } else {
      bets = SPOT_IDS.filter((k) => s.bets[k]).map((k) => chip(k, s.bets[k])).join('');
      if (s.broke) status = '<span class="bc-st out">Out of chips</span>';
      else if (s.confirmed) status = '<span class="bc-st ok">✓ Bets locked</span>';
      else if (s.passed) status = '<span class="bc-st muted">Sitting out</span>';
      else if (s.on_table) status = '<span class="bc-st think">Betting…</span>';
      else status = '<span class="bc-st think">Choosing…</span>';
      if (R && C) badge = `<span class="bc-net small ${R.net > 0 ? 'win' : R.net < 0 ? 'lose' : 'push'}">${signed(R.net)}</span>`;
    }
    // The stack only changes once the payout lands.
    const before = showCoup ? s.chips - R.returned : null;
    const stack = showCoup && before !== s.chips
      ? `<span class="bc-tick"><span class="bc-was" style="--d:0; --e:${T.paid.toFixed(2)}">${fmt(before + s.on_table)}</span><span class="bc-now" style="${d(T.paid)}">${fmt(s.chips + s.on_table)}</span></span>`
      : fmt(s.chips + (showCoup ? s.on_table : 0));
    const mood = showCoup ? (R.net > 0 ? 'win' : R.net < 0 ? 'lose' : '') : '';
    return `<div class="bc-seat ${mood} ${s.confirmed && !showCoup ? 'locked' : ''}" style="--pc:${color(pid)}; ${showCoup ? `--rd:${T.paid.toFixed(2)}` : ''}">
      <div class="bc-seat-head"><i class="bc-dot"></i><b>${name(pid)}</b>${bot(pid)}<span class="bc-stack"><i class="bc-coin"></i>${stack}</span></div>
      <div class="bc-seat-bets">${bets || '<span class="bc-none">No bets</span>'}</div>
      <div class="bc-seat-foot">${status}${badge}</div>
    </div>`;
  };

  // ---- side: bead road, tally, shoe and payouts
  const ROWS = 6, COLS = 14;
  const road = v.road.slice(-ROWS * COLS);
  const beads = road.map((b, i) => {
    const fresh = C && i === road.length - 1 && revealing;
    return bead(b, fresh ? 'pop' : '', fresh ? d(T.result + 0.2) : '');
  }).join('') + '<span class="bc-bead empty"></span>'.repeat(ROWS * COLS - road.length);
  const used = v.shoes ? v.shoe_size - v.shoe_left : 0;
  const shoePct = v.shoes ? (v.shoe_left / v.shoe_size) * 100 : 100;
  const cutPct = (v.cut / v.shoe_size) * 100;
  const n = v.order.length;

  el.innerHTML = `<div class="bc-tv" style="--t0:${t0.toFixed(2)}">
    <div class="bc-felt">
      <div class="bc-top">
        <div class="bc-shoe" title="Cards left in the shoe">
          <div class="bc-shoe-box"><span class="bc-shoe-card"></span></div>
          <div class="bc-shoe-text"><b>${fmt(v.shoes ? v.shoe_left : v.shoe_size)}</b><span>${v.reshuffle_next ? (v.shoes ? 'Reshuffle next' : 'Fresh 8-deck shoe') : `cards · shoe ${v.shoes}`}</span></div>
        </div>
        <div class="bc-banner ${C && revealing ? 'live' : ''}">${banner}</div>
        <div class="bc-coup">${C ? `Coup <b>${C.no}</b>` : 'First coup'}</div>
      </div>
      <div class="bc-hands">${hand('player')}<div class="bc-vs">vs</div>${hand('banker')}</div>
      <div class="bc-seats n${n}">${v.order.map(seat).join('')}</div>
    </div>
    <aside class="bc-side">
      <div class="bc-panel"><h3>Bead road</h3>
        <div class="bc-road">${beads}</div>
        <div class="bc-tally"><span class="player">P <b>${v.tally.player}</b></span><span class="banker">B <b>${v.tally.banker}</b></span><span class="tie">T <b>${v.tally.tie}</b></span></div>
      </div>
      <div class="bc-panel"><h3>Shoe</h3>
        <div class="bc-meter"><i style="width:${shoePct.toFixed(1)}%"></i>${v.shoes ? `<b style="left:${cutPct.toFixed(1)}%" title="Cut card"></b>` : ''}</div>
        <p>${used ? `${fmt(used)} dealt · cut card ${v.cut} from the end` : '8 decks, reshuffled at the cut card'}</p>
      </div>
      <div class="bc-panel"><h3>Pays</h3><table class="bc-pay">
        ${SPOT_IDS.map((k) => `<tr class="${k}"><td><i></i>${SPOTS[k].name}</td><td>${SPOTS[k].pays}</td></tr>`).join('')}
      </table><p>Player and Banker bets push on a tie. Banker pays less 5%.</p></div>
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

const ui = { verdictFor: null, spotSeen: {}, chip: 25, buzz: null, clock: { key: null, at: 0 }, cd: { round: null, at: 0 }, timer: 0, fired: null, args: null };

function renderPhone(el, v, ctx) {
  useGameCss('baccarat');
  const { send } = ctx;
  clearTimeout(ui.timer);
  ui.args = [el, v, ctx];
  if (v.spectator) {
    el.innerHTML = '<div class="bc-phone"><p class="muted center">Watching this shoe on the main screen.</p></div>';
    return;
  }
  const again = (ms) => { ui.timer = setTimeout(() => ui.args && renderPhone(...ui.args), Math.max(50, ms)); };

  // Match the main screen: hold your result back until the cards have turned there.
  const C = v.last;
  const t = C ? clock(ui.clock, C.no) : 0;
  const T = C ? timeline(C) : null;
  const R = v.my_last;
  const pending = C && t < T.result;
  const cd = countdown(ui.cd, v, T ? T.result - t : 0);

  if (ui.buzz == null) ui.buzz = v.my_buzz;
  if (!pending && v.my_buzz > ui.buzz) vibrate([60, 40, 60, 40, 220], { silent: true });
  if (!pending) ui.buzz = v.my_buzz;
  if (!pending && C && R) cue(`ph:${C.no}:result`, R.net > 0 ? 'win' : R.net < 0 ? 'lose' : 'tick');

  // No more bets: when the clock runs out, chips down are confirmed, an empty
  // mat passes, and a confirmed phone calls the deal.
  if (cd === 0 && ui.fired !== v.round) {
    ui.fired = v.round;
    if (v.can_deal) send({ type: 'deal' });
    else if (v.can_confirm) send({ type: 'confirm' });
    else if (v.can_pass) send({ type: 'pass' });
  }
  const wake = [];
  if (pending) wake.push((T.result - t) * 1000 + 30);
  if (cd != null && cd > 0) wake.push(Math.min(1, cd) * 1000 + 20);
  if (v.any_confirmed && cd == null && pending) wake.push((T.result - t) * 1000 + 30);
  if (wake.length) again(Math.min(...wake));

  const locked = pending; // betting waits until the main screen has dealt the coup out
  if (ui.chip > Math.max(v.my_chips, 5)) ui.chip = [...v.chips].reverse().find((c) => c <= v.my_chips) || v.chips[0];

  // ---- head: verdict of the last coup, or what's happening
  let head;
  if (pending) {
    head = `<div class="bc-ph-head"><h2>Cards are out</h2><p class="muted">Watch the squeeze on the main screen…</p></div>`;
  } else if (R) {
    const k = R.net > 0 ? 'win' : R.net < 0 ? 'lose' : 'push';
    const title = R.net > 0 ? `You win <em>${signed(R.net)}</em>` : R.net < 0 ? `You lose <em>${signed(R.net)}</em>` : 'Push · bets back';
    // Pop once per coup: the countdown and other players redraw the phone.
    const calm = ui.verdictFor === C.no ? 'calm' : '';
    ui.verdictFor = C.no;
    head = `<div class="bc-ph-verdict ${k} ${calm}"><b>${title}</b><span>${verdictText(C)}${C.player_pair ? ' · Player pair' : ''}${C.banker_pair ? ' · Banker pair' : ''}</span></div>`;
  } else if (C) {
    head = `<div class="bc-ph-head"><p class="muted">Last coup: <b>${verdictText(C)}</b></p></div>`;
  } else {
    head = `<div class="bc-ph-head"><h2>Place your bets</h2><p class="muted">Player or Banker: who gets closer to 9?</p></div>`;
  }

  // ---- status line
  let status;
  const others = v.waiting.filter((p) => p !== v.me).length;
  if (locked) status = '<div class="bc-ph-status">Next bets open after this coup</div>';
  else if (v.confirmed) status = `<div class="bc-ph-status ok">Bets locked · ${cd != null ? `dealing in ${Math.ceil(cd)}s` : others ? 'waiting for the others' : 'dealing…'}</div>`;
  else if (cd != null) status = `<div class="bc-ph-status hot">No more bets in <b>${Math.ceil(cd)}</b>s</div>`;
  else if (v.passed) status = '<div class="bc-ph-status">Sitting this coup out · tap a spot to bet</div>';
  else if (v.broke) status = '<div class="bc-ph-status">Out of chips</div>';
  else status = `<div class="bc-ph-status">Pick a chip, tap a spot</div>`;

  // ---- the mat
  const canBet = v.can_bet && !locked;
  const spot = (k, cls = '') => {
    const amt = v.my_bets[k];
    // The chip pops when it lands, not on every redraw.
    const fresh = amt && ui.spotSeen[k] !== amt;
    ui.spotSeen[k] = amt;
    return `<button class="bc-spot ${k} ${cls} ${amt ? 'has' : ''}" data-spot="${k}" ${canBet ? '' : 'disabled'}>
      <span class="bc-spot-name">${SPOTS[k].name}</span><span class="bc-spot-pays">${SPOTS[k].pays}</span>
      ${amt ? `<span class="bc-spot-chip ${fresh ? 'fresh' : ''}"><i></i>${fmt(amt)}</span>` : ''}</button>`;
  };
  const mat = `<div class="bc-mat ${canBet ? '' : 'off'}">
    <div class="bc-mat-row small">${spot('ppair')}${spot('tie')}${spot('bpair')}</div>
    <div class="bc-mat-row big">${spot('player')}${spot('banker')}</div>
  </div>`;
  const rack = `<div class="bc-rack">${v.chips.map((c) => `<button class="bc-chip c${c} ${ui.chip === c ? 'sel' : ''}" data-chip="${c}" ${canBet && v.my_chips >= Math.min(c, 5) ? '' : 'disabled'}><span>${c >= 1000 ? '1K' : c}</span></button>`).join('')}</div>`;

  let foot;
  if (v.can_rebuy && !locked) {
    foot = `<button class="btn primary bc-wide" data-a="rebuy">Rebuy · ${fmt(v.start_chips)} chips</button>`;
  } else if (v.confirmed) {
    foot = '<div class="pill">Good luck! Eyes on the main screen</div>';
  } else {
    foot = `<div class="bc-actions">
      <button class="btn" data-a="clear" ${v.can_clear && !locked ? '' : 'disabled'}>Clear</button>
      <button class="btn" data-a="pass" ${v.can_pass && !locked && !v.my_on_table ? '' : 'disabled'}>${v.passed ? 'Sitting out' : 'Pass'}</button>
      <button class="btn primary" data-a="confirm" ${v.can_confirm && !locked ? '' : 'disabled'}>${v.my_on_table ? `Bet ${fmt(v.my_on_table)}` : 'Confirm'}</button>
    </div>`;
  }

  const road = v.road.slice(-24).map((b, i, a) => (pending && i === a.length - 1 ? '' : bead(b))).join('');
  el = freshRoot(el);
  // While the main screen is still turning the cards, the rack shows what it held at the deal.
  const held = pending && R ? v.my_chips - R.returned : v.my_chips;
  const down = pending && R ? R.staked : v.my_on_table;
  el.innerHTML = `<div class="bc-phone" data-coup="${C && !pending ? C.no : 0}">
    <div class="bc-stats">
      <div><span>Chips</span><b><i class="bc-coin"></i>${fmt(held)}</b></div>
      <div><span>On the table</span><b>${fmt(down)}</b></div>
      <div><span>Coup</span><b>${v.round}</b></div>
    </div>
    ${head}${status}${mat}${rack}
    <div class="foot">${foot}</div>
    ${road ? `<div class="bc-ph-road">${road}</div>` : ''}
  </div>`;

  onTap(el, '[data-chip]', (b) => {
    if (b.disabled) return;
    ui.chip = +b.dataset.chip;
    vibrate(8, { silent: true });
    sound('tick');
    renderPhone(...ui.args);
  });
  onTap(el, '[data-spot]', (b) => {
    if (b.disabled) return;
    vibrate(12, { silent: true });
    sound('tick');
    send({ type: 'bet', spot: b.dataset.spot, amount: ui.chip });
  });
  onTap(el, '[data-a]', (b) => {
    if (b.disabled) return;
    send({ type: b.dataset.a });
  });
}

export default {
  id: 'baccarat',
  name: 'Baccarat',
  blurb: 'Bet on Player, Banker or Tie from your phone. The cards are squeezed open on the main screen.',
  players: [1, 8],
  // A coup takes several seconds to play out. Bots wait a little between
  // moves and hold back until the main screen has turned every card of the last coup
  // and shown its result for a moment, so the next coup is never dealt
  // halfway through the squeeze. A bot needs two moves (bet, then confirm)
  // before it can complete the table, so each wait is capped below the
  // demo's idle limit (7 s): the first move after a deal is always a bet.
  get botDelay() {
    return Math.max(BOT_PACE, Math.min(BOT_WAIT_MAX, tv.shownAt + RESULT_PAUSE - performance.now()));
  },
  renderTV,
  renderPhone,
};
