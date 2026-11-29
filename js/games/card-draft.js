// Card Draft renderers: a picnic pick-and-pass draft. The rules live in
// rust/games/card-draft (wasm).
// Main screen: everyone's picnic blanket (the cards they have taken this
// round), scores, who has locked in, and the big moment: every new pick
// flips over at once. After each round a score sheet; after three, the
// final table with the Cake bonus.
// Phone: your hand. Tap a card to see what it does for you, lock it in,
// and the rest of the hand passes on. A Basket lets you take two.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

// ------------------------------------------------------------- cards

const CARDS = {
  berry: { name: 'Strawberries', tip: 'Pair = 5', rule: '5 points for each pair.' },
  sandwich: { name: 'Sandwich', tip: 'Set of 3 = 10', rule: '10 points for each set of three.' },
  olive: { name: 'Olives', tip: '1·3·5·8·12·16', rule: 'The more the better: 1, 3, 5, 8, 12 or 16 points for 1 to 6+.' },
  lemonade: { name: 'Lemonade', tip: 'Most 6 · 2nd 3', rule: 'Most Lemonade this round scores 6, second most 3. Ties share.' },
  bun: { name: 'Bun', tip: 'Bread · 2', rule: 'Bread: 2 points. Double on Jam.', val: 2 },
  baguette: { name: 'Baguette', tip: 'Bread · 3', rule: 'Bread: 3 points. Double on Jam.', val: 3 },
  loaf: { name: 'Loaf', tip: 'Bread · 4', rule: 'Bread: 4 points. Double on Jam.', val: 4 },
  jam: { name: 'Jam', tip: 'Next bread ×2', rule: 'Your next Bread goes on the Jam and scores double.' },
  basket: { name: 'Basket', tip: 'Take 2 later', rule: 'On a later pick this round, take two cards at once. The Basket goes back into that hand.' },
  cake: { name: 'Cake', tip: 'Kept · most +8', rule: 'Kept until the end of the game. Most Cake +8, least Cake −4.' },
  melon: { name: 'Watermelon', tip: '1 per kind', rule: '1 point for each different kind of card on your blanket this round.' },
};
const KIND = { berry: 'berry', sandwich: 'sandwich', olive: 'olive', lemonade: 'lemonade', bun: 'bread', baguette: 'bread', loaf: 'bread', jam: 'jam', basket: 'basket', cake: 'cake', melon: 'melon' };
const KIND_ORDER = ['berry', 'sandwich', 'olive', 'lemonade', 'bread', 'jam', 'melon', 'basket', 'cake'];
const GUIDE = ['berry', 'sandwich', 'olive', 'lemonade', 'baguette', 'jam', 'melon', 'basket', 'cake'];
const OLIVES = [0, 1, 3, 5, 8, 12, 16];
const CATS = [
  ['berry', 'Strawberries'], ['sandwich', 'Sandwiches'], ['olive', 'Olives'],
  ['lemonade', 'Lemonade'], ['baguette', 'Bread'], ['melon', 'Watermelon'],
];

// Food art on a 48×48 grid. Fixed colours: cards are printed and look the
// same by day and by night.
const ART = {
  berry: `<path d="M24 15c-9 0-14 5-13 11 1 8 8 15 13 17 5-2 12-9 13-17 1-6-4-11-13-11z" fill="#E0453C"/>
    <path d="M24 15c-9 0-14 5-13 11 .3 2 1 4 2 6 1-8 6-13 11-13z" fill="#F07068" opacity=".6"/>
    <g fill="#FFE7A3"><circle cx="18" cy="24" r="1"/><circle cx="24" cy="22" r="1"/><circle cx="30" cy="24" r="1"/><circle cx="21" cy="30" r="1"/><circle cx="27" cy="30" r="1"/><circle cx="24" cy="36" r="1"/><circle cx="17" cy="31" r="1" /><circle cx="31" cy="31" r="1"/></g>
    <path d="M24 16c-3-4-8-4-10-2 3 0 5 1 6 3-3 0-5 1-6 3 3-1 7-1 10-1 3 0 7 0 10 1-1-2-3-3-6-3 1-2 3-3 6-3-2-2-7-2-10 2z" fill="#3E9A45"/>
    <path d="M24 16V9" stroke="#2F7A36" stroke-width="2" stroke-linecap="round"/>`,
  sandwich: `<path d="M7 34 L24 10 L41 34 Z" fill="#F3D18F" stroke="#C98D3A" stroke-width="2.5" stroke-linejoin="round"/>
    <path d="M10 34 Q16 30 20 34 Q25 29 30 34 Q35 30 39 34" fill="none" stroke="#4CAF50" stroke-width="3.4" stroke-linecap="round"/>
    <path d="M9 37 H39" stroke="#E25B45" stroke-width="3" stroke-linecap="round"/>
    <path d="M8 40 H40" stroke="#C98D3A" stroke-width="3.4" stroke-linecap="round"/>
    <path d="M17 24 L24 14 L31 24" fill="none" stroke="#FFF2CF" stroke-width="2" stroke-linecap="round" opacity=".8"/>`,
  olive: `<path d="M12 40 L36 8" stroke="#B0844A" stroke-width="2.2" stroke-linecap="round"/>
    <ellipse cx="20" cy="30" rx="7.5" ry="10" transform="rotate(-37 20 30)" fill="#6E8B2E"/>
    <ellipse cx="29" cy="18" rx="7" ry="9.5" transform="rotate(-37 29 18)" fill="#86A63A"/>
    <circle cx="20.6" cy="29.4" r="2.6" fill="#D9473E"/><circle cx="29.5" cy="17.6" r="2.4" fill="#D9473E"/>
    <path d="M16 25 q2-3 5-3" stroke="#B9D47A" stroke-width="1.6" fill="none" stroke-linecap="round"/>`,
  lemonade: `<path d="M13 12 H33 L31 41 H15 Z" fill="#FFF3B8" stroke="#D9B640" stroke-width="2.2" stroke-linejoin="round"/>
    <path d="M14 20 H32 L30.6 40 H15.4 Z" fill="#F6D545"/>
    <rect x="18" y="24" width="4" height="4" rx="1" fill="#FFFBE6" opacity=".9" transform="rotate(12 20 26)"/>
    <rect x="24" y="30" width="4" height="4" rx="1" fill="#FFFBE6" opacity=".9" transform="rotate(-10 26 32)"/>
    <path d="M27 6 L22 26" stroke="#E0569B" stroke-width="2.2" stroke-linecap="round"/>
    <circle cx="35" cy="13" r="6" fill="#F2C230" stroke="#D9A21B" stroke-width="1.6"/>
    <path d="M35 8v10M30 13h10M31.5 9.5l7 7M38.5 9.5l-7 7" stroke="#FFF3B8" stroke-width="1"/>`,
  bun: `<path d="M8 32 Q8 15 24 15 Q40 15 40 32 Z" fill="#D98C3F"/>
    <path d="M8 32 H40 Q40 37 35 37 H13 Q8 37 8 32Z" fill="#B96E2A"/>
    <path d="M14 22 Q24 17 34 22" stroke="#F0B46A" stroke-width="2.4" fill="none" stroke-linecap="round"/>
    <g fill="#FFF3D6"><ellipse cx="18" cy="21" rx="1.3" ry=".8"/><ellipse cx="24" cy="19" rx="1.3" ry=".8"/><ellipse cx="30" cy="21" rx="1.3" ry=".8"/><ellipse cx="21" cy="25" rx="1.3" ry=".8"/><ellipse cx="27" cy="25" rx="1.3" ry=".8"/></g>`,
  baguette: `<rect x="3" y="18" width="42" height="13" rx="6.5" transform="rotate(-30 24 24)" fill="#D9963F"/>
    <path d="M13 31 l4-4 M19 27 l4-4 M25 23 l4-4 M31 19 l4-4" stroke="#F6D29A" stroke-width="2.6" stroke-linecap="round" transform="translate(-1 1)"/>
    <rect x="3" y="18" width="42" height="13" rx="6.5" transform="rotate(-30 24 24)" fill="none" stroke="#A9682A" stroke-width="1.6"/>`,
  loaf: `<path d="M8 24 Q8 12 24 12 Q40 12 40 24 V38 H8 Z" fill="#C57A36"/>
    <path d="M11 24 Q11 15 24 15 Q37 15 37 24 V36 H11 Z" fill="#F1D3A2"/>
    <path d="M16 22 Q24 19 32 22" stroke="#E3B77C" stroke-width="2" fill="none" stroke-linecap="round"/>
    <path d="M16 28 Q24 25 32 28" stroke="#E3B77C" stroke-width="2" fill="none" stroke-linecap="round"/>`,
  jam: `<rect x="13" y="8" width="22" height="7" rx="2" fill="#E9E1D3" stroke="#B9AE9A" stroke-width="1.4"/>
    <path d="M12 14 h24 l-2 4 v18 q0 5-5 5 h-10 q-5 0-5-5 V18 Z" fill="#9C2F5E"/>
    <path d="M15 19 h6 v16 q-4 0-5-3 Z" fill="#C2457E" opacity=".6"/>
    <rect x="16" y="23" width="16" height="10" rx="2" fill="#FFF8EC"/>
    <path d="M21 28 q3-4 6 0 q-3 4-6 0z" fill="#E0453C"/>
    <path d="M13 10 l2 -3 l2 3 l2 -3 l2 3 l2 -3 l2 3 l2 -3 l2 3 l2 -3 l2 3" stroke="#E0453C" stroke-width="1.6" fill="none"/>`,
  basket: `<path d="M13 21 Q13 7 24 7 Q35 7 35 21" fill="none" stroke="#8A5A2B" stroke-width="3.2" stroke-linecap="round"/>
    <path d="M6 21 H42 L37 40 H11 Z" fill="#C98D4A"/>
    <path d="M6 21 H42 V25 H6Z" fill="#A86E33"/>
    <g stroke="#8A5A2B" stroke-width="1.6"><path d="M9 30 H39"/><path d="M10 35 H38"/><path d="M16 25 L17 40"/><path d="M24 25 V40"/><path d="M32 25 L31 40"/></g>
    <path d="M10 21 l6-6 h16 l6 6" fill="#E0453C"/><path d="M14 17h20" stroke="#FFF8EC" stroke-width="2" stroke-dasharray="3 3"/>`,
  cake: `<path d="M6 34 L36 22 L42 30 V40 H6 Z" fill="#FFF0E0"/>
    <path d="M6 34 L36 22 L42 30 L12 42 Z" fill="#F4A9C4"/>
    <path d="M6 34 H42 V40 H6 Z" fill="#E8D2B6"/>
    <path d="M6 37 H42" stroke="#E0569B" stroke-width="2.4"/>
    <path d="M7 34 Q14 29 20 32 Q27 26 36 23" stroke="#FFFFFF" stroke-width="3" fill="none" stroke-linecap="round"/>
    <circle cx="31" cy="20" r="4" fill="#D93A2B"/><path d="M31 16 q1-5 5-6" stroke="#3E9A45" stroke-width="1.6" fill="none"/>`,
  melon: `<path d="M5 18 A19 19 0 0 0 43 18 Z" fill="#3E9A45"/>
    <path d="M8 18 A16 16 0 0 0 40 18 Z" fill="#E9F5D8"/>
    <path d="M10 18 A14 14 0 0 0 38 18 Z" fill="#EE4D5B"/>
    <g fill="#2B1B17"><ellipse cx="17" cy="23" rx="1.1" ry="1.8"/><ellipse cx="24" cy="27" rx="1.1" ry="1.8"/><ellipse cx="31" cy="23" rx="1.1" ry="1.8"/><ellipse cx="20" cy="30" rx="1" ry="1.6"/><ellipse cx="28" cy="30" rx="1" ry="1.6"/></g>`,
};
const art = (c) => `<svg class="cd-art" viewBox="0 0 48 48" aria-hidden="true">${ART[c] || ''}</svg>`;

/** One face-up card. opts: cls, boost (Bread on Jam / used Jam), attrs, flip (ms since it flipped). */
function card(c, { cls = '', boost = false, attrs = '', flip = null, tip = false } = {}) {
  const info = CARDS[c] || {};
  const val = info.val ? `<span class="cd-val">${info.val}</span>` : '';
  const tag = boost && KIND[c] === 'bread' ? '<span class="cd-x2">×2</span>' : '';
  const face = `<span class="cd-face">${art(c)}<b class="cd-nm">${esc(info.name)}</b>${tip ? `<small class="cd-tip">${esc(info.tip)}</small>` : ''}${val}${tag}</span>`;
  const used = boost && c === 'jam' ? 'used' : '';
  if (flip == null) return `<div class="cd-card cd-c-${KIND[c]} ${used} ${cls}" ${attrs} aria-label="${esc(info.name)}">${face}</div>`;
  return `<div class="cd-card cd-c-${KIND[c]} ${used} flip ${cls}" style="--d:${-Math.round(flip)}ms" ${attrs} aria-label="${esc(info.name)}">
    <span class="cd-in"><span class="cd-front">${face}</span><span class="cd-back"></span></span></div>`;
}
const back = (cls = '', style = '') => `<div class="cd-card cd-backcard ${cls}" style="${style}"><span class="cd-back"></span></div>`;

/** Groups a blanket by kind: [{ kind, items: [{ card, boost, i }] }]. */
function groups(tableau) {
  const by = {};
  tableau.forEach((p, i) => (by[KIND[p.card]] ||= []).push({ ...p, i }));
  return KIND_ORDER.filter((k) => by[k]).map((k) => ({ kind: k, items: by[k] }));
}

/** What a group scores on its own right now ('' for none). */
function groupPts(kind, items, tableau) {
  const c = items.length;
  if (kind === 'berry') return c < 2 ? '1/2' : `${Math.floor(c / 2) * 5}`;
  if (kind === 'sandwich') return c < 3 ? `${c}/3` : `${Math.floor(c / 3) * 10}${c % 3 ? ` + ${c % 3}/3` : ''}`;
  if (kind === 'olive') return `${OLIVES[Math.min(c, 6)]}`;
  if (kind === 'bread') return `${items.reduce((a, p) => a + CARDS[p.card].val * (p.boost ? 2 : 1), 0)}`;
  if (kind === 'melon') return `${c * groups(tableau).length}`;
  if (kind === 'lemonade') return `${c} 🍋`;
  return '';
}

function blanketCards(tableau, fresh, flipAt) {
  return groups(tableau).map(({ kind, items }) => `<div class="cd-grp" style="--k:${items.length}">
      <div class="cd-stack">${items.map((p) => card(p.card, { boost: p.boost, flip: fresh.has(p.i) ? flipAt : null, cls: 'sm' })).join('')}</div>
      <span class="cd-gpts">${groupPts(kind, items, tableau)}</span>
    </div>`).join('');
}

// ---------------------------------------------------------------- helpers

function helpers(players) {
  const p = (pid) => players[pid] || {};
  const name = (pid) => esc(p(pid).name || '?');
  const color = (pid) => colorById(p(pid).color).hex;
  const bot = (pid) => (p(pid).bot ? '<span class="cd-bot" title="Bot">🤖</span>' : '');
  return { name, color, bot };
}

/** Picks already made this round. */
const done = (v) => (v.phase === 'pick' ? v.pick - 1 : v.picks);
/** The reveal that produced the blankets as they are now, if any. */
const freshReveal = (v) => (v.last && v.last.round === v.round && v.last.pick === done(v) && done(v) > 0 ? v.last : null);

// ms after a reveal.
const FLIP = 900; // all new cards turn over
const SHEET_AT = 1700; // the round's score sheet comes up
const SHEET_HOLD = 6500; // at an all-bot table a round's sheet stays this long while play moves on

// -------------------------------------------------------------------- TV

const tv = { seq: null, at: 0, res: null, resAt: 0, timer: null, args: null, lockAt: new Map() };

/** The face-down card's landing plays once per lock-in, not on every render. */
function lockStyle(v, i) {
  const k = `${v.game}:${v.round}:${v.pick}:${i}`;
  if (!tv.lockAt.has(k)) tv.lockAt.set(k, Date.now());
  if (tv.lockAt.size > 40) tv.lockAt.delete(tv.lockAt.keys().next().value);
  return `animation-delay:${-(Date.now() - tv.lockAt.get(k))}ms`;
}

function renderTV(el, v, ctx) {
  useGameCss('card-draft');
  tv.args = [el, v, ctx];
  const now = Date.now();
  const first = tv.seq === null;
  if (v.seq !== tv.seq) {
    tv.seq = v.seq; tv.at = first ? 0 : now;
    if (!first && v.seq > 0) sound('card');
  }
  const nres = v.results.length + v.game * 10;
  if (nres !== tv.res) {
    tv.resAt = tv.res === null ? 0 : now;
    tv.res = nres;
  }
  const since = now - tv.at;
  const H = helpers(ctx.players);
  const fr = freshReveal(v);

  // The score sheet: while the round is scored, and a little longer when play moves on.
  let sheet = '';
  const resAge = now - tv.resAt;
  // People move on with Next round; a table of bots gets a moment to read it.
  const allBots = v.order.every((pid) => ctx.players[pid]?.bot);
  // Its fade-in is timed from the last reveal, so re-renders never replay it.
  if (v.phase === 'over') sheet = finalSheet(v, H, SHEET_AT - since);
  else if (v.phase === 'scored') sheet = roundSheet(v, v.results[v.results.length - 1], H, SHEET_AT - since, true);
  else if (allBots && v.results.length && resAge < SHEET_HOLD) sheet = roundSheet(v, v.results[v.results.length - 1], H, -10000, false);

  const n = v.order.length;
  const guide = n <= 4 ? `<aside class="cd-guide"><h3>On the menu</h3>${GUIDE.map((c) => `<div class="cd-gl">${card(c, { cls: 'xs' })}<span><b>${esc(KIND[c] === 'bread' ? 'Bread' : CARDS[c].name)}</b>${esc(KIND[c] === 'bread' ? 'Bun 2, Baguette 3, Loaf 4. Double on Jam.' : CARDS[c].rule)}</span></div>`).join('')}</aside>` : '';
  el.innerHTML = `<div class="cd-tv cd-n${n} ${n >= 5 ? 'two' : ''}">
    ${topBar(v, H, fr && since < FLIP + 600)}
    <div class="cd-main">
      <div class="cd-blankets">${v.seats.map((s, i) => blanket(v, s, i, fr, since, H)).join('')}</div>
      ${guide}
    </div>
    ${sheet}
  </div>`;

  clearTimeout(tv.timer);
  const steps = [FLIP + 650, SHEET_AT].map((t) => t - since).concat(allBots && v.results.length ? [SHEET_HOLD - resAge] : []).filter((t) => t > 0);
  if (steps.length) tv.timer = setTimeout(() => { if (tv.args?.[0].isConnected) renderTV(...tv.args); }, Math.min(...steps) + 30);
}

function topBar(v, H, revealing) {
  const n = v.order.length;
  const arrow = v.dir === 'left' ? '→' : '←';
  let left, right;
  if (v.phase === 'over') {
    left = `<b>Final scores</b> · ${v.rounds} rounds played`;
    right = '';
  } else if (v.phase === 'scored') {
    left = `<b>Round ${v.round} of ${v.rounds}</b> · scored`;
    const ready = v.seats.filter((s) => s.ready).length;
    right = `<span class="cd-pill">${ready} / ${n} ready for round ${v.round + 1}</span>`;
  } else {
    left = `<b>Round ${v.round} of ${v.rounds}</b> · Pick ${v.pick} of ${v.picks} · <span class="cd-dir">hands pass ${v.dir} ${arrow}</span>`;
    right = revealing && !v.locked
      ? '<span class="cd-pill hot">Reveal!</span>'
      : `<span class="cd-pill ${v.locked === n ? 'hot' : ''}">${v.locked} / ${n} locked in</span>`;
  }
  return `<div class="cd-top"><span>${left}</span>${right}</div>`;
}

function blanket(v, s, i, fr, since, H) {
  const pid = s.pid;
  const fresh = new Set();
  if (fr && since < FLIP + 600) {
    const k = fr.cards[i].length;
    for (let j = s.tableau.length - k; j < s.tableau.length; j++) fresh.add(j);
  }
  let status;
  if (v.phase === 'pick') status = s.locked ? '<span class="cd-st on">🔒 Locked in</span>' : '<span class="cd-st">Choosing…</span>';
  else if (v.phase === 'scored') status = s.ready ? '<span class="cd-st on">✓ Ready</span>' : '<span class="cd-st">Looking at scores</span>';
  else status = v.fin?.winners.includes(i) ? '<span class="cd-st win">🏆 Winner</span>' : '';
  const basketed = fr && fresh.size && fr.basket[i] ? '<span class="cd-st bk">🧺 took two</span>' : '';
  // The pick being made: a face-down card once locked in.
  const slot = v.phase === 'pick'
    ? (s.locked ? back('sm cd-slot locked', lockStyle(v, i)) : '<div class="cd-card sm cd-slot empty"><span>?</span></div>')
    : '';
  const cakes = s.cakes ? `<span class="cd-cakes" title="Cake kept">${art('cake')}×${s.cakes}</span>` : '';
  const empty = !s.tableau.length ? `<span class="cd-none">${v.phase === 'pick' ? 'Nothing on the blanket yet' : ''}</span>` : '';
  return `<section class="cd-blanket ${s.locked && v.phase === 'pick' ? 'is-locked' : ''}" style="--pc:${H.color(pid)}">
    <div class="cd-who">
      <div class="cd-name"><i></i><b>${H.name(pid)}</b>${H.bot(pid)}</div>
      <div class="cd-score"><b>${s.total}</b><span>${v.phase === 'pick' || s.live ? `+${s.live} this round` : 'points'}</span></div>
      <div class="cd-meta">${status}${basketed}${cakes}</div>
    </div>
    <div class="cd-cards">${slot}${blanketCards(s.tableau, fresh, since)}${empty}</div>
  </section>`;
}

function catHead() {
  return CATS.map(([c, label]) => `<th title="${label}">${art(c)}</th>`).join('');
}

function roundSheet(v, r, H, delay, live) {
  if (!r) return '';
  const rows = v.order.map((pid, i) => ({ pid, i, t: r.total[i] })).sort((a, b) => b.t - a.t);
  const best = rows[0].t;
  const body = rows.map(({ pid, i, t }) => `<tr style="--pc:${H.color(pid)}" class="${t === best && t > 0 ? 'top' : ''}">
      <td class="cd-tn"><i></i>${H.name(pid)}${H.bot(pid)}</td>
      ${r.cats[i].map((x) => `<td class="${x ? '' : 'z'}">${x || '·'}</td>`).join('')}
      <td class="cd-tr">+${t}</td><td class="cd-tt">${runningTotal(v, i, r.round)}</td>
    </tr>`).join('');
  const foot = live ? `<p class="cd-sheet-foot">Tap <b>Next round</b> on your phone. Round ${r.round + 1} passes ${r.round + 1 === 2 ? 'right ←' : 'left →'}.</p>` : '';
  return `<div class="cd-sheet-wrap" style="--d:${Math.round(delay)}ms"><div class="cd-sheet">
    <div class="cd-kicker">Round ${r.round} of ${v.rounds}</div>
    <h2>Round ${r.round} scores</h2>
    <table class="cd-tbl"><thead><tr><th></th>${catHead()}<th>Round</th><th>Total</th></tr></thead><tbody>${body}</tbody></table>
    ${foot}
  </div></div>`;
}

/** A seat's total after round `upto`. */
function runningTotal(v, i, upto) {
  return v.results.filter((r) => r.round <= upto).reduce((a, r) => a + r.total[i], 0);
}

function finalSheet(v, H, delay) {
  const f = v.fin;
  if (!f) return '';
  const rows = v.order.map((pid, i) => ({ pid, i, t: v.seats[i].total })).sort((a, b) => b.t - a.t || v.seats[b.i].cakes - v.seats[a.i].cakes);
  const winners = f.winners.map((i) => v.order[i]);
  const head = winners.length === 1
    ? `<b style="color:${H.color(winners[0])}">${H.name(winners[0])}</b>${H.bot(winners[0])} wins the picnic!`
    : `${winners.map((p) => `<b style="color:${H.color(p)}">${H.name(p)}</b>`).join(' and ')} share the win!`;
  const body = rows.map(({ pid, i, t }, k) => `<tr style="--pc:${H.color(pid)}" class="${f.winners.includes(i) ? 'top' : ''}">
      <td class="cd-rank">${k + 1}</td>
      <td class="cd-tn"><i></i>${H.name(pid)}${H.bot(pid)}</td>
      ${v.results.map((r) => `<td>${r.total[i]}</td>`).join('')}
      <td class="${f.cake[i] > 0 ? 'pos' : f.cake[i] < 0 ? 'neg' : 'z'}">${f.cake[i] > 0 ? '+' : ''}${f.cake[i] || '·'} <small>(${v.seats[i].cakes})</small></td>
      <td class="cd-tt">${t}</td>
    </tr>`).join('');
  const bits = Array.from({ length: 24 }, (_, k) => `<i style="--x:${(k * 41) % 100}%;--dl:${((k * 0.31) % 2.4).toFixed(2)}s;--c:${['#E0453C', '#F2C230', '#3E9A45', '#E0569B', '#2F6FEB', '#E8742A'][k % 6]}"></i>`).join('');
  return `<div class="cd-sheet-wrap over" style="--d:${Math.round(delay)}ms"><div class="cd-sheet">
    <div class="cd-confetti">${bits}</div>
    <div class="cd-kicker">Game over</div>
    <h2>${head}</h2>
    <table class="cd-tbl"><thead><tr><th></th><th></th>${v.results.map((r) => `<th>Round ${r.round}</th>`).join('')}<th>${art('cake')} Cake</th><th>Total</th></tr></thead><tbody>${body}</tbody></table>
    <p class="cd-sheet-foot">Most Cake +8, least −4. Tap <b>Play again</b> on any phone for a new game.</p>
  </div></div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ph = { key: null, sel: [], two: false, sent: false, seq: null, slideSeq: null, slideAt: 0, res: null, over: null, args: null };

function renderPhone(el, v, ctx) {
  useGameCss('card-draft');
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching the picnic on the main screen.</p>'; return; }
  ph.args = [el, v, ctx];
  const H = helpers(ctx.players);
  const { send } = ctx;
  const key = `${v.game}:${v.round}:${v.pick}:${v.phase}`;
  if (key !== ph.key) {
    ph.key = key; ph.sel = []; ph.two = false; ph.sent = false;
  }
  // A new hand arrived: buzz once and slide it in from the passing side.
  if (v.seq !== ph.seq) {
    const first = ph.seq === null;
    ph.seq = v.seq;
    if (!first && v.phase === 'pick') { vibrate(30); ph.slideSeq = v.seq; ph.slideAt = Date.now(); }
  }
  const nres = `${v.game}:${v.results.length}`;
  if (nres !== ph.res) {
    const first = ph.res === null;
    ph.res = nres;
    if (!first && v.results.length && v.phase !== 'pick') vibrate(v.phase === 'over' ? [80, 60, 80, 60, 300] : [60, 50, 120]);
  }
  const root = freshRoot(el);
  let html;
  if (v.phase === 'pick') html = phonePick(v, H);
  else if (v.phase === 'scored') html = phoneScored(v, H);
  else html = phoneOver(v, H);
  root.innerHTML = `<div class="cd-phone">${html}</div>`;

  onTap(root, '[data-card]', (b) => {
    if (v.chosen || ph.sent) return;
    const i = +b.dataset.card;
    const at = ph.sel.indexOf(i);
    if (at >= 0) ph.sel.splice(at, 1);
    else if (ph.two && v.can_basket) { ph.sel.push(i); if (ph.sel.length > 2) ph.sel.shift(); }
    else ph.sel = [i];
    vibrate(10, { silent: true });
    renderPhone(...ph.args);
  });
  onTap(root, '[data-two]', () => {
    ph.two = !ph.two;
    if (!ph.two) ph.sel = ph.sel.slice(0, 1);
    renderPhone(...ph.args);
  });
  onTap(root, '[data-lock]', () => {
    if (v.chosen || ph.sent || !ph.sel.length) return;
    if (ph.two && ph.sel.length < 2) return;
    ph.sent = true;
    const [card, second] = ph.sel;
    send(second == null ? { type: 'pick', card } : { type: 'pick', card, second });
    sound('card');
    renderPhone(...ph.args);
  });
  onTap(root, '[data-a]', (b) => send({ type: b.dataset.a }));
}

/** What taking `c` does for this blanket right now, in words. */
function gain(c, v) {
  const t = v.seats[v.seat].tableau;
  const n = (k) => t.filter((p) => KIND[p.card] === k).length;
  const kinds = new Set(t.map((p) => KIND[p.card]));
  const melons = n('melon');
  let s;
  switch (KIND[c]) {
    case 'berry': s = n('berry') % 2 ? '+5 now: completes a pair' : 'Needs a second one for 5 points'; break;
    case 'sandwich': {
      const m = n('sandwich') % 3;
      s = m === 2 ? '+10 now: completes a set of three' : `${m + 1} of 3 for a 10-point set`; break;
    }
    case 'olive': { const k = Math.min(n('olive'), 6); s = `+${OLIVES[Math.min(k + 1, 6)] - OLIVES[k]} now (olive ${k + 1})`; break; }
    case 'lemonade': s = `You would have ${n('lemonade') + 1} Lemonade`; break;
    case 'bread': {
      const jam = t.some((p) => p.card === 'jam' && !p.boost);
      s = jam ? `+${CARDS[c].val * 2} now: it goes on your Jam` : `+${CARDS[c].val} now`; break;
    }
    case 'jam': s = 'Your next Bread scores double'; break;
    case 'basket': s = v.hand_size > 2 ? 'Take two cards on a later pick' : 'Too late in the round to use'; break;
    case 'cake': s = `Kept for the end: you would have ${v.seats[v.seat].cakes + n('cake') + 1}`; break;
    case 'melon': s = `+${kinds.size + (melons ? 0 : 1)} now, more for each new kind`; break;
    default: s = '';
  }
  if (melons && !kinds.has(KIND[c]) && KIND[c] !== 'melon') s += ` · +${melons} for your Watermelon`;
  return s;
}

function phonePick(v, H) {
  const chosen = v.chosen || (ph.sent ? ph.sel : null);
  const n = v.order.length;
  const waiting = n - v.locked;
  // The slide-in is timed from the hand's arrival, so a re-render does not replay it.
  const slideAge = Date.now() - ph.slideAt;
  const slide = ph.slideSeq === v.seq && slideAge < 700 ? `slide-${v.dir}" style="--sd:${-slideAge}ms` : '';
  const hand = v.hand.map((c, i) => {
    const on = (chosen || ph.sel).includes(i);
    const cls = `lg ${on ? 'on' : ''} ${chosen && !on ? 'off' : ''}`;
    return `<button class="cd-pick" data-card="${i}" ${chosen ? 'disabled' : ''} aria-pressed="${on}">${card(c, { cls, tip: true })}</button>`;
  }).join('');
  let head, detail = '', foot = '';
  const sel = ph.sel.map((i) => v.hand[i]);
  if (chosen) {
    const names = chosen.map((i) => CARDS[v.hand[i]].name).join(' + ');
    head = `<h2>Locked in: ${esc(names)}</h2><p class="cd-sub">${waiting ? `Waiting for ${waiting} more… then it flips on the main screen.` : 'Everyone is in. Look at the main screen!'}</p>`;
  } else {
    head = `<h2>${ph.two ? 'Choose two cards' : 'Choose one, pass the rest'}</h2>
      <p class="cd-sub">The rest of the hand goes ${v.dir} to <b style="color:${H.color(v.pass_to)}">${H.name(v.pass_to)}</b>.</p>`;
    if (sel.length) {
      const c = sel[sel.length - 1];
      detail = `<div class="cd-detail">${card(c, { cls: 'xs' })}<div><b>${esc(CARDS[c].name)}</b><span>${esc(CARDS[c].rule)}</span><em>${esc(gain(c, v))}</em></div></div>`;
    } else {
      detail = '<div class="cd-detail empty">Tap a card to see what it does for you.</div>';
    }
    const two = v.can_basket
      ? `<button class="cd-two ${ph.two ? 'on' : ''}" data-two>${art('basket')}<span><b>Use your Basket</b><small>${ph.two ? 'On: take two cards this pick' : 'Take two cards this pick'}</small></span><i>${ph.two ? 'On' : 'Off'}</i></button>`
      : '';
    const ready = ph.sel.length && (!ph.two || ph.sel.length === 2);
    const label = !ph.sel.length ? 'Pick a card' : ph.two && ph.sel.length < 2 ? 'Pick a second card' : `Lock in ${sel.map((c) => CARDS[c].name).join(' + ')}`;
    foot = `${two}<button class="btn primary cd-lock" data-lock ${ready ? '' : 'disabled'}>${esc(label)}</button>`;
  }
  const me = v.seats[v.seat];
  return `<div class="cd-ph-top"><span>Round ${v.round} of ${v.rounds} · Pick ${v.pick} of ${v.picks}</span>${head}</div>
    <div class="cd-hand ${slide}">${hand}</div>
    ${detail}
    ${foot ? `<div class="cd-ph-foot">${foot}</div>` : ''}
    ${myBlanket(v, me)}`;
}

function myBlanket(v, me) {
  const cards = groups(me.tableau).map(({ kind, items }) => `<div class="cd-grp" style="--k:${items.length}">
      <div class="cd-stack">${items.map((p) => card(p.card, { boost: p.boost, cls: 'sm' })).join('')}</div>
      <span class="cd-gpts">${groupPts(kind, items, me.tableau)}</span></div>`).join('');
  return `<div class="cd-mine">
    <div class="cd-mine-h"><b>Your blanket</b><span>+${me.live} this round · ${me.total} total${me.cakes ? ` · ${me.cakes} Cake kept` : ''}</span></div>
    <div class="cd-cards">${cards || '<span class="cd-none">Nothing yet. Your picks land here.</span>'}</div>
  </div>`;
}

function breakdown(v, cats) {
  return `<div class="cd-break">${CATS.map(([c, label], k) => `<div class="${cats[k] ? '' : 'z'}">${art(c)}<span>${label}</span><b>${cats[k]}</b></div>`).join('')}</div>`;
}

function rankOf(v, i, score) {
  const better = score.filter((x, j) => j !== i && x > score[i]).length;
  const tied = score.filter((x, j) => j !== i && x === score[i]).length;
  const ord = ['1st', '2nd', '3rd', '4th', '5th', '6th', '7th', '8th'][better];
  return tied ? `tied ${ord}` : ord;
}

function phoneScored(v, H) {
  const r = v.results[v.results.length - 1];
  const i = v.seat;
  const me = v.seats[i];
  const total = v.seats.map((s) => s.total);
  const btn = me.ready
    ? `<p class="cd-sub center">Waiting for ${v.seats.filter((s) => !s.ready).map((s) => H.name(s.pid)).join(', ')}…</p>`
    : `<button class="btn primary cd-lock" data-a="ready">Next round</button>`;
  return `<div class="cd-ph-top"><span>Round ${r.round} of ${v.rounds} scored</span>
      <h2>+${r.total[i]} this round</h2>
      <p class="cd-sub">${me.total} points in total, ${rankOf(v, i, total)} of ${v.order.length}. Round ${r.round + 1} passes ${r.round + 1 === 2 ? 'right' : 'left'}.</p></div>
    ${breakdown(v, r.cats[i])}
    ${r.cakes[i] ? `<p class="cd-sub">${art('cake')} ${r.cakes[i]} Cake put away for the end of the game.</p>` : ''}
    <div class="cd-ph-foot">${btn}</div>`;
}

function phoneOver(v, H) {
  const f = v.fin;
  const i = v.seat;
  const won = f.winners.includes(i);
  const total = v.seats.map((s) => s.total);
  const cake = f.cake[i];
  const winners = f.winners.map((k) => H.name(v.order[k])).join(' and ');
  return `<div class="cd-ph-over ${won ? 'me' : ''}">
      ${art('basket')}
      <h2>${won ? (f.winners.length > 1 ? 'You share the win!' : 'You win the picnic!') : `${winners} ${f.winners.length > 1 ? 'share the win' : 'wins'}`}</h2>
      <p class="cd-sub">${v.seats[i].total} points, ${rankOf(v, i, total)} of ${v.order.length}.</p>
      <div class="cd-rounds">${v.results.map((r) => `<span>Round ${r.round}<b>${r.total[i]}</b></span>`).join('')}<span>Cake (${v.seats[i].cakes})<b>${cake > 0 ? '+' : ''}${cake}</b></span></div>
    </div>
    <div class="cd-ph-foot"><button class="btn primary cd-lock" data-a="again">Play again</button></div>`;
}

export default {
  id: 'card-draft',
  name: 'Card Draft',
  blurb: 'Pick a card, pass the rest. Build the best picnic in three rounds.',
  players: [2, 8],
  botDelay: 800,
  renderTV,
  renderPhone,
};
