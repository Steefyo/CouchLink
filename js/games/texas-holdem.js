// Texas Hold'em renderers. The rules live in rust/games/texas-holdem (wasm).
// TV: the felt with every seat (stack, bet, status), the button and blinds,
// the community cards and the pots. Hole cards stay face down until a
// showdown, where the live hands flip one by one, an all-in board runs out
// street by street, and the pot slides to the winner.
// Phone: your two cards (hold to peek), pot and price, the bet slider with
// quick sizes, and fold / check / call / raise.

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

// --------------------------------------------------------------- cards

const SUIT = { s: '♠', h: '♥', d: '♦', c: '♣' };
const RANK = (r) => (r === 'T' ? '10' : r);
const red = (c) => c[1] === 'h' || c[1] === 'd';

/**
 * One playing card. `c` null draws a back with no face in the DOM, so a
 * hidden card can never leak. `cls` adds flip / deal / hi; `d` is the delay
 * in seconds after the current moment (see clock below).
 */
function card(c, { cls = '', d = 0 } = {}) {
  const face = c == null ? '' : `<div class="th-face ${red(c) ? 'red' : ''}">
      <span class="th-corner"><b>${RANK(c[0])}</b><i>${SUIT[c[1]]}</i></span>
      <span class="th-pip">${SUIT[c[1]]}</span></div>`;
  return `<div class="th-card ${c == null ? 'down' : ''} ${cls}" style="--d:${d.toFixed(2)}" ${c ? `data-card="${c}"` : ''}>
    <div class="th-in">${face}<div class="th-back"></div></div></div>`;
}

const slot = () => '<div class="th-card slot"><div class="th-in"></div></div>';
const chips = (n) => `<span class="th-chips"><i></i><i></i><i></i></span>${n.toLocaleString('en-US')}`;
const money = (n) => Number(n || 0).toLocaleString('en-US');

// --------------------------------------------------------------- timing
//
// Like Picture Poker: each moment (a street dealt, a showdown) is keyed and
// timed from when it was first seen. Every render sets --t0 (seconds since)
// and animated parts wait calc(--d - --t0), so a redraw resumes mid-way.

function clock(store, key) {
  if (store.key !== key) { store.key = key; store.at = performance.now(); }
  return (performance.now() - store.at) / 1000;
}

/** When each hand flips, each run-out card lands, and the pot moves. */
function timeline(v) {
  const R = v.result;
  const flip = {}, board = {};
  if (!R) return { flip, board, end: 0 };
  if (!R.showdown) return { flip, board, end: 0.5 };
  const run = v.runout_from != null && v.runout_from < 5;
  let t = 0.6;
  for (const p of R.reveal) { flip[p] = t; t += run ? 0.55 : 1.1; }
  if (run) {
    t += 0.5;
    let i = v.runout_from;
    if (i === 0) { for (let j = 0; j < 3; j++) board[j] = t + j * 0.18; t += 1.9; i = 3; }
    for (; i < 5; i++) { board[i] = t; t += 1.9; }
    t -= 1.0;
  }
  return { flip, board, end: t + 0.5 };
}

const name = (players, pid) => esc(players[pid]?.name || '?');
const list = (xs) => (xs.length <= 1 ? xs.join('') : `${xs.slice(0, -1).join(', ')} and ${xs[xs.length - 1]}`);

/** Where seat k of n sits around the oval, in % of the table. */
function spot(k, n) {
  const a = Math.PI / 2 + (k * 2 * Math.PI) / n;
  return { x: 50 + 41 * Math.cos(a), y: 50 + 39 * Math.sin(a) };
}

function verb(last, players) {
  if (!last) return '';
  const who = name(players, last.pid);
  switch (last.kind) {
    case 'fold': return `${who} folds`;
    case 'check': return `${who} checks`;
    case 'call': return `${who} calls ${money(last.amount)}`;
    case 'bet': return `${who} bets ${money(last.amount)}`;
    case 'raise': return `${who} raises to ${money(last.amount)}`;
    case 'allin': return `${who} is all-in!`;
    default: return '';
  }
}

/** "Ann wins 340 with a Flush" / "Ann and Ben split 300". */
function potLines(v, players) {
  const R = v.result;
  return R.pots.filter((p) => p.amount > 0).map((p, k) => {
      const who = list(p.winners.map((w) => name(players, w)));
      const label = R.pots.length > 1 ? (k === 0 ? 'Main pot' : `Side pot${R.pots.length > 2 ? ` ${k}` : ''}`) : '';
      const how = p.hand ? ` · ${esc(p.hand)}` : '';
      const act = p.winners.length > 1 ? `split ${money(p.amount)}` : `take${p.winners.length === 1 ? 's' : ''} ${money(p.amount)}`;
      return `${label ? `<small>${label}</small> ` : ''}<b>${who}</b> ${act}${how}`;
    });
}

// -------------------------------------------------------------------- TV

const tvClock = { key: null, at: 0 };
// When each bet chip first appeared, so a redraw doesn't pop it again.
const betBorn = new Map();
function betDelay(k) {
  const now = performance.now() / 1000;
  if (!betBorn.has(k)) { if (betBorn.size > 200) betBorn.clear(); betBorn.set(k, now); }
  return betBorn.get(k) - now;
}

function renderTV(el, v, { players }) {
  useGameCss('texas-holdem');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const n = v.order.length;
  const done = v.phase !== 'betting';
  const R = v.result;
  const key = done ? `done:${v.game_no}:${v.hand_no}` : `bet:${v.game_no}:${v.hand_no}:${v.board.length}`;
  const t0 = clock(tvClock, key);
  const T = timeline(v);
  const shown = R?.shown || {};
  // Winners of anything this hand (for the glow and the flying chips).
  const winners = R ? Object.keys(R.won) : [];
  const topHand = R?.showdown ? R.pots[0]?.winners : [];
  const allWinCards = new Set(winners.flatMap((p) => (shown[p] && topHand.includes(p) ? shown[p].best : [])));

  // ---- sounds, once per deal / flip / pot
  const hk = `tv:${v.game_no}:${v.hand_no}`;
  if (!done && v.street === 0) cue(`${hk}:hole`, 'card', 0.1 - t0);
  if (!done && v.street > 0) cue(`${hk}:board${v.board.length}`, 'card', 0.25 - t0);
  if (done && R) {
    for (const p of Object.keys(T.flip)) cue(`${hk}:flip:${p}`, 'card', T.flip[p] - t0);
    for (const i of Object.keys(T.board)) cue(`${hk}:run${i}`, 'card', T.board[i] - t0);
    cue(`${hk}:pot`, v.phase === 'over' ? 'win' : 'tick', T.end - t0);
  }

  // ---- board
  const newFrom = v.street === 1 ? 0 : v.board.length - 1;
  const board = [0, 1, 2, 3, 4].map((i) => {
    const c = v.board[i];
    if (!c) return slot();
    if (done && T.board[i] != null) return card(c, { cls: `deal ${allWinCards.has(c) ? 'hi' : ''}`, d: T.board[i] });
    const fresh = !done && i >= newFrom && v.street > 0;
    const hi = done && R?.showdown && allWinCards.has(c);
    return card(c, { cls: `${fresh ? 'deal' : ''} ${hi ? 'hi' : ''}`, d: fresh ? 0.25 + (i - newFrom) * 0.22 : 0 });
  }).join('');

  // ---- pot
  let pot;
  if (!done) {
    const pots = v.pots.length > 1
      ? v.pots.map((p, k) => `<span class="th-sidepot">${k === 0 ? 'Main' : 'Side'} ${money(p.amount)}</span>`).join('')
      : '';
    pot = `<div class="th-pot"><span class="th-pot-label">Pot</span><b>${chips(v.pot_total)}</b></div>
      ${pots ? `<div class="th-sidepots">${pots}</div>` : ''}`;
  } else {
    const total = R ? R.pots.reduce((a, p) => a + p.amount, 0) : 0;
    pot = `<div class="th-pot gone" style="--d:${T.end.toFixed(2)}"><span class="th-pot-label">Pot</span><b>${chips(total)}</b></div>`;
  }

  // ---- banner
  let banner;
  if (v.phase === 'over') {
    const end = (T.end + 0.8).toFixed(2);
    banner = `<div class="th-banner result over">
      ${R?.showdown ? `<b class="th-swap-a" style="--d:${end}">Showdown</b>` : ''}
      <div class="th-swap-b th-gameover" style="--d:${end}"><b>${name(players, v.winner)}</b> wins the game!</div>
      <span class="th-swap-b" style="--d:${(T.end + 1.4).toFixed(2)}">Rematch from a phone</span>
    </div>`;
  } else if (done && R) {
    const lines = potLines(v, players);
    const wait = v.waiting.map((p) => name(players, p));
    banner = `<div class="th-banner result">
      ${R.showdown ? `<b class="th-swap-a" style="--d:${T.end.toFixed(2)}">Showdown</b>` : ''}
      <div class="th-swap-b" style="--d:${T.end.toFixed(2)}">${lines.map((l) => `<div>${l}</div>`).join('')}</div>
      <span class="th-swap-b" style="--d:${(T.end + 0.6).toFixed(2)}">${wait.length ? `Next hand when ${list(wait)} ${wait.length === 1 ? 'is' : 'are'} ready` : 'Dealing…'}</span>
    </div>`;
  } else {
    const act = v.to_act;
    const owe = act ? Math.max(0, v.current_bet - v.seats[act].bet) : 0;
    banner = `<div class="th-banner">
      <span class="th-street">${esc(v.street_name)}</span>
      <span class="th-last">${verb(v.last, players) || `Blinds ${money(v.sb)} / ${money(v.bb)}`}</span>
    </div>`;
    if (act) banner += `<div class="th-turnline"><i style="background:${color(act)}"></i><b>${name(players, act)}</b> to act${owe ? ` · ${money(owe)} to call` : ''}</div>`;
  }

  // ---- seats
  const pos = v.order.map((_, k) => spot(k, n));
  const seat = (pid, k) => {
    const s = v.seats[pid];
    const { x, y } = pos[k];
    const turn = v.to_act === pid;
    const win = done && R && (R.won[pid] || 0) > 0;
    const sh = shown[pid];
    let cards = '';
    if (sh) {
      const best = new Set(topHand.includes(pid) ? sh.best : []);
      cards = sh.hole.map((c, j) => card(c, { cls: `flip ${best.has(c) ? 'hi' : ''}`, d: T.flip[pid] + j * 0.12 })).join('');
    } else if (s.in_hand && !s.folded) {
      cards = [0, 1].map((j) => card(null, { cls: v.street === 0 && !done ? 'deal' : '', d: 0.1 + (k + j * n) * 0.06 })).join('');
    }
    let status;
    if (s.out && !s.in_hand) status = `<span class="th-st out">${s.place ? `Out · ${ordinal(s.place)}` : 'Out'}</span>`;
    else if (s.out) status = `<span class="th-st out">Busted${s.place ? ` · ${ordinal(s.place)}` : ''}</span>`;
    else if (sh) status = `<span class="th-st hand pop" style="--d:${(T.flip[pid] + 0.5).toFixed(2)}">${esc(sh.name)}</span>`;
    else if (s.folded) status = '<span class="th-st">Folded</span>';
    else if (s.all_in) status = '<span class="th-st allin">All-in</span>';
    else if (turn) status = '<span class="th-st think">Thinking…</span>';
    else if (s.last) status = `<span class="th-st">${esc(s.last)}</span>`;
    else if (done && s.ready) status = '<span class="th-st ok">Ready ✓</span>';
    else status = '<span class="th-st">&nbsp;</span>';

    const won = done && R ? (R.won[pid] || 0) : 0;
    const stack = won
      ? `<span class="th-tick"><span class="th-was" style="--d:${(T.end + 0.7).toFixed(2)}">${money(s.stack - won)}</span><span class="th-now" style="--d:${(T.end + 0.7).toFixed(2)}">${money(s.stack)}</span></span>`
      : money(s.stack);
    const tags = [
      v.button === pid ? '<i class="th-btn" title="Dealer">D</i>' : '',
      !done && v.sb_pid === pid && v.street === 0 ? '<i class="th-blind">SB</i>' : '',
      !done && v.bb_pid === pid && v.street === 0 ? '<i class="th-blind">BB</i>' : '',
    ].join('');
    const bot = players[pid]?.bot ? '<span class="th-bot" title="Bot">🤖</span>' : '';
    const cls = [turn && 'turn', s.folded && 'folded', (s.out && !s.in_hand) && 'gone', win && 'win'].filter(Boolean).join(' ');
    return `<div class="th-seat ${cls}" style="left:${x}%; top:${y}%; --pc:${color(pid)}; --wd:${T.end.toFixed(2)}">
      <div class="th-hole">${cards}</div>
      <div class="th-plate">
        <div class="th-who"><i class="th-dot"></i><b>${name(players, pid)}</b>${bot}${tags}</div>
        <div class="th-stack">${stack}</div>
        ${status}
      </div>
      ${win ? `<div class="th-won" style="--d:${(T.end + 0.7).toFixed(2)}">+${money(won)}</div>` : ''}
    </div>`;
  };

  // Bets sit between each seat and the middle.
  const bets = v.order.map((pid, k) => {
    const b = v.seats[pid].bet;
    if (!b || done) return '';
    const { x, y } = pos[k];
    const d = betDelay(`${v.game_no}:${v.hand_no}:${v.street}:${pid}:${b}`);
    return `<div class="th-bet" style="animation-delay:${d.toFixed(2)}s; left:${50 + (x - 50) * 0.6}%; top:${50 + (y - 50) * 0.62}%">${chips(b)}</div>`;
  }).join('');

  // The pot flies to each winner once the hands are read.
  const fly = done && R ? winners.map((pid) => {
    const { x, y } = pos[v.order.indexOf(pid)];
    return `<div class="th-fly" style="--x:${x}%; --y:${y}%; --d:${T.end.toFixed(2)}">${chips(R.won[pid])}</div>`;
  }).join('') : '';

  const info = `<div class="th-info">
    <span>Hand <b>${v.hand_no}</b></span>
    <span>Blinds <b>${money(v.sb)} / ${money(v.bb)}</b></span>
    <span class="muted">${v.phase === 'over' ? '' : `${money(v.next_blinds[0])} / ${money(v.next_blinds[1])} in ${v.next_level_in} hand${v.next_level_in === 1 ? '' : 's'}`}</span>
  </div>`;

  const standings = v.phase === 'over' ? `<div class="th-standings">${[...v.order]
    .sort((a, b) => (v.seats[a].place || 99) - (v.seats[b].place || 99))
    .map((p) => `<div><span>${ordinal(v.seats[p].place || 1)}</span><i style="background:${color(p)}"></i><b>${name(players, p)}</b></div>`).join('')}</div>` : '';

  el.innerHTML = `<div class="th-tv n${n}" style="--t0:${t0.toFixed(2)}">
    ${info}
    <div class="th-table">
      <div class="th-felt"></div>
      <div class="th-middle">
        ${banner}
        <div class="th-board">${board}</div>
        ${pot}
        ${standings}
      </div>
      ${bets}
      ${v.order.map(seat).join('')}
      ${fly}
    </div>
  </div>`;
}

function ordinal(n) {
  const s = ['th', 'st', 'nd', 'rd'], m = n % 100;
  return n + (s[(m - 20) % 10] || s[m] || s[0]);
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { verdictFor: null, buzz: null, turnSeen: null, raise: null, raiseKey: null, clock: { key: null, at: 0 }, timer: 0, peek: false };

function renderPhone(el, v, ctx) {
  useGameCss('texas-holdem');
  const { send, players } = ctx;
  clearTimeout(ui.timer);
  if (v.spectator) {
    el.innerHTML = '<div class="th-phone"><p class="muted center">Watching this hand on the main screen.</p></div>';
    return;
  }
  const done = v.phase !== 'betting';
  const T = timeline(v);
  const t = clock(ui.clock, done ? `done:${v.game_no}:${v.hand_no}` : `bet:${v.game_no}:${v.hand_no}`);
  // Hold the result back until the main screen has played the showdown.
  const pending = done && v.result && t < T.end + 0.7;
  if (pending) ui.timer = setTimeout(() => renderPhone(el, v, ctx), (T.end + 0.7 - t) * 1000 + 30);

  if (ui.buzz == null) ui.buzz = v.buzz;
  if (!pending && v.buzz > ui.buzz) vibrate([60, 40, 60, 40, 240], { silent: true });
  if (!pending) ui.buzz = v.buzz;
  const hk = `ph:${v.game_no}:${v.hand_no}`;
  if (!done && v.hole.length) cue(`${hk}:hole`, 'card');
  if (done && v.result && !pending) {
    const won = v.result.won?.[v.me] || 0;
    const lost = !won && v.hole.length && !v.folded && v.result.showdown;
    if (won || lost || (v.phase === 'over' && v.winner !== v.me)) cue(`${hk}:result`, won ? 'win' : 'lose');
  }
  if (v.my_turn && ui.turnSeen !== v.seq) vibrate(50);
  ui.turnSeen = v.my_turn ? v.seq : null;

  // Slider value survives re-renders within one decision.
  const decision = `${v.game_no}:${v.hand_no}:${v.seq}`;
  if (ui.raiseKey !== decision) { ui.raiseKey = decision; ui.raise = v.can_raise ? (v.presets[0]?.to ?? v.min_to) : null; ui.peek = false; }
  if (ui.raise != null) ui.raise = Math.min(v.max_to, Math.max(v.min_to, ui.raise));

  const shown = v.result?.shown || {};
  const faceUp = v.folded || (done && !pending && v.hole.length) || ui.peek;
  const myBest = new Set(!pending && shown[v.me] ? shown[v.me].best : []);
  const hole = v.hole.length
    ? `<div class="th-hand ${faceUp ? 'up' : ''} ${v.folded ? 'mucked' : ''}" data-peek>
        ${v.hole.map((c, j) => card(c, { cls: `${faceUp ? '' : 'down'} ${myBest.has(c) ? 'hi' : ''} k${j}` })).join('')}
      </div>
      <p class="th-peek-hint">${v.folded ? 'Folded' : done ? esc(shown[v.me]?.name || v.hand_name || '') : faceUp ? `<b>${esc(v.hand_name || '')}</b>` : 'Hold to peek'}</p>`
    : `<div class="th-hand empty">${card(null, { cls: 'ghost' })}${card(null, { cls: 'ghost' })}</div>
      <p class="th-peek-hint">${v.out ? 'Out of chips' : 'Not in this hand'}</p>`;

  const boardRow = `<div class="th-mini-board">${[0, 1, 2, 3, 4].map((i) => (v.board[i] && (!pending || T.board[i] == null) ? card(v.board[i], { cls: myBest.has(v.board[i]) ? 'hi' : '' }) : slot())).join('')}</div>`;

  const potNow = done ? (v.result ? v.result.pots.reduce((a, p) => a + p.amount, 0) : 0) : v.pot_total;
  const stats = `<div class="th-stats">
    <div><span>Pot</span><b>${money(potNow)}</b></div>
    <div><span>To call</span><b>${money(v.to_call)}</b></div>
    <div><span>Stack</span><b>${money(pending ? v.stack - (v.result?.won?.[v.me] || 0) : v.stack)}</b></div>
  </div>`;

  // The verdict pops once per hand: later redraws keep it still.
  const calm = done && !pending && ui.verdictFor === `${v.game_no}:${v.hand_no}` ? 'calm' : '';
  if (done && !pending) ui.verdictFor = `${v.game_no}:${v.hand_no}`;
  let head, foot = '';
  if (v.phase === 'over' && !pending) {
    const me = v.seats[v.me];
    head = v.winner === v.me
      ? `<div class="th-verdict win ${calm}">You win the game!</div><p class="muted">Every chip at the table is yours.</p>`
      : `<div class="th-verdict ${calm}">${ordinal(me.place || 2)} place</div><p class="muted">${name(players, v.winner)} took every chip.</p>`;
    foot = v.can_rematch ? '<button class="btn primary" data-a="rematch">Rematch · 1,000 each</button>' : '';
  } else if (done) {
    if (pending) {
      head = `<h2>${v.result?.showdown ? 'Showdown!' : 'Hand over'}</h2><p class="muted">Eyes on the main screen…</p>`;
      foot = '<div class="pill">Watch the main screen</div>';
    } else {
      const won = v.result?.won?.[v.me] || 0;
      const lines = potLines(v, players);
      head = won
        ? `<div class="th-verdict win ${calm}">You win <em>+${money(won)}</em></div><p class="muted">${esc(shown[v.me]?.name || (v.result.showdown ? '' : 'Everyone else folded'))}</p>`
        : `<h2>${v.out ? 'Busted' : v.folded ? 'You folded' : shown[v.me] ? `Your ${esc(shown[v.me].name)} lost` : 'Hand over'}</h2><p class="muted th-lines">${lines.join('<br>')}</p>`;
      if (v.can_ready) foot = '<button class="btn primary" data-a="ready">Next hand</button>';
      else if (v.out) foot = `<div class="pill">You're out${v.seats[v.me].place ? ` · ${ordinal(v.seats[v.me].place)}` : ''}. Watch the main screen.</div>`;
      else foot = `<div class="pill">Waiting for ${list(v.waiting.map((p) => name(players, p))) || 'the others'}…</div>`;
    }
  } else if (v.my_turn) {
    head = `<h2 class="th-your-turn">Your turn</h2><p class="muted">${v.to_call ? `${money(v.to_call)} to call` : 'Check or bet'} · ${esc(v.street_name)}</p>`;
    foot = actions(v);
  } else {
    const who = v.to_act ? name(players, v.to_act) : '';
    // Your own move this street stays in view while the others act.
    const myLast = v.seats[v.me]?.last;
    const other = v.last && v.last.pid !== v.me ? verb(v.last, players) : '';
    const sub = myLast ? `You: <b>${esc(myLast)}</b>${other ? ` · ${other}` : ''}` : other || esc(v.street_name);
    head = v.folded
      ? '<h2>Folded</h2><p class="muted">Sit back and watch the hand play out.</p>'
      : v.out ? '<h2>Out of chips</h2><p class="muted">Watch the rest on the main screen.</p>'
      : `<h2>${who} to act</h2><p class="muted">${v.seats[v.me].all_in ? "You're all-in" : sub}</p>`;
    foot = `<div class="pill">${v.seats[v.me]?.all_in ? 'All-in · fingers crossed' : 'Waiting…'}</div>`;
  }

  el = freshRoot(el);
  el.innerHTML = `<div class="th-phone ${v.my_turn ? 'acting' : ''}">
    ${stats}
    <div class="th-head">${head}</div>
    <div class="th-felt-ph">${hole}${boardRow}</div>
    <div class="foot">${foot}</div>
    <p class="muted small center">Blinds ${money(v.sb)} / ${money(v.bb)} · hand ${v.hand_no}${v.button === v.me ? ' · you have the button' : ''}</p>
  </div>`;

  // Hold to peek: face up only while a finger is down.
  const hand = el.querySelector('.th-hand[data-peek]');
  if (hand && !v.folded && !done) {
    const show = (on) => {
      ui.peek = on;
      hand.classList.toggle('up', on);
      hand.querySelectorAll('.th-card').forEach((c) => c.classList.toggle('down', !on));
      el.querySelector('.th-peek-hint').innerHTML = on ? `<b>${esc(v.hand_name || '')}</b>` : 'Hold to peek';
    };
    hand.addEventListener('pointerdown', (e) => { e.preventDefault(); show(true); });
    for (const ev of ['pointerup', 'pointerleave', 'pointercancel']) hand.addEventListener(ev, () => show(false));
    hand.addEventListener('contextmenu', (e) => e.preventDefault());
  }

  const range = el.querySelector('.th-range');
  const sync = () => {
    const b = el.querySelector('[data-a="raise"]');
    if (b) b.innerHTML = raiseLabel(v, ui.raise);
    const out = el.querySelector('.th-amount b');
    if (out) out.textContent = money(ui.raise);
    if (range) range.value = ui.raise;
    el.querySelectorAll('[data-to]').forEach((q) => q.classList.toggle('on', +q.dataset.to === ui.raise));
  };
  range?.addEventListener('input', () => { ui.raise = +range.value; sync(); });

  onTap(el, '[data-step]', (b) => {
    const step = Math.max(1, v.bb);
    let x = ui.raise + (+b.dataset.step) * step;
    x = Math.min(v.max_to, Math.max(v.min_to, x));
    ui.raise = x;
    vibrate(8, { silent: true });
    sound('tick');
    sync();
  });
  onTap(el, '[data-to]', (b) => { ui.raise = +b.dataset.to; vibrate(8, { silent: true }); sound('tick'); sync(); });
  onTap(el, '[data-a]', (b) => {
    if (b.disabled) return;
    const a = b.dataset.a;
    if (a === 'raise') send({ type: 'raise', to: ui.raise });
    else send({ type: a });
  });
}

function raiseLabel(v, to) {
  const all = to >= v.max_to;
  if (all) return `All-in <small>${money(to)}</small>`;
  return `${v.current_bet ? 'Raise to' : 'Bet'} <small>${money(to)}</small>`;
}

function actions(v) {
  const call = v.can_check
    ? '<button class="btn th-call" data-a="check">Check</button>'
    : `<button class="btn th-call" data-a="call">${v.to_call >= v.stack ? 'All-in' : 'Call'} <small>${money(v.to_call)}</small></button>`;
  const raise = v.can_raise ? `
    <div class="th-sizer">
      <div class="th-amount"><span>${v.current_bet ? 'Raise to' : 'Bet'}</span><b>${money(ui.raise)}</b></div>
      <div class="th-slide">
        <button class="btn th-step" data-step="-1" aria-label="Less">−</button>
        <input class="th-range" type="range" min="${v.min_to}" max="${v.max_to}" step="1" value="${ui.raise}" aria-label="Bet size">
        <button class="btn th-step" data-step="1" aria-label="More">+</button>
      </div>
      <div class="th-quick">
        <button class="btn" data-to="${v.min_to}">Min</button>
        ${v.presets.map((p) => `<button class="btn ${p.to === ui.raise ? 'on' : ''}" data-to="${p.to}">${esc(p.label)}</button>`).join('')}
      </div>
    </div>` : '';
  return `${raise}<div class="th-actions ${v.can_raise ? '' : 'two'}">
    <button class="btn th-fold" data-a="fold">Fold</button>
    ${call}
    ${v.can_raise ? `<button class="btn primary th-raise" data-a="raise">${raiseLabel(v, ui.raise)}</button>` : ''}
  </div>`;
}

export default {
  id: 'texas-holdem',
  name: "Texas Hold'em",
  blurb: 'No-limit poker. Two secret cards on your phone, chips and the flop on the main screen.',
  players: [2, 8],
  renderTV,
  renderPhone,
};
