// Bingo renderers. The rules live in rust/games/bingo (wasm).
// TV: the ball being called, the board of called numbers, everyone's
// progress, and the claimed card checked line by line.
// Phone: your card(s), tap to daub (or auto-mark), a big BINGO button, and
// for the caller the Next ball button.

import { esc, onTap, vibrate, sound, colorById, avatar, useGameCss } from '../ui.js';

const LETTERS = 'BINGO';
const FREE = 12;
const letter = (n) => LETTERS[Math.min(4, Math.floor((n - 1) / 15))];
const PRIZE = { line: 'a line', house: 'full house' };
const PRIZE_TITLE = { line: 'Line', house: 'Full house' };

const nameOf = (players, pid) => esc(players[pid]?.name || '?');
const botMark = (players, pid) => (players[pid]?.bot ? '<span class="bn-bot" title="Bot">🤖</span>' : '');
const togoText = (n) => (n === 0 ? 'has it!' : n === 1 ? 'one to go!' : `${n} to go`);

// Animations that survive re-renders: the first time a key shows up its
// clock starts, and later renders resume it with a negative delay.
const clocks = new Map();
function since(key) {
  const now = performance.now();
  if (!clocks.has(key)) clocks.set(key, now);
  if (clocks.size > 60) clocks.delete(clocks.keys().next().value);
  return now - clocks.get(key);
}

function ball(n, cls = '', style = '') {
  if (!n) return `<div class="bn-ball empty ${cls}"><span class="bn-ball-n">?</span></div>`;
  return `<div class="bn-ball c-${letter(n)} ${cls}"${style ? ` style="${style}"` : ''}><span class="bn-ball-l">${letter(n)}</span><span class="bn-ball-n">${n}</span></div>`;
}

/** A 5x5 card. opts: marked (bool[25]), line (cells), check (animate the line), missing. */
function cardGrid(cells, { marked = [], line = [], cls = '', live = false, t = 0, bad = false } = {}) {
  const lit = new Map(line.map((i, k) => [i, k]));
  let h = `<div class="bn-card ${cls}"><div class="bn-card-head">${[...LETTERS].map((l) => `<b>${l}</b>`).join('')}</div><div class="bn-card-grid">`;
  for (let i = 0; i < 25; i++) {
    const free = i === FREE;
    const c = ['bn-sq'];
    if (free) c.push('free');
    if (marked[i] || free) c.push('dab');
    if (lit.has(i)) c.push(bad && !marked[i] && !free ? 'miss' : 'lit');
    const style = lit.has(i) ? ` style="--k:${lit.get(i)};--t:${-t}ms"` : '';
    h += `<div class="${c.join(' ')}"${style}${live ? ` data-i="${i}"` : ''}>${free ? 'FREE' : cells[i]}</div>`;
  }
  return h + '</div></div>';
}

// -------------------------------------------------------------------- TV

// The current ball: its key (round-count) and when it was first drawn, so
// the drop and the glow play once even though the main screen re-renders often.
let tvBall = null;
let tvBallAt = -1e9;
let tvClaim = 0;
let tvInit = false;

function renderTV(el, v, { players }) {
  useGameCss('bingo');
  const last = v.called[v.called.length - 1];
  const ballKey = `${v.round}-${v.called.length}`;
  if (ballKey !== tvBall) {
    if (tvBall != null && v.called.length) { tvBallAt = performance.now(); sound('dice'); }
    tvBall = ballKey;
  }
  const ballAge = performance.now() - tvBallAt;
  const claim = v.claim;
  if (claim && claim.seq !== tvClaim) {
    if (tvInit) sound(claim.ok ? 'win' : 'lose');
    tvClaim = claim.seq;
  }
  tvInit = true;
  const calledSet = new Set(v.called);
  const caller = nameOf(players, v.caller);

  // Ball stage.
  const seats = v.order.map((pid) => ({ pid, ...v.seats[pid] }));
  const playing = v.phase !== 'over';
  let shout = '';
  if (v.phase === 'play' && v.called.length === 0) shout = `<span class="bn-shout">${caller} calls the first ball</span>`;
  else if (playing) {
    const close = seats.filter((s) => s.togo <= 1 && !v.winners.some((w) => w.pid === s.pid && w.prize === v.prize));
    const best = Math.min(...seats.map((s) => s.togo));
    if (close.length) {
      const names = close.slice(0, 3).map((s) => nameOf(players, s.pid)).join(', ') + (close.length > 3 ? ` +${close.length - 3}` : '');
      shout = `<span class="bn-shout hot">${names}: one away!</span>`;
    } else if (Number.isFinite(best)) shout = `<span class="bn-shout">Closest: ${best} to go</span>`;
  }
  const trail = v.called.slice(-6, -1).reverse().map((n) => ball(n, 'mini')).join('');
  const stage = `<section class="bn-stage">
    <div class="bn-prize ${v.prize}">${playing ? `Playing for <b>${PRIZE[v.prize]}</b>` : '<b>Round over</b>'}</div>
    <div class="bn-ball-wrap">${ball(last, `big ${ballAge < 900 ? 'drop' : ''}`, `--t:${-Math.round(ballAge)}ms`)}</div>
    <div class="bn-count">${v.called.length ? `Ball ${v.called.length} of ${v.total}` : 'No balls yet'}</div>
    ${shout}
    <div class="bn-trail">${trail}</div>
  </section>`;

  // Called board.
  let board = '<section class="bn-board">';
  for (let r = 0; r < 5; r++) {
    board += `<div class="bn-row"><b class="bn-rl c-${LETTERS[r]}">${LETTERS[r]}</b>`;
    for (let k = 1; k <= 15; k++) {
      const n = r * 15 + k;
      const cls = n === last ? 'last' : calledSet.has(n) ? 'on' : '';
      const glow = n === last && ballAge < 4500 ? ` style="--t:${-Math.round(ballAge)}ms"` : '';
      board += `<span class="bn-num ${cls} ${n === last && ballAge >= 4500 ? 'still' : ''}"${glow}>${n}</span>`;
    }
    board += '</div>';
  }
  board += '</section>';

  // Players.
  const lead = Math.min(...seats.map((s) => s.togo));
  const people = seats.map((s) => {
    const p = players[s.pid];
    const won = v.winners.filter((w) => w.pid === s.pid);
    let status;
    if (s.bench) status = `<span class="bn-st bad">Benched · ${s.bench} ball${s.bench === 1 ? '' : 's'}</span>`;
    else if (won.some((w) => w.prize === v.prize) && playing) status = '<span class="bn-st good">BINGO ✓</span>';
    else if (!playing) status = `<span class="bn-st">${won.length ? won.map((w) => PRIZE_TITLE[w.prize]).join(' + ') : '—'}</span>`;
    else status = `<span class="bn-st ${s.togo <= 1 ? 'hot' : ''}">${togoText(s.togo)}</span>`;
    const pips = s.togo <= 5 && playing && !s.bench ? `<span class="bn-pips">${'<i></i>'.repeat(Math.max(0, 5 - s.togo))}${'<i class="off"></i>'.repeat(Math.min(5, s.togo))}</span>` : '';
    return `<div class="bn-player ${s.togo === lead && playing ? 'lead' : ''} ${s.pid === v.caller ? 'caller' : ''}" style="--pc:${colorById(p?.color).hex}">
      ${avatar(p?.name, p?.color)}
      <div class="bn-pl-text"><b>${nameOf(players, s.pid)}${botMark(players, s.pid)}</b>
        <small>${s.pid === v.caller ? '🎙️ caller · ' : ''}${s.cards} card${s.cards === 1 ? '' : 's'}${s.score ? ` · ★ ${s.score}` : ''}</small></div>
      <div class="bn-pl-right">${status}${pips}</div>
    </div>`;
  }).join('');

  const winnersLine = v.winners.length
    ? `<div class="bn-winners">${v.winners.map((w) => `<span class="bn-win-chip ${w.prize}">${PRIZE_TITLE[w.prize]} · ${nameOf(players, w.pid)}</span>`).join('')}</div>` : '';

  el.innerHTML = `<div class="bn-tv">
    ${stage}
    <div class="bn-main">${board}${winnersLine}<section class="bn-people n${Math.min(seats.length, 8)}">${people}</section></div>
    ${overlay(v, players)}
  </div>`;
}

function overlay(v, players) {
  const c = v.claim;
  if (v.phase === 'over') {
    const ranked = [...v.order].sort((a, b) => v.seats[b].score - v.seats[a].score);
    const cards = ['line', 'house'].map((pr) => {
      const ws = v.winners.filter((w) => w.prize === pr);
      if (!ws.length) return '';
      const w = ws[ws.length - 1];
      return `<div class="bn-over-prize"><div class="bn-over-cap">${PRIZE_TITLE[pr]} · ${ws.map((x) => nameOf(players, x.pid)).join(' & ')} <small>on ball ${w.ball}</small></div>
        ${cardGrid(w.cells, { marked: w.marked, line: pr === 'line' ? w.line : [], cls: 'small done' })}</div>`;
    }).join('');
    return `<div class="bn-veil" style="--t:${-since('over-' + v.round)}ms"><div class="bn-sheet over">
      <h2>Round ${v.round} is over</h2>
      <div class="bn-over-cards">${cards}</div>
      <div class="bn-standings">${ranked.map((pid) => `<span style="--pc:${colorById(players[pid]?.color).hex}"><i></i>${nameOf(players, pid)}${botMark(players, pid)} <b>★ ${v.seats[pid].score}</b></span>`).join('')}</div>
      <p class="bn-foot">New round on any phone</p>
    </div></div>`;
  }
  if (!c) return '';
  const t = since('claim-' + c.seq);
  if (v.phase === 'check' && c.ok) {
    const ws = v.winners.filter((w) => w.prize === v.prize);
    const more = ws.length > 1 ? `<p class="bn-also">Also: ${ws.filter((w) => w.pid !== c.pid).map((w) => nameOf(players, w.pid)).join(', ')}</p>` : '';
    const pc = colorById(players[c.pid]?.color).hex;
    return `<div class="bn-veil" style="--t:${-t}ms"><div class="bn-sheet win" style="--pc:${pc}">
      <div class="bn-claim-head"><span class="bn-bingo">BINGO!</span><span>${nameOf(players, c.pid)}${botMark(players, c.pid)} claims ${PRIZE[c.prize]}</span></div>
      ${cardGrid(c.cells, { marked: c.marked, line: c.line, cls: `check ${c.prize}`, t })}
      <div class="bn-verdict" style="--t:${-t}ms">✓ ${c.prize === 'line' ? 'A full line' : 'Every number'}, all called. ${nameOf(players, c.pid)} wins ${PRIZE[c.prize]}!</div>
      ${more}
      <p class="bn-foot">${v.prize === 'line' ? 'Next: full house.' : 'That ends the round.'} ${nameOf(players, v.caller)} continues.</p>
    </div></div>`;
  }
  if (!c.ok && t < 4200) {
    return `<div class="bn-veil fleeting" style="--t:${-t}ms"><div class="bn-sheet bad">
      <div class="bn-claim-head"><span class="bn-bingo">BINGO?</span><span>${nameOf(players, c.pid)} claims ${PRIZE[c.prize]}</span></div>
      ${cardGrid(c.cells, { marked: c.marked, line: c.line, cls: 'check', t, bad: true })}
      <div class="bn-verdict">✕ Not yet: ${c.line.filter((i) => !c.marked[i]).length} missing. Benched for 3 balls.</div>
    </div></div>`;
  }
  return '';
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { tab: 0, buzz: null, oops: null, balls: null, round: 0 };

function renderPhone(el, v, ctx) {
  useGameCss('bingo');
  const { send, players } = ctx;
  if (v.spectator) {
    const last = v.called[v.called.length - 1];
    el.innerHTML = `<div class="bn-phone"><p class="muted center">Watching this round on the main screen.</p>${last ? `<div class="bn-called">${letter(last)} ${last} was called</div>` : ''}</div>`;
    return;
  }
  const me = players[v.me];
  const last = v.called[v.called.length - 1];
  const called = new Set(v.called);

  // Sounds and vibrations, once each: a win, a false claim, a new ball
  // (a chime and a buzz when it is on my card and I mark by hand).
  if (ui.round === v.round) {
    if (ui.buzz != null && v.buzz > ui.buzz) { vibrate([120, 60, 120, 60, 320], { silent: true }); sound('win'); }
    if (ui.oops != null && v.oops > ui.oops) { vibrate([450], { silent: true }); sound('lose'); }
    if (ui.balls != null && v.called.length > ui.balls && last) {
      if (!v.auto && v.cards.some((c) => c.cells.includes(last))) vibrate(35);
      else sound('tick');
    }
  } else ui.tab = 0;
  ui.buzz = v.buzz; ui.oops = v.oops; ui.balls = v.called.length; ui.round = v.round;
  if (ui.tab >= v.cards.length) ui.tab = 0;

  const card = v.cards[ui.tab];
  const callerName = nameOf(players, v.caller);
  let head;
  if (v.phase === 'over') head = `Round ${v.round} is over`;
  else if (!last) head = v.is_caller ? 'You call the balls' : `${callerName} calls the first ball`;
  else head = `<span class="bn-hl c-${letter(last)}">${letter(last)} ${last}</span> was called`;

  const tabs = v.cards.length > 1
    ? `<div class="bn-tabs">${v.cards.map((c, k) => `<button class="bn-tab ${k === ui.tab ? 'on' : ''}" data-tab="${k}">Card ${k + 1}</button>`).join('')}</div>` : '';

  const marked = card.daubed.map((d, i) => d && (i === FREE || called.has(card.cells[i])));
  const winLine = v.winners.find((w) => w.pid === v.me && w.card === ui.tab && w.prize === v.prize && v.phase !== 'over');
  const grid = cardGrid(card.cells, { marked, line: winLine ? winLine.line : [], cls: `phone ${v.phase === 'over' ? '' : 'live'}`, live: v.phase !== 'over' });

  let claimBtn = '';
  if (v.phase !== 'over') {
    let label = 'BINGO!', sub = '';
    if (v.won) { label = 'BINGO ✓'; sub = v.prize === 'line' ? 'You won the line' : 'You won the full house'; }
    else if (v.bench_left) { sub = `On the bench: ${v.bench_left} more ball${v.bench_left === 1 ? '' : 's'}`; }
    else if (!v.called.length) sub = 'Wait for the first ball';
    else sub = `Playing for ${PRIZE[v.prize]}`;
    claimBtn = `<button class="bn-claim ${v.won ? 'won' : ''}" data-a="claim" ${v.can_claim ? '' : 'disabled'}><b>${label}</b><small>${sub}</small></button>`;
  }

  let callerBox = '';
  if (v.phase === 'over') {
    callerBox = `<button class="btn primary big bn-wide" data-a="rematch">New round</button>`;
  } else if (v.is_caller) {
    if (v.phase === 'check') callerBox = `<button class="btn primary big bn-wide" data-a="continue">Continue${v.prize === 'line' ? ' to full house' : ''}</button>`;
    else callerBox = `<button class="btn primary big bn-wide bn-next" data-a="call" ${v.can_call ? '' : 'disabled'}>${v.called.length ? 'Next ball' : 'Draw the first ball'}</button>`;
  } else if (v.phase === 'check') {
    callerBox = `<div class="pill">The main screen is checking a card…</div>`;
  }

  const setup = v.can_cards
    ? `<div class="bn-seg"><span>Cards</span>${[1, 2].map((n) => `<button class="${v.cards.length === n ? 'on' : ''}" data-cards="${n}">${n}</button>`).join('')}</div>` : '';

  // My own claim's outcome, until the next claim (or the bench is over).
  let over = '';
  const c = v.claim;
  if (c && c.pid === v.me && v.phase !== 'over' && (c.ok ? v.phase === 'check' || v.won : v.bench_left > 0)) {
    const missing = c.line.filter((i) => !c.marked[i]).length;
    over = c.ok
      ? `<div class="bn-result good">BINGO ✓ You win ${PRIZE[c.prize]}! <span>+${c.prize === 'line' ? 1 : 2} ★ · ${v.seats[v.me].score} in total</span></div>`
      : `<div class="bn-result bad">Not yet: ${missing} number${missing === 1 ? '' : 's'} missing <span>Benched for ${v.bench_left} more ball${v.bench_left === 1 ? '' : 's'}</span></div>`;
  }
  if (v.phase === 'over') {
    const mine = v.winners.filter((w) => w.pid === v.me);
    over = `<div class="bn-result ${mine.length ? 'good' : ''}">${mine.length ? `You won ${mine.map((w) => PRIZE[w.prize]).join(' and ')}!` : 'No prize this round.'} <span>★ ${v.seats[v.me].score} in total</span></div>`;
  }

  const root = freshRoot(el);
  root.innerHTML = `<div class="bn-phone">
    <div class="bn-who">${esc(me?.name || 'You')} · card ${ui.tab + 1} of ${v.cards.length}</div>
    <div class="bn-called">${head}</div>
    ${over}${tabs}
    ${grid}
    <div class="bn-tools">
      <label class="bn-switch"><input type="checkbox" data-a="auto" ${v.auto ? 'checked' : ''}><i></i><span>Auto-mark</span></label>
      ${setup}
    </div>
    ${v.phase !== 'over' && !v.auto ? '<p class="bn-tip">Tap a number to mark it, or switch on auto-mark.</p>' : ''}
    ${claimBtn}
    ${callerBox}
  </div>`;

  onTap(root, '.bn-card.live .bn-sq[data-i]', (sq) => {
    const i = +sq.dataset.i;
    if (i === FREE) return;
    if (!card.daubed[i] && !called.has(card.cells[i])) {
      sq.classList.remove('nope'); void sq.offsetWidth; sq.classList.add('nope');
      return;
    }
    sq.classList.toggle('dab');
    send({ type: 'daub', card: ui.tab, i });
  });
  onTap(root, '[data-tab]', (b) => { ui.tab = +b.dataset.tab; renderPhone(el, v, ctx); });
  onTap(root, '[data-cards]', (b) => send({ type: 'cards', n: +b.dataset.cards }));
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'claim' && v.can_claim) send({ type: 'claim' });
    if (a === 'call' && v.can_call) send({ type: 'call' });
    if (a === 'continue') send({ type: 'continue' });
    if (a === 'rematch') send({ type: 'rematch' });
  });
  root.querySelector('[data-a="auto"]').addEventListener('change', (e) => send({ type: 'auto', on: e.target.checked }));
}

export default {
  id: 'bingo',
  name: 'Bingo',
  blurb: 'Your card on your phone, the balls on the main screen. First to a line, then a full house.',
  players: [1, 8],
  renderTV,
  renderPhone,
};
