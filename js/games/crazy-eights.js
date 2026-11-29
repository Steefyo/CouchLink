// Crazy Eights / Pesten renderers. The rules live in rust/games/crazy-eights (wasm).
// TV: everyone's card count, the draw and discard piles, the suit in play and
// the direction; the big moments (a draw stack landing, a wild naming a new
// suit, skips, reverses, last-card calls and catches, the winning card) play
// out in the middle.
// Phone: your hand with the playable cards lit, Draw / Take, Last card! and Catch.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const SUITS = ['clubs', 'diamonds', 'spades', 'hearts'];
const ACE = 1, JACK = 11, QUEEN = 12, KING = 13;
const Cap = (s) => s.charAt(0).toUpperCase() + s.slice(1);
const isRed = (s) => s === 'hearts' || s === 'diamonds';

// ---------------------------------------------------------------- art

const SUIT_PATH = {
  hearts: '<path d="M12 21.2C6.4 16.6 1.8 12.9 1.8 8.1 1.8 5 4.2 2.7 7 2.7c2.1 0 3.9 1.2 5 3 1.1-1.8 2.9-3 5-3 2.8 0 5.2 2.3 5.2 5.4 0 4.8-4.6 8.5-10.2 13.1Z"/>',
  diamonds: '<path d="M12 1.6 20.4 12 12 22.4 3.6 12Z"/>',
  spades: '<path d="M12 1.8C9.3 5.6 2.6 9.4 2.6 14.1c0 2.7 2.1 4.6 4.6 4.6 1.6 0 2.9-.7 3.7-1.8-.3 2.1-1 3.7-2.3 5.1h6.8c-1.3-1.4-2-3-2.3-5.1.8 1.1 2.1 1.8 3.7 1.8 2.5 0 4.6-1.9 4.6-4.6 0-4.7-6.7-8.5-9.4-12.3Z"/>',
  clubs: '<circle cx="12" cy="6.6" r="4.6"/><circle cx="6.4" cy="13.6" r="4.6"/><circle cx="17.6" cy="13.6" r="4.6"/><path d="M12 9.5c-.4 5.4-1.3 9.2-3.6 12.7h7.2c-2.3-3.5-3.2-7.3-3.6-12.7Z"/>',
};
const suitSvg = (s, cls = '') => `<svg class="c8-suit ${cls}" viewBox="0 0 24 24" aria-hidden="true">${SUIT_PATH[s] || ''}</svg>`;

// Emblems for the picture cards: a crown, a tiara and a plumed cap.
const EMBLEM = {
  [KING]: '<svg viewBox="0 0 40 30" aria-hidden="true"><path d="M4 26h32l2-18-9 7-9-12-9 12-9-7Z" fill="var(--c8-gold)" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/><circle cx="20" cy="18" r="2.6" fill="currentColor"/><circle cx="11" cy="20" r="1.6" fill="currentColor"/><circle cx="29" cy="20" r="1.6" fill="currentColor"/><path d="M4 26h32" stroke="currentColor" stroke-width="2.4"/></svg>',
  [QUEEN]: '<svg viewBox="0 0 40 30" aria-hidden="true"><path d="M5 25c3-9 9-14 15-14s12 5 15 14Z" fill="var(--c8-gold)" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/><circle cx="20" cy="7" r="3.4" fill="currentColor"/><circle cx="10.5" cy="12" r="2.2" fill="currentColor"/><circle cx="29.5" cy="12" r="2.2" fill="currentColor"/><path d="M12 20q8-5 16 0" fill="none" stroke="currentColor" stroke-width="1.6"/></svg>',
  [JACK]: '<svg viewBox="0 0 40 30" aria-hidden="true"><path d="M6 25c1-8 6-12 14-12s12 4 13 12Z" fill="var(--c8-gold)" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/><path d="M23 14C26 6 32 3 37 3c-3 3-5 7-6 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><path d="M6 25h27" stroke="currentColor" stroke-width="2.4"/></svg>',
};

const JESTER = '<svg viewBox="0 0 48 40" aria-hidden="true"><path d="M8 34C8 22 14 12 24 10 34 12 40 22 40 34Z" fill="var(--c8-gold)"/><path d="M24 10C18 4 9 4 4 10c5 0 9 4 10 12M24 10c6-6 15-6 20 0-5 0-9 4-10 12M24 10c0-5 0-7 0-8" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"/><path d="M24 10C16 13 11 21 10 34M24 10c8 3 13 11 14 24" fill="var(--c8-joker)" opacity=".9"/><circle cx="4" cy="10" r="3" fill="var(--c8-joker)"/><circle cx="44" cy="10" r="3" fill="var(--c8-joker)"/><circle cx="24" cy="3" r="3" fill="var(--c8-gold)" stroke="currentColor" stroke-width="1.4"/><path d="M6 34h36" stroke="currentColor" stroke-width="3" stroke-linecap="round"/></svg>';

// Pip positions inside the pip box (x, y in %).
const PIPS = {
  2: [[50, 0], [50, 100]],
  3: [[50, 0], [50, 50], [50, 100]],
  4: [[0, 0], [100, 0], [0, 100], [100, 100]],
  5: [[0, 0], [100, 0], [50, 50], [0, 100], [100, 100]],
  6: [[0, 0], [100, 0], [0, 50], [100, 50], [0, 100], [100, 100]],
  7: [[0, 0], [100, 0], [50, 25], [0, 50], [100, 50], [0, 100], [100, 100]],
  8: [[0, 0], [100, 0], [50, 25], [0, 50], [100, 50], [50, 75], [0, 100], [100, 100]],
  9: [[0, 0], [100, 0], [0, 33.3], [100, 33.3], [50, 50], [0, 66.7], [100, 66.7], [0, 100], [100, 100]],
  10: [[0, 0], [100, 0], [50, 16.7], [0, 33.3], [100, 33.3], [0, 66.7], [100, 66.7], [50, 83.3], [0, 100], [100, 100]],
};

const rankTxt = (r) => ({ [ACE]: 'A', [JACK]: 'J', [QUEEN]: 'Q', [KING]: 'K' })[r] || String(r);
const RANK_NAME = { [ACE]: 'ace', [JACK]: 'jack', [QUEEN]: 'queen', [KING]: 'king' };
const cardName = (c) => (c.s === 'joker' ? 'a joker' : `the ${RANK_NAME[c.r] || c.r} of ${c.s}`);
const shortName = (c) => (c.s === 'joker' ? 'Joker' : `${rankTxt(c.r)}${{ clubs: '♣', diamonds: '♦', spades: '♠', hearts: '♥' }[c.s]}`);

/** One face-up card. */
function card(c, { cls = '', attrs = '', style = '' } = {}) {
  if (c.s === 'joker') {
    return `<div class="c8-card c8-joker-card ${cls}" ${attrs} style="${style}" aria-label="Joker">
      <span class="c8-idx tl"><b>★</b><em>JOKER</em></span><span class="c8-idx br"><b>★</b><em>JOKER</em></span>
      <div class="c8-jester">${JESTER}<span>JOKER</span></div><div class="c8-big"><b>★</b></div></div>`;
  }
  const idx = `<b>${rankTxt(c.r)}</b>${suitSvg(c.s)}`;
  let mid;
  if (c.r >= JACK) {
    mid = `<div class="c8-face"><div class="c8-emblem">${EMBLEM[c.r]}</div><b class="c8-face-r">${rankTxt(c.r)}</b>${suitSvg(c.s, 'c8-face-s')}</div>`;
  } else if (c.r === ACE) {
    mid = `<div class="c8-ace">${suitSvg(c.s)}</div>`;
  } else {
    mid = `<div class="c8-pips">${PIPS[c.r].map(([x, y]) => `<i class="${y > 50 ? 'flip' : ''}" style="left:${x}%;top:${y}%">${suitSvg(c.s)}</i>`).join('')}</div>`;
  }
  return `<div class="c8-card ${isRed(c.s) ? 'c8-red' : 'c8-black'} ${cls}" ${attrs} style="${style}" aria-label="${esc(cardName(c))}">
    <span class="c8-idx tl">${idx}</span><span class="c8-idx br">${idx}</span>${mid}
    <div class="c8-big"><b>${rankTxt(c.r)}</b>${suitSvg(c.s)}</div></div>`;
}

/** A face-down card: no face in the DOM at all. */
const back = (cls = '', style = '') => `<div class="c8-card c8-back ${cls}" style="${style}"><i class="c8-lattice"></i><span class="c8-seal">8</span></div>`;

/** A little hash so stacked cards sit at slightly different angles. */
const tilt = (id) => ((id * 37) % 17) - 8;

// --------------------------------------------------------------- shared

const nameOf = (players, pid) => esc(players[pid]?.name || '?');
const isBot = (players, pid) => !!players[pid]?.bot;
const RULES = { eights: 'Crazy Eights', pesten: 'Pesten' };

function face(players, pid) {
  const p = players[pid];
  const c = colorById(p?.color).hex;
  if (p?.bot) return `<span class="av c8-av" style="--pc:${c}">🤖</span>`;
  const initial = esc((String(p?.name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="av c8-av" style="--pc:${c}">${initial}</span>`;
}

const points = (c, rules) => (c.s === 'joker' ? 50 : rules === 'eights' && c.r === 8 ? 50
  : rules === 'pesten' && c.r === JACK ? 20 : c.r >= JACK ? 10 : c.r);
const handPts = (h, rules) => (h || []).reduce((a, c) => a + points(c, rules), 0);
const namesSuit = (c, rules) => c.s !== 'joker' && c.r === (rules === 'eights' ? 8 : JACK);
const suitChip = (s) => `<span class="c8-chip-suit ${isRed(s) ? 'c8-red' : 'c8-black'}">${suitSvg(s)}</span>`;

/** One line about a moment, for the main screen feed and the phones. */
function say(m, players) {
  const by = nameOf(players, m.by);
  const t = m.target ? nameOf(players, m.target) : '';
  switch (m.kind) {
    case 'deal': return `${by} deals · ${esc(cardName(m.card))} starts the pile`;
    case 'play': return `${by} played ${esc(cardName(m.card))}${m.suit ? ` · ${Cap(m.suit)} next` : ''}`;
    case 'draw': return m.n > 1 ? `${by} drew ${m.n} cards` : `${by} drew a card`;
    case 'keep': return `${by} kept the card`;
    case 'pass': return `${by} passes · nothing left to draw`;
    case 'skip': return `${t} is skipped`;
    case 'reverse': return `${by} turned the direction around`;
    case 'again': return `${by} plays again`;
    case 'stack': return `${t} must take ${m.n} or stack`;
    case 'take': return `${by} takes ${m.n} card${m.n === 1 ? '' : 's'}`;
    case 'last': return `${by}: last card!`;
    case 'catch': return `${by} caught ${t} · +${m.n}`;
    case 'reshuffle': return 'The discard pile is shuffled into a new draw pile';
    case 'win': return `${by} wins the round · +${m.n}`;
    case 'blocked': return 'Nobody can draw or play · the lowest hand wins';
    default: return '';
  }
}

// ------------------------------------------------------------- timing
//
// The main screen redraws on every update. Each batch of new moments is stamped with
// the time it was first seen, and every animation is delayed by minus its
// age, so a redraw halfway through picks up where it was. Sounds play once
// per batch.

const tvClock = { seen: -1, from: 0, at: 0, heard: -1 };

function freshMoments(v, clock) {
  const log = v.log || [];
  const top = log.length ? log[log.length - 1].seq : 0;
  const now = performance.now();
  if (clock.seen < 0 || top < clock.seen) { clock.seen = top; clock.from = top - 1; clock.at = now; clock.heard = top; }
  if (top > clock.seen) { clock.from = clock.seen; clock.seen = top; clock.at = now; }
  const age = (now - clock.at) / 1000;
  const fresh = age < 3 ? log.filter((m) => m.seq > clock.from) : [];
  return { fresh, age };
}

const delay = (age, d = 0) => `animation-delay:${(d - age).toFixed(2)}s`;

function tvSounds(fresh) {
  if (tvClock.heard >= tvClock.seen) return;
  tvClock.heard = tvClock.seen;
  const has = (k) => fresh.some((m) => m.kind === k);
  if (has('win')) sound('win');
  else if (has('stack') || has('catch') || has('take')) sound('alert');
  else if (has('play') || has('deal')) sound('card');
  else if (has('draw') || has('last')) sound('tick');
}

// -------------------------------------------------------------------- TV

const BIG = ['win', 'catch', 'stack', 'take', 'last', 'wild', 'skip', 'reverse', 'again', 'reshuffle'];

function renderTV(el, v, { players }) {
  useGameCss('crazy-eights');
  const { fresh, age } = freshMoments(v, tvClock);
  const n = v.order.length;

  if (v.phase === 'setup') {
    el.innerHTML = `<div class="c8-tv"><div class="c8-felt c8-setup">
      <div class="c8-hero"><div class="c8-hero-fan">${card({ id: 1, s: 'hearts', r: 8 }, { style: '--r:-14deg' })}${card({ id: 2, s: 'spades', r: JACK }, { style: '--r:0deg' })}${card({ id: 3, s: 'joker', r: 0 }, { style: '--r:14deg' })}</div>
      <div><h2>Crazy Eights</h2>
      <p><b>${nameOf(players, v.chooser)}</b> is choosing on their phone:</p>
      <div class="c8-modes"><div><b>Crazy Eights</b><span>Eights are wild</span></div><span>or</span><div><b>Pesten</b><span>2s, jokers, 7s, 8s, aces, jacks</span></div></div></div></div>
      <div class="c8-seats n${n}">${v.order.map((p) => seatChip(v, players, p, {})).join('')}</div>
    </div></div>`;
    return;
  }

  tvSounds(fresh);
  const tagged = fresh.map((m) => (m.kind === 'play' && m.suit ? { ...m, kind: 'wild' } : m));
  const big = BIG.map((k) => tagged.find((m) => m.kind === k)).find(Boolean);
  const hits = {};
  for (const m of fresh) {
    if (m.kind === 'take' && m.n) hits[m.by] = { n: m.n, kind: 'take' };
    if (m.kind === 'catch') hits[m.target] = { n: m.n, kind: 'catch' };
    if (m.kind === 'skip') hits[m.target] = hits[m.target] || { skip: true };
    if (m.kind === 'last') hits[m.by] = hits[m.by] || { last: true };
  }

  const chips = `<div class="c8-seats n${n}">${v.order.map((p) => seatChip(v, players, p, { hit: hits[p], age })).join('')}</div>`;

  if (v.phase === 'round' || v.phase === 'over') {
    el.innerHTML = `<div class="c8-tv"><div class="c8-felt">${chips}${resultPanel(v, players, age, fresh)}</div></div>`;
    return;
  }

  // ---- the pile: the last few cards played, the newest on top
  const played = (v.log || []).filter((m) => (m.kind === 'play' || m.kind === 'deal') && m.card).slice(-4);
  const under = played.slice(0, -1).filter((m) => m.card.id !== v.top?.id)
    .map((m) => card(m.card, { cls: 'pile under', style: `--r:${tilt(m.card.id)}deg` })).join('');
  const landed = fresh.some((m) => (m.kind === 'play' || m.kind === 'deal') && m.card?.id === v.top?.id);
  const topCard = v.top ? card(v.top, { cls: `pile top ${landed ? 'land' : ''}`, style: `--r:${tilt(v.top.id)}deg; ${landed ? delay(age) : ''}` }) : '';
  const reversed = fresh.some((m) => m.kind === 'reverse');

  // ---- headline + status
  const isPlay = (m) => m.kind === 'play' || m.kind === 'deal';
  const head = [...fresh].reverse().find(isPlay) || [...(v.log || [])].reverse().find(isPlay);
  const up = nameOf(players, v.turn);
  let status;
  if (v.stack) status = `<b>${up}</b> must take ${v.stack} or stack a 2 or joker`;
  else if (v.again) status = `<b>${up}</b> plays again`;
  else if (v.drawing) status = `<b>${up}</b> drew a card that fits…`;
  else if (v.until && v.drew) status = `<b>${up}</b> keeps drawing… (${v.drew})`;
  else status = `<b>${up}</b> is up`;
  const dirTxt = v.dir > 0 ? '↻ Clockwise' : '↺ Counter-clockwise';
  const suit = v.suit
    ? `<div class="c8-insuit ${isRed(v.suit) ? 'c8-red' : 'c8-black'} ${fresh.some((m) => m.suit) ? 'pop' : ''}" style="${fresh.some((m) => m.suit) ? delay(age, 0.2) : ''}">${suitSvg(v.suit)}<span>${Cap(v.suit)}</span></div>`
    : '<div class="c8-insuit any"><b>★</b><span>Anything goes</span></div>';

  const feed = (v.log || []).slice(-5).reverse()
    .map((m, i) => `<li class="${i === 0 ? 'now' : ''}">${say(m, players)}</li>`).join('');

  el.innerHTML = `<div class="c8-tv"><div class="c8-felt">
    ${chips}
    <div class="c8-middle">
      <div class="c8-piles">
        <div class="c8-ring ${v.dir > 0 ? 'cw' : 'ccw'} ${reversed ? 'spin' : ''}" style="${reversed ? delay(age) : ''}">
          <svg viewBox="0 0 100 100" aria-hidden="true"><circle cx="50" cy="50" r="47"/>${[0, 90, 180, 270].map((a) => `<path d="M50 3 l-3.6 -2.8 M50 3 l-3.6 2.8" transform="rotate(${a} 50 50)"/>`).join('')}</svg>
        </div>
        <div class="c8-deck">${v.deck > 1 ? back('pile behind', '--r:3deg') : ''}${v.deck ? back('pile', '--r:-3deg') : '<div class="c8-card c8-empty"></div>'}<span class="c8-count">${v.deck}</span></div>
        <div class="c8-discard">${under}${topCard}
          ${v.stack ? `<div class="c8-owed" style="${fresh.some((m) => m.kind === 'stack') ? delay(age, 0.3) : ''}">+${v.stack}</div>` : ''}</div>
        ${big ? burst(big, v, players, age) : ''}
      </div>
      <div class="c8-info">
        <div class="c8-tags"><span class="c8-rules">${RULES[v.rules]}</span>${suit}</div>
        <div class="c8-head">${head ? say(head, players) : ''}</div>
        <div class="c8-status ${v.stack ? 'owed' : ''}">${status}</div>
        <div class="c8-dir">${dirTxt} · Draw pile: ${v.deck}</div>
        <ul class="c8-feed">${feed}</ul>
      </div>
    </div>
    <div class="c8-goal">${v.single === false ? `Round ${v.round} · first to ${v.goal}` : 'One round'}${v.until ? ' · draw until it fits' : ''}</div>
  </div></div>`;
}

function seatChip(v, players, pid, { hit, age = 0 }) {
  const s = v.players[pid];
  const on = v.phase === 'play' && v.turn === pid;
  const k = Math.min(s.cards, 12);
  const fan = Array.from({ length: k }, (_, i) => `<i style="--i:${i - (k - 1) / 2}"></i>`).join('');
  let sub = `${s.cards} card${s.cards === 1 ? '' : 's'}`;
  if (v.phase === 'setup') sub = isBot(players, pid) ? 'Bot' : 'Ready';
  else if (on) sub = v.stack ? `owes ${v.stack}…` : v.again ? 'again…' : v.drawing ? 'drew one…' : 'playing…';
  if (v.phase === 'round' || v.phase === 'over') {
    const won = v.result?.winner === pid;
    sub = v.phase === 'round' && s.ready ? 'Ready ✓' : won ? (v.phase === 'over' ? 'Winner!' : 'Won the round') : `${s.cards} card${s.cards === 1 ? '' : 's'} left`;
  }
  const badge = s.last ? '<span class="c8-badge">LAST</span>' : v.exposed === pid ? '<span class="c8-badge forgot">no call!</span>' : '';
  let pop = '';
  if (hit?.n) pop = `<span class="c8-pop ${hit.kind}" style="${delay(age, 0.35)}">+${hit.n}</span>`;
  else if (hit?.skip) pop = `<span class="c8-pop skip" style="${delay(age, 0.3)}">⦸</span>`;
  const score = v.single === false && v.phase !== 'setup' ? `<span class="c8-pts">${s.score}</span>` : '';
  return `<div class="c8-seat ${on ? 'on' : ''} ${hit ? (hit.last ? 'called' : 'hit') : ''}" style="--pc:${colorById(players[pid]?.color).hex}; ${hit ? delay(age, 0.3) : ''}">
    ${face(players, pid)}
    <div class="c8-seat-text"><b><span>${nameOf(players, pid)}</span>${badge}</b><small>${sub}</small></div>
    ${v.phase === 'setup' ? '' : `<div class="c8-fan">${fan}</div>`}${score}${pop}</div>`;
}

function burst(m, v, players, age) {
  const t = m.target ? nameOf(players, m.target) : '';
  const by = nameOf(players, m.by);
  let big, small = '', cls = m.kind;
  switch (m.kind) {
    case 'stack': big = `+${m.n}`; small = `${t}: take ${m.n} or stack`; if (m.card?.s === 'joker') cls += ' joker'; break;
    case 'take': if (m.n < 4) return ''; big = `+${m.n}`; small = `${by} takes ${m.n}`; break;
    case 'wild': big = suitSvg(m.suit); small = `${by} names ${Cap(m.suit)}`; cls += isRed(m.suit) ? ' c8-red' : ' c8-black'; break;
    case 'skip': big = 'Skip!'; small = `${t} sits this one out`; break;
    case 'reverse': big = '⇄'; small = 'The other way round!'; break;
    case 'again': big = '7'; small = `${by} plays again`; break;
    case 'last': big = 'Last card!'; small = by; break;
    case 'catch': big = 'Caught!'; small = `${by} caught ${t} · +${m.n}`; break;
    case 'reshuffle': big = '↻'; small = 'Reshuffled'; break;
    default: return '';
  }
  return `<div class="c8-burst ${cls}" style="${delay(age, 0.15)}"><div class="c8-burst-big">${big}</div><div class="c8-burst-small">${small}</div></div>`;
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
    const shown = h.slice(0, 14).map((c) => card(c, { cls: 'mini' })).join('') + (h.length > 14 ? `<span class="c8-more">+${h.length - 14}</span>` : '');
    return `<div class="c8-hand-row" style="${delay(age, 0.6 + i * 0.12)}">${face(players, p)}<b>${nameOf(players, p)}</b>
      <div class="c8-hand-cards">${shown || '<span class="muted">—</span>'}</div><span class="c8-hand-pts">${handPts(h, v.rules)}</span></div>`;
  }).join('');
  const board = v.single === false
    ? `<div class="c8-board">${[...v.order].sort((a, b) => v.players[b].score - v.players[a].score).map((p) => {
      const sc = v.players[p].score;
      return `<div class="c8-bar" style="--pc:${colorById(players[p]?.color).hex}; --w:${Math.min(100, (sc / v.goal) * 100).toFixed(1)}%">
        <span>${nameOf(players, p)}</span><i></i><b>${sc}</b></div>`;
    }).join('')}<div class="c8-board-goal">First to ${v.goal}</div></div>`
    : '';
  const title = over ? `${winner} wins the game!` : `${winner} wins round ${v.round}!`;
  const waiting = v.order.filter((p) => !v.players[p].ready).map((p) => nameOf(players, p));
  const foot = over ? 'Tap Play again on a phone' : waiting.length ? `Next round when everyone taps Next · waiting for ${waiting.join(', ')}` : 'Dealing…';
  const lead = R.blocked ? '<p class="c8-blocked">Nobody could draw or play: the lowest hand wins.</p>' : '';
  return `<div class="c8-result ${over ? 'over' : ''}">
    <div class="c8-win">
      <div class="c8-win-card ${landed ? 'land' : ''}" style="${landed ? delay(age) : ''}">${R.card ? card(R.card, { cls: 'xl' }) : back('xl')}</div>
      <div><h2>${title}</h2>${lead}<p class="c8-plus">+${R.points} points</p><p class="muted">${foot}</p></div>
    </div>
    <div class="c8-result-body"><div class="c8-hands">${rows}</div>${board}</div>
    ${landed ? `<div class="c8-confetti" style="${delay(age)}">${Array.from({ length: 24 }, (_, i) => `<i style="--x:${(i * 41) % 100}%; --d:${((i * 7) % 10) / 10}s; --c:${['#C8262E', '#1B1B1F', '#D9A520', '#2F6FEB'][i % 4]}"></i>`).join('')}</div>` : ''}
  </div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { wild: null, buzz: null, turn: false, catchKey: null, ended: null, setup: { rules: 'eights', single: false, until: false } };

function renderPhone(el, v, ctx) {
  useGameCss('crazy-eights');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = '<div class="c8-phone"><p class="muted center">Watching this game on the main screen.</p></div>';
    return;
  }

  // Vibrate when you have to draw, when it becomes your turn, and when there is someone to catch.
  if (ui.buzz == null || v.buzz < ui.buzz) ui.buzz = v.buzz;
  if (v.buzz > ui.buzz) { vibrate([120, 60, 220]); sound('alert'); }
  ui.buzz = v.buzz;
  if (v.my_turn && !ui.turn) { vibrate(40); sound('turn'); }
  ui.turn = !!v.my_turn;
  if (v.catch && ui.catchKey !== v.catch) vibrate([30, 40, 30]);
  ui.catchKey = v.catch;
  if (!v.playable?.includes(ui.wild)) ui.wild = null;
  const endKey = v.result ? `${v.round}:${v.result.winner}` : null;
  if (endKey && ui.ended !== endKey && ui.ended !== null) sound(v.result.winner === v.me ? 'win' : 'lose');
  ui.ended = endKey || '';

  const host = el; // el becomes a fresh root below; redraws must start from the original
  const rerender = () => renderPhone(host, v, ctx);
  el = freshRoot(el);

  if (v.phase === 'setup') return setupPhone(el, v, players, send, rerender);
  if (v.phase === 'round' || v.phase === 'over') return resultPhone(el, v, players, send);

  // ---- play
  const top = v.top;
  const lit = new Set(v.playable);
  const up = nameOf(players, v.turn);
  const wild = v.rules === 'eights' ? 'an eight' : 'a jack or joker';
  let title, hint;
  if (v.my_turn && v.stack) {
    title = `Take ${v.stack}, or stack`;
    hint = lit.size ? 'Put a 2 or a joker on it and the next player owes the lot.' : `No 2 or joker to stack: take the ${v.stack} cards.`;
  } else if (v.my_turn && v.drawn != null) {
    const d = v.hand.find((c) => c.id === v.drawn);
    title = `You drew ${d ? esc(cardName(d)) : 'a card'}`;
    hint = 'It fits! Play it, or keep it.';
  } else if (v.my_turn) {
    title = v.again ? 'Play again' : 'Your turn';
    const an = (w) => `${/^[aeiou8]/i.test(w) ? 'an' : 'a'} ${w}`;
    const want = v.suit ? `${an(v.suit.replace(/s$/, ''))}${top.s !== 'joker' ? ` or ${an(String(RANK_NAME[top.r] || top.r))}` : ''}` : 'anything';
    if (!lit.size) hint = v.until && v.drew ? `Still nothing. Keep drawing (${v.drew} so far).` : 'Nothing fits. Draw a card.';
    else hint = `Play ${want}${v.suit ? `, or ${wild}` : ''}`;
  } else {
    title = v.stack ? `${up} owes ${v.stack}…` : `${up} is up`;
    hint = 'Watch the main screen';
  }

  const catchBar = v.catch
    ? `<button class="c8-catch" data-a="catch"><b>Catch ${nameOf(players, v.catch)}!</b><span>No last card called · +2 for them</span></button>` : '';
  const urgent = v.can_last && v.hand.length === 1;

  const handHtml = v.hand.map((c) => {
    const on = lit.has(c.id);
    return card(c, { cls: `${on ? 'lit' : v.my_turn ? 'dim' : ''} ${c.id === v.drawn ? 'drawn' : ''} ${ui.wild === c.id ? 'picked' : ''}`, attrs: `data-card="${c.id}"` });
  }).join('');

  let main;
  if (v.can_take) main = `<button class="btn big primary c8-takebtn" data-a="take">Take ${v.stack}</button>`;
  else if (v.can_keep) main = '<button class="btn big" data-a="keep">Keep it</button>';
  else main = `<button class="btn big ${v.my_turn && !lit.size ? 'primary' : ''}" data-a="draw" ${v.can_draw ? '' : 'disabled'}>Draw</button>`;
  const lastBtn = v.rules === 'pesten'
    ? `<button class="btn big c8-lastbtn ${urgent ? 'urgent' : ''} ${v.called && v.hand.length <= 2 ? 'done' : ''}" data-a="last" ${v.can_last ? '' : 'disabled'}>${v.called && v.hand.length <= 2 ? 'Called ✓' : 'Last card!'}</button>`
    : '';

  const others = v.order.filter((p) => p !== v.me).map((p) => {
    const s = v.players[p];
    return `<span class="c8-mini ${v.turn === p ? 'on' : ''}">${face(players, p)}<b>${s.cards}</b>${s.last ? '<em>LAST</em>' : ''}</span>`;
  }).join('');

  const picker = ui.wild != null ? `<div class="c8-sheet"><div class="c8-sheet-card">
      <h3>Name the next suit</h3>
      <div class="c8-swatches">${SUITS.map((s) => `<button class="c8-sw ${isRed(s) ? 'c8-red' : 'c8-black'}" data-suit="${s}">${suitSvg(s)}<span>${Cap(s)}</span><small>${v.hand.filter((c) => c.s === s && c.id !== ui.wild).length} in hand</small></button>`).join('')}</div>
      <button class="btn ghost" data-a="cancel">Cancel</button></div></div>` : '';

  const suitNow = v.suit ? `${suitChip(v.suit)}${Cap(v.suit)}` : '★ Anything';
  el.innerHTML = `<div class="c8-phone ${v.my_turn ? 'turn' : ''} ${v.my_turn && v.stack ? 'owed' : ''}">
    ${catchBar}
    <div class="c8-ph-top">
      <div class="c8-ph-pile">${card(top, { cls: 'sm' })}${v.stack ? `<span class="c8-ph-owed">+${v.stack}</span>` : ''}</div>
      <div class="c8-ph-text"><h2>${title}</h2><p>${hint}</p><div class="c8-ph-suit">${suitNow}</div></div>
    </div>
    <div class="c8-hand ${v.my_turn ? 'live' : ''}">${handHtml}</div>
    <p class="c8-tip">${v.my_turn && lit.size ? 'Lit cards are playable. Tap one to play it.' : `${v.hand.length} card${v.hand.length === 1 ? '' : 's'} in your hand`}</p>
    <div class="c8-buttons ${lastBtn ? '' : 'one'}">${main}${lastBtn}</div>
    <div class="c8-others">${others}</div>
    ${picker}
  </div>`;

  onTap(el, '.c8-hand.live .c8-card.lit', (c) => {
    const id = +c.dataset.card;
    const cardObj = v.hand.find((x) => x.id === id);
    if (!cardObj) return;
    if (namesSuit(cardObj, v.rules)) { ui.wild = id; rerender(); return; }
    vibrate(12);
    sound('card');
    send({ type: 'play', card: id });
  });
  onTap(el, '[data-suit]', (b) => {
    const id = ui.wild;
    ui.wild = null;
    if (id == null) return;
    vibrate(12);
    sound('card');
    send({ type: 'play', card: id, suit: b.dataset.suit });
  });
  onTap(el, '[data-a]', (b) => {
    if (b.disabled) return;
    const a = b.dataset.a;
    if (a === 'cancel') { ui.wild = null; rerender(); return; }
    send({ type: a });
  });
}

function setupPhone(el, v, players, send, rerender) {
  const S = ui.setup;
  if (!v.choose) {
    el.innerHTML = `<div class="c8-phone"><div class="c8-ph-hero">${card({ id: 1, s: 'hearts', r: 8 }, { cls: 'md' })}<h2>Crazy Eights</h2></div>
      <div class="pill">${nameOf(players, v.chooser)} is choosing the rules</div></div>`;
    return;
  }
  const opt = (key, val, label, sub) => `<button class="c8-opt ${String(S[key]) === val ? 'on' : ''}" data-${key}="${val}"><b>${label}</b>${sub ? `<span>${sub}</span>` : ''}</button>`;
  el.innerHTML = `<div class="c8-phone">
    <div class="c8-cap">Rules</div>
    <div class="c8-opts two">
      ${opt('rules', 'eights', 'Crazy Eights', 'Match suit or rank. Eights are wild.')}
      ${opt('rules', 'pesten', 'Pesten', '2 +2 · Joker +5 (stack them) · 7 again · 8 skip · Ace reverse · Jack wild')}
    </div>
    <div class="c8-cap">Length</div>
    <div class="c8-opts">${opt('single', 'false', `To ${v.goal} points`)}${opt('single', 'true', 'One round')}</div>
    ${S.rules === 'eights' ? `<div class="c8-cap">When nothing fits</div>
    <div class="c8-opts">${opt('until', 'false', 'Draw one')}${opt('until', 'true', 'Draw until it fits')}</div>` : ''}
    <button class="btn primary big" data-a="start">Deal</button>
    <p class="muted small center">${S.rules === 'pesten' ? 'With one card left, tap Last card! before someone catches you.' : 'First out of cards scores what is left in the other hands.'}</p>
  </div>`;
  for (const key of ['rules', 'single', 'until']) {
    onTap(el, `[data-${key}]`, (b) => {
      const raw = b.dataset[key];
      S[key] = key === 'rules' ? raw : raw === 'true';
      rerender();
    });
  }
  onTap(el, '[data-a="start"]', () => send({ type: 'start', rules: S.rules, single: S.single, until: S.rules === 'eights' && S.until }));
}

function resultPhone(el, v, players, send) {
  const R = v.result;
  const won = R?.winner === v.me;
  const mine = v.players[v.me];
  const how = R?.card ? `with ${esc(cardName(R.card))}` : 'with the lowest hand';
  const head = won
    ? `<div class="c8-verdict win">${v.phase === 'over' ? 'You win the game!' : 'You win the round!'}<em>+${R.points}</em></div>`
    : `<div class="c8-verdict">${nameOf(players, R?.winner)} ${v.phase === 'over' ? 'wins the game' : 'wins the round'}<em>${how}</em></div>`;
  const left = v.hand.length && !won ? `<div class="c8-cap">Left in your hand · ${handPts(v.hand, v.rules)} points for ${nameOf(players, R?.winner)}</div>
    <div class="c8-hand small">${v.hand.map((c) => card(c)).join('')}</div>` : '';
  const rows = v.single === false
    ? [...v.order].sort((a, b) => v.players[b].score - v.players[a].score)
      .map((p) => `<div class="${p === v.me ? 'me' : ''}"><span>${face(players, p)}${nameOf(players, p)}</span><b>${v.players[p].score}</b></div>`)
    : v.order.map((p) => {
      const h = R?.hands[p] || [];
      return `<div class="${p === v.me ? 'me' : ''}"><span>${face(players, p)}${nameOf(players, p)}</span>
        <small>${p === R?.winner ? `+${R.points}` : `${h.length} card${h.length === 1 ? '' : 's'} · ${handPts(h, v.rules)} pts`}</small></div>`;
    });
  const scores = `<div class="c8-cap">${v.single === false ? `Scores · first to ${v.goal}` : 'This round'}</div><div class="c8-ph-scores">${rows.join('')}</div>`;
  let foot;
  if (v.can_rematch) foot = `<button class="btn primary big" data-a="rematch">Play again</button>${v.can_rules ? '<button class="btn big" data-a="rules">Change rules</button>' : ''}`;
  else if (v.can_next) foot = '<button class="btn primary big" data-a="next">Next round</button>';
  else foot = `<div class="pill">${mine.ready ? 'Ready · waiting for the others' : 'Watch the main screen'}</div>`;
  el.innerHTML = `<div class="c8-phone">${head}${left}${scores}<div class="c8-foot">${foot}</div></div>`;
  onTap(el, '[data-a]', (b) => send({ type: b.dataset.a }));
}

export default {
  id: 'crazy-eights',
  name: 'Crazy Eights',
  blurb: 'Match suit or rank and shed your hand. Classic Crazy Eights, or Pesten with stacking 2s and jokers.',
  players: [2, 8],
  renderTV,
  renderPhone,
};
