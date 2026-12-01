// Blackjack renderers. The rules live in rust/games/blackjack (wasm).
// TV: the dealer (up card and a face-down hole card until the dealer plays),
// every seat's face-up hands with totals and bets, the shoe and the banner.
// Phone: your chips and bet (chip buttons, Deal), then Hit / Stand / Double /
// Split / Surrender with your total and a basic-strategy hint.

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

const RANKS = ['A', '2', '3', '4', '5', '6', '7', '8', '9', '10', 'J', 'Q', 'K'];
const SUITS = ['♠', '♥', '♦', '♣'];
const CHIP_CLASS = { 10: 'c10', 50: 'c50', 100: 'c100', 250: 'c250' };

const upValue = (c) => { const r = c % 13; return r === 0 ? 'ace' : r >= 9 ? 10 : r + 1; };

/**
 * One card. c == null is a face-down card with no face in the DOM at all,
 * so the hole card can never leak. `anim` is an animation-delay in seconds
 * (negative resumes a running animation after a redraw).
 */
function card(c, { cls = '', anim = null } = {}) {
  const style = anim == null ? '' : ` style="animation-delay:${anim.toFixed(2)}s"`;
  if (c == null) return `<div class="bj-card down ${cls}"${style}><div class="bj-back"></div></div>`;
  const r = RANKS[c % 13], s = SUITS[Math.floor(c / 13) % 4];
  const red = s === '♥' || s === '♦';
  return `<div class="bj-card ${red ? 'red' : ''} ${cls}"${style} aria-label="${r}${s}">
    <span class="bj-corner">${r}<i>${s}</i></span><span class="bj-pip">${s}</span>
    <span class="bj-corner bj-br">${r}<i>${s}</i></span></div>`;
}

const money = (n) => `$${Math.abs(n).toLocaleString('en-US')}`;
const signed = (n) => (n > 0 ? `+${money(n)}` : n < 0 ? `−${money(n)}` : '±$0');

function totalText(h) {
  if (h.blackjack) return 'Blackjack';
  if (h.total > 21) return `${h.total}`;
  return h.soft && !h.done ? `soft ${h.total}` : `${h.total}`;
}

function resultText(h) {
  switch (h.outcome) {
    case 'blackjack': return `Blackjack ${signed(h.net)}`;
    case 'win': return signed(h.net);
    case 'push': return 'Push';
    case 'lose': return signed(h.net);
    case 'bust': return `Bust ${signed(h.net)}`;
    case 'surrender': return `Surrender ${signed(h.net)}`;
    default: return '';
  }
}
const good = (o) => o === 'win' || o === 'blackjack';
const immediate = (o) => o === 'bust' || o === 'surrender' || o === 'blackjack';

// ------------------------------------------------------------- timing
//
// The main screen redraws on every update. Every animated thing is keyed, and the
// moment a key is first seen is remembered, so a redraw resumes animations
// instead of restarting them.

const FLIP_AT = 0.35;     // the hole card starts turning
const FLIP_LEN = 0.9;     // a slow, dramatic flip
const DRAW_STEP = 0.8;    // between the dealer's extra cards
const DEAL_STEP = 0.17;   // between cards of the opening deal

/** Seconds after the reveal when results show: after the dealer's last card. */
const resultsAt = (drew) => FLIP_AT + FLIP_LEN + drew * DRAW_STEP + 0.25;

function makeClock() {
  const born = new Map();
  let round = null;
  return {
    /** animation-delay for `key`, starting `d` seconds after it was first
     *  seen. With `sfx`, that sound plays once when the animation starts. */
    at(round_, key, d = 0, sfx = null) {
      if (round !== round_) { round = round_; born.clear(); }
      const now = performance.now() / 1000;
      if (!born.has(key)) born.set(key, now);
      const delay = born.get(key) + d - now;
      if (sfx) cue(`${round_}:${key}:${sfx}`, sfx, delay);
      return delay;
    },
  };
}

// -------------------------------------------------------------------- TV

const tv = makeClock();
let tvTimer = 0;

function renderTV(el, v, { players }) {
  useGameCss('blackjack');
  const name = (pid) => esc(players[pid]?.name || '?');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const bot = (pid) => players[pid]?.bot;
  const round = v.hand_no;
  const D = v.dealer;
  const dealt = v.order.filter((p) => v.seats[p].in_round);
  const settled = v.phase === 'bet' && round > 0 && !D.hole && D.cards.length > 0;
  // How long ago the reveal started (negative delays are already running).
  const revealDelay = settled ? tv.at(round, 'reveal') : 0;
  const resDelay = (o) => (settled && !immediate(o) ? revealDelay + resultsAt(D.drew) : null);
  const resultsShown = !settled || revealDelay + resultsAt(D.drew) <= 0;
  clearTimeout(tvTimer);
  if (!resultsShown) {
    // Redraw once the results are in, even if nothing else changes.
    const ctx = { players };
    tvTimer = setTimeout(() => { if (el.isConnected) renderTV(el, v, ctx); }, (revealDelay + resultsAt(D.drew)) * 1000 + 40);
  }

  // Opening deal order: everyone, the up card, everyone, the hole card.
  const dealIdx = (pid, i) => (i === 0 ? dealt.indexOf(pid) : dealt.length + 1 + dealt.indexOf(pid));
  const cardAnim = (pid, hi, i, hand) => {
    const opening = hi === 0 && i < 2 && !hand.split;
    return tv.at(round, `${pid}:${hi}:${i}`, opening ? dealIdx(pid, i) * DEAL_STEP : 0, 'card');
  };

  // ---- dealer
  let dealerCards = '';
  if (D.cards.length) {
    const up = card(D.cards[0], { cls: 'deal', anim: tv.at(round, 'd0', dealt.length * DEAL_STEP, 'card') });
    let rest = '';
    if (D.hole) {
      rest = card(null, { cls: 'deal', anim: tv.at(round, 'd1', (2 * dealt.length + 1) * DEAL_STEP, 'card') });
    } else {
      cue(`tv:${round}:flip`, 'card', revealDelay + FLIP_AT);
      D.cards.slice(2).forEach((_, k) => cue(`tv:${round}:draw${k}`, 'card', revealDelay + FLIP_AT + FLIP_LEN + k * DRAW_STEP));
      rest = `<div class="bj-flip" style="animation-delay:${(revealDelay + FLIP_AT).toFixed(2)}s">${card(D.cards[1])}${card(null)}</div>`;
      rest += D.cards.slice(2).map((c, k) => card(c, { cls: 'deal', anim: revealDelay + FLIP_AT + FLIP_LEN + k * DRAW_STEP })).join('');
    }
    dealerCards = up + rest;
  } else {
    dealerCards = card(null, { cls: 'ghost' }) + card(null, { cls: 'ghost' });
  }
  let dealerTotal = '';
  if (D.cards.length) {
    if (D.hole) {
      dealerTotal = `<span class="bj-total quiet">showing ${D.total === 11 ? 'an ace' : D.total}</span>`;
    } else {
      const txt = D.blackjack ? 'Blackjack' : D.bust ? `Bust · ${D.total}` : `${D.total}`;
      dealerTotal = `<span class="bj-total pop ${D.bust ? 'bust' : ''} ${D.blackjack ? 'bj' : ''}" style="animation-delay:${(revealDelay + resultsAt(D.drew) - 0.2).toFixed(2)}s">${txt}</span>`;
    }
  }

  // ---- banner
  const list = (xs) => (xs.length <= 1 ? xs.join('') : `${xs.slice(0, -1).join(', ')} and ${xs[xs.length - 1]}`);
  const waiting = v.waiting.map(name);
  let big = '', small = '';
  const L = v.last;
  if (v.phase === 'bet' && round === 0) {
    big = 'Place your bets';
    small = waiting.length ? `Chips on your phones, then Deal · waiting for ${list(waiting)}` : 'Dealing…';
  } else if (v.phase === 'bet') {
    const winners = dealt.filter((p) => v.seats[p].hands.some((h) => good(h.outcome)));
    big = D.blackjack ? 'Dealer has blackjack' : D.bust ? 'Dealer busts!' : `Dealer stands on ${D.total}`;
    if (!D.blackjack && dealt.every((p) => v.seats[p].hands.every((h) => immediate(h.outcome)))) big = `Dealer shows ${D.total}`;
    const sum = winners.length ? `${list(winners.map(name))} win${winners.length === 1 ? 's' : ''}` : 'The house takes it';
    const next = waiting.length ? `Bet again on your phones · waiting for ${list(waiting)}` : 'Dealing…';
    small = resultsShown ? `${sum} · ${next}` : 'The dealer turns the hole card…';
    if (!resultsShown) big = 'Dealer’s turn';
  } else if (v.phase === 'insurance') {
    big = 'Dealer shows an ace';
    small = `Insurance? Pays 2 to 1 · waiting for ${list(waiting)}`;
  } else if (v.turn) {
    const s = v.seats[v.turn.pid];
    const h = s.hands[v.turn.hand];
    const split = s.hands.length > 1 ? ` · hand ${v.turn.hand + 1} of ${s.hands.length}` : '';
    big = `${name(v.turn.pid)} · ${totalText(h)}${split}`;
    small = `Against a dealer ${D.total === 11 ? 'ace' : D.total}`;
    if (L && L.pid && L.kind !== 'hit') {
      const who = name(L.pid);
      const phrase = {
        stand: `${who} stands`, double: `${who} doubles`, split: `${who} splits`, surrender: `${who} surrenders`,
        bust: `${who} busts!`, twentyone: `${who} makes 21`, insure: `${who} takes insurance`, noinsure: '',
      }[L.kind];
      if (phrase && L.pid !== v.turn.pid) small = `${phrase} · ${small}`;
      if (phrase && L.pid === v.turn.pid && L.kind === 'split') small = `${phrase} · ${small}`;
    }
  }
  const bannerKey = `${round}:${v.phase}:${L?.seq}`;
  const peekBanner = settled && D.blackjack;

  // ---- seats
  const n = v.order.length;
  const mid = (n - 1) / 2;
  const seat = (pid, idx) => {
    const s = v.seats[pid];
    const acting = v.turn?.pid === pid;
    const many = s.hands.length;
    const hands = s.hands.map((h, hi) => {
      const on = acting && v.turn.hand === hi;
      const cards = h.cards.map((c, i) => card(c, { cls: 'deal', anim: cardAnim(pid, hi, i, h) })).join('');
      let badge = '';
      if (h.outcome) {
        const d = resDelay(h.outcome) ?? tv.at(round, `res:${pid}:${hi}`);
        badge = `<span class="bj-res ${h.outcome} pop" style="animation-delay:${d.toFixed(2)}s">${resultText(h)}</span>`;
      }
      const status = h.outcome ? '' : on ? 'acting' : h.doubled ? 'doubled' : h.done ? 'stand' : '';
      return `<div class="bj-hand ${on ? 'on' : ''} ${h.outcome && resultsShown ? h.outcome : ''}">
        <div class="bj-cards">${cards}</div>
        <div class="bj-hand-line"><b>${totalText(h)}</b><span>${money(h.bet)}${status ? ` · ${status}` : ''}</span></div>
        ${badge}</div>`;
    }).join('');
    let foot;
    if (s.broke && !s.in_round) foot = '<span class="bj-dim">Out of chips</span>';
    else if (v.phase === 'bet' && s.ready) foot = `<span class="bj-ok">Bet ${money(s.bet)} ✓</span>`;
    else if (v.phase === 'bet' && resultsShown) foot = `<span class="bj-think">Betting…</span>`;
    else if (v.phase === 'insurance' && s.in_round) foot = s.insured == null ? '<span class="bj-think">Insurance?</span>' : s.insured ? `<span class="bj-ok">Insured ${money(s.insurance)}</span>` : '<span class="bj-dim">No insurance</span>';
    else if (s.ins_net != null) foot = `<span class="${s.ins_net > 0 ? 'bj-ok' : 'bj-dim'}">Insurance ${signed(s.ins_net)}</span>`;
    else if (!s.in_round && v.phase !== 'bet') foot = '<span class="bj-dim">Sitting out</span>';
    else foot = '';
    const empty = !many ? `<div class="bj-hand"><div class="bj-cards">${card(null, { cls: 'ghost' })}${card(null, { cls: 'ghost' })}</div>
      <div class="bj-hand-line"><b>&nbsp;</b>${s.bet && v.phase === 'bet' ? `<span>${money(s.bet)}</span>` : ''}</div></div>` : '';
    // The purse only changes once the results are in.
    const back = s.hands.reduce((a, h) => a + (immediate(h.outcome) ? 0 : h.outcome === 'win' ? 2 * h.bet : h.outcome === 'push' ? h.bet : 0), 0)
      + (D.blackjack && s.ins_net > 0 ? 3 * s.insurance : 0);
    const rd = (revealDelay + resultsAt(D.drew)).toFixed(2);
    const purse = settled && !resultsShown && back
      ? `<span class="bj-tick"><span class="bj-was" style="animation-delay:${rd}s">${money(s.chips - back)}</span><span class="bj-now" style="animation-delay:${rd}s">${money(s.chips)}</span></span>`
      : money(s.chips);
    const lift = Math.round(Math.pow(Math.abs(idx - mid), 1.6) * (n > 4 ? 7 : 12));
    return `<div class="bj-seat ${acting ? 'acting' : ''} ${many > 1 ? `split s${Math.min(many, 4)}` : ''}" style="--pc:${color(pid)}; --lift:${(lift / 16).toFixed(2)}rem">
      <div class="bj-hands">${hands || empty}</div>
      <div class="bj-seat-name"><i class="bj-dot"></i><b>${name(pid)}</b>${bot(pid) ? '<span class="bj-bot" title="Bot">🤖</span>' : ''}<span class="bj-purse">${purse}</span></div>
      <div class="bj-seat-foot">${foot}</div>
    </div>`;
  };

  // ---- shoe
  const left = v.shoe_left / v.shoe_size;
  const fresh = v.new_shoe && (v.phase !== 'bet' || settled);
  const shoe = `<div class="bj-shoe" title="${v.shoe_left} cards left">
    <div class="bj-shoe-bar"><i style="height:${(left * 100).toFixed(1)}%"></i><b style="bottom:${(v.cut / v.shoe_size * 100).toFixed(1)}%"></b></div>
    <span>Shoe<br><small>${v.decks} decks</small>${fresh && round > 1 ? '<em>New shoe</em>' : ''}</span></div>`;

  el.innerHTML = `<div class="bj-tv n${n}">
    <div class="bj-felt">
      <div class="bj-top">
        <div class="bj-handno">${round ? `Hand ${round}` : ''}</div>
        <div class="bj-dealer">
          <div class="bj-label">Dealer</div>
          <div class="bj-dealer-cards">${dealerCards}</div>
          <div class="bj-dealer-total">${dealerTotal}</div>
        </div>
        ${shoe}
      </div>
      <div class="bj-rules">Dealer stands on all 17s · Blackjack pays 3 to 2 · Insurance pays 2 to 1</div>
      <div class="bj-banner ${peekBanner ? 'peek' : ''}" data-k="${esc(bannerKey)}"><b>${big}</b><span>${small}</span></div>
      <div class="bj-seats">${v.order.map(seat).join('')}</div>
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

const ui = { buzz: null, turnKey: null, reveal: { round: null, at: 0 }, timer: 0, verdictFor: null };
const HINT = { hit: 'Hit', stand: 'Stand', double: 'Double', split: 'Split', surrender: 'Surrender' };

function renderPhone(el, v, ctx) {
  useGameCss('blackjack');
  const { send, players } = ctx;
  clearTimeout(ui.timer);
  if (v.spectator) {
    el.innerHTML = '<div class="bj-phone"><p class="muted center">Watching this hand on the main screen.</p></div>';
    return;
  }
  const name = (pid) => esc(players[pid]?.name || '?');
  const mine = v.seats[v.me];
  const D = v.dealer;

  // Match the main screen: results show once the dealer has played there.
  const settled = v.phase === 'bet' && v.hand_no > 0 && !D.hole && mine.in_round;
  if (settled && ui.reveal.round !== v.hand_no) ui.reveal = { round: v.hand_no, at: performance.now() };
  const wait = settled ? resultsAt(D.drew) - (performance.now() - ui.reveal.at) / 1000 : 0;
  const pending = wait > 0;
  if (pending) ui.timer = setTimeout(() => renderPhone(el, v, ctx), wait * 1000 + 30);

  if (ui.buzz == null) ui.buzz = v.buzz;
  if (v.buzz > ui.buzz) {
    vibrate(v.buzz_kind === 'blackjack' ? [60, 40, 60, 40, 240] : [350], { silent: true });
    sound(v.buzz_kind === 'blackjack' ? 'win' : 'lose');
  }
  ui.buzz = v.buzz;
  // A card for each one that lands in your hand.
  const nCards = mine.hands.reduce((a, h) => a + h.cards.length, 0);
  if (mine.in_round && v.phase !== 'bet' && nCards > 0) cue(`ph:${v.hand_no}:${nCards}`, 'card');
  const turnKey = v.my_turn != null ? `${v.hand_no}:${v.my_turn}` : null;
  if (turnKey && turnKey !== ui.turnKey) vibrate(40);
  ui.turnKey = turnKey;

  const handsHtml = (opts = {}) => mine.hands.map((h, hi) => {
    const on = v.my_turn === hi;
    const out = h.outcome && (!pending || immediate(h.outcome));
    return `<div class="bj-ph-hand ${on ? 'on' : ''} ${mine.hands.length > 1 ? 'small' : ''}">
      <div class="bj-cards">${h.cards.map((c) => card(c)).join('')}</div>
      <div class="bj-hand-line"><b>${totalText(h)}</b><span>${money(h.bet)}${h.doubled ? ' · doubled' : ''}</span>
      ${out && opts.results !== false ? `<em class="bj-res ${h.outcome}">${resultText(h)}</em>` : ''}</div></div>`;
  }).join('');
  const dealerLine = D.cards.length
    ? `<div class="bj-ph-dealer"><span>Dealer</span><div class="bj-cards mini">${D.cards.map((c) => card(c)).join('')}${D.hole ? card(null) : ''}</div>
       <b>${D.hole ? (D.total === 11 ? 'A' : D.total) : pending ? '…' : D.blackjack ? 'BJ' : D.total}</b></div>`
    : '';

  let head = '', body = '', foot = '', note = '';
  const me = name(v.me);

  if (v.phase === 'play' && v.my_turn != null) {
    const h = mine.hands[v.my_turn];
    const up = upValue(D.cards[0]);
    head = `<div class="bj-kicker">${me} · ${mine.hands.length > 1 ? `hand ${v.my_turn + 1} of ${mine.hands.length}` : 'your hand'}</div>
      <h2>Hit or stand?</h2>`;
    body = `${handsHtml()}<p class="bj-vs">${totalText(h)} against a dealer ${up === 'ace' ? 'ace' : up}</p>`;
    const btn = (a, label, cls = '') => `<button class="btn bj-act ${cls}" data-a="${a}" ${v[`can_${a}`] ? '' : 'disabled'}>${label}</button>`;
    foot = `<div class="bj-actions">${btn('hit', 'Hit', 'primary')}${btn('stand', 'Stand')}${btn('double', `Double <small>+${money(h.bet)}</small>`)}${btn('split', 'Split')}
      ${btn('surrender', 'Surrender', 'wide')}</div>`;
    if (v.hint) note = `<p class="bj-hint">Basic strategy says <b>${HINT[v.hint]}</b></p>`;
  } else if (v.phase === 'insurance' && mine.in_round) {
    head = `<div class="bj-kicker">${me} · your hand</div><h2>Insurance?</h2>`;
    body = `${handsHtml()}<p class="bj-vs">The dealer shows an ace. Insurance costs ${money(v.insure_cost)} and pays 2 to 1 if the dealer has blackjack.</p>`;
    foot = mine.insured == null
      ? `<div class="bj-actions"><button class="btn bj-act" data-a="insure" ${v.can_insure ? '' : 'disabled'}>Insure ${money(v.insure_cost)}</button>
         <button class="btn primary bj-act" data-a="noinsure">No thanks</button></div>`
      : `<div class="pill">${mine.insured ? `Insured for ${money(mine.insurance)}` : 'No insurance'} · waiting for the others</div>`;
  } else if (v.phase === 'play' && mine.in_round) {
    const turn = v.turn ? name(v.turn.pid) : 'the dealer';
    head = `<div class="bj-kicker">${me} · your hand</div><h2>${mine.hands.every((h) => h.outcome === 'bust') ? 'Bust' : mine.hands.some((h) => h.outcome === 'blackjack') ? 'Blackjack!' : 'Standing'}</h2>`;
    body = `${dealerLine}${handsHtml()}`;
    foot = `<div class="pill">${turn} is playing · watch the main screen</div>`;
  } else if (v.phase !== 'bet') {
    head = `<div class="bj-kicker">${me}</div><h2>Sitting this one out</h2>`;
    body = '<p class="bj-vs">You are dealt in next hand.</p>';
    foot = '<div class="pill">Watch the main screen</div>';
  } else {
    // Betting, with last round's result on top.
    if (settled && pending) {
      head = `<div class="bj-kicker">${me} · your hand</div><h2>Dealer’s turn…</h2>`;
      body = `${dealerLine}${handsHtml({ results: false })}`;
      foot = '<div class="pill">Eyes on the main screen</div>';
    } else {
      if (settled) {
        const net = mine.round_net ?? 0;
        const anyBj = mine.hands.some((h) => h.outcome === 'blackjack');
        const allPush = mine.hands.every((h) => h.outcome === 'push');
        const verdict = anyBj ? 'Blackjack!' : allPush ? 'Push' : net > 0 ? 'You win' : net < 0 ? (mine.hands.every((h) => h.outcome === 'bust') ? 'Bust' : 'Dealer wins') : 'Even';
        const mood = net > 0 ? 'win' : net < 0 ? 'lose' : 'push';
        // Pop once per hand: later redraws (others betting, bots) keep it still.
        const calm = ui.verdictFor === v.hand_no ? 'calm' : '';
        ui.verdictFor = v.hand_no;
        // Bust and blackjack already sounded the moment they happened.
        if (!mine.hands.every((h) => immediate(h.outcome))) cue(`ph:${v.hand_no}:verdict`, mood === 'win' ? 'win' : mood === 'lose' ? 'lose' : 'tick');
        head = `<div class="bj-verdict ${mood} ${calm}">${verdict} <em>${signed(net)}</em></div>`;
        body = `${dealerLine}${handsHtml()}${mine.ins_net != null ? `<p class="bj-vs">Insurance ${signed(mine.ins_net)}</p>` : ''}`;
      } else {
        head = `<div class="bj-kicker">${me}</div><h2>${v.hand_no ? 'Next hand' : 'Place your bet'}</h2>`;
      }
      if (v.can_newgame) {
        body += '<p class="bj-vs">You are out of chips.</p>';
        foot = `<button class="btn primary big bj-wide" data-a="newgame">New game · ${money(1000)}</button>`;
      } else if (mine.ready) {
        foot = `<div class="bj-betbox ready"><span>Your bet</span><b>${money(mine.bet)}</b></div>
          <div class="pill">Ready · waiting for ${v.waiting.length ? v.waiting.map(name).join(', ') : 'the deal'}</div>`;
      } else {
        const chip = (c) => `<button class="bj-chip ${CHIP_CLASS[c] || ''}" data-chip="${c}" ${v.can_chip.includes(c) ? '' : 'disabled'} aria-label="Add ${c}"><span>${c}</span></button>`;
        foot = `<div class="bj-betbox"><span>Your bet</span><b>${mine.bet ? money(mine.bet) : '—'}</b>
            <button class="link" data-a="clear" ${v.can_clear ? '' : 'disabled'}>Clear</button></div>
          <div class="bj-chips">${v.chips.map(chip).join('')}</div>
          <button class="btn primary big bj-wide" data-a="deal" ${v.can_deal ? '' : 'disabled'}>${v.can_deal ? `Deal · ${money(mine.bet)}` : `Tap chips to bet (min ${money(v.min_bet)})`}</button>`;
        note = `<p class="bj-hint">Table limits ${money(v.min_bet)}–${money(v.max_bet)} · blackjack pays 3 to 2</p>`;
      }
    }
  }

  el = freshRoot(el);
  el.innerHTML = `<div class="bj-phone">
    <div class="bj-ph-head">${head}</div>
    <div class="bj-ph-felt">${body}</div>
    <div class="bj-ph-foot">${foot}</div>${note}
    <div class="bj-stack"><span>Chips</span><b>${money(v.my_chips)}</b></div>
  </div>`;

  onTap(el, '[data-chip]', (b) => { if (!b.disabled) { vibrate(10, { silent: true }); sound('tick'); send({ type: 'chip', v: +b.dataset.chip }); } });
  onTap(el, '[data-a]', (b) => {
    if (b.disabled) return;
    const a = b.dataset.a;
    if (a === 'insure') send({ type: 'insure', yes: true });
    else if (a === 'noinsure') send({ type: 'insure', yes: false });
    else send({ type: a });
  });
}

export default {
  id: 'blackjack',
  name: 'Blackjack',
  blurb: 'Everyone against the dealer. Bet, hit or stand on your phone.',
  players: [1, 7],
  renderTV,
  renderPhone,
};
