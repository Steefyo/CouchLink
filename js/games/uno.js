// UNO renderers. The rules live in rust/games/uno (wasm).
// TV: everyone's card count, the discard pile, the colour in play and the
// direction; the big moments (Draw Two / Draw Four landing, skips, reverses,
// UNO calls and catches, the winning card) play out in the middle.
// Phone: your hand with the playable cards lit, Draw, UNO! and Catch.
// House rules (picked on the first phone): jump-in, +2 / +4 stacking, 0/7
// swaps, random seat order and teams; the main screen shows them as chips, the
// running stack, the jump-ins and the hands flying between seats, and
// teammates' phones show each other's hands.

import { esc, onTap, vibrate, colorById, useGameCss } from '../ui.js';

const SKIP = 10, REVERSE = 11, DRAW2 = 12, WILD = 13, WILD4 = 14;
const COLOURS = ['red', 'yellow', 'green', 'blue'];
const CNAME = { red: 'red', yellow: 'yellow', green: 'green', blue: 'blue', wild: '' };
const Cap = (s) => s.charAt(0).toUpperCase() + s.slice(1);

// ---------------------------------------------------------------- cards

const SVG = {
  skip: '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="8.2" fill="none" stroke="currentColor" stroke-width="3"/><path d="M6.4 17.6 17.6 6.4" stroke="currentColor" stroke-width="3"/></svg>',
  reverse: '<svg viewBox="0 0 24 24" aria-hidden="true"><g fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 13.5 13.5 4.5M8 4.5h5.5V10"/><path d="M19.5 10.5l-9 9M16 19.5h-5.5V14"/></g></svg>',
};

function glyph(v) {
  if (v <= 9) return `<b class="${v === 6 || v === 9 ? 'un-ul' : ''}">${v}</b>`;
  if (v === SKIP) return SVG.skip;
  if (v === REVERSE) return SVG.reverse;
  if (v === DRAW2) return '<b>+2</b>';
  if (v === WILD4) return '<b>+4</b>';
  return '';
}

function cornerGlyph(v) {
  if (v <= 9) return String(v);
  if (v === SKIP) return SVG.skip;
  if (v === REVERSE) return SVG.reverse;
  if (v === DRAW2) return '+2';
  if (v === WILD4) return '+4';
  return 'W';
}

const VNAME = { [SKIP]: 'Skip', [REVERSE]: 'Reverse', [DRAW2]: 'Draw Two', [WILD]: 'Wild', [WILD4]: 'Wild Draw Four' };
const cardName = (c) => (c.c === 'wild' ? VNAME[c.v] : `${CNAME[c.c]} ${c.v <= 9 ? c.v : VNAME[c.v]}`);

/** One face-up card. */
function card(c, { cls = '', attrs = '', style = '' } = {}) {
  return `<div class="un-card un-${c.c} ${c.v >= SKIP ? 'act' : ''} ${cls}" ${attrs} style="${style}" aria-label="${esc(cardName(c))}">
    <i class="un-oval"></i><span class="un-glyph">${glyph(c.v)}</span>
    <span class="un-corner tl">${cornerGlyph(c.v)}</span><span class="un-corner br">${cornerGlyph(c.v)}</span></div>`;
}

/** A face-down card: no face in the DOM at all. */
const back = (cls = '', style = '') => `<div class="un-card un-back ${cls}" style="${style}"><i class="un-oval"></i><span class="un-logo">UNO</span></div>`;

/** A little hash so stacked cards sit at slightly different angles. */
const tilt = (id) => ((id * 37) % 19) - 9;

// ---------------------------------------------------------- house rules

const RULES = [
  { k: 'jump_in', name: 'Jump-in', tip: 'Hold a card identical to the top one? Play it any time, out of turn. Play goes on from you.' },
  { k: 'stack', name: '+2 stacking', tip: 'Answer a Draw Two with your own to pass the total on. Whoever can\'t, draws it all.' },
  { k: 'stack4', name: '+4 stacking', sub: true, tip: 'A Wild Draw Four also answers a +2 or a +4 (never a +2 on a +4).' },
  { k: 'seven_zero', name: '7 swap · 0 pass', tip: 'Play a 7: swap hands with a player you pick. Play a 0: everyone passes their hand on, the way play goes.' },
  { k: 'random', name: 'Random seat order', tip: 'The play order is shuffled at the start.' },
  { k: 'teams', name: 'Teams', tip: 'Seats 1 & 3 (& 5 & 7) against 2 & 4 (& 6 & 8). You see your partner\'s hand; either of you going out wins.' },
];

/** The house rules in play, as small chips. */
function ruleChips(r, cls = '') {
  const on = RULES.filter((x) => r?.[x.k]);
  return on.length ? `<div class="un-rules ${cls}">${on.map((x) => `<span class="un-rule-chip" data-rule="${x.k}">${x.name}</span>`).join('')}</div>` : '';
}

const TEAM_NAME = ['A', 'B'];
/** "Team Ann & Cas" */
function teamName(v, players, t) {
  return `Team ${v.order.filter((p) => v.players[p].team === t).map((p) => nameOf(players, p)).join(' & ')}`;
}
const handPts = (h) => (h || []).reduce((a, c) => a + (c.v <= 9 ? c.v : c.v <= DRAW2 ? 20 : 50), 0);
const mates = (v, a, b) => a !== b && v.players[a]?.team != null && v.players[a]?.team === v.players[b]?.team;

// --------------------------------------------------------------- shared

const nameOf = (players, pid) => esc(players[pid]?.name || '?');
const isBot = (players, pid) => !!players[pid]?.bot;

function face(players, pid) {
  const p = players[pid];
  const c = colorById(p?.color).hex;
  if (p?.bot) return `<span class="av un-av" style="--pc:${c}">🤖</span>`;
  const initial = esc((String(p?.name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="av un-av" style="--pc:${c}">${initial}</span>`;
}

/** One line about a moment, for the main screen feed and the phones. */
function say(m, players, v) {
  const by = nameOf(players, m.by);
  const t = m.target ? nameOf(players, m.target) : '';
  switch (m.kind) {
    case 'deal': return `${by} deals · ${esc(cardName(m.card))} starts the pile`;
    case 'order': return `Seats shuffled · ${v.order.map((p) => nameOf(players, p)).join(' → ')}`;
    case 'jump': return `${by} jumped in on ${t}'s turn!`;
    case 'stack': return `+${m.n} on ${t} · stack or draw`;
    case 'play': return `${by} played ${m.card.c === 'wild' ? `a ${VNAME[m.card.v]} · ${Cap(m.color)}` : esc(cardName(m.card))}`;
    case 'draw': return `${by} drew a card`;
    case 'keep': return `${by} kept the card`;
    case 'pass': return `${by} passes · nothing left to draw`;
    case 'skip': return `${t} is skipped`;
    case 'reverse': return `${by} reversed the direction`;
    case 'draw2': return `${t} draws ${m.n} and is skipped`;
    case 'wild4': return `${t} draws ${m.n}${v.phase === 'play' ? ' and is skipped' : ''}`;
    case 'challenge': return m.ok ? `${by} challenged · ${t} was bluffing and draws ${m.n}` : `${by} challenged ${t} and was wrong · draws ${m.n}`;
    case 'uno': return `${by}: UNO!`;
    case 'catch': return `${by} caught ${t} · +${m.n}`;
    case 'reshuffle': return 'The discard pile is shuffled into a new draw pile';
    case 'swap': return `${by} swapped hands with ${t}`;
    case 'rotate': return `Every hand moves on ${m.dir < 0 ? '↺' : '↻'}`;
    case 'win': return v.team_score ? `${by} goes out · Team ${TEAM_NAME[v.players[m.by]?.team] || ''} +${m.n}` : `${by} wins the round · +${m.n}`;
    default: return '';
  }
}

// ------------------------------------------------------------- timing
//
// The main screen redraws on every update. Each batch of new moments is stamped with
// the time it was first seen, and every animation is delayed by minus its
// age, so a redraw halfway through picks up where it was.

const BIG = ['win', 'swap', 'rotate', 'jump', 'catch', 'challenge', 'wild4', 'draw2', 'stack', 'uno', 'skip', 'reverse', 'order', 'reshuffle'];
const tvClock = { seen: -1, from: 0, at: 0, game: null };

function freshMoments(v, clock) {
  const log = v.log || [];
  const top = log.length ? log[log.length - 1].seq : 0;
  const now = performance.now();
  if (clock.seen < 0 || top < clock.seen) { clock.seen = top; clock.from = top - 1; clock.at = now; }
  if (top > clock.seen) { clock.from = clock.seen; clock.seen = top; clock.at = now; }
  const age = (now - clock.at) / 1000;
  const fresh = age < 3 ? log.filter((m) => m.seq > clock.from) : [];
  return { fresh, age };
}

const delay = (age, d = 0) => `animation-delay:${(d - age).toFixed(2)}s`;

// 0/7: the hands flying between the seats keep their own clock, so the next
// move (a bot's, a second later) doesn't cut them off mid-air.
const FLY_S = 1.9;
const flyClock = { seq: -1, at: 0 };

function flyingMove(v) {
  const last = [...(v.log || [])].reverse().find((m) => m.kind === 'swap' || m.kind === 'rotate');
  const now = performance.now();
  const seq = last?.seq ?? 0;
  if (flyClock.seq < 0 || seq < flyClock.seq) { flyClock.seq = seq; flyClock.at = -1e9; }
  if (seq > flyClock.seq) { flyClock.seq = seq; flyClock.at = now; }
  const age = (now - flyClock.at) / 1000;
  return last && age < FLY_S ? { m: last, age } : null;
}

/** Face-down hands flying from seat to seat, laid over the felt. */
function flyHands(felt, v, { m, age }) {
  const n = v.order.length;
  const moves = m.kind === 'swap'
    ? [[m.by, m.target], [m.target, m.by]]
    : v.order.map((p, i) => [p, v.order[(((i + (m.dir || 1)) % n) + n) % n]]);
  const box = felt.getBoundingClientRect();
  const at = (pid) => {
    const seat = [...felt.querySelectorAll('.un-seat')].find((x) => x.dataset.pid === pid);
    if (!seat) return null;
    const r = seat.getBoundingClientRect();
    return [r.left + r.width / 2 - box.left, r.top + r.height / 2 - box.top];
  };
  const html = moves.map(([from, to], i) => {
    const a = at(from), b = at(to);
    if (!a || !b) return '';
    const k = Math.max(1, Math.min(5, v.players[to]?.cards || 1));
    const dip = Math.max(a[1], b[1]) + 70 + Math.min(150, Math.abs(a[0] - b[0]) * 0.22);
    const cards = Array.from({ length: k }, (_, j) => back('', `--j:${(j - (k - 1) / 2).toFixed(1)}`)).join('');
    return `<div class="un-fly" style="--x0:${a[0].toFixed(0)}px; --y0:${a[1].toFixed(0)}px; --x1:${b[0].toFixed(0)}px; --y1:${b[1].toFixed(0)}px; --ym:${dip.toFixed(0)}px; ${delay(age, 0.25 + (i % 2) * 0.08)}">${cards}</div>`;
  }).join('');
  const layer = document.createElement('div');
  layer.className = 'un-flights';
  layer.innerHTML = html;
  felt.appendChild(layer);
}

// -------------------------------------------------------------------- TV

function renderTV(el, v, { players }) {
  useGameCss('uno');
  const { fresh, age } = freshMoments(v, tvClock);
  const n = v.order.length;

  if (v.phase === 'setup') {
    el.innerHTML = `<div class="un-tv"><div class="un-felt un-setup">
      <div class="un-hero">${back('xl')}<div><h2>UNO</h2>
      <p><b>${nameOf(players, v.chooser)}</b> is choosing on their phone:</p>
      <p class="un-modes"><span>Play to ${v.goal} points</span><span>or</span><span>One round</span></p>
      ${ruleChips(v.rules, 'big') || '<p class="un-norules">Official rules · no house rules yet</p>'}</div></div>
      <div class="un-seats n${n}">${v.order.map((p) => seatChip(v, players, p, {})).join('')}</div>
    </div></div>`;
    return;
  }

  const big = BIG.map((k) => fresh.find((m) => m.kind === k)).find(Boolean);
  const hits = {};
  for (const m of fresh) {
    if (['draw2', 'wild4', 'catch'].includes(m.kind) || (m.kind === 'challenge')) {
      const who = m.kind === 'challenge' ? (m.ok ? m.target : m.by) : m.target;
      hits[who] = { n: m.n, kind: m.kind };
    }
    if (m.kind === 'stack') hits[m.target] = { n: m.n, kind: 'stack' };
    if (m.kind === 'skip') hits[m.target] = hits[m.target] || { skip: true };
    if (m.kind === 'uno') hits[m.by] = hits[m.by] || { uno: true };
    if (m.kind === 'swap') for (const p of [m.by, m.target]) hits[p] = hits[p] || { moved: true };
    if (m.kind === 'rotate') for (const p of v.order) hits[p] = hits[p] || { moved: true };
  }
  const flying = v.phase === 'play' ? flyingMove(v) : null;

  const chips = `<div class="un-seats n${n}">${v.order.map((p) => seatChip(v, players, p, { hit: hits[p], age })).join('')}</div>`;

  if (v.phase === 'round' || v.phase === 'over') {
    el.innerHTML = `<div class="un-tv"><div class="un-felt">${chips}${resultPanel(v, players, age, fresh)}</div></div>`;
    return;
  }

  // ---- the pile: the last few cards played, the newest on top
  const played = (v.log || []).filter((m) => (m.kind === 'play' || m.kind === 'deal') && m.card).slice(-3);
  const under = played.slice(0, -1).map((m, i) => card(m.card, { cls: 'pile under', style: `--r:${tilt(m.card.id)}deg; --k:${i}` })).join('');
  const landed = fresh.some((m) => (m.kind === 'play' || m.kind === 'deal') && m.card?.id === v.top?.id);
  const topCard = v.top ? card(v.top, { cls: `pile top ${landed ? 'land' : ''}`, style: `--r:${tilt(v.top.id)}deg; ${landed ? delay(age) : ''}` }) : '';
  const reversed = fresh.some((m) => m.kind === 'reverse');

  // ---- headline + status
  const head = [...fresh].reverse().find((m) => m.kind === 'play' || m.kind === 'deal') || [...(v.log || [])].reverse().find((m) => m.kind === 'play' || m.kind === 'deal');
  const up = nameOf(players, v.turn);
  let status;
  if (v.challenge && v.stack && v.rules?.stack4) status = `<b>${nameOf(players, v.challenge.target)}</b>: stack a +4, take 4, or challenge ${nameOf(players, v.challenge.by)}?`;
  else if (v.challenge) status = `<b>${nameOf(players, v.challenge.target)}</b>: take 4, or challenge ${nameOf(players, v.challenge.by)}?`;
  else if (v.stack) status = `<b>${up}</b>: stack it, or draw ${v.stack.n}`;
  else if (v.drawing) status = `<b>${up}</b> drew a card that fits…`;
  else status = `<b>${up}</b> is up`;
  const dirTxt = v.dir > 0 ? '↻ Clockwise' : '↺ Counter-clockwise';

  const feed = (v.log || []).slice(-5).reverse()
    .map((m, i) => `<li class="${i === 0 ? 'now' : ''}">${say(m, players, v)}</li>`).join('');

  el.innerHTML = `<div class="un-tv"><div class="un-felt">
    ${chips}
    <div class="un-middle">
      <div class="un-piles">
        <div class="un-ring ${v.dir > 0 ? 'cw' : 'ccw'} ${reversed ? 'spin' : ''}" style="--col:var(--un-${v.color}); ${reversed ? delay(age) : ''}">
        <svg viewBox="0 0 100 100" aria-hidden="true"><circle cx="50" cy="50" r="46" pathLength="100"/>
          <path d="M50 4 l-4 -3.2 M50 4 l-4 3.2" transform="rotate(0 50 50)"/><path d="M50 4 l-4 -3.2 M50 4 l-4 3.2" transform="rotate(120 50 50)"/><path d="M50 4 l-4 -3.2 M50 4 l-4 3.2" transform="rotate(240 50 50)"/></svg>
      </div>
        <div class="un-deck">${v.deck ? back('pile', '--r:-4deg') : '<div class="un-card un-empty"></div>'}${v.deck > 1 ? back('pile behind', '--r:3deg') : ''}<span class="un-count">${v.deck}</span></div>
        <div class="un-discard" style="--col:var(--un-${v.color})">${under}${topCard}${v.stack ? `<span class="un-stack ${fresh.some((m) => m.kind === 'stack') ? 'grow' : ''}" style="${delay(age, 0.2)}">+${v.stack.n}</span>` : ''}</div>
      </div>
      <div class="un-info">
        <div class="un-colour" style="--col:var(--un-${v.color})"><i></i>${Cap(v.color)}</div>
        <div class="un-head">${head ? say(head, players, v) : ''}</div>
        <div class="un-status">${status}</div>
        <div class="un-dir">${dirTxt} · Draw pile: ${v.deck}</div>
        <ul class="un-feed">${feed}</ul>
      </div>
      ${big ? burst(big, v, players, age) : ''}
    </div>
    <div class="un-foot-tv">${ruleChips(v.rules)}${goalLine(v, players)}</div>
  </div></div>`;
  if (flying) flyHands(el.querySelector('.un-felt'), v, flying);
}

function goalLine(v, players) {
  if (v.team_score && v.single === false) {
    return `<div class="un-goal">${[0, 1].map((t) => `<span class="un-team-score t${t}">${teamName(v, players, t)} <b>${v.team_score[t]}</b></span>`).join('')} · first to ${v.goal}</div>`;
  }
  return v.single === false ? `<div class="un-goal">Round ${v.round} · first to ${v.goal}</div>` : `<div class="un-goal">One round</div>`;
}

function seatChip(v, players, pid, { hit, age = 0 }) {
  const s = v.players[pid];
  const on = v.phase === 'play' && v.turn === pid;
  const k = Math.min(s.cards, 12);
  const fan = Array.from({ length: k }, (_, i) => `<i style="--i:${i - (k - 1) / 2}"></i>`).join('');
  let sub = `${s.cards} card${s.cards === 1 ? '' : 's'}`;
  if (v.phase === 'setup') sub = isBot(players, pid) ? 'Bot' : 'Ready';
  else if (on) sub = v.challenge || v.stack ? 'deciding…' : v.drawing ? 'drew one…' : 'playing…';
  if (v.phase === 'round' || v.phase === 'over') {
    const won = v.result?.winner === pid;
    sub = v.phase === 'round' && s.ready ? 'Ready ✓' : won ? (v.phase === 'over' ? 'Winner!' : 'Won the round') : `${s.cards} card${s.cards === 1 ? '' : 's'} left`;
  }
  const badge = s.uno ? '<span class="un-badge">UNO</span>' : v.exposed?.includes(pid) ?'<span class="un-badge forgot">no UNO!</span>' : '';
  let pop = '';
  if (hit?.n) pop = `<span class="un-pop ${hit.kind}" style="${delay(age, 0.35)}">+${hit.n}</span>`;
  else if (hit?.skip) pop = `<span class="un-pop skip" style="${delay(age, 0.3)}">${SVG.skip}</span>`;
  const score = v.single === false && v.phase !== 'setup' && !v.team_score ? `<span class="un-pts">${s.score}</span>` : '';
  const team = s.team != null ? ` t${s.team}` : '';
  const pos = v.rules?.random && v.phase !== 'setup' ? `<span class="un-pos">${v.order.indexOf(pid) + 1}</span>` : '';
  const tag = s.team != null ? `<span class="un-team-tag">Team ${TEAM_NAME[s.team]}</span>` : '';
  return `<div class="un-seat ${on ? 'on' : ''}${team} ${hit ? (hit.uno ? 'called' : hit.moved ? 'moved' : 'hit') : ''}" data-pid="${esc(pid)}" style="--pc:${colorById(players[pid]?.color).hex}; ${hit ? delay(age, 0.3) : ''}">
    ${pos}${tag}${face(players, pid)}
    <div class="un-seat-text"><b>${nameOf(players, pid)}${badge}</b><small>${sub}</small></div>
    ${v.phase === 'setup' ? '' : `<div class="un-fan">${fan}</div>`}${score}${pop}</div>`;
}

function burst(m, v, players, age) {
  const t = m.target ? nameOf(players, m.target) : '';
  const by = nameOf(players, m.by);
  let big, small = '', cls = m.kind;
  switch (m.kind) {
    case 'draw2': big = `+${m.n || 2}`; small = `${t} draws ${m.n}`; break;
    case 'wild4': big = `+${m.n || 4}`; small = `${t} draws ${m.n}`; break;
    case 'stack': big = `+${m.n}!`; small = `${t}: stack it or draw ${m.n}`; break;
    case 'jump': {
      big = 'Jump in!';
      const st = (v.log || []).find((x) => x.kind === 'stack' && x.seq > m.seq);
      small = st ? `${by} jumps in · +${st.n} on ${nameOf(players, st.target)}` : `${by} jumps in · ${esc(cardName(m.card))}`;
      break;
    }
    case 'order': big = '🔀'; small = v.order.map((p, i) => `${i + 1}. ${nameOf(players, p)}`).join(' · '); break;
    case 'challenge': big = m.ok ? 'Bluff!' : 'Wrong!'; small = m.ok ? `${t} draws ${m.n}` : `${by} draws ${m.n}`; break;
    case 'skip': big = SVG.skip; small = `${t} is skipped`; break;
    case 'reverse': big = SVG.reverse; small = 'Reverse!'; break;
    case 'uno': big = 'UNO!'; small = by; break;
    case 'catch': big = 'Caught!'; small = `${by} caught ${t} · +${m.n}`; break;
    case 'reshuffle': big = '↻'; small = 'Reshuffled'; break;
    case 'swap': {
      big = 'Swap!';
      const jumped = (v.log || []).some((x) => x.kind === 'jump' && x.by === m.by && x.seq < m.seq && x.seq >= m.seq - 2);
      small = `${by} ${jumped ? 'jumps in with a 7 and swaps' : 'swaps hands'} with ${t}`;
      break;
    }
    case 'rotate': big = 'Pass it on!'; small = `${by} played a 0 · every hand moves one seat ${m.dir < 0 ? '↺' : '↻'}`; break;
    default: return '';
  }
  return `<div class="un-burst ${cls}" style="${delay(age, 0.15)}"><div class="un-burst-big">${big}</div><div class="un-burst-small">${small}</div></div>`;
}

function resultPanel(v, players, age, fresh) {
  const R = v.result;
  if (!R) return '';
  const winner = nameOf(players, R.winner);
  const over = v.phase === 'over';
  const landed = fresh.some((m) => m.kind === 'win');
  const others = v.order.filter((p) => p !== R.winner);
  const rows = others.map((p, i) => {
    const h = R.hands[p] || [];
    const partner = mates(v, p, R.winner);
    const pts = partner ? 'team' : handPts(h);
    const shown = h.slice(0, 14).map((c) => card(c, { cls: 'mini' })).join('') + (h.length > 14 ? `<span class="un-more">+${h.length - 14}</span>` : '');
    return `<div class="un-hand-row" style="${delay(age, 0.6 + i * 0.12)}">${face(players, p)}<b>${nameOf(players, p)}</b>
      <div class="un-hand-cards">${shown || '<span class="muted">—</span>'}</div><span class="un-hand-pts">${pts}</span></div>`;
  }).join('');
  const board = v.team_score && v.single === false
    ? `<div class="un-board">${[0, 1].map((t) => `<div class="un-bar t${t}" style="--w:${Math.min(100, (v.team_score[t] / v.goal) * 100).toFixed(1)}%">
        <span>${teamName(v, players, t)}</span><i></i><b>${v.team_score[t]}</b></div>`).join('')}<div class="un-board-goal">First to ${v.goal}</div></div>`
    : v.single === false
    ? `<div class="un-board">${[...v.order].sort((a, b) => v.players[b].score - v.players[a].score).map((p) => {
      const sc = v.players[p].score;
      return `<div class="un-bar" style="--pc:${colorById(players[p]?.color).hex}; --w:${Math.min(100, (sc / v.goal) * 100).toFixed(1)}%">
        <span>${nameOf(players, p)}</span><i></i><b>${sc}</b></div>`;
    }).join('')}<div class="un-board-goal">First to ${v.goal}</div></div>`
    : '';
  const who = R.team != null ? teamName(v, players, R.team) : winner;
  const title = over ? `${who} win${R.team != null ? '' : 's'} the game!` : `${who} win${R.team != null ? '' : 's'} round ${v.round}!`;
  const waiting = v.order.filter((p) => !v.players[p].ready).map((p) => nameOf(players, p));
  const foot = over ? 'Tap Play again on a phone' : waiting.length ? `Next round when everyone taps Next · waiting for ${waiting.join(', ')}` : 'Dealing…';
  return `<div class="un-result ${over ? 'over' : ''}">
    <div class="un-win">
      <div class="un-win-card ${landed ? 'land' : ''}" style="${landed ? delay(age) : ''}">${card(R.card, { cls: 'xl' })}</div>
      <div><h2>${title}</h2><p class="un-plus">+${R.points} points${R.team != null ? ` · ${winner} went out` : ''}</p><p class="muted">${foot}</p></div>
    </div>
    <div class="un-result-body"><div class="un-hands">${rows}</div>${board}</div>
    ${landed ? `<div class="un-confetti" style="${delay(age)}">${Array.from({ length: 24 }, (_, i) => `<i style="--x:${(i * 41) % 100}%; --d:${((i * 7) % 10) / 10}s; --c:var(--un-${COLOURS[i % 4]})"></i>`).join('')}</div>` : ''}
  </div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { wild: null, seven: null, buzz: null, turnKey: null, catchKey: null, jumpKey: null, moveKey: null, game: null };

/** 0/7: playing this card needs a player to swap with (a 7 that doesn't go out). */
const needsTarget = (v, c) => !!v.rules?.seven_zero && c?.v === 7 && v.hand.length > 1;

/** The last 0/7 swap or pass, until the next card is played. */
function lastMove(v) {
  const log = v.log || [];
  const i = log.findLastIndex((m) => m.kind === 'swap' || m.kind === 'rotate');
  if (i < 0 || log.slice(i + 1).some((m) => m.kind === 'play' || m.kind === 'deal' || m.kind === 'win')) return null;
  return log[i];
}

/** What a swap or pass meant for this phone. */
function moveNote(m, v, players) {
  const by = nameOf(players, m.by), t = nameOf(players, m.target);
  if (m.kind === 'swap') {
    if (m.by === v.me) return `You swapped hands with ${t} · ${m.n} card${m.n === 1 ? '' : 's'} for you`;
    if (m.target === v.me) return `${by} swapped hands with you`;
    return `${by} and ${t} swapped hands`;
  }
  const n = v.order.length, i = v.order.indexOf(v.me);
  const from = v.order[(((i - (m.dir || 1)) % n) + n) % n];
  return `${by} played a 0 · you got ${nameOf(players, from)}'s hand`;
}

function renderPhone(el, v, ctx) {
  useGameCss('uno');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = '<div class="un-phone"><p class="muted center">Watching this game on the main screen.</p></div>';
    return;
  }

  // Vibrate when you have to draw, when it becomes your turn, and when there is someone to catch.
  if (ui.buzz == null || v.buzz < ui.buzz) ui.buzz = v.buzz;
  if (v.buzz > ui.buzz) vibrate([120, 60, 220]);
  ui.buzz = v.buzz;
  const turnKey = v.my_turn ? (v.log?.[v.log.length - 1]?.seq ?? 0) : null;
  if (v.my_turn && ui.turnKey == null) vibrate(40);
  ui.turnKey = turnKey;
  if (v.catch && ui.catchKey !== v.catch) vibrate([30, 40, 30]);
  ui.catchKey = v.catch;
  // A new chance to jump in: buzz and the alert sound, once.
  const jumpKey = v.jump != null ? `${v.jump}:${v.top?.id}:${(v.log || []).filter((m) => m.kind === 'play' || m.kind === 'deal').pop()?.seq}` : null;
  if (jumpKey && jumpKey !== ui.jumpKey) vibrate([60, 40, 60]);
  ui.jumpKey = jumpKey;
  if (!v.playable?.includes(ui.wild)) ui.wild = null;
  if (ui.seven && !(ui.seven.jump ? v.jump === ui.seven.id : v.playable?.includes(ui.seven.id))) ui.seven = null;
  // 0/7: buzz once when your hand is swapped or passed on.
  const move = v.phase === 'play' ? lastMove(v) : null;
  const myMove = move && (move.kind === 'rotate' || move.by === v.me || move.target === v.me);
  const moveKey = myMove ? move.seq : null;
  const arrived = moveKey != null && moveKey !== ui.moveKey && ui.game === v.round;
  if (arrived) vibrate([80, 50, 80]);
  ui.moveKey = moveKey;
  ui.game = v.round;

  const host = el; // el becomes a fresh root below; redraws must start from the original
  const rerender = () => renderPhone(host, v, ctx);
  el = freshRoot(el);

  if (v.phase === 'setup') {
    const r = v.rules || {};
    const toggles = RULES.map((x) => {
      const off = (x.k === 'stack4' && !r.stack) || (x.k === 'teams' && !v.teams_ok);
      const tip = x.k === 'teams' && !v.teams_ok ? 'Needs 4, 6 or 8 players.' : x.tip;
      return `<button class="un-toggle ${x.sub ? 'sub' : ''} ${r[x.k] && !off ? 'on' : ''}" data-rule="${x.k}" aria-pressed="${!!r[x.k] && !off}" ${off ? 'disabled' : ''}>
        <span class="un-switch"></span><span><b>${x.name}</b><small>${tip}</small></span></button>`;
    }).join('');
    el.innerHTML = `<div class="un-phone">
      <div class="un-ph-hero">${back('md')}<h2>UNO</h2></div>
      ${v.choose
    ? `<div class="un-cap">House rules · all off is the official game</div>
         <div class="un-toggles">${toggles}</div>
         <p class="center muted">How long do you want to play?</p>
         <button class="btn primary big" data-mode="points">Play to ${v.goal} points</button>
         <button class="btn big" data-mode="single">One round</button>
         <p class="muted small center">To ${v.goal}: the winner of each round scores the cards left in everyone else's hand.</p>`
    : `<div class="pill">${nameOf(players, v.chooser)} is choosing the rules and how long to play</div>${ruleChips(r, 'center')}`}
    </div>`;
    onTap(el, '[data-rule]', (b) => {
      if (b.disabled) return;
      const k = b.dataset.rule;
      const next = { ...r, [k]: !r[k] };
      if (k === 'stack' && !next.stack) next.stack4 = false;
      send({ type: 'rules', rules: next });
    });
    onTap(el, '[data-mode]', (b) => send({ type: 'mode', single: b.dataset.mode === 'single', rules: r }));
    return;
  }

  if (v.phase === 'round' || v.phase === 'over') {
    const R = v.result;
    const won = R?.winner === v.me || (R?.team != null && R.team === v.team);
    const mine = v.players[v.me];
    const youWin = R?.team != null && R.winner !== v.me ? `Your team wins${v.phase === 'over' ? ' the game' : ''}!` : v.phase === 'over' ? 'You win the game!' : 'You win the round!';
    const head = won
      ? `<div class="un-verdict win">${youWin}<em>+${R.points}${R?.team != null && R.winner !== v.me ? ` · ${nameOf(players, R.winner)} went out` : ''}</em></div>`
      : `<div class="un-verdict">${nameOf(players, R?.winner)} ${v.phase === 'over' ? 'wins the game' : 'wins the round'}<em>with ${R ? (R.card.c === 'wild' ? `a ${VNAME[R.card.v]}` : `a ${esc(cardName(R.card))}`) : ''}</em></div>`;
    const left = v.hand.length ? `<div class="un-cap">Left in your hand · ${v.hand.reduce((a, c) => a + (c.v <= 9 ? c.v : c.v <= DRAW2 ? 20 : 50), 0)} points for ${nameOf(players, R?.winner)}</div>
      <div class="un-hand small">${v.hand.map((c) => card(c)).join('')}</div>` : '';
    const pts = (p) => (R?.hands[p] || []).reduce((a, c) => a + (c.v <= 9 ? c.v : c.v <= DRAW2 ? 20 : 50), 0);
    const rows = v.team_score && v.single === false
      ? [0, 1].map((t) => `<div class="${t === v.team ? 'me' : ''}"><span><i class="un-team-dot t${t}"></i>${teamName(v, players, t)}</span><b>${v.team_score[t]}</b></div>`)
      : v.single === false
      ? [...v.order].sort((a, b) => v.players[b].score - v.players[a].score)
        .map((p) => `<div class="${p === v.me ? 'me' : ''}"><span>${face(players, p)}${nameOf(players, p)}</span><b>${v.players[p].score}</b></div>`)
      : v.order.map((p) => `<div class="${p === v.me ? 'me' : ''}"><span>${face(players, p)}${nameOf(players, p)}</span>
          <small>${p === R?.winner ? `+${R.points}` : `${(R?.hands[p] || []).length} card${(R?.hands[p] || []).length === 1 ? '' : 's'} · ${pts(p)} pts`}</small></div>`);
    const scores = `<div class="un-cap">${v.single === false ? `Scores · first to ${v.goal}` : 'This round'}</div><div class="un-ph-scores">${rows.join('')}</div>`;
    let foot;
    if (v.can_rematch) foot = '<button class="btn primary big" data-a="rematch">Play again</button>';
    else if (v.can_next) foot = '<button class="btn primary big" data-a="next">Next round</button>';
    else foot = `<div class="pill">${mine.ready ? 'Ready · waiting for the others' : 'Watch the main screen'}</div>`;
    el.innerHTML = `<div class="un-phone">${head}${left}${scores}<div class="un-foot">${foot}</div></div>`;
    onTap(el, '[data-a]', (b) => send({ type: b.dataset.a }));
    return;
  }

  // ---- play
  const top = v.top;
  const lit = new Set(v.playable);
  const up = nameOf(players, v.turn);
  let title, hint;
  const facingTxt = v.facing ? `${v.top.v === WILD4 ? 'a +4' : v.rules?.stack4 ? 'a +2 or a +4' : 'a +2'}` : '';
  if (v.respond && v.facing && lit.size) {
    title = `+${v.facing} coming your way!`;
    hint = `Stack a +4 to pass +${v.facing + 4} on, take ${v.facing}, or challenge ${nameOf(players, v.respond)}.`;
  } else if (v.facing) {
    title = `+${v.facing} coming your way!`;
    hint = lit.size ? `Stack ${facingTxt} to pass it on, or draw ${v.facing}.` : `You have nothing to stack. Draw ${v.facing}.`;
  } else if (v.respond) {
    title = `${nameOf(players, v.respond)} played Wild Draw Four`;
    hint = `Take 4, or challenge: if ${nameOf(players, v.respond)} held a ${CNAME[v.challenge.prev]} card they draw 4 instead. If not, you draw 6.`;
  } else if (v.my_turn && v.drawn != null) {
    const d = v.hand.find((c) => c.id === v.drawn);
    title = `You drew ${d ? (d.c === 'wild' ? `a ${VNAME[d.v]}` : `a ${esc(cardName(d))}`) : 'a card'}`;
    hint = 'It fits! Play it, or keep it.';
  } else if (v.my_turn) {
    title = 'Your turn';
    const sym = top.v <= 9 ? `a ${top.v}` : top.c === 'wild' ? 'a wild' : `a ${VNAME[top.v]}`;
    if (!lit.size) hint = 'Nothing fits. Draw a card.';
    else hint = top.c === 'wild' ? `Play a ${v.color} card or a wild` : `Play a ${v.color} or ${sym}`;
  } else {
    title = v.challenge ? `${nameOf(players, v.challenge.target)} is deciding…` : `${up} is up`;
    hint = 'Watch the main screen';
  }

  const catchBar = v.catch
    ? `<button class="un-catch" data-catch="${esc(v.catch)}"><b>Catch ${nameOf(players, v.catch)}!</b><span>No UNO called · +2 for them</span></button>` : '';
  const urgent = v.can_uno && v.hand.length === 1;

  const handHtml = v.hand.map((c) => {
    const on = lit.has(c.id);
    const fresh = c.id === v.drawn;
    const jumpable = c.id === v.jump;
    return card(c, { cls: `${on ? 'lit' : jumpable ? 'jumpable' : v.my_turn && !v.respond && !v.facing ? 'dim' : ''} ${fresh ? 'drawn' : ''} ${ui.wild === c.id || ui.seven?.id === c.id ? 'picked' : ''}`, attrs: `data-card="${c.id}"` });
  }).join('');

  let buttons;
  if (v.respond) {
    buttons = `<button class="btn big" data-a="accept">Draw ${v.facing || 4}</button><button class="btn primary big" data-a="challenge">Challenge</button>`;
  } else if (v.facing) {
    buttons = `<button class="btn big ${lit.size ? '' : 'primary'}" data-a="accept">Draw ${v.facing}</button><button class="btn big un-unobtn ${urgent ? 'urgent' : ''} ${v.called && v.hand.length <= 2 ? 'done' : ''}" data-a="uno" ${v.can_uno ? '' : 'disabled'}>${v.called && v.hand.length <= 2 ? 'UNO ✓' : 'UNO!'}</button>`;
  } else {
    const drawBtn = v.can_keep
      ? '<button class="btn big" data-a="keep">Keep it</button>'
      : `<button class="btn big ${v.my_turn && !lit.size ? 'primary' : ''}" data-a="draw" ${v.can_draw ? '' : 'disabled'}>Draw</button>`;
    buttons = `${drawBtn}<button class="btn big un-unobtn ${urgent ? 'urgent' : ''} ${v.called && v.hand.length <= 2 ? 'done' : ''}" data-a="uno" ${v.can_uno ? '' : 'disabled'}>${v.called && v.hand.length <= 2 ? 'UNO ✓' : 'UNO!'}</button>`;
  }

  const others = v.order.filter((p) => p !== v.me).map((p) => {
    const s = v.players[p];
    return `<span class="un-mini ${v.turn === p ? 'on' : ''} ${mates(v, p, v.me) ? 'mate' : ''}" style="--pc:${colorById(players[p]?.color).hex}">${face(players, p)}<b>${s.cards}</b>${s.uno ? '<em>UNO</em>' : ''}</span>`;
  }).join('');
  const jumpBar = v.jump != null
    ? `<button class="un-jump" data-jump="${v.jump}">${card(v.hand.find((c) => c.id === v.jump), { cls: 'mini' })}<span><b>Jump in!</b><small>You hold the same card · play it now</small></span></button>` : '';
  const partners = (v.partners || []).map((pt) => `<div class="un-partner t${v.team}">
      <div class="un-partner-head">${face(players, pt.pid)}<b>${v.partners.length > 1 ? `${nameOf(players, pt.pid)}'s hand` : `Partner's hand · ${nameOf(players, pt.pid)}`}</b><small>${pt.hand.length} card${pt.hand.length === 1 ? '' : 's'}</small></div>
      <div class="un-partner-cards">${pt.hand.map((c) => card(c, { cls: 'mini' })).join('')}</div></div>`).join('');

  const picker = ui.wild != null ? `<div class="un-sheet"><div class="un-sheet-card">
      <h3>Pick a colour</h3>
      <div class="un-swatches">${COLOURS.map((c) => `<button class="un-sw un-${c}" data-colour="${c}">${Cap(c)}</button>`).join('')}</div>
      <button class="btn ghost" data-a="cancel">Cancel</button></div></div>` : '';

  // 0/7: who to swap hands with, in play order from you.
  let sevenSheet = '';
  if (ui.seven) {
    const i = v.order.indexOf(v.me), n = v.order.length;
    const step = v.dir < 0 ? -1 : 1;
    const others = Array.from({ length: n - 1 }, (_, k) => v.order[(((i + step * (k + 1)) % n) + n) % n]);
    const keep = v.hand.length - 1;
    sevenSheet = `<div class="un-sheet"><div class="un-sheet-card un-swap-sheet">
      <h3>Swap hands with…</h3>
      <p class="un-sheet-sub">You give your other ${keep} card${keep === 1 ? '' : 's'} and take theirs.</p>
      <div class="un-targets">${others.map((p) => {
        const k = v.players[p].cards;
        const mate = mates(v, p, v.me);
        return `<button class="un-target ${mate ? 'mate' : ''} ${k < keep ? 'good' : ''}" data-target="${esc(p)}" style="--pc:${colorById(players[p]?.color).hex}">
          ${face(players, p)}<span class="un-target-name"><b>${nameOf(players, p)}</b><small>${mate ? 'Your partner · ' : ''}${k < keep ? `${keep - k} fewer than you` : k === keep ? 'same as you' : `${k - keep} more than you`}</small></span>
          <span class="un-target-count"><b>${k}</b><small>card${k === 1 ? '' : 's'}</small></span></button>`;
      }).join('')}</div>
      <button class="btn ghost" data-a="cancel">Cancel</button></div></div>`;
  }
  const note = move ? `<div class="un-moved ${arrived ? 'fresh' : ''}"><span>${move.kind === 'swap' ? '⇄' : move.dir < 0 ? '↺' : '↻'}</span>${moveNote(move, v, players)}</div>` : '';

  el.innerHTML = `<div class="un-phone ${v.my_turn ? 'turn' : ''}">
    ${jumpBar}${catchBar}
    <div class="un-ph-top">
      <div class="un-ph-pile" style="--col:var(--un-${v.color})">${card(top, { cls: 'sm' })}</div>
      <div class="un-ph-text"><h2>${title}</h2><p>${hint}</p></div>
    </div>
    ${note}
    <div class="un-hand ${v.my_turn ? 'live' : ''} ${arrived ? 'arrive' : ''}">${handHtml}</div>
    <p class="un-tip">${v.my_turn && lit.size && !v.respond ? 'Lit cards are playable. Tap one to play it.' : `${v.hand.length} card${v.hand.length === 1 ? '' : 's'} in your hand`}</p>
    <div class="un-buttons">${buttons}</div>
    <div class="un-others">${others}</div>
    ${partners}
    ${ruleChips(v.rules, 'center')}
    ${picker}${sevenSheet}
  </div>`;

  onTap(el, '.un-hand.live .un-card.lit', (c) => {
    const id = +c.dataset.card;
    const cardObj = v.hand.find((x) => x.id === id);
    if (!cardObj) return;
    if (cardObj.c === 'wild') { ui.wild = id; rerender(); return; }
    if (needsTarget(v, cardObj)) { ui.seven = { id, jump: false }; rerender(); return; }
    vibrate(12);
    send({ type: 'play', card: id });
  });
  onTap(el, '[data-jump], .un-hand .un-card.jumpable', (b) => {
    const id = +(b.dataset.jump ?? b.dataset.card);
    if (needsTarget(v, v.hand.find((x) => x.id === id))) { ui.seven = { id, jump: true }; rerender(); return; }
    vibrate(12, { silent: true });
    send({ type: 'jump', card: id });
  });
  onTap(el, '[data-target]', (b) => {
    const pick = ui.seven;
    ui.seven = null;
    if (!pick) return;
    vibrate(12);
    send({ type: pick.jump ? 'jump' : 'play', card: pick.id, target: b.dataset.target });
  });
  onTap(el, '[data-catch]', (b) => send({ type: 'catch', target: b.dataset.catch }));
  onTap(el, '[data-colour]', (b) => {
    const id = ui.wild;
    ui.wild = null;
    if (id == null) return;
    vibrate(12);
    send({ type: 'play', card: id, color: b.dataset.colour });
  });
  onTap(el, '[data-a]', (b) => {
    if (b.disabled) return;
    const a = b.dataset.a;
    if (a === 'cancel') { ui.wild = null; ui.seven = null; rerender(); return; }
    send({ type: a });
  });
}

export default {
  id: 'uno',
  name: 'UNO',
  blurb: 'Match colours and numbers, hit them with +4s, and don\'t forget to shout UNO.',
  players: [2, 8],
  renderTV,
  renderPhone,
};
