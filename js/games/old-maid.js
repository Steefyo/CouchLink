// Old Maid renderers. The rules live in rust/games/old-maid (wasm).
// TV: the players round the table, each hand as fanned backs in the order it
// is held; the pairs landing face up on the pile in the middle; the card
// being drawn sliding from one hand to the next (face down, so the old maid
// changing hands looks like any other draw), and the final reveal.
// Phone: your hand, which you can rearrange or shuffle to bluff; on your turn
// the neighbour's hand as backs: tap one to eye it, tap again to take it.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const QUEEN = 12;
const RANK = ['', 'A', '2', '3', '4', '5', '6', '7', '8', '9', '10', 'J', 'Q', 'K'];
const RNAME = ['', 'ace', '2', '3', '4', '5', '6', '7', '8', '9', '10', 'jack', 'queen', 'king'];
const SUIT = ['♠', '♥', '♦', '♣'];
const SNAME = ['spades', 'hearts', 'diamonds', 'clubs'];
const red = (c) => c.s === 1 || c.s === 2;
const cardName = (c) => `${RNAME[c.r]} of ${SNAME[c.s]}`;
const short = (c) => `${RANK[c.r]}${SUIT[c.s]}`;

// ------------------------------------------------------------ card art
//
// Our own faces: a king with a crown and beard, a jack with a feathered cap
// and, for the queens, the old maid herself: a bun, round glasses and a lace
// collar. The suit colour dresses them.

const SKIN = '#F4CDAE', INK = '#26232E';
const face = {
  13: `<path d="M17 20 L20 8 L26 15 L30 5 L34 15 L40 8 L43 20 Z" fill="#E7B53C" stroke="${INK}" stroke-width="1.2" stroke-linejoin="round"/>
    <circle cx="30" cy="9.5" r="1.6" fill="var(--om-suit)"/>
    <ellipse cx="30" cy="31" rx="11" ry="12" fill="${SKIN}"/>
    <path d="M19 31 Q19 50 30 51 Q41 50 41 31 Q38 40 30 40 Q22 40 19 31Z" fill="#EDEAE4" stroke="${INK}" stroke-width="1"/>
    <path d="M25 36.5 Q30 34 35 36.5" fill="none" stroke="${INK}" stroke-width="1.3" stroke-linecap="round"/>
    <circle cx="25.5" cy="29" r="1.4" fill="${INK}"/><circle cx="34.5" cy="29" r="1.4" fill="${INK}"/>
    <path d="M8 80 Q10 54 30 52 Q50 54 52 80Z" fill="var(--om-suit)"/>
    <path d="M30 52 V80" stroke="#E7B53C" stroke-width="3"/>`,
  12: `<circle cx="30" cy="12" r="7" fill="#C9C3D6" stroke="${INK}" stroke-width="1"/>
    <ellipse cx="30" cy="31" rx="15" ry="15" fill="#C9C3D6" stroke="${INK}" stroke-width="1"/>
    <ellipse cx="30" cy="34" rx="11" ry="12.5" fill="${SKIN}"/>
    <path d="M19.5 27 Q30 19 40.5 27" fill="#C9C3D6"/>
    <g fill="none" stroke="${INK}" stroke-width="1.4"><circle cx="25" cy="32.5" r="3.6" fill="rgba(255,255,255,.55)"/><circle cx="35" cy="32.5" r="3.6" fill="rgba(255,255,255,.55)"/><path d="M28.6 32.5h2.8"/></g>
    <circle cx="25" cy="32.8" r="1.1" fill="${INK}"/><circle cx="35" cy="32.8" r="1.1" fill="${INK}"/>
    <circle cx="22" cy="39" r="2.2" fill="#EE9A9A" opacity=".7"/><circle cx="38" cy="39" r="2.2" fill="#EE9A9A" opacity=".7"/>
    <path d="M26.5 41 Q30 43.5 33.5 41" fill="none" stroke="${INK}" stroke-width="1.3" stroke-linecap="round"/>
    <path d="M8 80 Q10 55 30 52 Q50 55 52 80Z" fill="var(--om-suit)"/>
    <path d="M19 55.5 Q30 63 41 55.5" fill="none" stroke="#FFFFFF" stroke-width="3.4" stroke-linecap="round" stroke-dasharray=".1 3.6"/>
    <circle cx="30" cy="66" r="2.2" fill="#E7B53C"/>`,
  11: `<path d="M16 25 Q17 9 31 10 Q44 11 44 25 Z" fill="var(--om-suit)" stroke="${INK}" stroke-width="1"/>
    <path d="M41 14 Q53 4 51 -1 Q49 8 38 12" fill="#E7B53C" stroke="${INK}" stroke-width="1"/>
    <ellipse cx="30" cy="34" rx="10.5" ry="12" fill="${SKIN}"/>
    <path d="M19.5 28 Q30 22 40.5 28 V25 H19.5Z" fill="#7A4A2A"/>
    <circle cx="25.5" cy="33" r="1.4" fill="${INK}"/><circle cx="34.5" cy="33" r="1.4" fill="${INK}"/>
    <path d="M26 40 Q30 42.5 34 40" fill="none" stroke="${INK}" stroke-width="1.3" stroke-linecap="round"/>
    <path d="M8 80 Q10 55 30 52 Q50 55 52 80Z" fill="var(--om-suit)"/>
    <path d="M22 53 L30 64 L38 53" fill="none" stroke="#FFFFFF" stroke-width="2.4" stroke-linejoin="round"/>`,
};

/** One face-up card. */
function card(c, { cls = '', attrs = '', style = '' } = {}) {
  const center = c.r >= 11
    ? `<svg class="om-face" viewBox="0 0 60 80" aria-hidden="true">${face[c.r]}</svg>`
    : `<span class="om-pip ${c.r === 1 ? 'ace' : ''}">${SUIT[c.s]}</span>`;
  const idx = `<b>${RANK[c.r]}</b><i>${SUIT[c.s]}</i>`;
  return `<div class="om-card ${red(c) ? 'red' : 'black'} ${c.r === QUEEN ? 'queen' : ''} ${cls}" ${attrs} style="${style}" aria-label="${esc(cardName(c))}">
    <span class="om-idx tl">${idx}</span>${center}<span class="om-idx br">${idx}</span></div>`;
}

/** A face-down card: nothing of the face in the DOM. */
const back = (cls = '', attrs = '', style = '') => `<div class="om-card om-back ${cls}" ${attrs} style="${style}"><i></i></div>`;

/** A small hash so pile cards lie at slightly different angles. */
const tilt = (id) => ((id * 37) % 23) - 11;

// --------------------------------------------------------------- shared

const nameOf = (players, pid) => esc(players[pid]?.name || '?');
const pcol = (players, pid) => colorById(players[pid]?.color).hex;

function avatar(players, pid, cls = '') {
  const p = players[pid];
  const inner = p?.bot ? '🤖' : esc((String(p?.name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="av om-av ${cls}" style="--pc:${pcol(players, pid)}">${inner}</span>`;
}

/** Little queen marks for the rounds a player lost. */
function marks(n, cls = '') {
  if (!n) return '';
  const k = Math.min(n, 5);
  return `<span class="om-marks ${cls}" title="Lost ${n}">${'<i>Q</i>'.repeat(k)}${n > 5 ? `<em>×${n}</em>` : ''}</span>`;
}

const place = (n) => (n === 1 ? '1st' : n === 2 ? '2nd' : n === 3 ? '3rd' : `${n}th`);
const nth = (i) => ['first', 'second', 'third', 'fourth', 'fifth', 'sixth', 'seventh', 'eighth', 'ninth', 'tenth', 'eleventh', 'twelfth', 'thirteenth'][i] || `#${i + 1}`;

function say(m, players) {
  const by = nameOf(players, m.by);
  switch (m.kind) {
    case 'deal': return `New round · ${by} draws first`;
    case 'pairs': return m.pairs?.length ? `${by} throws away ${m.pairs.length} pair${m.pairs.length === 1 ? '' : 's'}` : `${by} has no pairs`;
    case 'draw': return m.pairs?.length
      ? `${by} draws from ${nameOf(players, m.from)} · a pair of ${RNAME[m.pairs[0][0].r]}${m.pairs[0][0].r === 6 ? 'e' : ''}s!`
      : `${by} draws from ${nameOf(players, m.from)}`;
    case 'shuffle': return `${by} shuffles their hand`;
    case 'safe': return `${by} is out of cards · safe!`;
    case 'lose': return `${by} is the Old Maid`;
    default: return '';
  }
}

// ------------------------------------------------------------- timing
//
// The main screen redraws on every update. Each batch of new moments is stamped with
// the time it was first seen, and every animation is delayed by minus its
// age, so a redraw halfway through picks up where it was.

const tvClock = { seen: -1, from: 0, at: 0, eye: null, eyeAt: 0, sounded: 0 };

function freshMoments(v, clock) {
  const log = v.log || [];
  const top = log.length ? log[log.length - 1].seq : 0;
  const now = performance.now();
  if (clock.seen < 0 || top < clock.seen) { clock.seen = top; clock.from = top - 1; clock.at = now; }
  if (top > clock.seen) { clock.from = clock.seen; clock.seen = top; clock.at = now; }
  const age = (now - clock.at) / 1000;
  const fresh = age < 5 ? log.filter((m) => m.seq > clock.from) : [];
  return { fresh, age };
}

const delay = (age, d = 0) => `animation-delay:${(d - age).toFixed(2)}s`;
const later = (d, fn) => (d <= 0.02 ? fn() : setTimeout(fn, d * 1000));

// --------------------------------------------------------------- seating

/** Seat centres round an oval, in % of the table, first seat at the bottom. */
function seatPos(i, n) {
  const a = (Math.PI / 2) + (2 * Math.PI * i) / n;
  return { x: 50 + 39 * Math.cos(a), y: 50 + 36.5 * Math.sin(a) };
}

/** A hand of backs, fanned, in the order it is held. */
function fan(count, { eye = null, cls = '', age = 0, eyeAge = 9 } = {}) {
  const k = Math.min(count, 16);
  const spread = k > 1 ? Math.min(1.25, 8.2 / (k - 1)) : 0;
  const cards = Array.from({ length: k }, (_, i) => {
    const off = i - (k - 1) / 2;
    const lifted = eye === i;
    return back(`fan ${lifted ? 'eye' : ''}`, '', `--x:${(off * spread).toFixed(2)}rem; --r:${(off * Math.min(5, 30 / k)).toFixed(1)}deg; --k:${i}; ${lifted ? delay(eyeAge) : ''}`);
  }).join('');
  return `<div class="om-fan ${cls}" style="${cls.includes('deal') ? `--age:${age}` : ''}">${cards || '<span class="om-none"></span>'}</div>`;
}

// -------------------------------------------------------------------- TV

function renderTV(el, v, { players }) {
  useGameCss('old-maid');
  const { fresh, age } = freshMoments(v, tvClock);
  const n = v.order.length;

  if (v.phase === 'setup') {
    el.innerHTML = `<div class="om-tv"><div class="om-felt om-setup">
      <div class="om-hero">
        <div class="om-hero-cards">${back('xl', '', '--r:-12deg')}${card({ id: 0, r: QUEEN, s: 1 }, { cls: 'xl', style: '--r:8deg' })}</div>
        <div><h2>Old Maid</h2>
        <p>Pair up your cards and get rid of them. Whoever is left holding the odd queen is the Old Maid.</p>
        <p class="om-wait"><b>${nameOf(players, v.chooser)}</b> is choosing how many rounds: 1, 3 or 5</p></div>
      </div>
      <div class="om-lineup">${v.order.map((p) => `<span class="om-chip">${avatar(players, p)}<b>${nameOf(players, p)}</b></span>`).join('')}</div>
    </div></div>`;
    return;
  }

  // Sounds on the main screen, once per event.
  const newest = (v.log || []).at(-1)?.seq ?? 0;
  if (tvClock.sounded && newest > tvClock.sounded) {
    for (const m of fresh) {
      if (m.kind === 'draw') { later(0.7, () => sound('card')); if (m.pairs?.length) later(1.35, () => sound('card')); }
      if (m.kind === 'deal') sound('card');
      if (m.kind === 'shuffle') sound('dice');
      if (m.kind === 'lose') later(1.9, () => sound('lose'));
    }
  }
  tvClock.sounded = newest;

  // The eyed card: when it changed, so its lift animates once.
  const eyeKey = v.phase === 'play' && v.eye != null ? `${v.turn}:${v.target}:${v.eye}:${newest}` : null;
  if (eyeKey !== tvClock.eye) { tvClock.eye = eyeKey; tvClock.eyeAt = performance.now(); }
  const eyeAge = (performance.now() - tvClock.eyeAt) / 1000;

  const P = Object.fromEntries(v.order.map((p, i) => [p, seatPos(i, n)]));
  const dealing = fresh.some((m) => m.kind === 'deal');
  const draw = [...fresh].reverse().find((m) => m.kind === 'draw');
  const shuffled = new Set(fresh.filter((m) => m.kind === 'shuffle').map((m) => m.by));
  const safeNow = new Set(fresh.filter((m) => m.kind === 'safe').map((m) => m.by));
  const lose = (v.log || []).find((m) => m.kind === 'lose');

  // ---- seats
  const seats = v.order.map((p, i) => {
    const s = v.seats[p];
    const { x, y } = P[p];
    const isTurn = v.turn === p, isTarget = v.target === p;
    const loser = lose?.by === p;
    let sub;
    if (v.phase === 'play') {
      if (s.safe) sub = `Safe · ${place(s.safe)} out`;
      else if (isTurn) sub = v.eye != null ? 'choosing…' : 'drawing';
      else if (isTarget) sub = `${s.cards} card${s.cards === 1 ? '' : 's'} · offering`;
      else sub = `${s.cards} card${s.cards === 1 ? '' : 's'}`;
    } else {
      sub = loser ? 'The Old Maid' : s.safe ? `Safe · ${place(s.safe)} out` : '';
      if (v.phase === 'round' && s.ready && !loser) sub = 'Ready ✓';
      if (v.phase === 'round' && s.ready && loser) sub = 'The Old Maid · ready';
    }
    const fanCls = `${dealing ? 'deal' : ''} ${shuffled.has(p) ? 'shuffle' : ''}`;
    const cards = v.phase === 'play' ? s.cards : loser ? 1 : 0;
    return `<div class="om-seat ${isTurn ? 'turn' : ''} ${isTarget ? 'target' : ''} ${s.safe ? 'safe' : ''} ${loser && v.phase !== 'play' ? 'loser' : ''} ${y < 50 ? 'top' : ''}"
        style="left:${x.toFixed(2)}%; top:clamp(5.8rem, ${y.toFixed(2)}%, calc(100% - 4.6rem)); --pc:${pcol(players, p)}; --seat:${i}" data-seat="${esc(p)}">
      ${fan(cards, { eye: isTarget ? v.eye : null, cls: fanCls, age, eyeAge })}
      <div class="om-tag">${avatar(players, p)}<b>${nameOf(players, p)}</b>${marks(s.lost)}</div>
      <small class="om-sub">${sub}</small>
      ${safeNow.has(p) ? `<span class="om-pop" style="${delay(age, draw ? 1.3 : 2.2)}">Safe!</span>` : ''}
    </div>`;
  }).join('');

  // ---- flying cards
  let fx = '';
  if (dealing) {
    let k = 0;
    for (const m of fresh.filter((x) => x.kind === 'pairs')) {
      const from = P[m.by];
      for (const pr of m.pairs || []) {
        const d = 0.5 + k * 0.09;
        pr.forEach((c, j) => {
          fx += card(c, { cls: 'fly pairfly', style: `--x0:${from.x}%; --y0:${from.y}%; --x1:${50 + (j ? 1.6 : -1.6)}%; --y1:56%; --r:${tilt(c.id)}deg; ${delay(age, d)}` });
        });
        k++;
      }
    }
  }
  const pileIn = dealing ? 0.5 + (v.pile.length) * 0.09 + 0.5 : draw?.pairs?.length ? 1.45 : null;
  if (draw && P[draw.from] && P[draw.by]) {
    const a = P[draw.from], b = P[draw.by];
    fx += back('fly drawfly', '', `--x0:${a.x}%; --y0:${a.y}%; --x1:${b.x}%; --y1:${b.y}%; ${delay(age, 0.05)}`);
    if (draw.pairs?.length) {
      draw.pairs[0].forEach((c, j) => {
        fx += card(c, { cls: 'fly pairfly', style: `--x0:${b.x}%; --y0:${b.y}%; --x1:${50 + (j ? 1.6 : -1.6)}%; --y1:56%; --r:${tilt(c.id)}deg; ${delay(age, 0.85 + j * 0.08)}` });
      });
    }
  }

  // ---- the pile
  const shown = v.pile.slice(-6);
  const pile = shown.map((pr, i) => {
    const last = i === shown.length - 1;
    const land = pileIn != null && (dealing || last);
    return pr.map((c, j) => card(c, {
      cls: `pile ${land ? 'land' : ''}`,
      style: `--r:${tilt(c.id) + (j ? 7 : -7)}deg; --dx:${((j ? 1.05 : -1.05) + (((i * 13) % 5) - 2) * 0.75).toFixed(2)}rem; --dy:${((((i * 7) % 5) - 2) * 0.25).toFixed(2)}rem; --z:${i * 2 + j}; ${land ? delay(age, pileIn) : ''}`,
    })).join('');
  }).join('');

  // ---- the middle
  let middle;
  if (v.phase === 'play') {
    const up = nameOf(players, v.turn), from = nameOf(players, v.target);
    const head = v.eye != null
      ? `<b>${up}</b> eyes ${from}'s ${nth(v.eye)} card…`
      : `<b>${up}</b> draws from <b>${from}</b>`;
    const lastLine = [...(v.log || [])].reverse().find((m) => ['draw', 'safe', 'shuffle', 'pairs', 'deal'].includes(m.kind));
    const left = v.order.filter((p) => !v.seats[p].safe).length;
    middle = `<div class="om-mid">
      <div class="om-round">Round ${v.round} of ${v.rounds} · ${left} still holding cards</div>
      <div class="om-head">${head}</div>
      <div class="om-pile">${pile || '<div class="om-card om-empty"></div>'}<span class="om-count">${v.pile.length} pair${v.pile.length === 1 ? '' : 's'}</span></div>
      <div class="om-line">${lastLine ? say(lastLine, players) : ''}</div>
    </div>`;
  } else {
    middle = reveal(v, players, lose, fresh, age);
  }

  el.innerHTML = `<div class="om-tv"><div class="om-felt ${v.phase !== 'play' ? 'done' : ''}">
    <div class="om-oval"></div>
    ${middle}
    ${seats}
    <div class="om-fx">${fx}</div>
  </div></div>`;
}

/** The final reveal of a round, and the tally. */
function reveal(v, players, lose, fresh, age) {
  const over = v.phase === 'over';
  const landed = fresh.some((m) => m.kind === 'lose');
  const d = landed ? (fresh.some((m) => m.kind === 'draw' && m.pairs?.length) ? 1.6 : 0.9) : -10;
  const queen = lose?.card || { id: 0, r: QUEEN, s: 0 };
  const loser = lose ? nameOf(players, lose.by) : '?';
  const best = Math.min(...v.order.map((p) => v.seats[p].lost));
  const worst = Math.max(...v.order.map((p) => v.seats[p].lost));
  const winners = v.order.filter((p) => v.seats[p].lost === best);
  const rows = [...v.order].sort((a, b) => v.seats[a].lost - v.seats[b].lost || (v.seats[a].safe || 99) - (v.seats[b].safe || 99)).map((p) => {
    const s = v.seats[p];
    return `<div class="om-row ${lose?.by === p ? 'lost' : ''} ${over && s.lost === best ? 'best' : ''}">${avatar(players, p)}<b>${nameOf(players, p)}</b>
      <span class="om-row-marks">${marks(s.lost) || '<span class="om-clean">no queens</span>'}</span></div>`;
  }).join('');
  const title = over
    ? (best === worst ? 'Everyone drew the queen equally often!' : `${winners.map((p) => nameOf(players, p)).join(' & ')} win${winners.length === 1 ? 's' : ''}!`)
    : `${loser} is the Old Maid!`;
  const waiting = v.order.filter((p) => !v.seats[p].ready).map((p) => nameOf(players, p));
  const foot = over ? 'Tap Play again on a phone' : waiting.length ? `Next round when everyone taps Next · waiting for ${waiting.join(', ')}` : 'Dealing…';
  const sub = over ? `${loser} kept the queen in the last round · fewest queens wins` : `Round ${v.round} of ${v.rounds} · stuck with the ${cardName(queen)}`;
  return `<div class="om-mid om-reveal">
    <div class="om-flip ${landed ? 'go' : 'done'}" style="${delay(age, d)}">
      <div class="om-flip-in">${back('xl side back-side')}${card(queen, { cls: 'xl side front-side' })}</div>
    </div>
    <div class="om-reveal-text" style="${landed ? delay(age, d + 0.9) : ''}">
      <h2>${title}</h2><p>${sub}</p>
      <div class="om-board">${rows}</div>
      <p class="om-foot">${foot}</p>
    </div>
  </div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { sel: null, news: null, turn: null, lose: null, round: null, seenPairs: null };

function renderPhone(el, v, ctx) {
  useGameCss('old-maid');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = '<div class="om-phone"><p class="muted center">Watching this game on the main screen.</p></div>';
    return;
  }
  const rerender = () => renderPhone(el, v, ctx);
  el = freshRoot(el);

  if (v.phase === 'setup') {
    el.innerHTML = `<div class="om-phone">
      <div class="om-ph-hero">${back('md', '', '--r:-10deg')}${card({ id: 0, r: QUEEN, s: 1 }, { cls: 'md', style: '--r:7deg' })}</div>
      <h2 class="center">Old Maid</h2>
      ${v.choose
    ? `<p class="center muted">How many rounds? Each round, whoever is left with the odd queen gets a mark. Fewest marks wins.</p>
         <div class="om-modes">${[1, 3, 5].map((k) => `<button class="btn big ${k === 3 ? 'primary' : ''}" data-rounds="${k}">${k} round${k === 1 ? '' : 's'}</button>`).join('')}</div>`
    : `<div class="pill">${nameOf(players, v.chooser)} is choosing how many rounds</div>`}
    </div>`;
    onTap(el, '[data-rounds]', (b) => send({ type: 'rounds', n: +b.dataset.rounds }));
    return;
  }

  const me = v.seats[v.me];
  const lose = (v.log || []).find((m) => m.kind === 'lose');

  // Buzz: your turn; every draw you are part of (the same for every card,
  // so nobody on the couch can hear the queen move); and the loser at the end.
  if (v.my_turn && ui.turn == null) vibrate(40);
  ui.turn = v.my_turn ? v.turn : null;
  if (v.news && ui.news != null && v.news.seq > ui.news) vibrate(25, { silent: true });
  if (v.news) ui.news = v.news.seq;
  else if (ui.round !== v.round) ui.news = 0;
  if (lose && ui.lose !== `${v.round}:${lose.seq}`) {
    if (lose.by === v.me) { vibrate([200, 80, 200, 80, 500], { silent: true }); sound('lose'); }
    else sound('win');
    ui.lose = `${v.round}:${lose.seq}`;
  }
  if (ui.round !== v.round) { ui.round = v.round; ui.sel = null; }
  if (!v.can_arrange || ui.sel >= v.hand.length) ui.sel = null;

  if (v.phase === 'round' || v.phase === 'over') {
    const over = v.phase === 'over';
    const lost = lose?.by === v.me;
    const best = Math.min(...v.order.map((p) => v.seats[p].lost));
    const won = over && me.lost === best && Math.max(...v.order.map((p) => v.seats[p].lost)) !== best;
    const queen = lose?.card;
    const head = lost
      ? `<div class="om-verdict lost">${queen ? card(queen, { cls: 'md', style: '--r:-6deg' }) : ''}<div><b>You're the Old Maid!</b><em>Stuck with the ${queen ? cardName(queen) : 'queen'}</em></div></div>`
      : `<div class="om-verdict ${me.safe ? 'safe' : ''}"><div><b>${me.safe ? `Safe · ${place(me.safe)} out` : 'Round over'}</b><em>${lose ? nameOf(players, lose.by) : '?'} is the Old Maid</em></div></div>`;
    const rows = [...v.order].sort((a, b) => v.seats[a].lost - v.seats[b].lost)
      .map((p) => `<div class="${p === v.me ? 'me' : ''}"><span>${avatar(players, p)}${nameOf(players, p)}</span>${marks(v.seats[p].lost) || '<small>no queens</small>'}</div>`).join('');
    let foot;
    if (v.can_rematch) foot = '<button class="btn primary big" data-a="rematch">Play again</button>';
    else if (v.can_next) foot = '<button class="btn primary big" data-a="next">Next round</button>';
    else foot = `<div class="pill">${me.ready ? 'Ready · waiting for the others' : 'Watch the main screen'}</div>`;
    el.innerHTML = `<div class="om-phone">
      ${over ? `<div class="om-final ${won ? 'won' : ''}">${won ? 'You win the game!' : 'Game over'}</div>` : ''}
      ${head}
      <div class="om-cap">${over ? `After ${v.rounds} round${v.rounds === 1 ? '' : 's'} · fewest queens wins` : `Queens so far · round ${v.round} of ${v.rounds}`}</div>
      <div class="om-scores">${rows}</div>
      <div class="om-foot">${foot}</div>
    </div>`;
    onTap(el, '[data-a]', (b) => send({ type: b.dataset.a }));
    return;
  }

  // ---- play
  const up = nameOf(players, v.turn), tgt = nameOf(players, v.target);
  let title, hint;
  if (v.my_turn) {
    title = 'Your turn';
    hint = v.eye != null ? `Take ${tgt}'s ${nth(v.eye)} card, or eye another one.` : `Pick a card from ${tgt}'s hand.`;
  } else if (v.drawn_from) {
    title = `${up} is picking from your hand`;
    hint = v.eye != null ? `They're eyeing your ${nth(v.eye)} card. Keep a straight face!` : 'Keep a straight face!';
  } else if (me.safe) {
    title = 'You\'re safe!';
    hint = `Out of cards · ${place(me.safe)} out. Watch who ends up with the queen.`;
  } else {
    title = `${up} draws from ${tgt}`;
    hint = v.can_arrange ? 'Rearrange your hand while you wait.' : 'Watch the main screen.';
  }

  let news = '';
  const N = v.news;
  if (N) {
    const o = nameOf(players, N.other);
    const q = N.card.r === QUEEN && !N.paired;
    const txt = N.took
      ? (N.paired ? `You took the ${short(N.card)} from ${o}: a pair!` : q ? `You took the ${short(N.card)} from ${o}. Uh oh…` : `You took the ${short(N.card)} from ${o}. No pair.`)
      : (N.paired ? `${o} took your ${short(N.card)} and made a pair.` : q ? `${o} took your ${short(N.card)}. Phew!` : `${o} took your ${short(N.card)}.`);
    const fresh = ui.newsShown !== N.seq;
    ui.newsShown = N.seq;
    news = `<div class="om-news ${N.took ? 'took' : 'gave'} ${q ? 'q' : ''} ${fresh ? 'in' : ''}">${card(N.card, { cls: 'mini' })}<span>${txt}</span></div>`;
  }

  // The round's own pairs, once, when the cards are dealt.
  let pairs = '';
  const mine = (v.log || []).find((m) => m.kind === 'pairs' && m.by === v.me);
  const dealKey = `${v.round}:${mine?.seq}`;
  if (mine && !(v.log || []).some((m) => m.kind === 'draw')) {
    const fresh = ui.seenPairs !== dealKey;
    pairs = `<div class="om-dealt ${fresh ? 'in' : ''}"><div class="om-cap">${mine.pairs.length ? `You threw away ${mine.pairs.length} pair${mine.pairs.length === 1 ? '' : 's'}` : 'No pairs dealt to you'}</div>
      <div class="om-pairs">${mine.pairs.map((pr, i) => `<span class="om-pr" style="--k:${i}">${pr.map((c) => card(c, { cls: 'mini' })).join('')}</span>`).join('')}</div></div>`;
  }
  ui.seenPairs = dealKey;

  const offer = v.my_turn ? `<div class="om-offer">
      <div class="om-cap">${tgt}'s hand · ${v.offer} card${v.offer === 1 ? '' : 's'}</div>
      <div class="om-backs n${Math.min(v.offer, 13)}">${Array.from({ length: v.offer }, (_, i) => back(`pick ${v.eye === i ? 'eye' : ''}`, `data-pos="${i}" role="button" aria-label="${nth(i)} card"`)).join('')}</div>
      <button class="btn primary big" data-a="take" ${v.eye == null ? 'disabled' : ''}>${v.eye == null ? 'Tap a card to eye it' : 'Take this card'}</button>
    </div>` : '';

  const takenId = N?.took && !N.paired ? N.card.id : null;
  const hand = v.hand.map((c, i) => card(c, {
    cls: `${ui.sel === i ? 'sel' : ''} ${v.drawn_from && v.eye === i ? 'eyed' : ''} ${c.id === takenId ? 'new' : ''}`,
    attrs: `data-i="${i}"`,
  })).join('');
  const handCap = me.safe ? '' : `<div class="om-cap">Your hand · ${v.hand.length} card${v.hand.length === 1 ? '' : 's'}${v.drawn_from ? ' · locked while they pick' : ''}</div>`;
  const tools = me.safe ? '' : `<div class="om-tools">
      <button class="btn" data-a="shuffle" ${v.can_arrange ? '' : 'disabled'}>Shuffle</button>
      <button class="btn" data-a="sort" ${v.can_arrange ? '' : 'disabled'}>Sort</button></div>
    <p class="om-tip">${v.can_arrange ? (ui.sel != null ? 'Now tap where it should go.' : 'Tap a card, then tap where it should go. Others draw in this order.') : ''}</p>`;

  const others = v.order.filter((p) => p !== v.me).map((p) => {
    const s = v.seats[p];
    return `<span class="om-mini ${v.turn === p ? 'on' : ''} ${s.safe ? 'safe' : ''}" style="--pc:${pcol(players, p)}">${avatar(players, p)}<b>${s.safe ? '✓' : s.cards}</b>${marks(s.lost, 'sm')}</span>`;
  }).join('');

  el.innerHTML = `<div class="om-phone ${v.my_turn ? 'turn' : ''} ${v.drawn_from ? 'offering' : ''}">
    <div class="om-ph-top"><h2>${title}</h2><p>${hint}</p></div>
    ${news}
    ${offer}
    ${pairs}
    ${handCap}
    <div class="om-hand ${v.can_arrange ? 'live' : ''} ${ui.sel != null ? 'moving' : ''}">${hand}</div>
    ${tools}
    <div class="om-others">${others}</div>
    <p class="om-round-ph">Round ${v.round} of ${v.rounds}</p>
  </div>`;

  onTap(el, '[data-pos]', (b) => {
    const pos = +b.dataset.pos;
    vibrate(10, { silent: true });
    if (v.eye === pos) send({ type: 'draw', pos });
    else send({ type: 'eye', pos });
  });
  onTap(el, '.om-hand.live [data-i]', (c) => {
    const i = +c.dataset.i;
    if (ui.sel == null) ui.sel = i;
    else if (ui.sel === i) ui.sel = null;
    else { const from = ui.sel; ui.sel = null; send({ type: 'move', from, to: i }); }
    rerender();
  });
  onTap(el, '[data-a]', (b) => {
    if (b.disabled) return;
    const a = b.dataset.a;
    if (a === 'take') { if (v.eye != null) send({ type: 'draw', pos: v.eye }); return; }
    ui.sel = null;
    send({ type: a });
  });
}

export default {
  id: 'old-maid',
  name: 'Old Maid',
  blurb: 'Pair off your cards, draw blind from your neighbour, and don\'t get stuck with the odd queen.',
  players: [2, 8],
  botDelay: 1500,
  renderTV,
  renderPhone,
};
