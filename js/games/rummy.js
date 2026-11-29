// Rummy and Gin Rummy renderers. The rules live in rust/games/rummy (wasm).
// Main screen: the melds on the table, the stock, the top of the discard pile, how
// many cards everyone holds, and the big moments (big melds, going out,
// knock, gin, undercut). Phone: your hand, sortable by suit or rank, with
// your best melds picked out; tap cards to select them, then meld, lay off,
// discard or knock.

import { esc, onTap, vibrate, colorById, useGameCss } from '../ui.js';

const SUITS = ['♠︎', '♥︎', '♣︎', '♦︎'];
const SUIT_NAME = ['spades', 'hearts', 'clubs', 'diamonds'];
const RANK = (r) => ({ 1: 'A', 11: 'J', 12: 'Q', 13: 'K' }[r] || String(r));
const red = (c) => c.s === 1 || c.s === 3;
const cardName = (c) => `${RANK(c.r)}${SUITS[c.s]}`;
const value = (c) => Math.min(c.r, 10);
const pts = (h) => (h || []).reduce((a, c) => a + value(c), 0);

// ---------------------------------------------------------------- cards

/** One face-up card, our own art: corner index and a big centre pip. */
function card(c, { cls = '', attrs = '', style = '' } = {}) {
  const court = c.r > 10;
  return `<div class="rm-card ${red(c) ? 'red' : 'blk'} ${court ? 'court' : ''} ${cls}" data-id="${c.id}" ${attrs} style="${style}" aria-label="${RANK(c.r)} of ${SUIT_NAME[c.s]}">
    <span class="rm-ix"><b>${RANK(c.r)}</b><i>${SUITS[c.s]}</i></span>
    <span class="rm-pip ${c.r === 1 ? 'ace' : ''}">${court ? `<em>${RANK(c.r)}</em>` : ''}${SUITS[c.s]}</span>
    <span class="rm-ix br"><b>${RANK(c.r)}</b><i>${SUITS[c.s]}</i></span></div>`;
}

/** A face-down card: no face in the DOM. */
const back = (cls = '', style = '') => `<div class="rm-card rm-back ${cls}" style="${style}"><i></i></div>`;

const nameOf = (players, pid) => esc(players[pid]?.name || '?');

function face(players, pid, cls = '') {
  const p = players[pid];
  const c = colorById(p?.color).hex;
  const inner = p?.bot ? '🤖' : esc((String(p?.name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="av rm-av ${cls}" style="--pc:${c}">${inner}</span>`;
}

const VNAME = { rummy: 'Rummy', gin: 'Gin Rummy' };
const goalTxt = (v) => (v.target ? `first to ${v.target}` : 'one hand');

/** One line about a moment. */
function say(m, players) {
  const by = nameOf(players, m.by);
  const t = m.target ? nameOf(players, m.target) : '';
  const cs = (m.cards || []).map(cardName).join(' ');
  switch (m.kind) {
    case 'deal': return `${by} deals · ${cs} turned up`;
    case 'draw': return `${by} drew from the stock`;
    case 'take': return `${by} took the ${cs}`;
    case 'meld': return `${by} melded ${cs}`;
    case 'layoff': return `${by} laid off the ${cs}${m.target && m.target !== m.by ? ` on ${t}'s meld` : ''}`;
    case 'discard': return `${by} discarded the ${cs}`;
    case 'flip': return `The discard pile is turned over as a new stock`;
    case 'out': return `${by} wins the hand · +${m.n}`;
    case 'knock': return `${by} knocks with ${m.n}`;
    case 'gin': return `${by} goes gin!`;
    case 'undercut': return `${by} undercuts ${t} · +${m.n}`;
    case 'void': return 'The stock ran out · no score this hand';
    default: return '';
  }
}

// ------------------------------------------------------------- timing
//
// The main screen redraws on every update. A batch of new moments is stamped with
// the time it was first seen and every animation is delayed by minus its
// age, so a redraw halfway through picks up where it was.

const tvClock = { seen: -1, from: 0, at: 0 };

function freshMoments(v, clock) {
  const log = v.log || [];
  const top = log.length ? log[log.length - 1].seq : 0;
  const now = performance.now();
  if (clock.seen < 0 || top < clock.seen) { clock.seen = top; clock.from = top; clock.at = now; }
  if (top > clock.seen) { clock.from = clock.seen; clock.seen = top; clock.at = now; }
  const age = (now - clock.at) / 1000;
  const fresh = age < 3.2 ? log.filter((m) => m.seq > clock.from) : [];
  return { fresh, age };
}

const delay = (age, d = 0) => `animation-delay:${(d - age).toFixed(2)}s`;

// -------------------------------------------------------------------- TV

function seatChip(v, players, pid, hit, age) {
  const s = v.players[pid];
  const on = (v.phase === 'play' && v.turn === pid) || (v.phase === 'layoff' && v.knock?.defender === pid);
  const k = Math.min(s.cards, 11);
  const fan = Array.from({ length: k }, (_, i) => `<i style="--i:${i - (k - 1) / 2}"></i>`).join('');
  let sub = `${s.cards} card${s.cards === 1 ? '' : 's'}`;
  if (v.phase === 'setup') sub = players[pid]?.bot ? 'Bot' : 'Ready';
  else if (v.phase === 'play' && on) sub = v.drawn ? 'melding…' : 'drawing…';
  else if (v.phase === 'layoff' && on) sub = 'laying off…';
  else if (v.phase === 'hand') sub = s.ready ? 'Ready ✓' : `${s.cards} left`;
  const score = v.phase !== 'setup' && v.target ? `<span class="rm-pts">${s.score}</span>` : '';
  const pop = hit ? `<span class="rm-pop" style="${delay(age, 0.4)}">${hit}</span>` : '';
  return `<div class="rm-seat ${on ? 'on' : ''}" style="--pc:${colorById(players[pid]?.color).hex}">
    ${face(players, pid)}<div class="rm-seat-text"><b>${nameOf(players, pid)}</b><small>${sub}</small></div>
    ${v.phase === 'setup' ? '' : `<div class="rm-fan">${fan}</div>`}${score}${pop}</div>`;
}

function meldRow(m, players, fresh, age, { mini = false, attrs = '', cls = '' } = {}) {
  const newIds = new Set(fresh.filter((x) => (x.kind === 'meld' || x.kind === 'layoff')).flatMap((x) => x.cards.map((c) => c.id)));
  const cards = m.cards.map((c, i) => card(c, { cls: newIds.has(c.id) ? 'land' : '', style: newIds.has(c.id) ? delay(age, i * 0.05) : '' })).join('');
  return `<div class="rm-meld ${m.kind} ${mini ? 'mini' : ''} ${cls}" data-meld="${m.id}" ${attrs} style="--pc:${colorById(players[m.by]?.color).hex}">
    <span class="rm-meld-tag"></span><div class="rm-meld-cards">${cards}</div></div>`;
}

function burst(m, v, players, age) {
  const by = nameOf(players, m.by);
  const t = m.target ? nameOf(players, m.target) : '';
  let big, small;
  switch (m.kind) {
    case 'meld': if (m.n < 4) return ''; big = 'Big meld!'; small = `${by} · ${m.cards.map(cardName).join(' ')}`; break;
    case 'out': if (v.variant === 'gin') return ''; big = 'Rummy!'; small = `${by} goes out · +${m.n}`; break;
    case 'knock': big = 'Knock!'; small = `${by} knocks with ${m.n}`; break;
    case 'gin': big = 'Gin!'; small = `${by} · no deadwood`; break;
    case 'undercut': big = 'Undercut!'; small = `${by} catches ${t} · +${m.n}`; break;
    case 'flip': big = '↻'; small = 'New stock from the discards'; break;
    default: return '';
  }
  return `<div class="rm-burst ${m.kind}" style="${delay(age, 0.1)}"><div class="rm-burst-big">${big}</div><div class="rm-burst-small">${small}</div></div>`;
}

const BIG = ['gin', 'undercut', 'knock', 'out', 'meld', 'flip'];

function renderTV(el, v, { players }) {
  useGameCss('rummy');
  const { fresh, age } = freshMoments(v, tvClock);
  const n = v.order.length;

  if (v.phase === 'setup') {
    el.innerHTML = `<div class="rm-tv"><div class="rm-felt rm-setup">
      <div class="rm-hero"><div class="rm-hero-cards">${card({ id: 0, r: 7, s: 1 }, { cls: 'xl t1' })}${card({ id: 1, r: 8, s: 1 }, { cls: 'xl t2' })}${card({ id: 2, r: 9, s: 1 }, { cls: 'xl t3' })}</div>
      <div><h2>Rummy</h2>
      <p><b>${nameOf(players, v.chooser)}</b> is choosing on their phone:</p>
      <p class="rm-modes"><span>Rummy</span>${v.gin_ok ? '<span>or</span><span>Gin Rummy</span>' : ''}</p>
      <p class="rm-sub">Make sets and runs, lay off on the table, and be the first to empty your hand.</p></div></div>
      <div class="rm-seats">${v.order.map((p) => seatChip(v, players, p, '', age)).join('')}</div>
    </div></div>`;
    return;
  }

  const hits = {};
  for (const m of fresh) {
    if (m.kind === 'meld') hits[m.by] = `+${m.n}`;
    if (m.kind === 'take') hits[m.by] = cardName(m.cards[0]);
  }
  const chips = `<div class="rm-seats n${n}">${v.order.map((p) => seatChip(v, players, p, hits[p], age)).join('')}</div>`;

  if (v.phase === 'hand' || v.phase === 'over') {
    const big = BIG.map((k) => fresh.find((m) => m.kind === k)).find(Boolean);
    el.innerHTML = `<div class="rm-tv"><div class="rm-felt">${chips}${resultPanel(v, players, age, fresh)}${big ? burst(big, v, players, age) : ''}</div></div>`;
    return;
  }

  // ---- piles
  const landed = fresh.some((m) => (m.kind === 'discard' || m.kind === 'deal') && m.cards?.[0]?.id === v.top?.id);
  const tilt = (id) => ((id * 37) % 13) - 6;
  const discard = v.top
    ? `${v.discard > 1 ? back('pile under', '--r:5deg') : ''}${card(v.top, { cls: `pile ${landed ? 'land' : ''}`, style: `--r:${tilt(v.top.id)}deg; ${landed ? delay(age) : ''}` })}`
    : '<div class="rm-card rm-empty"></div>';
  const stock = v.stock ? `${v.stock > 1 ? back('pile under', '--r:-3deg') : ''}${back('pile', '--r:1deg')}` : '<div class="rm-card rm-empty"></div>';

  // ---- status
  const up = nameOf(players, v.turn);
  let status;
  if (v.phase === 'layoff') {
    status = `<b>${nameOf(players, v.knock.defender)}</b> lays off on ${nameOf(players, v.knock.by)}'s melds`;
  } else if (v.drawn) {
    status = v.variant === 'gin' ? `<b>${up}</b> is choosing a discard` : `<b>${up}</b> may meld, lay off, then discard`;
  } else {
    status = `<b>${up}</b> draws from the stock or takes the ${v.top ? cardName(v.top) : 'discard'}`;
  }
  const feed = (v.log || []).slice(-4).reverse().map((m, i) => `<li class="${i === 0 ? 'now' : ''}">${say(m, players)}</li>`).join('');

  // ---- the table
  let table;
  if (v.melds.length) {
    table = `<div class="rm-melds ${v.melds.length > 8 ? 'dense' : ''}">${v.melds.map((m) => meldRow(m, players, fresh, age)).join('')}</div>`;
  } else {
    table = `<div class="rm-empty-table">${v.variant === 'gin' ? 'Gin Rummy · melds stay in the hand until someone knocks' : 'No melds on the table yet'}</div>`;
  }
  let knockBox = '';
  if (v.knock) {
    const dead = v.knock.dead.map((c) => card(c)).join('');
    knockBox = `<div class="rm-knock"><span>${face(players, v.knock.by)} ${nameOf(players, v.knock.by)}'s deadwood · <b>${v.knock.points}</b></span>
      <div class="rm-dead">${dead || '<em>none · gin</em>'}</div></div>`;
  }
  const big = BIG.map((k) => fresh.find((m) => m.kind === k)).find(Boolean);

  el.innerHTML = `<div class="rm-tv"><div class="rm-felt">
    ${chips}
    <div class="rm-mid">
      <div class="rm-side">
        <div class="rm-piles">
          <div class="rm-pile"><div class="rm-stack">${stock}</div><span>Stock · <b>${v.stock}</b></span></div>
          <div class="rm-pile"><div class="rm-stack">${discard}</div><span>Discard</span></div>
        </div>
        <div class="rm-status">${status}</div>
        <ul class="rm-feed">${feed}</ul>
      </div>
      <div class="rm-table">${knockBox}${table}</div>
      ${big ? burst(big, v, players, age) : ''}
    </div>
    <div class="rm-goal">${VNAME[v.variant]} · hand ${v.round} · ${goalTxt(v)}</div>
  </div></div>`;
}

function resultPanel(v, players, age, fresh) {
  const R = v.result;
  if (!R) return '';
  const over = v.phase === 'over';
  const landed = fresh.some((m) => ['out', 'undercut', 'void'].includes(m.kind));
  const who = R.winner ? nameOf(players, R.winner) : '';
  const how = { out: 'goes out', gin: 'goes gin', knock: 'wins the knock', undercut: 'undercuts', void: '' }[R.kind];
  let title;
  if (over) title = `${nameOf(players, v.winner)} wins the game!`;
  else if (R.kind === 'void') title = 'No winner this hand';
  else title = `${who} ${how}!`;
  const sub = R.kind === 'void' ? 'The stock ran out' : `+${R.points} points${over && R.winner && R.winner !== v.winner ? ` for ${who}` : ''}`;
  const rows = v.order.map((p, i) => {
    const left = R.left[p] || [];
    const melds = (R.melds?.[p] || []).map((m) => `<div class="rm-res-meld">${m.map((c) => card(c, { cls: 'mini' })).join('')}</div>`).join('');
    const loose = left.map((c) => card(c, { cls: 'mini' })).join('');
    const tag = p === R.winner ? '<span class="rm-won">Winner</span>' : p === R.knocker ? '<span class="rm-tag">Knocked</span>' : '';
    const dw = R.dead?.[p] ?? pts(left);
    return `<div class="rm-res-row ${p === R.winner ? 'win' : ''}" style="${delay(age, 0.5 + i * 0.12)}">${face(players, p)}<b>${nameOf(players, p)}</b>${tag}
      <div class="rm-res-cards">${melds}${loose ? `<div class="rm-res-loose">${loose}</div>` : ''}${!melds && !loose ? '<span class="muted">out</span>' : ''}</div>
      <span class="rm-res-pts">${p === R.winner && R.kind === 'out' ? '0' : dw}</span></div>`;
  }).join('');
  const board = v.target ? `<div class="rm-board">${[...v.order].sort((a, b) => v.players[b].score - v.players[a].score).map((p) => {
    const sc = v.players[p].score;
    return `<div class="rm-bar" style="--pc:${colorById(players[p]?.color).hex}; --w:${Math.min(100, (sc / v.target) * 100).toFixed(1)}%"><span>${nameOf(players, p)}</span><i></i><b>${sc}</b></div>`;
  }).join('')}<div class="rm-board-goal">First to ${v.target}</div></div>` : '';
  const waiting = v.order.filter((p) => !v.players[p].ready).map((p) => nameOf(players, p));
  const foot = over ? 'Tap Play again on a phone' : waiting.length ? `Next hand when everyone taps Next · waiting for ${waiting.join(', ')}` : 'Dealing…';
  return `<div class="rm-result ${over ? 'over' : ''}">
    <div class="rm-win ${landed ? 'land' : ''}" style="${landed ? delay(age) : ''}"><h2>${title}</h2><p class="rm-plus">${sub}</p><p class="muted">${foot}</p></div>
    <div class="rm-res-body"><div class="rm-res-rows"><div class="rm-res-head"><span></span><span>${v.variant === 'gin' ? 'Melds and deadwood' : 'Cards left'}</span><span>Points</span></div>${rows}</div>${board}</div>
  </div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { sel: [], sort: 'suit', buzz: null, turn: false, round: null };

function sortHand(hand, how) {
  const h = [...hand];
  if (how === 'rank') h.sort((a, b) => a.r - b.r || a.s - b.s || a.id - b.id);
  else h.sort((a, b) => a.s - b.s || a.r - b.r || a.id - b.id);
  return h;
}

const same = (a, b) => a.length === b.length && [...a].sort((x, y) => x - y).every((x, i) => x === [...b].sort((p, q) => p - q)[i]);

function renderPhone(el, v, ctx) {
  useGameCss('rummy');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = '<div class="rm-phone"><p class="muted center">Watching this game on the main screen.</p></div>';
    return;
  }
  if (ui.buzz == null || v.buzz < ui.buzz) ui.buzz = v.buzz;
  if (v.buzz > ui.buzz) vibrate([120, 60, 220]);
  ui.buzz = v.buzz;
  const acting = v.my_turn || v.defending;
  if (acting && !ui.turn) vibrate(40);
  ui.turn = acting;
  if (ui.round !== v.round) { ui.sel = []; ui.round = v.round; }
  const ids = new Set((v.hand || []).map((c) => c.id));
  ui.sel = ui.sel.filter((id) => ids.has(id));

  const host = el;
  const rerender = () => renderPhone(host, v, ctx);
  el = freshRoot(el);

  if (v.phase === 'setup') {
    el.innerHTML = `<div class="rm-phone">
      <div class="rm-ph-hero">${card({ id: 0, r: 7, s: 1 }, { cls: 't1' })}${card({ id: 1, r: 8, s: 1 }, { cls: 't2' })}${card({ id: 2, r: 9, s: 1 }, { cls: 't3' })}</div>
      <h2 class="center">Rummy</h2>
      ${v.choose ? `
      <div class="rm-choice"><h3>Rummy</h3><p>Meld sets and runs, lay off on anyone's melds. Go out first to score the cards left in the other hands.</p>
        <div class="rm-choice-btns"><button class="btn primary big" data-start="rummy" data-target="100">To 100</button><button class="btn big" data-start="rummy" data-target="250">To 250</button><button class="btn big" data-start="rummy" data-target="0">One hand</button></div></div>
      ${v.gin_ok ? `<div class="rm-choice"><h3>Gin Rummy</h3><p>Two players. Knock with 10 or less deadwood, go gin with none, and beware the undercut.</p>
        <div class="rm-choice-btns"><button class="btn primary big" data-start="gin" data-target="100">To 100</button><button class="btn big" data-start="gin" data-target="0">One hand</button></div></div>` : '<p class="muted small center">Gin Rummy is for two players.</p>'}`
    : `<div class="pill">${nameOf(players, v.chooser)} is choosing the game</div>`}
    </div>`;
    onTap(el, '[data-start]', (b) => send({ type: 'start', variant: b.dataset.start, target: +b.dataset.target }));
    return;
  }

  if (v.phase === 'hand' || v.phase === 'over') {
    const R = v.result;
    const won = R?.winner === v.me;
    const over = v.phase === 'over';
    let head;
    if (over) head = v.winner === v.me ? '<div class="rm-verdict win">You win the game!</div>' : `<div class="rm-verdict">${nameOf(players, v.winner)} wins the game</div>`;
    else if (R?.kind === 'void') head = '<div class="rm-verdict">No score<em>The stock ran out</em></div>';
    else if (won) head = `<div class="rm-verdict win">${R.kind === 'gin' ? 'Gin!' : R.kind === 'undercut' ? 'Undercut!' : 'You win the hand!'}<em>+${R.points}</em></div>`;
    else head = `<div class="rm-verdict">${nameOf(players, R?.winner)} ${R?.kind === 'undercut' ? 'undercut you' : R?.kind === 'gin' ? 'went gin' : 'wins the hand'}<em>+${R?.points} for them</em></div>`;
    const left = R?.left?.[v.me] || [];
    const leftHtml = left.length ? `<div class="rm-cap">${v.variant === 'gin' ? 'Your deadwood' : 'Left in your hand'} · ${R.dead?.[v.me] ?? pts(left)} points</div><div class="rm-mini-row">${left.map((c) => card(c, { cls: 'mini' })).join('')}</div>` : '';
    const rows = [...v.order].sort((a, b) => v.players[b].score - v.players[a].score)
      .map((p) => `<div class="${p === v.me ? 'me' : ''}"><span>${face(players, p)}${nameOf(players, p)}</span><b>${v.players[p].score}</b></div>`).join('');
    let foot;
    if (v.can_rematch) foot = '<button class="btn primary big" data-a="rematch">Play again</button>';
    else if (v.can_next) foot = '<button class="btn primary big" data-a="next">Next hand</button>';
    else foot = `<div class="pill">${v.players[v.me].ready ? 'Ready · waiting for the others' : 'Watch the main screen'}</div>`;
    el.innerHTML = `<div class="rm-phone">${head}${leftHtml}<div class="rm-cap">Scores · ${goalTxt(v)}</div><div class="rm-ph-scores">${rows}</div><div class="rm-foot">${foot}</div></div>`;
    onTap(el, '[data-a]', (b) => send({ type: b.dataset.a }));
    return;
  }

  // ---- play / layoff
  const sel = ui.sel;
  const gin = v.variant === 'gin';
  const hand = sortHand(v.hand, ui.sort);
  const groupOf = {};
  (v.groups || []).forEach((g, i) => g.forEach((id) => { groupOf[id] = i; }));
  const meldOk = sel.length >= 3 && (v.meldable || []).some((m) => same(m, sel));
  const one = sel.length === 1 ? sel[0] : null;
  const layFor = one != null ? (v.layoffs || []).filter((l) => l.card === one) : [];
  const canDiscard = one != null && (v.discards || []).includes(one);
  const knock = one != null ? (v.knocks || []).find((k) => k.card === one) : null;

  let title, hint;
  if (v.defending) {
    title = `${nameOf(players, v.knock.by)} knocked with ${v.knock.points}`;
    hint = 'Lay off cards on their melds to cut your deadwood, then tap Done.';
  } else if (v.my_turn && !v.can_draw) {
    title = 'Your turn';
    hint = gin ? (v.knocks?.length ? 'You can knock! Pick a card to discard.' : 'Pick a card to discard.') : 'Select cards to meld or lay off, then pick one to discard.';
  } else if (v.my_turn) {
    title = 'Your turn';
    hint = 'Draw from the stock or take the discard.';
  } else if (v.phase === 'layoff') {
    title = `${nameOf(players, v.knock.defender)} is laying off`;
    hint = 'Watch the main screen';
  } else {
    title = `${nameOf(players, v.turn)} is up`;
    hint = 'Plan your melds';
  }

  const handHtml = hand.map((c) => {
    const g = groupOf[c.id];
    return card(c, {
      cls: `${sel.includes(c.id) ? 'sel' : ''} ${g != null ? `g g${g % 4}` : ''} ${c.id === v.took ? 'took' : ''}`,
      attrs: `data-card="${c.id}"`,
    });
  }).join('');

  // Quick picks: the melds the phone found.
  const quick = !gin && v.my_turn && !v.can_draw
    ? (v.groups || []).filter((g) => (v.meldable || []).some((m) => same(m, g)))
      .map((g, i) => `<button class="rm-quick g${i % 4}" data-group="${g.join(',')}">Meld ${g.map((id) => cardName(v.hand.find((c) => c.id === id))).join(' ')}</button>`).join('')
    : '';

  let buttons = '';
  if (v.my_turn && v.can_draw) {
    buttons = `<button class="btn primary big" data-a="draw">Draw from stock</button>
      <button class="btn big rm-takebtn" data-a="take" ${v.can_take ? '' : 'disabled'}>Take ${v.top ? `<span class="${red(v.top) ? 'redtxt' : ''}">${cardName(v.top)}</span>` : ''}</button>`;
  } else if (v.my_turn && gin) {
    buttons = `<button class="btn big" data-a="discard" ${canDiscard ? '' : 'disabled'}>Discard</button>
      <button class="btn primary big rm-knockbtn ${knock?.deadwood === 0 ? 'gin' : ''}" data-a="knock" ${knock ? '' : 'disabled'}>${knock ? (knock.deadwood === 0 ? 'Gin!' : `Knock · ${knock.deadwood}`) : 'Knock'}</button>`;
  } else if (v.my_turn) {
    buttons = `<button class="btn big" data-a="meld" ${meldOk ? '' : 'disabled'}>Meld</button>
      <button class="btn big" data-a="layoff" ${layFor.length ? '' : 'disabled'}>Lay off</button>
      <button class="btn primary big" data-a="discard" ${canDiscard ? '' : 'disabled'}>Discard</button>`;
  } else if (v.defending) {
    buttons = `<button class="btn big" data-a="layoff" ${layFor.length ? '' : 'disabled'}>Lay off</button>
      <button class="btn primary big" data-a="done">Done</button>`;
  }

  const fits = new Set(layFor.map((l) => l.meld));
  const showTable = v.melds.length > 0;
  const tableHtml = showTable ? `<div class="rm-cap">${gin ? `${nameOf(players, v.knock?.by)}'s melds` : 'On the table'}${fits.size ? ' · tap a lit meld to lay off' : ''}</div>
    <div class="rm-ph-melds">${v.melds.map((m) => meldRow(m, players, [], 0, { mini: true, cls: fits.has(m.id) ? 'fits' : '' })).join('')}</div>` : '';

  const others = v.order.filter((p) => p !== v.me).map((p) => `<span class="rm-other ${v.turn === p ? 'on' : ''}">${face(players, p)}<b>${v.players[p].cards}</b></span>`).join('');

  el.innerHTML = `<div class="rm-phone ${acting ? 'turn' : ''}">
    <div class="rm-ph-top">
      <div class="rm-ph-pile">${v.top ? card(v.top, { cls: 'sm' }) : '<div class="rm-card sm rm-empty"></div>'}<small>${v.stock} in stock</small></div>
      <div class="rm-ph-text"><h2>${title}</h2><p>${hint}</p></div>
    </div>
    <div class="rm-ph-bar">
      <div class="rm-sort" role="group" aria-label="Sort"><button data-sort="suit" class="${ui.sort === 'suit' ? 'on' : ''}">By suit</button><button data-sort="rank" class="${ui.sort === 'rank' ? 'on' : ''}">By rank</button></div>
      <span class="rm-dw">Deadwood <b>${v.deadwood}</b></span>
    </div>
    <div class="rm-hand ${acting && !v.can_draw ? 'live' : ''}">${handHtml}</div>
    ${quick ? `<div class="rm-quicks">${quick}</div>` : ''}
    <div class="rm-buttons">${buttons}</div>
    ${tableHtml}
    <div class="rm-others">${others}<span class="rm-goal-ph">${VNAME[v.variant]} · ${goalTxt(v)}</span></div>
  </div>`;

  onTap(el, '[data-sort]', (b) => { ui.sort = b.dataset.sort; rerender(); });
  onTap(el, '.rm-hand.live [data-card]', (c) => {
    const id = +c.dataset.card;
    ui.sel = sel.includes(id) ? sel.filter((x) => x !== id) : [...sel, id];
    vibrate(8, { silent: true });
    rerender();
  });
  onTap(el, '[data-group]', (b) => {
    vibrate(12, { silent: true });
    ui.sel = [];
    send({ type: 'meld', cards: b.dataset.group.split(',').map(Number) });
  });
  onTap(el, '.rm-meld.fits', (m) => {
    if (one == null) return;
    ui.sel = [];
    send({ type: 'layoff', card: one, meld: +m.dataset.meld });
  });
  onTap(el, '[data-a]', (b) => {
    if (b.disabled) return;
    const a = b.dataset.a;
    vibrate(12, { silent: true });
    if (a === 'meld') { const cards = sel; ui.sel = []; send({ type: 'meld', cards }); return; }
    if (a === 'layoff') { if (!layFor.length) return; ui.sel = []; send({ type: 'layoff', card: one, meld: layFor[0].meld }); return; }
    if (a === 'discard' || a === 'knock') { ui.sel = []; send({ type: a, card: one }); return; }
    send({ type: a });
  });
}

export default {
  id: 'rummy',
  name: 'Rummy',
  blurb: 'Draw, meld sets and runs, lay off and go out first. Or play Gin Rummy: knock low, go gin.',
  players: [2, 6],
  renderTV,
  renderPhone,
};
