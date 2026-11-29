// Guess Who renderers. The rules live in rust/games/guess-who (wasm).
// TV: the 24 people, whose turn it is, the latest question and its answer,
// how many faces each board has left, the question log and the big reveal.
// Phone: your secret person, your own board to flip, the question picker
// and the final guess.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

// ------------------------------------------------------------------ faces

const SKIN = [
  ['#F8DDCB', '#E3B89C'], ['#EEC3A0', '#D4A07B'], ['#DBA67E', '#BE865F'],
  ['#BF8558', '#A0693F'], ['#946043', '#774830'], ['#64402B', '#4C2F1E'],
];
const HAIR = {
  black: ['#2B2523', '#0E0B0A'], brown: ['#7B4B2A', '#4A2B16'], blonde: ['#EBC56C', '#A9832F'],
  red: ['#C9552D', '#84300F'], white: ['#ECE9E4', '#8F8981'],
};
const BROW = { black: '#231C19', brown: '#4A2B16', blonde: '#A07A30', red: '#8A3517', white: '#9E9790' };
export const TOP = { red: '#D9483D', blue: '#3A71D3', green: '#3A9A5E', yellow: '#EDB52F', purple: '#8A59C9' };
const HAT = { cap: ['#2F5D8A', '#1F4266'], beanie: ['#E0703A', '#B9511F'], beret: ['#3B3F58', '#262938'] };
// Half width, top and bottom of the head.
const HEAD = { oval: [19, 26, 74], round: [21, 28, 72], square: [20, 27, 73] };

/** Hair shapes are drawn twice: a thick outline, then the fill, so
 *  overlapping parts (fringe, spikes, bun) read as one head of hair. */
function hairLayer(shapes, [fill, line]) {
  if (!shapes.length) return '';
  const body = shapes.join('');
  return `<g fill="${line}" stroke="${line}" stroke-width="2.4" stroke-linejoin="round">${body}</g><g fill="${fill}">${body}</g>`;
}

function faceParts(p) {
  const [W, T, B] = HEAD[p.face];
  const L = 50 - W, R = 50 + W;
  const [sk, skd] = SKIN[p.skin];
  const hair = HAIR[p.hair_color];
  const out = [];

  // Shoulders, then hair that falls behind the head.
  out.push(`<path d="M12 112 C12 93 28 85 50 85 C72 85 88 93 88 112 Z" fill="${TOP[p.top]}"/>`);
  out.push(`<path d="M30 92 Q50 84 70 92" stroke="rgba(0,0,0,.14)" stroke-width="2" fill="none"/>`);
  const back = [];
  if (p.hair === 'long') back.push(`<path d="M${L - 3} 48 C${L - 5} ${T - 12} ${R + 5} ${T - 12} ${R + 3} 48 L${R + 7} 91 Q50 98 ${L - 7} 91 Z"/>`);
  if (p.hair === 'curly') {
    const cy = T + 17, r = W + 7;
    back.push(`<ellipse cx="50" cy="${cy}" rx="${r}" ry="${r - 2}"/>`);
    for (let a = 150; a <= 390; a += 20) {
      const t = (a * Math.PI) / 180;
      back.push(`<circle cx="${(50 + Math.cos(t) * r).toFixed(1)}" cy="${(cy + Math.sin(t) * (r - 2)).toFixed(1)}" r="7"/>`);
    }
  }
  if (p.hair === 'bun') back.push(`<circle cx="50" cy="${T - 5}" r="9.5"/>`);
  out.push(hairLayer(back, hair));

  // Neck, ears, head.
  out.push(`<path d="M43 62 V85 L50 93 L57 85 V62 Z" fill="${skd}"/>`);
  out.push(`<ellipse cx="${L}" cy="52" rx="4.3" ry="6.2" fill="${sk}"/><ellipse cx="${R}" cy="52" rx="4.3" ry="6.2" fill="${sk}"/>`);
  out.push(`<ellipse cx="${L + .3}" cy="52.5" rx="1.8" ry="3" fill="${skd}"/><ellipse cx="${R - .3}" cy="52.5" rx="1.8" ry="3" fill="${skd}"/>`);
  out.push(p.face === 'square'
    ? `<rect x="${L}" y="${T}" width="${2 * W}" height="${B - T}" rx="14" fill="${sk}"/>`
    : `<ellipse cx="50" cy="${(T + B) / 2}" rx="${W}" ry="${(B - T) / 2}" fill="${sk}"/>`);
  if (p.hair === 'bald') out.push(`<ellipse cx="43" cy="${T + 7}" rx="6.5" ry="3" fill="#fff" opacity=".3" transform="rotate(-22 43 ${T + 7})"/>`);

  // Hair on top of the head.
  if (p.hair !== 'bald') {
    const front = [];
    if (p.hair === 'spiky') {
      front.push(`<path d="M${L - 1} ${T + 9} L${L + 1} ${T - 9} L${L + 9} ${T} L${48} ${T - 13} L${54} ${T - 1} L${R - 8} ${T - 11} L${R - 2} ${T + 1} L${R + 4} ${T - 5} L${R + 2} ${T + 10} Z"/>`);
    }
    front.push(`<path d="M${L - 2} 54 C${L - 4} ${T - 12} ${R + 4} ${T - 12} ${R + 2} 54 C${R} 44 ${R - 6} 37 52 36 C${L + 8} 36 ${L + 1} 42 ${L - 2} 54 Z"/>`);
    if (p.hair === 'curly') {
      for (let x = L + 1; x <= R - 1; x += 6.5) front.push(`<circle cx="${x.toFixed(1)}" cy="${(T + 10 + Math.abs(x - 50) * .25).toFixed(1)}" r="5.2"/>`);
    }
    out.push(hairLayer(front, hair));
  }

  // Face.
  const brow = BROW[p.hair_color];
  out.push(`<path d="M38 43.5 Q42 40.8 46 42.8 M54 42.8 Q58 40.8 62 43.5" stroke="${brow}" stroke-width="2.4" fill="none" stroke-linecap="round"/>`);
  out.push(`<ellipse cx="42" cy="50" rx="2.5" ry="3" fill="#241B17"/><ellipse cx="58" cy="50" rx="2.5" ry="3" fill="#241B17"/>`);
  out.push(`<circle cx="42.9" cy="48.9" r=".9" fill="#fff"/><circle cx="58.9" cy="48.9" r=".9" fill="#fff"/>`);
  out.push(`<path d="M50 52 Q47 57.5 50.5 58.3" stroke="${skd}" stroke-width="1.9" fill="none" stroke-linecap="round"/>`);
  out.push(`<circle cx="37.5" cy="58" r="3.8" fill="#F0786A" opacity=".2"/><circle cx="62.5" cy="58" r="3.8" fill="#F0786A" opacity=".2"/>`);
  if (p.freckles) {
    out.push(`<g fill="#9A5230" opacity=".8">${[[36, 56], [39.5, 57.6], [36.8, 59.6], [64, 56], [60.5, 57.6], [63.2, 59.6]]
      .map(([x, y]) => `<circle cx="${x}" cy="${y}" r="1.25"/>`).join('')}</g>`);
  }
  if (p.beard) {
    out.push(hairLayer([`<path d="M${L + 1} 50 C${L + 1} ${B + 12} ${R - 1} ${B + 12} ${R - 1} 50 C${R - 3} 58 ${59} 61 50 61 C${41} 61 ${L + 3} 58 ${L + 1} 50 Z"/>`], hair));
  }
  out.push(p.grin
    ? `<path d="M42.6 62.6 Q50 73 57.4 62.6 Z" fill="#4A1714"/><path d="M43.4 63 Q50 65.4 56.6 63 L55.7 64.9 Q50 66.9 44.3 64.9 Z" fill="#fff"/>`
    : `<path d="M44.5 64 Q50 68.4 55.5 64" stroke="#3A1612" stroke-width="2" fill="none" stroke-linecap="round"/>`);
  if (p.moustache) {
    out.push(hairLayer([`<path d="M50 60.4 C46.5 58.4 42 59 40.6 62.8 C44 61.4 47 61.8 50 61.6 C53 61.8 56 61.4 59.4 62.8 C58 59 53.5 58.4 50 60.4 Z"/>`], hair));
  }
  if (p.glasses) {
    const lens = p.glasses === 'round'
      ? '<circle cx="42" cy="50" r="6.3"/><circle cx="58" cy="50" r="6.3"/>'
      : '<rect x="35.2" y="45" width="13" height="10" rx="2.6"/><rect x="51.8" y="45" width="13" height="10" rx="2.6"/>';
    out.push(`<g stroke="#26262F" stroke-width="2" fill="rgba(255,255,255,.22)">${lens}</g>
      <path d="M48.2 49.4 Q50 47.8 51.8 49.4 M35.6 49 L${L} 48 M64.4 49 L${R} 48" stroke="#26262F" stroke-width="2" fill="none" stroke-linecap="round"/>`);
  }
  if (p.earrings) {
    out.push(`<g fill="none" stroke="#E2AE2F" stroke-width="2.1"><circle cx="${L - .5}" cy="61" r="3.3"/><circle cx="${R + .5}" cy="61" r="3.3"/></g>`);
  }
  if (p.hat) {
    const [c1, c2] = HAT[p.hat];
    if (p.hat === 'cap') {
      out.push(`<path d="M${L - 3} ${T + 13} C${L - 3} ${T - 11} ${R + 3} ${T - 11} ${R + 3} ${T + 13} Z" fill="${c1}"/>
        <path d="M50 ${T - 4} V${T + 12}" stroke="${c2}" stroke-width="1.4"/><circle cx="50" cy="${T - 4.5}" r="2.2" fill="${c2}"/>
        <path d="M${L - 6} ${T + 13} Q50 ${T + 7} ${R + 6} ${T + 13} Q${R + 3} ${T + 20} 50 ${T + 19} Q${L - 3} ${T + 20} ${L - 6} ${T + 13} Z" fill="${c2}"/>`);
    } else if (p.hat === 'beanie') {
      out.push(`<path d="M${L - 3} ${T + 14} C${L - 3} ${T - 13} ${R + 3} ${T - 13} ${R + 3} ${T + 14} Z" fill="${c1}"/>
        <rect x="${L - 4}" y="${T + 7}" width="${2 * W + 8}" height="8.5" rx="4" fill="${c2}"/>
        <circle cx="50" cy="${T - 8}" r="5.2" fill="${c2}"/>`);
    } else {
      out.push(`<rect x="46.5" y="${T - 7}" width="2.6" height="5" rx="1.2" fill="${c1}"/>
        <ellipse cx="47" cy="${T + 3}" rx="${W + 7}" ry="7.5" fill="${c1}" transform="rotate(-10 47 ${T + 3})"/>
        <path d="M${L - 4} ${T + 7} Q50 ${T + 11} ${R + 6} ${T + 1}" stroke="${c2}" stroke-width="1.6" fill="none"/>`);
    }
  }
  return out.join('');
}

const faceCache = new Map();
/** One person's portrait as inline SVG (cropped to head and shoulders). */
export function faceSvg(p, cls = '') {
  const key = p.name;
  if (!faceCache.has(key)) faceCache.set(key, faceParts(p));
  return `<svg class="gw-face ${cls}" viewBox="8 12 84 92" aria-hidden="true">${faceCache.get(key)}</svg>`;
}

// ---------------------------------------------------------------- helpers

const GROUPS = [['face', 'Face'], ['hair', 'Hair'], ['colour', 'Hair colour'], ['top', 'Clothes']];
const plural = (n, one, many = one + 's') => `${n} ${n === 1 ? one : many}`;
const nameOf = (players, pid) => esc(players[pid]?.name || '?');
const hexOf = (players, pid) => colorById(players[pid]?.color).hex;
const botMark = (players, pid) => (players[pid]?.bot ? '<span class="gw-bot" title="Bot">🤖</span>' : '');
const hasTrait = (q, i) => ((q.mask >>> i) & 1) === 1;
const swatch = (q) => {
  if (q.group === 'colour') return `<i class="gw-sw" style="--sw:${HAIR[q.id][0]};--swl:${HAIR[q.id][1]}"></i>`;
  if (q.group === 'top') return `<i class="gw-sw" style="--sw:${TOP[q.id.slice(4)]};--swl:${TOP[q.id.slice(4)]}"></i>`;
  return '';
};

/** People still possible for `target` from every answer about them. */
function fits(v, target) {
  const about = v.log.filter((e) => e.target === target);
  return v.cast.map((_, i) => about.every((e) => hasTrait(v.questions[e.q], i) === e.yes));
}

const answerPill = (yes, cls = '') => `<b class="gw-ans ${yes ? 'yes' : 'no'} ${cls}">${yes ? 'Yes' : 'No'}</b>`;

/** The latest event (question or guess) with a sequence number. */
const latestSeq = (v) => Math.max(v.log.at(-1)?.seq || 0, v.guess?.seq || 0);

// -------------------------------------------------------------------- TV

const tv = { guessSeq: null, guessAt: 0, askSeq: null };
const REVEAL_MS = 5200;

function renderTV(el, v, { players }) {
  useGameCss('guess-who');
  const last = v.log.at(-1);
  const freshAsk = last && last.seq !== tv.askSeq && tv.askSeq !== null;
  if (tv.askSeq === null || last?.seq !== tv.askSeq) tv.askSeq = last?.seq ?? 0;
  // The reveal plays once per guess; later redraws continue it where it is.
  if (v.guess && v.guess.seq !== tv.guessSeq) {
    tv.guessSeq = v.guess.seq;
    tv.guessAt = Date.now();
  }
  const sinceGuess = Date.now() - tv.guessAt;
  const revealing = v.guess && sinceGuess < REVEAL_MS;

  const over = v.phase === 'over';
  const turn = v.turn;
  const two = v.order.length === 2;
  const other = (pid) => v.order.find((p) => p !== pid);

  // ----- the banner above the faces
  let banner;
  const showQ = v.phase === 'answered' && last && last.by === turn;
  if (over) {
    const w = v.winner;
    const g = v.guess;
    const why = g
      ? g.correct ? `${nameOf(players, g.by)} found ${nameOf(players, g.target)}: ${esc(v.cast[g.who].name)}.`
        : `${nameOf(players, g.by)} guessed ${esc(v.cast[g.who].name)}, but it was ${esc(v.cast[g.actual].name)}.`
      : '';
    banner = `<div class="gw-banner win" style="--pc:${hexOf(players, w)}">
      <div class="gw-b-main"><b>${nameOf(players, w)}${botMark(players, w)} wins!</b><span>${why}</span></div>
      <div class="gw-b-side">Rematch on any phone</div></div>`;
  } else if (showQ) {
    const q = v.questions[last.q];
    banner = `<div class="gw-banner ask" style="--pc:${hexOf(players, last.by)}">
      <div class="gw-b-main"><span class="gw-kicker">${nameOf(players, last.by)} asks ${two ? '' : `${nameOf(players, last.target)} `}</span>
        <b class="gw-q">${esc(q.text)}</b></div>
      <div class="gw-stamp ${last.yes ? 'yes' : 'no'} ${freshAsk ? 'pop' : ''}">${last.yes ? 'Yes' : 'No'}</div></div>`;
  } else {
    const prev = last ? `<span class="gw-prev">Last: ${nameOf(players, last.by)} asked ${esc(v.questions[last.q].short.toLowerCase())}? ${answerPill(last.yes)}</span>` : '<span class="gw-prev">Ask about what you can see. The game answers truthfully.</span>';
    banner = `<div class="gw-banner" style="--pc:${hexOf(players, turn)}">
      <div class="gw-b-main"><span class="gw-kicker">${nameOf(players, turn)}${botMark(players, turn)}'s turn</span>
        <b class="gw-think">${two ? `Picking a question about ${nameOf(players, other(turn))}'s person…` : 'Picking someone to question…'}</b></div>
      <div class="gw-b-side">${prev}</div></div>`;
  }

  // ----- the 24 people; the asked trait lights up
  const q = showQ ? v.questions[last.q] : null;
  const cards = v.cast.map((p, i) => {
    let cls = 'gw-card';
    if (q) cls += hasTrait(q, i) ? ' lit' : ' dim';
    return `<div class="${cls}" data-i="${i}">${faceSvg(p)}<span class="gw-name">${esc(p.name)}</span></div>`;
  }).join('');

  // ----- players: faces left on their boards
  const seats = v.order.map((pid) => {
    const s = v.players[pid];
    const active = !over && pid === turn;
    const won = over && pid === v.winner;
    const opps = Object.entries(s.left);
    let body;
    if (!s.alive && !over) {
      body = `<div class="gw-out">Out</div>`;
    } else if (opps.length === 1 && two) {
      const [, n] = opps[0];
      body = `<div class="gw-left"><b>${n}</b><span>${n === 1 ? 'face left' : 'faces left'}</span></div>
        <div class="gw-pips">${Array.from({ length: 24 }, (_, i) => `<i class="${i < n ? 'on' : ''}"></i>`).join('')}</div>`;
    } else if (opps.length) {
      body = `<ul class="gw-vs">${opps.map(([t, n]) => `<li><span>${nameOf(players, t)}</span><b>${n}</b></li>`).join('')}</ul>`;
    } else body = '';
    const reveal = s.revealed != null
      ? `<div class="gw-was">${faceSvg(v.cast[s.revealed], 'mini')}<span>was <b>${esc(v.cast[s.revealed].name)}</b></span></div>` : '';
    return `<div class="gw-seat ${active ? 'active' : ''} ${won ? 'won' : ''} ${s.alive || over ? '' : 'gone'}" style="--pc:${hexOf(players, pid)}">
      <div class="gw-seat-head"><i class="gw-dot"></i><span class="gw-pname">${nameOf(players, pid)}${botMark(players, pid)}</span>${active ? '<small>Turn</small>' : won ? '<small>Winner</small>' : ''}</div>
      ${body}${reveal}</div>`;
  }).join('');

  // ----- the log, newest first
  const events = [
    ...v.log.map((e) => ({ seq: e.seq, html: `<li><span class="gw-who" style="--pc:${hexOf(players, e.by)}">${nameOf(players, e.by)}${two ? '' : ` → ${nameOf(players, e.target)}`}</span><span class="gw-lq">${swatch(v.questions[e.q])}${esc(v.questions[e.q].short)}?</span>${answerPill(e.yes)}</li>` })),
    ...v.guesses.map((g) => ({ seq: g.seq, html: `<li class="guess"><span class="gw-who" style="--pc:${hexOf(players, g.by)}">${nameOf(players, g.by)}${two ? '' : ` → ${nameOf(players, g.target)}`}</span><span class="gw-lq">Is it ${esc(v.cast[g.who].name)}?</span><b class="gw-ans ${g.correct ? 'yes' : 'no'}">${g.correct ? 'Right' : 'Wrong'}</b></li>` })),
  ].sort((a, b) => b.seq - a.seq);
  const log = events.length ? events.slice(0, 14).map((e) => e.html).join('') : '<li class="gw-empty">No questions yet</li>';
  const asked = v.log.length;

  el.innerHTML = `<div class="gw-tv ${v.order.length > 4 ? 'many' : ''}">
    <aside class="gw-seats">${seats}</aside>
    <main class="gw-main">${banner}<div class="gw-gallery">${cards}</div></main>
    <aside class="gw-log"><h3>Questions <span>${asked}</span></h3><ul>${log}</ul></aside>
    ${revealing ? revealOverlay(v, players, sinceGuess) : ''}
  </div>`;
  // Take the faded reveal away even when nothing else redraws the main screen.
  clearTimeout(tv.revealTimer);
  if (revealing) {
    const node = el.querySelector('.gw-reveal');
    tv.revealTimer = setTimeout(() => node.remove(), REVEAL_MS - sinceGuess);
  }
}

function revealOverlay(v, players, since) {
  const g = v.guess;
  const guessed = v.cast[g.who];
  const actual = g.actual != null ? v.cast[g.actual] : null;
  const verdict = g.correct ? 'Right!' : 'Wrong!';
  const sub = g.correct
    ? `${nameOf(players, g.target)} was ${esc(guessed.name)}`
    : actual ? `${nameOf(players, g.target)} was ${esc(actual.name)}` : `${nameOf(players, g.by)} is out`;
  const backFace = actual && !g.correct ? actual : guessed;
  return `<div class="gw-reveal ${g.correct ? 'right' : 'wrong'}" style="--delay:-${since}ms;--pc:${hexOf(players, g.by)}">
    <div class="gw-rv-box">
      <div class="gw-rv-ask"><b>${nameOf(players, g.by)}</b> thinks ${nameOf(players, g.target)} is…</div>
      <div class="gw-rv-cards">
        <div class="gw-rv-card guess">${faceSvg(guessed)}<span>${esc(guessed.name)}</span></div>
        <div class="gw-rv-card truth">${actual || g.correct ? `${faceSvg(backFace)}<span>${esc(backFace.name)}</span>` : '<div class="gw-rv-q">?</div><span>Still secret</span>'}</div>
      </div>
      <div class="gw-rv-verdict"><b>${verdict}</b><span>${sub}</span></div>
    </div>
  </div>`;
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = {
  q: null, target: null, tab: null, mode: 'ask', guessing: false, pick: null,
  seenGuess: null, seenAsk: null, turnKey: null, prev: {}, round: 0,
};

function renderPhone(el, v, ctx) {
  useGameCss('guess-who');
  const { send, players } = ctx;
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this round on the main screen.</p>'; return; }
  const me = v.me;
  const mine = v.cast[v.secret];
  const over = v.phase === 'over';
  const myTurn = !over && v.turn === me && v.alive;
  const opps = v.order.filter((p) => p !== me && v.players[p].alive);
  const two = v.order.length === 2;
  const last = v.log.at(-1);

  if (v.round !== ui.round) {
    Object.assign(ui, { q: null, target: null, tab: null, mode: 'ask', guessing: false, pick: null, prev: {}, round: v.round });
  }
  // Buzz: the player a guess knocks out; a short one when your turn starts.
  const g = v.guess;
  if (g && g.seq !== ui.seenGuess) {
    if (ui.seenGuess !== null) {
      const lost = (g.correct && g.target === me) || (!g.correct && g.by === me);
      const won = over && v.winner === me;
      if (lost) vibrate([220, 90, 320]);
      else if (won) sound('win');
    }
    ui.seenGuess = g.seq;
  } else if (!g && ui.seenGuess === null) ui.seenGuess = 0;
  const turnKey = myTurn && v.phase === 'ask' ? `${v.round}:${latestSeq(v)}` : null;
  if (turnKey && turnKey !== ui.turnKey) {
    vibrate(45);
    Object.assign(ui, { q: null, mode: 'ask', guessing: false, pick: null });
  }
  ui.turnKey = turnKey;
  if (last && last.seq !== ui.seenAsk) {
    if (ui.seenAsk !== null && last.target === me && last.by !== me) sound('tick');
    ui.seenAsk = last.seq;
  } else if (!last && ui.seenAsk === null) ui.seenAsk = 0;
  if (!myTurn) ui.guessing = false;

  // Which opponent the board and picker are about.
  if (!opps.includes(ui.tab)) ui.tab = opps[0] || null;
  if (myTurn && v.phase === 'answered' && last?.by === me && ui.lastTabbed !== last.seq) { ui.tab = last.target; ui.lastTabbed = last.seq; }
  if (!opps.includes(ui.target)) ui.target = opps[0] || null;
  const target = ui.tab;

  const root = freshRoot(el);
  const rerender = () => renderPhone(el, v, ctx);
  const tgtSend = (a) => send(two ? a : { ...a, target: ui.tab });

  const strip = `<div class="gw-mine">
    ${faceSvg(mine, 'mine')}
    <div class="gw-mine-text"><span>Your person</span><b>${esc(mine.name)}</b></div>
    ${v.alive || over ? '' : '<span class="gw-tag out">Out</span>'}
  </div>`;

  let head = '', body = '', foot = '';

  if (over) {
    const won = v.winner === me;
    const reveals = v.order.filter((p) => p !== me).map((p) => {
      const r = v.players[p].revealed;
      return r == null ? '' : `<div class="gw-pwas">${faceSvg(v.cast[r], 'mini')}<span>${nameOf(players, p)} was <b>${esc(v.cast[r].name)}</b></span></div>`;
    }).join('');
    head = `<div class="gw-result ${won ? 'won' : 'lost'}"><h2>${won ? 'You win!' : `${nameOf(players, v.winner)} wins`}</h2>
      <p>${g ? guessLine(v, g, players, me) : ''}</p></div>${reveals}`;
    foot = `<button class="btn primary" data-a="rematch">Rematch</button>`;
    root.innerHTML = `<div class="gw-phone">${strip}${head}<div class="gw-foot">${foot}</div></div>`;
    onTap(root, '[data-a="rematch"]', () => send({ type: 'rematch' }));
    return;
  }

  if (!v.alive) {
    head = `<div class="gw-result lost"><h2>You're out</h2><p>${g ? guessLine(v, g, players, me) : ''}</p></div>
      <p class="muted center">The others play on. Watch the main screen.</p>`;
    root.innerHTML = `<div class="gw-phone">${strip}${head}</div>`;
    return;
  }

  const fitting = target ? fits(v, target) : [];
  const board = target ? v.boards[target] : [];
  const up = board.filter((d) => !d).length;
  const canMatch = target && board.some((d, i) => !d && !fitting[i]);

  // ----- choosing a question
  const asking = myTurn && v.phase === 'ask' && !ui.guessing && ui.mode === 'ask';
  if (asking) {
    const askTarget = two ? opps[0] : ui.target;
    head = `<h2 class="gw-ph-title">Your turn</h2>`;
    let picker = '';
    if (!two) {
      picker += `<div class="gw-sub">Ask who?</div><div class="gw-targets">${opps.map((p) => `<button class="gw-tchip ${p === ui.target ? 'on' : ''}" data-t="${esc(p)}" style="--pc:${hexOf(players, p)}"><i></i>${nameOf(players, p)}<small>${v.boards[p].filter((d) => !d).length}</small></button>`).join('')}</div>`;
    }
    if (askTarget) {
      const askedAbout = new Map(v.log.filter((e) => e.target === askTarget).map((e) => [e.q, e.yes]));
      const myBoard = v.boards[askTarget];
      picker += GROUPS.map(([gid, gname]) => `<div class="gw-sub">${gname}</div><div class="gw-chips">${v.questions.map((q, qi) => {
        if (q.group !== gid) return '';
        const done = askedAbout.has(qi);
        return `<button class="gw-chip ${ui.q === q.id ? 'on' : ''} ${done ? 'done' : ''}" data-q="${q.id}" ${done ? 'disabled' : ''}>${swatch(q)}${esc(q.short)}${done ? answerPill(askedAbout.get(qi), 'sm') : ''}</button>`;
      }).join('')}</div>`).join('');
      const sel = v.questions.find((q) => q.id === ui.q);
      let split = '';
      if (sel) {
        const upIdx = myBoard.map((d, i) => (d ? -1 : i)).filter((i) => i >= 0);
        const yes = upIdx.filter((i) => hasTrait(sel, i)).length;
        split = `<p class="gw-split">On your board: <b>${yes}</b> would stay on a yes, <b>${upIdx.length - yes}</b> on a no.</p>`;
      }
      foot = `${split}<button class="btn primary" data-a="ask" ${sel ? '' : 'disabled'}>${sel ? esc(sel.text) : 'Pick a question'}</button>
        <div class="gw-row"><button class="btn" data-a="board">My board · ${up}</button><button class="btn" data-a="guessmode">Make a guess</button></div>`;
    } else {
      foot = `<div class="gw-row"><button class="btn" data-a="board">My boards</button><button class="btn" data-a="guessmode">Make a guess</button></div>`;
    }
    body = `<div class="gw-picker">${picker}</div>`;
  } else {
    // ----- the board (flip faces, or pick your guess)
    if (ui.guessing) {
      head = `<h2 class="gw-ph-title">Who is ${nameOf(players, target)}'s person?</h2><p class="gw-sub2">Tap a face. A wrong guess and you're out.</p>`;
    } else if (myTurn && v.phase === 'answered' && last) {
      head = `<div class="gw-answer ${last.yes ? 'yes' : 'no'}"><span>${esc(v.questions[last.q].text)}</span><b>${last.yes ? 'Yes' : 'No'}</b></div>
        <p class="gw-sub2">${canMatch ? 'Flip down the faces that don’t fit.' : `${plural(up, 'face')} left.`}</p>`;
    } else if (myTurn) {
      head = `<h2 class="gw-ph-title">Your board</h2><p class="gw-sub2">${plural(up, 'face')} left. Tap to flip.</p>`;
    } else {
      const about = last && last.target === me && last.by !== me;
      head = last && v.phase === 'answered' && last.by === v.turn
        ? `<div class="gw-answer small ${last.yes ? 'yes' : 'no'}"><span>${nameOf(players, last.by)} asked${about ? ' about yours' : two ? '' : ` ${nameOf(players, last.target)}`}: ${esc(v.questions[last.q].text)}</span><b>${last.yes ? 'Yes' : 'No'}</b></div>`
        : `<h2 class="gw-ph-title">${nameOf(players, v.turn)} is asking…</h2>`;
      head += `<p class="gw-sub2">${plural(up, 'face')} left on your board. Tap to flip.</p>`;
    }
    let tabs = '';
    if (!two) {
      tabs = `<div class="gw-targets">${opps.map((p) => `<button class="gw-tchip ${p === ui.tab ? 'on' : ''}" data-tab="${esc(p)}" style="--pc:${hexOf(players, p)}"><i></i>${nameOf(players, p)}<small>${v.boards[p].filter((d) => !d).length}</small></button>`).join('')}</div>`;
    }
    const prev = ui.prev[target] || board;
    const cards = v.cast.map((p, i) => {
      const down = board[i];
      const flipped = prev[i] !== down;
      const picked = ui.guessing && ui.pick === i;
      const cls = ['gw-pc', down ? 'down' : 'up', flipped ? 'turn' : '', picked ? 'picked' : '', ui.guessing ? 'pickable' : ''].join(' ');
      return `<button class="${cls}" data-i="${i}" aria-label="${esc(p.name)}">${down
        ? `<span class="gw-back"><span>${esc(p.name)}</span></span>`
        : `${faceSvg(p)}<span class="gw-name">${esc(p.name)}</span>`}</button>`;
    }).join('');
    ui.prev[target] = board.slice();
    body = `${tabs}<div class="gw-board">${cards}</div>`;

    if (ui.guessing) {
      const who = ui.pick != null ? v.cast[ui.pick] : null;
      foot = `<button class="btn primary gw-danger" data-a="guess" ${who ? '' : 'disabled'}>${who ? `Guess ${esc(who.name)}` : 'Tap a face'}</button>
        <button class="btn" data-a="cancel">Cancel</button>`;
    } else if (myTurn && v.phase === 'answered') {
      foot = `${canMatch ? '<button class="btn primary" data-a="match">Flip all that don’t fit</button>' : ''}
        <div class="gw-row"><button class="btn ${canMatch ? '' : 'primary'}" data-a="done">End turn</button><button class="btn" data-a="guessmode">Make a guess</button></div>`;
    } else if (myTurn) {
      foot = `<div class="gw-row"><button class="btn primary" data-a="askmode">Ask a question</button><button class="btn" data-a="guessmode">Make a guess</button></div>`;
    } else {
      foot = `${canMatch ? '<button class="btn" data-a="match">Flip all that don’t fit</button>' : ''}${up < 24 ? '<button class="link gw-reset" data-a="reset">Stand all faces back up</button>' : ''}`;
    }
  }

  root.innerHTML = `<div class="gw-phone">${strip}${head}${body}<div class="gw-foot">${foot}</div></div>`;

  onTap(root, '[data-q]', (b) => { ui.q = b.dataset.q; rerender(); });
  onTap(root, '[data-t]', (b) => { ui.target = b.dataset.t; ui.tab = b.dataset.t; rerender(); });
  onTap(root, '[data-tab]', (b) => { ui.tab = b.dataset.tab; rerender(); });
  onTap(root, '.gw-pc', (b) => {
    const i = +b.dataset.i;
    if (ui.guessing) { ui.pick = i; rerender(); return; }
    tgtSend({ type: 'flip', i });
  });
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'ask' && ui.q) {
      const t = two ? undefined : ui.target;
      send(t ? { type: 'ask', q: ui.q, target: t } : { type: 'ask', q: ui.q });
      if (t) ui.tab = t;
      ui.q = null;
    }
    if (a === 'board') { ui.mode = 'board'; rerender(); }
    if (a === 'askmode') { ui.mode = 'ask'; rerender(); }
    if (a === 'guessmode') { ui.guessing = true; ui.pick = null; if (!two && ui.target) ui.tab = ui.target; rerender(); }
    if (a === 'cancel') { ui.guessing = false; ui.pick = null; rerender(); }
    if (a === 'guess' && ui.pick != null) { tgtSend({ type: 'guess', who: ui.pick }); ui.guessing = false; ui.pick = null; }
    if (a === 'match') tgtSend({ type: 'match' });
    if (a === 'reset') tgtSend({ type: 'reset' });
    if (a === 'done') send({ type: 'done' });
  });
}

function guessLine(v, g, players, me) {
  const by = g.by === me ? 'You' : nameOf(players, g.by);
  const tgt = g.target === me ? 'your person' : `${nameOf(players, g.target)}'s person`;
  const name = esc(v.cast[g.who].name);
  if (g.correct) return `${by} guessed ${tgt}: ${name}. Right!`;
  const actual = g.actual != null ? ` It was ${esc(v.cast[g.actual].name)}.` : '';
  return `${by} guessed ${name} for ${tgt}. Wrong!${actual}`;
}

export default {
  id: 'guess-who',
  name: 'Guess Who',
  blurb: 'Ask yes-or-no questions, flip faces on your phone, and name their secret person.',
  players: [2, 8],
  botDelay: 1400,
  renderTV,
  renderPhone,
};
