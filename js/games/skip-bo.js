// Skip-Bo renderers. The rules live in rust/games/skip-bo (wasm).
// Main screen: the four building piles and the draw pile in the middle, and
// every player's stockpile (count and face-up top card) and four discard
// piles around them. Big moments: a stockpile card played, a pile reaching 12
// and being shuffled away, the winner.
// Phone: your hand, your stockpile and discard piles. Tap a card, then a
// building pile; tap a hand card, then one of your discard piles to end the
// turn.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const WILD = 0;
const TOP = 12;

// ---------------------------------------------------------------- art

/** 1–4 blue, 5–8 green, 9–12 red; wilds have their own look. */
const band = (v) => (v === WILD ? 'w' : v <= 4 ? 'lo' : v <= 8 ? 'mid' : 'hi');
const STAR = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 1.5l2.9 6.6 7.1.7-5.4 4.8 1.6 7-6.2-3.7-6.2 3.7 1.6-7L2 8.8l7.1-.7Z"/></svg>';
const cardName = (v) => (v === WILD ? 'a wild' : `a ${v}`);

/** One face-up card. `as`: the value a wild counts as on a building pile. */
function card(v, { cls = '', attrs = '', as = 0 } = {}) {
  if (v === WILD) {
    return `<div class="sb-card sb-w ${cls}" ${attrs} aria-label="Wild card${as ? ` as ${as}` : ''}">
      <span class="sb-idx tl">★</span><span class="sb-idx br">★</span>
      <div class="sb-wild">${STAR}<b>WILD</b></div>${as ? `<span class="sb-as">${as}</span>` : ''}</div>`;
  }
  return `<div class="sb-card sb-${band(v)} ${cls}" ${attrs} aria-label="${v}">
    <span class="sb-idx tl">${v}</span><span class="sb-idx br">${v}</span>
    <div class="sb-num"><b>${v}</b></div></div>`;
}

/** A face-down card: a little staircase climbing to 12. */
const back = (cls = '') => `<div class="sb-card sb-back ${cls}"><div class="sb-steps">${[1, 2, 3, 4, 5].map((i) => `<i style="--h:${i * 18}%"></i>`).join('')}</div></div>`;
const slot = (cls = '', label = '') => `<div class="sb-card sb-slot ${cls}" style="--k:0">${label}</div>`;

// --------------------------------------------------------------- shared

const nameOf = (players, pid) => esc(players[pid]?.name || '?');
const pcol = (players, pid) => colorById(players[pid]?.color).hex;

function face(players, pid, cls = '') {
  const p = players[pid];
  const c = colorById(p?.color).hex;
  if (p?.bot) return `<span class="av sb-av ${cls}" style="--pc:${c}">🤖</span>`;
  const initial = esc((String(p?.name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="av sb-av ${cls}" style="--pc:${c}">${initial}</span>`;
}

const plural = (n, w) => `${n} ${w}${n === 1 ? '' : 's'}`;

function fromTxt(m, players, v) {
  const mate = v.players[m.by]?.mate;
  switch (m.from) {
    case 'hand': return 'from their hand';
    case 'stock': return 'from their stockpile';
    case 'discard': return 'from a discard pile';
    case 'mate_stock': return `from ${nameOf(players, mate)}'s stockpile`;
    case 'mate_discard': return `from ${nameOf(players, mate)}'s discard pile`;
    default: return '';
  }
}

/** One line about a moment, for the main screen feed and the phones. */
function say(m, players, v) {
  const by = nameOf(players, m.by);
  switch (m.kind) {
    case 'start': return `New game · ${m.n} cards in each stockpile · ${by} starts`;
    case 'draw': return `${by} draws ${m.n}`;
    case 'refill': return `${by} emptied their hand · draws ${m.n} more`;
    case 'play': {
      const what = m.card === WILD ? `a wild as the ${m.value}` : `the ${m.value}`;
      return `${by} plays ${what} ${fromTxt(m, players, v)} on pile ${m.pile + 1}`;
    }
    case 'complete': return `Pile ${m.pile + 1} reached 12 · shuffled into the draw pile`;
    case 'discard': return `${by} discards ${cardName(m.card)} · turn over`;
    case 'pass': return `${by} has no cards left · passes`;
    case 'win': return v.teams ? `${winnersTxt(v, players)} win!` : `${by} empties their stockpile and wins!`;
    case 'stalemate': return 'Nothing left to play · fewest stockpile cards wins';
    default: return '';
  }
}

const winnersTxt = (v, players) => v.winners.map((p) => nameOf(players, p)).join(' & ');
const isStockPlay = (m) => m.kind === 'play' && (m.from === 'stock' || m.from === 'mate_stock');
/** Whose stockpile a play came from. */
const stockOwner = (m, v) => (m.from === 'mate_stock' ? v.players[m.by]?.mate : m.by);

// ------------------------------------------------------------- timing
//
// The main screen redraws on every update. Each batch of new moments is
// stamped with the time it was first seen and every animation is delayed by
// minus its age, so a redraw halfway through picks up where it was. Sounds
// play once per batch.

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
  const has = (f) => fresh.some(f);
  if (has((m) => m.kind === 'win')) sound('win');
  else if (has((m) => m.kind === 'complete')) sound('alert');
  else if (has(isStockPlay)) sound('turn');
  else if (has((m) => m.kind === 'play' || m.kind === 'discard')) sound('card');
  else if (has((m) => m.kind === 'draw' || m.kind === 'refill')) sound('tick');
}

// -------------------------------------------------------------------- TV

function renderTV(el, v, { players }) {
  useGameCss('skip-bo');
  const { fresh, age } = freshMoments(v, tvClock);

  if (v.phase === 'setup') {
    el.innerHTML = `<div class="sb-tv"><div class="sb-felt sb-setup">
      <div class="sb-hero">
        <div class="sb-hero-fan">${[1, 5, 9, WILD].map((c, i) => card(c, { cls: 'xl', attrs: `style="--r:${(i - 1.5) * 9}deg"` })).join('')}</div>
        <div><h2>Skip-Bo</h2>
          <p><b>${nameOf(players, v.chooser)}</b> is choosing on their phone.</p>
          <p class="sb-lead">Build the piles in the middle from 1 up to 12. The first to empty their stockpile wins.</p>
          <div class="sb-modes"><div><b>Stockpiles</b><span>${v.order.length <= 4 ? '30' : '20'} cards, or a quick ${v.order.length <= 4 ? '15' : '10'}</span></div>
          ${v.can_teams ? '<div><b>Teams</b><span>Play from your partner\'s piles too</span></div>' : ''}</div>
        </div>
      </div>
      <div class="sb-chips">${v.order.map((p) => `<span class="sb-chip" style="--pc:${pcol(players, p)}">${face(players, p)}<b>${nameOf(players, p)}</b></span>`).join('')}</div>
    </div></div>`;
    return;
  }

  tvSounds(fresh);
  const landed = new Map(); // pile -> moment
  for (const m of fresh) if (m.kind === 'play') landed.set(m.pile, m);
  const cleared = new Map();
  for (const m of fresh) if (m.kind === 'complete') cleared.set(m.pile, m);
  const stockHit = new Set(fresh.filter(isStockPlay).map((m) => stockOwner(m, v)));
  const discarded = new Map();
  for (const m of fresh) if (m.kind === 'discard') discarded.set(m.by, m.pile);

  // ---- the middle: draw pile + building piles
  const piles = v.build.map((b, i) => {
    const m = landed.get(i);
    const done = cleared.get(i);
    let inner;
    if (done) {
      // The finished pile flies off to the draw pile.
      inner = `<div class="sb-sweep" style="${delay(age, 0.2)}">${card(TOP, { cls: 'big' })}</div>${slot('big', '<span>1</span>')}`;
    } else if (b.len) {
      const under = b.len > 1 ? '<div class="sb-card big sb-under"></div>' : '';
      inner = `${under}${card(b.top, { cls: `big ${m ? 'land' : ''}`, as: b.top === WILD ? b.len : 0, attrs: m ? `style="${delay(age)}"` : '' })}`;
    } else {
      inner = slot('big', '<span>1</span>');
    }
    const by = m ? `<span class="sb-by" style="--pc:${pcol(players, m.by)}; ${delay(age)}">${nameOf(players, m.by)}</span>` : '';
    return `<div class="sb-build ${done ? 'done' : ''}">
      <div class="sb-build-cards">${inner}${by}</div>
      <div class="sb-build-lab">${b.len ? `<b>${b.len}</b> · next ${b.need}` : 'Start with 1'}</div>
    </div>`;
  }).join('');

  const deckFresh = cleared.size > 0;
  const deck = `<div class="sb-deck ${deckFresh ? 'grow' : ''}" style="${deckFresh ? delay(age, 0.8) : ''}">
    <div class="sb-build-cards">${v.deck ? `${v.deck > 1 ? back('big behind') : ''}${back('big')}` : slot('big', '')}</div>
    <div class="sb-build-lab"><b>${v.deck}</b> to draw</div></div>`;

  const big = burst(fresh, v, players, age);

  // ---- players
  const n = v.order.length;
  const topRow = v.order.slice(0, Math.ceil(n / 2));
  const botRow = v.order.slice(Math.ceil(n / 2));
  const panel = (p) => seatPanel(v, players, p, { stockHit: stockHit.has(p), discarded: discarded.get(p), age });

  const head = headline(v, players, fresh);
  const result = v.phase === 'over' ? resultPanel(v, players, fresh, age) : '';

  el.innerHTML = `<div class="sb-tv"><div class="sb-felt n${n}">
    <div class="sb-top">${head}</div>
    <div class="sb-row">${topRow.map(panel).join('')}</div>
    <div class="sb-center">${deck}<div class="sb-builds">${piles}</div>${big}</div>
    <div class="sb-row">${botRow.map(panel).join('')}</div>
    ${result}
  </div></div>`;
}

function headline(v, players, fresh) {
  const up = v.turn;
  const recent = [...(v.log || [])].reverse().find((m) => m.kind !== 'draw') || null;
  const status = v.phase === 'over'
    ? (v.stalemate ? 'The table is stuck' : `${winnersTxt(v, players)} win${v.winners.length === 1 ? 's' : ''}!`)
    : `<b>${nameOf(players, up)}</b> is playing`;
  const tag = v.teams ? '<span class="sb-tag">Teams</span>' : '';
  const quick = v.quick ? '<span class="sb-tag">Quick</span>' : '';
  return `<div class="sb-status" style="--pc:${pcol(players, up)}">${v.phase === 'play' ? face(players, up) : ''}<span>${status}</span></div>
    <div class="sb-feed ${fresh.length ? 'new' : ''}">${recent ? say(recent, players, v) : ''}</div>
    <div class="sb-tags">${tag}${quick}<span class="sb-tag">${plural(v.stock_size, 'card')} each</span></div>`;
}

function seatPanel(v, players, pid, { stockHit, discarded, age }) {
  const s = v.players[pid];
  const on = v.phase === 'play' && v.turn === pid;
  const won = v.winners.includes(pid);
  const stock = s.stock
    ? `${s.stock > 1 ? back('md behind') : ''}${card(s.top, { cls: `md ${stockHit ? 'pop' : ''}`, attrs: stockHit ? `style="${delay(age)}"` : '' })}`
    : slot('md sb-empty-stock', '✓');
  const discards = s.discards.map((d, i) => {
    const shown = d.slice(-4);
    const more = d.length - shown.length;
    const fan = shown.map((c, k) => card(c, { cls: `mini ${discarded === i && k === shown.length - 1 ? 'drop' : ''}`, attrs: `style="--k:${k}; ${discarded === i && k === shown.length - 1 ? delay(age) : ''}"` })).join('');
    return `<div class="sb-dpile" style="--n:${Math.max(1, shown.length)}">${fan || slot('mini')}${more > 0 ? `<span class="sb-more">+${more}</span>` : ''}</div>`;
  }).join('');
  const team = s.team != null ? `<span class="sb-team t${s.team}">Team ${s.team + 1}</span>` : '';
  const sub = v.phase === 'over' ? (won ? 'Winner!' : `${plural(s.stock, 'card')} left`) : on ? 'playing…' : `${plural(s.hand, 'card')} in hand`;
  return `<div class="sb-seat ${on ? 'on' : ''} ${won ? 'won' : ''}" style="--pc:${pcol(players, pid)}">
    <div class="sb-seat-head">${face(players, pid)}<b>${nameOf(players, pid)}</b>${team}<small>${sub}</small></div>
    <div class="sb-seat-body">
      <div class="sb-stock"><div class="sb-stock-cards">${stock}</div><span class="sb-count ${stockHit ? 'pop' : ''}" style="${stockHit ? delay(age, 0.2) : ''}">${s.stock}</span></div>
      <div class="sb-dpiles">${discards}</div>
    </div>
  </div>`;
}

function burst(fresh, v, players, age) {
  const win = fresh.find((m) => m.kind === 'win');
  if (win) return '';
  const done = fresh.find((m) => m.kind === 'complete');
  if (done) {
    return `<div class="sb-burst complete" style="${delay(age, 0.1)}"><div class="sb-burst-big">12!</div>
      <div class="sb-burst-small">${nameOf(players, done.by)} completes pile ${done.pile + 1} · back into the draw pile</div></div>`;
  }
  const st = fresh.find(isStockPlay);
  if (st) {
    const owner = stockOwner(st, v);
    const left = st.n;
    return `<div class="sb-burst stock" style="--pc:${pcol(players, owner)}; ${delay(age, 0.1)}">
      <div class="sb-burst-big">${card(st.card, { cls: 'md', as: st.card === WILD ? st.value : 0 })}</div>
      <div class="sb-burst-small"><b>${nameOf(players, owner)}</b>'s stockpile · ${left ? `${left} to go` : 'empty!'}</div></div>`;
  }
  return '';
}

function resultPanel(v, players, fresh, age) {
  const landed = fresh.some((m) => m.kind === 'win' || m.kind === 'stalemate');
  const rows = [...v.order].sort((a, b) => v.players[a].stock - v.players[b].stock).map((p) => {
    const won = v.winners.includes(p);
    return `<div class="sb-res-row ${won ? 'won' : ''}" style="--pc:${pcol(players, p)}">${face(players, p)}<b>${nameOf(players, p)}</b>
      <span>${v.players[p].stock ? `${plural(v.players[p].stock, 'card')} left` : 'Stockpile empty'}</span>${won ? '<em>★</em>' : ''}</div>`;
  }).join('');
  const title = v.stalemate ? `${winnersTxt(v, players)} win${v.winners.length === 1 ? 's' : ''}` : `${winnersTxt(v, players)} win${v.winners.length === 1 ? 's' : ''}!`;
  const lead = v.stalemate ? 'The draw pile ran dry and nobody could play: the fewest stockpile cards left wins.' : v.teams ? 'Both stockpiles are empty.' : 'The stockpile is empty.';
  return `<div class="sb-result ${landed ? 'land' : ''}" style="${landed ? delay(age, 0.4) : ''}">
    <div class="sb-result-card">
      <div class="sb-result-fan">${[10, 11, 12].map((c, i) => card(c, { cls: 'md', attrs: `style="--r:${(i - 1) * 10}deg"` })).join('')}</div>
      <h2>${title}</h2><p class="muted">${lead}</p>
      <div class="sb-res">${rows}</div>
      <p class="sb-again">Tap Play again on a phone</p>
    </div>
    ${landed ? `<div class="sb-confetti" style="${delay(age, 0.4)}">${Array.from({ length: 28 }, (_, i) => `<i style="--x:${(i * 37) % 100}%; --d:${((i * 7) % 10) / 10}s; --c:${['#2F6FEB', '#2E9E5B', '#E0454B', '#E8742A'][i % 4]}"></i>`).join('')}</div>` : ''}
  </div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

// sel: the picked card, { from, card, i }. heard: the last log seq this phone reacted to.
const ui = { sel: null, turn: false, heard: null, game: null, setup: { teams: false, quick: false } };

/** The card a selection points at right now, or undefined. */
function selected(v) {
  const S = ui.sel;
  if (!S || !v.my_turn) return undefined;
  const me = v.players[v.me];
  const mate = v.my_mate ? v.players[v.my_mate] : null;
  switch (S.from) {
    case 'hand': return v.hand.includes(S.card) ? S.card : undefined;
    case 'stock': return me.stock ? me.top : undefined;
    case 'discard': return me.discards[S.i]?.at(-1);
    case 'mate_stock': return mate?.stock ? mate.top : undefined;
    case 'mate_discard': return mate?.discards[S.i]?.at(-1);
    default: return undefined;
  }
}

const fitsPile = (c, b) => b.len < TOP && (c === WILD || c === b.len + 1);

function phoneReact(v) {
  if (v.my_turn && !ui.turn) { vibrate(40); sound('turn'); }
  ui.turn = !!v.my_turn;
  const log = v.log || [];
  const top = log.length ? log[log.length - 1].seq : 0;
  if (ui.heard == null || ui.game !== v.games) { ui.heard = top; ui.game = v.games; return; }
  for (const m of log) {
    if (m.seq <= ui.heard) continue;
    if (m.kind === 'win' || m.kind === 'stalemate') {
      const won = v.winners.includes(v.me);
      vibrate(won ? [80, 60, 80, 60, 240] : [200]);
      sound(won ? 'win' : 'lose');
    } else if (isStockPlay(m) && stockOwner(m, v) === v.me && m.by !== v.me) {
      vibrate([30, 40, 30]); // a partner played from your stockpile
    } else if (m.kind === 'complete' && m.by === v.me) {
      vibrate([60, 40, 120]);
    }
  }
  ui.heard = top;
}

function renderPhone(el, v, ctx) {
  useGameCss('skip-bo');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = '<div class="sb-phone"><p class="muted center">Watching this game on the main screen.</p></div>';
    return;
  }
  phoneReact(v);
  const host = el;
  const rerender = () => renderPhone(host, v, ctx);
  el = freshRoot(el);

  if (v.phase === 'setup') return setupPhone(el, v, players, send, rerender);
  if (v.phase === 'over') return resultPhone(el, v, players, send);

  const pick = selected(v);
  if (pick === undefined) ui.sel = null;
  const S = ui.sel;
  const me = v.players[v.me];
  const mate = v.my_mate ? v.players[v.my_mate] : null;

  // ---- head
  let title, hint;
  if (v.my_turn) {
    title = 'Your turn';
    if (v.can_pass) hint = 'No cards left in your hand and nothing to draw. Play what you can, then pass.';
    else if (S?.from === 'hand') hint = v.build.some((b) => fitsPile(pick, b)) ? 'Tap a lit building pile to play it, or one of your discard piles to end your turn.' : 'It fits no building pile. Tap one of your discard piles to end your turn with it.';
    else if (S) hint = v.build.some((b) => fitsPile(pick, b)) ? 'Tap a lit building pile.' : 'It fits no building pile yet.';
    else hint = 'Tap a card, then a building pile. End your turn by discarding a hand card.';
  } else {
    title = `${nameOf(players, v.turn)} is playing`;
    hint = 'Watch the main screen.';
  }

  const sel = (from, i = 0, c = null) => S && S.from === from && (from === 'hand' ? S.card === c : (S.i || 0) === i);
  const live = v.my_turn;

  const builds = v.build.map((b, i) => {
    const ok = pick !== undefined && fitsPile(pick, b);
    const inner = b.len ? card(b.top, { cls: 'sm', as: b.top === WILD ? b.len : 0 }) : slot('sm', '<span>1</span>');
    return `<button class="sb-target ${ok ? 'lit' : ''}" data-build="${i}" ${ok ? '' : 'aria-disabled="true"'}>${inner}<small>${b.len ? `next ${b.need}` : 'start 1'}</small></button>`;
  }).join('');

  const myStock = me.stock
    ? `<button class="sb-src ${sel('stock') ? 'picked' : ''}" data-src="stock" ${live ? '' : 'disabled'}>${me.stock > 1 ? back('sm behind') : ''}${card(me.top, { cls: 'sm' })}</button>`
    : `<div class="sb-src">${slot('sm', '✓')}</div>`;

  const discardTarget = S?.from === 'hand';
  const dpiles = (piles, from, owner) => piles.map((d, i) => {
    const shown = d.slice(-3);
    const fan = shown.map((c, k) => card(c, { cls: 'xs', attrs: `style="--k:${k}"` })).join('') || slot('xs');
    const target = owner === 'me' && discardTarget;
    const can = live && (target || d.length);
    return `<button class="sb-dp ${sel(from, i) ? 'picked' : ''} ${target ? 'drop' : ''}" data-${target ? 'drop' : 'src'}="${target ? i : from}" data-i="${i}" style="--n:${Math.max(1, shown.length)}" ${can ? '' : 'disabled'}>
      ${fan}${d.length > 3 ? `<span class="sb-more">${d.length}</span>` : ''}</button>`;
  }).join('');

  const hand = v.hand.map((c, k) => {
    const fitsAny = v.build.some((b) => fitsPile(c, b));
    return `<button class="sb-hcard ${sel('hand', 0, c) && (v.hand.indexOf(c) === k) ? 'picked' : ''} ${live && fitsAny ? 'fits' : ''}" data-src="hand" data-card="${c}" ${live ? '' : 'disabled'}>${card(c)}</button>`;
  }).join('') || '<p class="muted sb-nohand">No cards in hand</p>';

  const mateRow = mate ? `<div class="sb-cap">${nameOf(players, v.my_mate)}'s piles · your partner</div>
    <div class="sb-mine sb-mate">
      ${mate.stock ? `<button class="sb-src ${sel('mate_stock') ? 'picked' : ''}" data-src="mate_stock" ${live ? '' : 'disabled'}>${card(mate.top, { cls: 'sm' })}<span class="sb-badge">${mate.stock}</span></button>` : `<div class="sb-src">${slot('sm', '✓')}</div>`}
      <div class="sb-dps">${dpiles(mate.discards, 'mate_discard', 'mate')}</div>
    </div>` : '';

  const others = v.order.filter((p) => p !== v.me && p !== v.my_mate).map((p) => {
    const s = v.players[p];
    return `<span class="sb-opp ${v.turn === p ? 'on' : ''}" style="--pc:${pcol(players, p)}">${face(players, p)}${s.stock ? card(s.top, { cls: 'tiny' }) : ''}<b>${s.stock}</b></span>`;
  }).join('');

  const foot = v.can_pass
    ? '<button class="btn big primary" data-a="pass">Pass</button>'
    : S ? '<button class="btn big ghost" data-a="cancel">Put it back</button>' : '';

  el.innerHTML = `<div class="sb-phone ${live ? 'turn' : ''}">
    <div class="sb-ph-head"><h2>${title}</h2><p>${hint}</p></div>
    <div class="sb-cap">Building piles <span>${v.deck} to draw</span></div>
    <div class="sb-builds-ph">${builds}</div>
    <div class="sb-cap">Your stockpile <span>${plural(me.stock, 'card')}</span><span class="sb-cap-r">Discard piles</span></div>
    <div class="sb-mine">
      <div class="sb-stockwrap">${myStock}<span class="sb-badge">${me.stock}</span></div>
      <div class="sb-dps">${dpiles(me.discards, 'discard', 'me')}</div>
    </div>
    <div class="sb-cap">Your hand</div>
    <div class="sb-hand">${hand}</div>
    ${mateRow}
    <div class="sb-foot">${foot}</div>
    <div class="sb-opps">${others}</div>
  </div>`;

  onTap(el, '[data-src]', (b) => {
    if (b.disabled || !v.my_turn) return;
    const from = b.dataset.src;
    const next = { from, i: +(b.dataset.i || 0), card: from === 'hand' ? +b.dataset.card : null };
    const same = S && S.from === next.from && S.i === next.i && S.card === next.card;
    ui.sel = same ? null : next;
    vibrate(8, { silent: true });
    rerender();
  });
  onTap(el, '[data-build]', (b) => {
    const p = +b.dataset.build;
    if (!S || pick === undefined || !fitsPile(pick, v.build[p])) return;
    ui.sel = null;
    vibrate(12);
    sound('card');
    send({ type: 'play', from: S.from, card: S.card ?? 0, i: S.i || 0, pile: p });
  });
  onTap(el, '[data-drop]', (b) => {
    if (!S || S.from !== 'hand') return;
    ui.sel = null;
    vibrate(12);
    sound('card');
    send({ type: 'discard', card: S.card, pile: +b.dataset.drop });
  });
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'cancel') { ui.sel = null; rerender(); return; }
    send({ type: a });
  });
}

function setupPhone(el, v, players, send, rerender) {
  const S = ui.setup;
  if (!v.choose) {
    el.innerHTML = `<div class="sb-phone"><div class="sb-ph-hero">${[1, 5, 9, WILD].map((c, i) => card(c, { cls: 'sm', attrs: `style="--r:${(i - 1.5) * 9}deg"` })).join('')}</div>
      <h2 class="center">Skip-Bo</h2>
      <div class="pill">${nameOf(players, v.chooser)} is choosing the options</div></div>`;
    return;
  }
  const big = v.order.length <= 4 ? 30 : 20;
  const opt = (key, val, label, sub) => `<button class="sb-opt ${S[key] === val ? 'on' : ''}" data-${key}="${val}"><b>${label}</b>${sub ? `<span>${sub}</span>` : ''}</button>`;
  el.innerHTML = `<div class="sb-phone">
    <div class="sb-ph-hero">${[1, 5, 9, WILD].map((c, i) => card(c, { cls: 'sm', attrs: `style="--r:${(i - 1.5) * 9}deg"` })).join('')}</div>
    <div class="sb-cap">Stockpiles</div>
    <div class="sb-opts">${opt('quick', false, `${big} cards`, 'The classic game')}${opt('quick', true, `${big / 2} cards`, 'A quick game')}</div>
    ${v.can_teams ? `<div class="sb-cap">Teams</div>
    <div class="sb-opts">${opt('teams', false, 'Everyone for themselves')}${opt('teams', true, 'Teams of two', 'Partners sit opposite and may play from each other\'s stockpile and discard piles')}</div>` : ''}
    <button class="btn primary big" data-a="start">Deal</button>
    <p class="muted small center">Build the piles in the middle from 1 up to 12. Wilds fit anywhere. First to empty their stockpile wins.</p>
  </div>`;
  for (const key of ['quick', 'teams']) {
    onTap(el, `[data-${key}]`, (b) => { S[key] = b.dataset[key] === 'true'; rerender(); });
  }
  onTap(el, '[data-a="start"]', () => send({ type: 'start', teams: v.can_teams && S.teams, quick: S.quick }));
}

function resultPhone(el, v, players, send) {
  const won = v.winners.includes(v.me);
  const head = won
    ? `<div class="sb-verdict win">${v.winners.length > 1 && v.teams ? 'Your team wins!' : 'You win!'}<em>${v.stalemate ? 'Fewest stockpile cards left' : 'Stockpile empty'}</em></div>`
    : `<div class="sb-verdict">${winnersTxt(v, players)} win${v.winners.length === 1 ? 's' : ''}<em>${v.stalemate ? 'The table got stuck: fewest cards left' : 'Their stockpile is empty'}</em></div>`;
  const rows = [...v.order].sort((a, b) => v.players[a].stock - v.players[b].stock)
    .map((p) => `<div class="${p === v.me ? 'me' : ''}"><span>${face(players, p)}${nameOf(players, p)}</span><b>${v.players[p].stock ? `${v.players[p].stock} left` : '✓'}</b></div>`).join('');
  const foot = `<button class="btn primary big" data-a="rematch">Play again</button>${v.can_rules ? '<button class="btn big" data-a="rules">Change options</button>' : ''}`;
  el.innerHTML = `<div class="sb-phone">${head}<div class="sb-cap">Stockpiles</div><div class="sb-ph-scores">${rows}</div><div class="sb-foot col">${foot}</div></div>`;
  onTap(el, '[data-a]', (b) => send({ type: b.dataset.a }));
}

export default {
  id: 'skip-bo',
  name: 'Skip-Bo',
  blurb: 'Build the shared piles from 1 to 12 and be the first to empty your stockpile.',
  players: [2, 6],
  botDelay: 1000,
  renderTV,
  renderPhone,
};
