// Rolit renderers. The rules live in rust/games/rolit (wasm).
// TV: the big tray, the scores and the last move; captures roll over in a
// cascade outward from the new ball. Phone: the same tray with your legal
// squares and how many balls each would roll; tap to pick, tap again (or the
// button) to place. Losing a handful of balls at once makes your phone buzz.

import { esc, onTap, vibrate, sound, useGameCss } from '../ui.js';

const SIZE = 8;
const COLOR_NAMES = ['Red', 'Yellow', 'Green', 'Blue'];
const FILES = 'abcdefgh';
const sqName = (i) => FILES[i % SIZE] + (Math.floor(i / SIZE) + 1);
const ballVar = (c) => `var(--rl-${c})`;
const dist = (a, b) => Math.max(Math.abs(Math.floor(a / SIZE) - Math.floor(b / SIZE)), Math.abs((a % SIZE) - (b % SIZE)));
const plural = (n, one, many = one + 's') => `${n} ${n === 1 ? one : many}`;

// Cascade timing on the main screen: the new ball drops, then each ring of captured
// balls rolls over a beat after the one nearer to it.
const DROP_MS = 380;
const STEP_MS = 130;
const ROLL_MS = 520;

function ball(color, { cls = '', style = '' } = {}) {
  return `<i class="rl-ball ${cls}" style="--c:${ballVar(color)};${style}"></i>`;
}

/**
 * The tray. opts:
 *   legal   Map square -> balls it rolls (phone, your turn)
 *   sel     the square picked on the phone
 *   preview Set of squares that roll if `sel` is placed
 *   hints   Set of squares to dot (TV: where the current player may go)
 *   anim    { at, rolls: Map square -> { delay, from } } for the cascade
 *   last    square of the last placed ball
 *   color   the colour to tint hints and picks with
 */
function tray(v, opts = {}) {
  const { legal, sel, preview, hints, anim, last, color, cls = '' } = opts;
  let cells = '';
  for (let i = 0; i < SIZE * SIZE; i++) {
    const b = v.board[i];
    let k = 'rl-cell';
    let inner = '';
    if (b >= 0) {
      const roll = anim?.rolls.get(i);
      if (roll) {
        inner = ball(b, { cls: 'roll', style: `--from:${ballVar(roll.from)};animation-delay:${roll.delay}ms` });
      } else {
        inner = ball(b, { cls: anim?.at === i ? 'drop' : '' });
      }
      if (preview?.has(i)) k += ' will-roll';
      if (last === i) k += ' last';
    } else if (legal?.has(i)) {
      k += ' legal' + (sel === i ? ' sel' : '');
      const n = legal.get(i);
      inner = sel === i
        ? ball(color, { cls: 'ghost' })
        : `<span class="rl-n">${n || ''}</span>`;
    } else if (hints?.has(i)) {
      k += ' hint';
    }
    cells += `<div class="${k}" data-i="${i}">${inner}</div>`;
  }
  const files = [...FILES].map((f) => `<span>${f}</span>`).join('');
  const ranks = Array.from({ length: SIZE }, (_, r) => `<span>${r + 1}</span>`).join('');
  return `<div class="rl-tray ${cls}" style="--hc:${color != null ? ballVar(color) : 'transparent'}">
    <div class="rl-files"><span></span>${files}</div>
    <div class="rl-body"><div class="rl-ranks">${ranks}</div><div class="rl-board">${cells}${opts.onBoard || ''}</div></div>
    ${opts.over || ''}
  </div>`;
}

function seatName(players, pid) {
  return esc(players[pid]?.name || '?');
}

function ranking(v) {
  return v.seats.slice().sort((a, b) => b.count - a.count);
}

function scoreBar(v) {
  const total = SIZE * SIZE;
  const counted = v.seats.reduce((n, s) => n + s.count, 0);
  const neutral = total - v.empty - counted;
  return `<div class="rl-bar">${v.seats.map((s) => `<span style="width:${(s.count / total) * 100}%;background:${ballVar(s.color)}"></span>`).join('')}
    ${neutral > 0 ? `<span class="neutral" style="width:${(neutral / total) * 100}%"></span>` : ''}</div>`;
}

function winTitle(v, players) {
  if (v.winners.length > 1) return 'A tie!';
  return `${seatName(players, v.winners[0])} wins!`;
}

// -------------------------------------------------------------------- TV

let tvSeenSeq = 0, tvOver = null;

function renderTV(el, v, { players }) {
  useGameCss('rolit');
  const L = v.last;
  const animate = !!L && L.seq !== tvSeenSeq;
  if (L) tvSeenSeq = L.seq;

  let anim = null;
  let cascadeMs = 0;
  if (animate) {
    const rolls = new Map();
    L.flipped.forEach((sq, k) => {
      const delay = DROP_MS + STEP_MS * (dist(sq, L.at) - 1);
      rolls.set(sq, { delay, from: L.from[k] });
      cascadeMs = Math.max(cascadeMs, delay + ROLL_MS);
    });
    anim = { at: L.at, rolls };
  }

  const over = v.phase === 'over';
  const turnSeat = v.seats.find((s) => s.pid === v.turn);
  const hints = over ? null : new Set(v.moves);
  // Sounds once per event: the result, a big roll.
  if (over) { if (tvOver !== v.round) sound('win'); tvOver = v.round; }
  else if (animate && L.flipped.length >= 3) sound('card');

  // Floating "+N" (balls gained) above the new ball when a move rolls a crowd.
  let boom = '';
  if (animate && L.flipped.length >= 3) {
    const r = Math.floor(L.at / SIZE), c = L.at % SIZE;
    boom = `<div class="rl-boom ${L.flipped.length >= 6 ? 'huge' : ''}" style="--x:${(c + 0.5) / SIZE * 100}%;--y:${(r + 0.5) / SIZE * 100}%;--c:${ballVar(L.color)};animation-delay:${cascadeMs - 200}ms">+${L.flipped.length + 1}</div>`;
  }

  let overlay = '';
  if (over) {
    overlay = `<div class="rl-over" style="animation-delay:${animate ? cascadeMs + 300 : 0}ms">
      <h2>${winTitle(v, players)}</h2>
      <div class="rl-final">${ranking(v).map((s) => `<span>${ball(s.color)}<b>${seatName(players, s.pid)}</b>${s.count}</span>`).join('')}</div>
      <div class="rl-sub">Tap <b>Play again</b> on a phone for another round</div>
    </div>`;
  }

  const seats = v.seats.map((s) => {
    const turn = s.pid === v.turn;
    const won = over && v.winners.includes(s.pid);
    const lost = animate ? (L.lost[s.pid] || 0) : 0;
    const gain = animate && L.by === s.pid ? L.flipped.length + 1 : 0;
    return `<div class="rl-seat ${turn ? 'turn' : ''} ${won ? 'won' : ''}" style="--c:${ballVar(s.color)}">
      ${ball(s.color)}
      <div class="who"><b>${seatName(players, s.pid)}</b><small>${COLOR_NAMES[s.color]}${turn ? ' · to move' : ''}${won ? ' · winner' : ''}</small></div>
      ${gain ? `<span class="rl-delta up" style="animation-delay:${cascadeMs}ms">+${gain}</span>` : ''}
      ${lost ? `<span class="rl-delta down" style="animation-delay:${cascadeMs}ms">−${lost}</span>` : ''}
      <span class="n">${s.count}</span>
    </div>`;
  }).join('');

  let lastMove = '<div class="rl-muted">No moves yet</div>';
  if (L) {
    const victims = Object.entries(L.lost).filter(([, n]) => n > 0)
      .map(([pid, n]) => `${seatName(players, pid)} −${n}`).join(' · ');
    lastMove = `<div class="rl-last ${animate ? 'fresh' : ''}">
      ${ball(L.color)}
      <div><b>${seatName(players, L.by)}</b> placed ${sqName(L.at)}
        <div class="rl-muted">${L.flipped.length ? `rolled ${plural(L.flipped.length, 'ball')}${victims ? ` · ${victims}` : ''}` : 'no capture'}</div></div>
    </div>`;
  }

  let status;
  if (over) {
    status = `<div class="rl-status">Tray full · game over</div>`;
  } else {
    status = `<div class="rl-status" style="--c:${ballVar(turnSeat.color)}">
      ${ball(turnSeat.color)}<div><b>${seatName(players, v.turn)}</b> is choosing…
      <div class="rl-muted">${v.capture ? 'A capture is possible, so it must capture' : 'No capture possible: any square touching a ball'}</div></div></div>`;
  }

  el.innerHTML = `<div class="rl-tv">
    <div class="rl-stage">
      <div class="rl-wrap">${tray(v, { hints, anim, last: L?.at, color: turnSeat?.color, cls: 'tv' + (animate ? ' animating' : ''), onBoard: boom, over: overlay })}</div>
    </div>
    <aside class="rl-side">
      <div class="rl-lab">Scores${v.round > 1 ? ` · round ${v.round}` : ''}</div>
      <div class="rl-seats">${seats}</div>
      ${scoreBar(v)}
      <div class="rl-lab">Last move</div>
      ${lastMove}
      <div class="rl-push"></div>
      ${status}
      <div class="rl-lab">${plural(v.empty, 'square')} left</div>
    </aside>
  </div>`;
  if (animate && hints?.size) {
    // Show where the next player may go only once the cascade has settled.
    el.querySelector('.rl-tray').style.setProperty('--hint-delay', `${cascadeMs}ms`);
  }
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

// mine: this phone's own last move, kept while the others play theirs.
const ui = { sel: null, seq: -1, buzz: null, turnSeen: null, mine: null, round: null, over: null };

function renderPhone(el, v, ctx) {
  useGameCss('rolit');
  const { send, players } = ctx;
  if (v.spectator) {
    el = freshRoot(el);
    el.innerHTML = `<div class="rl-phone"><h2>Watching</h2><p class="muted">This table is full. Follow the game on the main screen.</p>
      ${tray(v, { last: v.last?.at, cls: 'phone' })}</div>`;
    return;
  }

  const seq = v.last?.seq ?? 0;
  if (ui.round !== v.round) { ui.round = v.round; ui.mine = null; }
  if (seq !== ui.seq) {
    ui.sel = null; ui.seq = seq;
    if (v.last?.by === v.me) ui.mine = v.last;
  }
  if (v.phase === 'over') {
    if (ui.buzz != null && ui.over !== v.round) {
      const won = v.winners.includes(v.me);
      vibrate(won ? 60 : [120, 60, 260], { silent: true });
      sound(won ? 'win' : 'lose');
    }
    ui.over = v.round;
  } else if (ui.buzz != null && v.buzz > ui.buzz) vibrate([120, 60, 120, 60, 260]);
  ui.buzz = v.buzz;
  if (v.my_turn && ui.turnSeen !== seq) vibrate(40);
  ui.turnSeen = v.my_turn ? seq : null;

  const legal = new Map(v.legal.map((m) => [m.at, m.flips.length]));
  const pick = v.legal.find((m) => m.at === ui.sel);
  if (!pick) ui.sel = null;
  const preview = new Set(pick?.flips || []);
  const over = v.phase === 'over';
  const L = v.last;

  const chips = v.seats.map((s) => `<div class="rl-chip ${s.pid === v.turn ? 'turn' : ''} ${s.pid === v.me ? 'me' : ''}" style="--c:${ballVar(s.color)}">
    ${ball(s.color)}<span>${s.pid === v.me ? 'You' : seatName(players, s.pid)}</span><b>${s.count}</b></div>`).join('');

  let head, sub, foot;
  if (over) {
    const won = v.winners.includes(v.me);
    const tie = v.winners.length > 1;
    const mine = v.seats.find((s) => s.pid === v.me).count;
    head = won ? (tie ? 'Shared win!' : 'You win!') : winTitle(v, players);
    sub = `You finished with ${plural(mine, 'ball')}.`;
    foot = `<button class="btn primary" data-a="rematch">Play again</button>`;
  } else if (v.my_turn) {
    head = 'Your turn';
    sub = v.capture
      ? 'You must capture. Pick a glowing square: the number is how many balls roll.'
      : 'No capture possible. Place anywhere touching a ball.';
    foot = pick
      ? `<button class="btn primary" data-a="place">Place on ${sqName(pick.at)}${pick.flips.length ? ` · roll ${pick.flips.length}` : ''}</button>`
      : `<button class="btn primary" disabled>Tap a glowing square</button>`;
  } else {
    head = `${seatName(players, v.turn)} is choosing…`;
    const took = L && L.by !== v.me ? L.lost[v.me] || 0 : 0;
    sub = took
      ? `${seatName(players, L.by)} rolled ${plural(took, 'of your balls', 'of your balls')}.`
      : L && L.by !== v.me ? `${seatName(players, L.by)} placed ${sqName(L.at)}${L.flipped.length ? ` and rolled ${L.flipped.length}` : ''}.` : '';
    // Your own last move stays here until your next one.
    const M = ui.mine;
    if (M) {
      sub += `<span class="rl-mine">${ball(v.color)}You placed <b>${sqName(M.at)}</b>${M.flipped.length ? ` · rolled <b>${plural(M.flipped.length, 'ball')}</b>` : ' · no capture'}</span>`;
    }
    if (!sub) sub = 'Watch the main screen.';
    foot = `<div class="pill">Look at the main screen</div>`;
  }

  el = freshRoot(el);
  el.innerHTML = `<div class="rl-phone">
    <div class="rl-you" style="--c:${ballVar(v.color)}">${ball(v.color)}<span>You play <b>${COLOR_NAMES[v.color]}</b></span></div>
    <div class="rl-chips">${chips}</div>
    <h2>${head}</h2>
    <p class="muted rl-sub">${sub}</p>
    ${tray(v, { legal: v.my_turn ? legal : null, sel: ui.sel, preview, last: L?.at, color: v.color, cls: 'phone' + (v.my_turn ? ' mine' : '') })}
    <div class="rl-foot">${foot}</div>
  </div>`;

  const place = () => { if (pick) { send({ type: 'place', at: pick.at }); ui.sel = null; } };
  if (v.my_turn) {
    onTap(el, '.rl-cell.legal', (c) => {
      const i = +c.dataset.i;
      if (ui.sel === i) return place();
      ui.sel = i;
      vibrate(12, { silent: true });
      sound('tick');
      renderPhone(el.parentNode, v, ctx);
    });
  }
  onTap(el, '[data-a]', (b) => {
    if (b.dataset.a === 'place') place();
    if (b.dataset.a === 'rematch') send({ type: 'rematch' });
  });
}

export default {
  id: 'rolit',
  name: 'Rolit',
  blurb: 'Place a ball, trap a line and watch it roll to your colour.',
  players: [2, 4],
  renderTV,
  renderPhone,
};
