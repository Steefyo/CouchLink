// Mastermind renderers. The rules live in rust/games/mastermind (wasm).
// The main screen is the public table: every codebreaker's board with feedback pins
// only (black: right colour, right place; white: right colour, wrong place)
// and the guesses used, behind a shield that hides the code. At the end of
// a round the shield lifts and every guess shows in colour. The phone is
// your own board: compose a guess from the colour pegs, see your pins, and
// in a duel set the code your opponent has to crack. Every peg carries its
// number as well as its colour.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const NAMES = ['Red', 'Blue', 'Green', 'Yellow', 'Purple', 'Orange', 'Cyan', 'Pink'];
const ord = (n) => `${n}${[, 'st', 'nd', 'rd'][n % 100 > 10 && n % 100 < 14 ? 0 : n % 10] || 'th'}`;
/** Inline style that keeps a CSS animation in step across re-renders. */
const since = (t0) => `animation-delay:${-Math.max(0, Math.round(performance.now() - t0))}ms`;
const plural = (n, w) => `${n} ${n === 1 ? w : w.endsWith('s') ? `${w}es` : `${w}s`}`;
const TOAST = 3200;

function who(players) {
  return {
    name: (pid) => esc(players[pid]?.name || '?'),
    color: (pid) => colorById(players[pid]?.color).hex,
    bot: (pid) => (players[pid]?.bot ? '<small class="mm-bot" title="Bot">🤖</small>' : ''),
  };
}

// ---------------------------------------------------------------- pieces

const peg = (c, cls = '', style = '') => (c == null
  ? `<span class="mm-peg empty ${cls}"></span>`
  : `<span class="mm-peg c${c} ${cls}" role="img" aria-label="${NAMES[c]}"${style ? ` style="${style}"` : ''}>${c + 1}</span>`);
const hidden = (cls = '') => `<span class="mm-peg hide ${cls}" aria-label="hidden"></span>`;
const code = (c, cls = '', style = '') => `<span class="mm-code">${c.map((x) => peg(x, cls, style)).join('')}</span>`;

function pins(b, w, n, cls = '') {
  let h = '';
  for (let i = 0; i < n; i++) h += `<i class="${i < b ? 'b' : i < b + w ? 'w' : ''}"></i>`;
  return `<span class="mm-pins n${n} ${cls}" role="img" aria-label="${b} black, ${w} white">${h}</span>`;
}

const optsLine = (v) => `${v.opts.pegs} pegs · ${v.opts.colours} colours · ${v.opts.dupes ? 'repeats allowed' : 'no repeats'} · ${v.max_guesses} guesses`;
const modeName = (v) => (v.mode === 'duel' ? 'Duel' : 'Codebreakers race');

const legend = `<div class="mm-legend"><span>${pins(1, 0, 1, 'one')} right colour, right place</span>
  <span>${pins(0, 1, 1, 'one')} right colour, wrong place</span></div>`;

function standings(v) {
  return [...v.order].sort((a, b) => (v.wins[b] - v.wins[a]) || (v.used[a] - v.used[b]));
}

// -------------------------------------------------------------------- TV

// Per round: how many rows each board had and when its latest row came in
// (its pins pop in once, in step across re-renders), who has solved, and
// the toasts for fresh solves.
const tv = { key: null, rows: {}, rowAt: {}, solved: {}, toasts: [], timer: 0, revealAt: 0, phase: null, args: null };
const POP = 900;
/** Inline style for a row whose pins pop in, started at t0. */
const popStyle = (t0) => `--t0:${-Math.max(0, Math.round(performance.now() - t0))}ms`;

function trackTV(v) {
  const key = `${v.game}:${v.round}`;
  const now = performance.now();
  const first = tv.phase === null;
  if (tv.key !== key) {
    tv.key = key;
    tv.rows = {};
    tv.rowAt = {};
    tv.solved = {};
    tv.toasts = [];
    // A TV that opens mid-round does not replay what already happened.
    for (const p of v.order) { tv.rows[p] = first ? v.boards[p].used : 0; tv.solved[p] = first && v.boards[p].solved; }
  }
  let newPins = false, newSolve = false;
  for (const p of v.order) {
    const b = v.boards[p];
    if (b.used > (tv.rows[p] ?? b.used)) { newPins = true; tv.rowAt[p] = now; }
    tv.rows[p] = b.used;
    if (b.solved && !tv.solved[p]) { tv.toasts.push({ pid: p, at: now, n: b.used }); newSolve = true; }
    tv.solved[p] = b.solved;
  }
  if (newSolve) sound('win');
  else if (newPins) sound('tick');
  if (v.phase !== tv.phase) {
    tv.revealAt = first ? now - 1e5 : now;
    if (!first && v.phase === 'reveal' && !newSolve) sound(v.reveal?.winner ? 'card' : 'lose');
  }
  tv.phase = v.phase;
  tv.toasts = tv.toasts.filter((t) => now - t.at < TOAST);
}

function renderTV(el, v, ctx) {
  useGameCss('mastermind');
  const W = who(ctx.players);
  tv.args = [el, v, ctx];
  trackTV(v);
  drawTV(el, v, W);
}

function boardTV(v, pid, W, { duel = false } = {}) {
  const b = v.boards[pid];
  const n = v.opts.pegs;
  const guesses = v.reveal?.guesses?.[pid];
  const winner = v.reveal?.winner === pid && v.phase !== 'play';
  const cur = v.turn === pid;
  let rows = '';
  for (let i = 0; i < v.max_guesses; i++) {
    const used = i < b.used;
    const at = tv.rowAt[pid] ?? -1e9;
    const fresh = used && i === b.used - 1 && performance.now() - at < POP;
    const pegs = used
      ? (guesses ? guesses[i].map((c) => peg(c, '', since(tv.revealAt))).join('') : Array.from({ length: n }, () => hidden()).join(''))
      : Array.from({ length: n }, () => peg(null)).join('');
    const p = used ? b.pins[i] : [0, 0];
    const hit = used && p[0] === n;
    rows += `<div class="mm-row ${used ? 'used' : ''} ${fresh ? 'fresh' : ''} ${hit ? 'hit' : ''} ${cur && i === b.used ? 'next' : ''}"${fresh ? ` style="${popStyle(at)}"` : ''}>
      <span class="mm-num">${i + 1}</span><span class="mm-code">${pegs}</span>${pins(p[0], p[1], n)}</div>`;
  }
  let status;
  if (v.phase === 'set') status = b.ready ? '<b class="ok">Code set ✓</b>' : 'Setting a code…';
  else if (b.solved) status = `<b class="ok">Cracked in ${b.used}</b>${!duel && b.place ? ` · ${ord(b.place)}` : ''}`;
  else if (b.done && v.phase === 'play') status = b.used >= v.max_guesses ? 'Out of guesses' : 'Can’t catch up';
  else if (b.done || v.phase !== 'play') status = b.used >= v.max_guesses ? 'Out of guesses' : `Stopped at ${b.used}`;
  else if (duel) status = cur ? '<b>Guessing…</b>' : `${b.used} of ${v.max_guesses} used`;
  else status = b.used ? `Guess ${b.used + 1} of ${v.max_guesses}` : 'Thinking…';
  let shield = '';
  if (duel) {
    const target = b.target;
    const tcode = v.reveal?.codes?.[target];
    shield = `<div class="mm-shield small ${tcode ? 'open' : ''}">
      <span class="lbl">${W.name(target)}’s code</span>
      ${tcode ? code(tcode, '', since(tv.revealAt)) : `<span class="mm-code">${Array.from({ length: n }, () => hidden()).join('')}</span>`}</div>`;
  }
  const wins = v.wins[pid] || 0;
  return `<div class="mm-board ${cur ? 'cur' : ''} ${b.solved ? 'solved' : ''} ${winner ? 'winner' : ''} ${b.done && !b.solved && v.phase === 'play' ? 'out' : ''}" style="--pc:${W.color(pid)}">
    <div class="mm-bhead"><i class="dot"></i><b class="nm">${W.name(pid)}</b>${W.bot(pid)}
      ${v.opts.rounds > 1 ? `<span class="mm-wins" title="Rounds won">${'★'.repeat(Math.min(wins, 5))}${wins > 5 ? wins : ''}</span>` : ''}
      ${winner ? '<span class="mm-crown">👑</span>' : ''}</div>
    <div class="mm-status">${status}</div>
    ${shield}
    <div class="mm-rows">${rows}</div>
  </div>`;
}

function drawTV(el, v, W) {
  if (!el.isConnected) return;
  const now = performance.now();
  const n = v.order.length;
  const duel = v.mode === 'duel';
  let body = '';
  const round = v.opts.rounds > 1 ? ` · Round ${Math.max(1, v.round)} of ${v.opts.rounds}` : '';

  if (v.phase === 'setup') {
    const demo = [0, 3, 1, 5];
    body = `<div class="mm-setup">
      <div class="mm-logo">${code(demo, 'big')}<h1>Mastermind</h1></div>
      <p class="mm-lead"><b>${W.name(v.host)}</b> sets up the game on their phone</p>
      <div class="mm-chips">
        <div class="mm-chip"><small>Mode</small><b>${modeName(v)}</b></div>
        <div class="mm-chip"><small>Code</small><b>${v.opts.pegs} pegs · ${v.opts.colours} colours</b></div>
        <div class="mm-chip"><small>Repeats</small><b>${v.opts.dupes ? 'Allowed' : 'None'}</b></div>
        <div class="mm-chip"><small>Rounds</small><b>${v.opts.rounds}</b></div>
      </div>
      <p class="mm-how">${duel ? 'Each of you sets a secret code on your phone for the other. Take turns guessing: fewer guesses wins.'
    : 'The main screen hides a secret code. Everyone cracks it at the same time on their own phone: fewest guesses wins, ties go to whoever finished first.'}</p>
      ${legend}
      <div class="mm-seats">${v.order.map((p) => `<span class="mm-seat" style="--pc:${W.color(p)}"><i class="dot"></i>${W.name(p)}${W.bot(p)}</span>`).join('')}</div>
    </div>`;
  } else if (v.phase === 'over') {
    const list = standings(v);
    const win = v.winners;
    const title = n === 1 ? (v.wins[win[0]] ? `${W.name(win[0])} cracked ${plural(v.wins[win[0]], 'code')}` : 'The codes held out')
      : win.length > 1 ? `${win.map(W.name).join(' & ')} share the match` : `${W.name(win[0])} wins the match!`;
    const rows = list.map((p) => {
      const place = 1 + v.order.filter((q) => (v.wins[q] > v.wins[p]) || (v.wins[q] === v.wins[p] && v.used[q] < v.used[p])).length;
      const per = v.results.map((r) => `<span class="${r.winner === p ? 'won' : ''} ${r.solved[p] ? '' : 'miss'}">${r.solved[p] ? r.used[p] : '✗'}</span>`).join('');
      return `<li class="${win.includes(p) ? 'first' : ''}" style="--pc:${W.color(p)}"><span class="pl">${win.includes(p) ? '🏆' : place}</span>
        <i class="dot"></i><b>${W.name(p)}</b>${W.bot(p)}<span class="per">${v.results.length > 1 ? per : ''}</span>
        <span class="wins">${'★'.repeat(Math.min(v.wins[p], 5))}${v.wins[p] > 5 ? v.wins[p] : ''}</span><span class="tot">${v.used[p]} guesses</span></li>`;
    }).join('');
    body = `<div class="mm-over">
      <div class="mm-confetti">${[...Array(16).keys()].map((k) => `<i class="c${k % 8}" style="--k:${k};${since(tv.revealAt)}"></i>`).join('')}</div>
      <h1>${title}</h1>
      <p class="mm-lead">${modeName(v)} · ${plural(v.opts.rounds, 'round')} · Rematch on any phone</p>
      <ol class="mm-final">${rows}</ol>
      ${v.results.length > 1 ? '<p class="mm-note">Per round: guesses used (✗ not cracked). ★ round wins.</p>' : ''}
    </div>`;
  } else {
    // set, play, reveal
    const reveal = v.phase === 'reveal';
    let banner;
    if (v.phase === 'set') banner = `<b>${v.order.filter((p) => !v.boards[p].ready).map(W.name).join(' & ')}</b> ${v.order.filter((p) => !v.boards[p].ready).length > 1 ? 'are' : 'is'} setting a secret code`;
    else if (reveal) {
      const w = v.reveal.winner;
      const wb = w && v.boards[w];
      banner = w ? `<b>${W.name(w)}</b> wins the round · cracked in ${wb.used}` : duel ? 'A drawn round' : 'Nobody cracked the code';
    } else if (duel) banner = `<b>${W.name(v.turn)}</b> is guessing ${W.name(v.boards[v.turn].target)}’s code`;
    else {
      const left = v.order.filter((p) => !v.boards[p].done).length;
      banner = `${n === 1 ? 'Crack the code' : 'Everyone is cracking the same code'}${left < n ? ` · ${left} still at it` : ''}`;
    }
    const secret = !duel ? (v.reveal?.secret
      ? `<div class="mm-shield open"><span class="lbl">The code</span>${code(v.reveal.secret, '', since(tv.revealAt))}</div>`
      : `<div class="mm-shield"><span class="lbl">Secret code</span><span class="mm-code">${Array.from({ length: v.opts.pegs }, () => hidden()).join('')}</span></div>`) : '';
    const boards = v.order.map((p) => boardTV(v, p, W, { duel })).join('');
    const toasts = tv.toasts.map((t, k) => `<div class="mm-toast" style="--pc:${W.color(t.pid)};--k:${k};${since(t.at)}">
      <b>${W.name(t.pid)}</b> cracked it in ${t.n}!</div>`).join('');
    body = `<div class="mm-play ${duel ? 'duel' : 'race'} ${reveal ? 'reveal' : ''}">
      <div class="mm-top">
        <div class="mm-title"><h1>Mastermind</h1><small>${modeName(v)}${round}</small></div>
        <div class="mm-banner">${banner}</div>
        ${secret}
      </div>
      <div class="mm-boards" style="--n:${n};--pegs:${v.opts.pegs};--rows:${v.max_guesses}">${boards}</div>
      <div class="mm-foot">${legend}<span class="mm-opts">${optsLine(v)}</span>
        ${reveal ? `<span class="mm-next">${W.name(v.host)} starts the ${v.round >= v.opts.rounds ? 'final results' : 'next round'}</span>` : ''}</div>
      <div class="mm-toasts">${toasts}</div>
    </div>`;
  }
  el.innerHTML = `<div class="mm-tv">${body}</div>`;
  clearTimeout(tv.timer);
  if (tv.toasts.length) {
    const end = Math.min(...tv.toasts.map((t) => t.at + TOAST));
    tv.timer = setTimeout(() => {
      if (!tv.args) return;
      const [e, vv, c] = tv.args;
      tv.toasts = tv.toasts.filter((t) => performance.now() - t.at < TOAST);
      drawTV(e, vv, who(c.players));
    }, Math.max(0, end - now) + 30);
  }
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

// draft: the guess (or code) being composed; key: the round it belongs to.
const ph = { key: null, draft: [], cursor: 0, sent: -1, buzzSolve: null, buzzTurn: null, buzzEnd: null, editing: false, rows: -1, rowAt: -1e9, openTheirs: false };

function resetDraft(n) {
  ph.draft = Array(n).fill(null);
  ph.cursor = 0;
}

function renderPhone(el, v, ctx) {
  useGameCss('mastermind');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = '<div class="mm-phone"><div class="mm-card"><h2>Watching</h2><p class="muted">This game is under way. You can join the next one from the lobby.</p></div></div>';
    return;
  }
  const W = who(players);
  const n = v.opts.pegs;
  const key = `${v.game}:${v.round}:${v.phase === 'set' ? 'set' : 'play'}:${n}`;
  if (ph.key !== key) { ph.key = key; resetDraft(n); ph.sent = -1; ph.editing = false; }
  if (ph.sent >= 0 && v.rows.length > ph.sent) ph.sent = -1;
  if (ph.rows >= 0 && v.rows.length > ph.rows && v.phase === 'play') {
    ph.rowAt = performance.now();
    if (!v.solved) sound('tick');
  }
  ph.rows = v.rows.length;
  const popAt = performance.now() - ph.rowAt < POP ? ph.rowAt : null;
  const host = el; // el becomes a fresh root below; redraws must start from the original
  const rerender = () => renderPhone(host, v, ctx);
  const roundKey = `${v.game}:${v.round}`;

  // Buzzes: you cracked it, your turn in a duel, the round's result.
  if (v.solved && ph.buzzSolve !== roundKey) { ph.buzzSolve = roundKey; vibrate([80, 60, 80, 60, 260]); }
  const myTurn = v.mode === 'duel' && v.can_guess;
  if (myTurn && ph.buzzTurn !== `${roundKey}:${v.rows.length}`) { ph.buzzTurn = `${roundKey}:${v.rows.length}`; vibrate(40); }
  if (v.phase === 'reveal' && ph.buzzEnd !== roundKey) {
    ph.buzzEnd = roundKey;
    if (v.reveal?.winner && v.reveal.winner !== v.me) sound('lose');
    else if (v.reveal?.winner === v.me) sound('win');
  }

  let body = '';
  const segs = (field, opts, cur, label = (x) => x) => `<div class="mm-seg n${opts.length}">${opts.map((o) =>
    `<button class="${o === cur ? 'on' : ''}" data-cfg="${field}" data-val="${o}">${label(o)}</button>`).join('')}</div>`;

  const palette = (live) => `<div class="mm-palette n${v.opts.colours}">${Array.from({ length: v.opts.colours }, (_, c) =>
    `<button class="mm-pick" data-c="${c}" ${live ? '' : 'disabled'} aria-label="${NAMES[c]} (${c + 1})">${peg(c)}</button>`).join('')}</div>`;
  const slots = (live) => `<div class="mm-slots">${ph.draft.map((c, i) =>
    `<button class="mm-slot ${live && i === ph.cursor ? 'at' : ''}" data-slot="${i}" ${live ? '' : 'disabled'}>${peg(c)}</button>`).join('')}</div>`;
  const myRows = (rows, { last = true } = {}) => rows.map((r, i) => {
    const pop = last && i === rows.length - 1 && popAt != null;
    return `<div class="mm-prow ${r.black === n ? 'hit' : ''} ${last && i === rows.length - 1 ? 'last' : ''} ${pop ? 'pop' : ''}"${pop ? ` style="${popStyle(popAt)}"` : ''}>
      <span class="mm-num">${i + 1}</span>${code(r.code)}${pins(r.black, r.white, n)}<span class="mm-pt">${r.black}●${r.white}○</span></div>`;
  }).join('');

  if (v.phase === 'setup') {
    if (v.can_config) {
      body = `<div class="mm-card"><h2>Set up Mastermind</h2>
        <div class="mm-field"><small>Mode</small>${v.duel_ok
    ? segs('mode', ['race', 'duel'], v.mode, (m) => (m === 'race' ? 'Race' : 'Duel'))
    : '<div class="mm-seg n1"><button class="on" disabled>Codebreakers race</button></div>'}
          <p class="muted small">${v.mode === 'duel' ? 'You each set a code for the other, then take turns guessing.' : 'The main screen hides a code; everyone cracks it at once.'}</p></div>
        <div class="mm-field"><small>Pegs</small>${segs('pegs', [4, 5], v.opts.pegs)}</div>
        <div class="mm-field"><small>Colours</small>${segs('colours', [6, 8], v.opts.colours)}</div>
        <div class="mm-field"><small>Repeated colours</small>${segs('dupes', ['true', 'false'], String(v.opts.dupes), (d) => (d === 'true' ? 'Allowed' : 'None'))}</div>
        <div class="mm-field"><small>Rounds</small>${segs('rounds', [1, 3, 5], v.opts.rounds)}</div>
        </div>
        <button class="btn primary big mm-go" data-a="start">Start</button>`;
    } else {
      body = `<div class="mm-card"><h2>Get ready</h2><p class="muted"><b>${W.name(v.host)}</b> is setting up: ${modeName(v)}, ${optsLine(v)}, ${plural(v.opts.rounds, 'round')}.</p>
        ${legend}</div>`;
    }
  } else if (v.phase === 'set') {
    const mine = v.my_code;
    const full = ph.draft.every((c) => c != null);
    const dupOk = v.opts.dupes || new Set(ph.draft.filter((c) => c != null)).size === ph.draft.filter((c) => c != null).length;
    body = `<div class="mm-phead"><h2>${mine && !ph.editing ? 'Code set ✓' : `Set a code for ${W.name(v.opp)}`}</h2>
      <p>${mine && !ph.editing ? `Waiting for ${W.name(v.opp)}…` : `${n} pegs${v.opts.dupes ? '' : ', no repeated colours'}. Keep it secret!`}</p></div>
      ${mine && !ph.editing ? `<div class="mm-mycode">${code(mine, 'big')}</div>
        <button class="btn mm-go" data-a="edit">Change code</button>`
    : `${slots(true)}${dupOk ? '' : '<p class="mm-warn">Each colour only once</p>'}${palette(true)}
        <div class="mm-btns"><button class="btn" data-a="random">Random</button>
        <button class="btn primary" data-a="setcode" ${full && dupOk ? '' : 'disabled'}>Lock in code</button></div>`}`;
  } else if (v.phase === 'play') {
    const left = v.max_guesses - v.rows.length;
    const pending = ph.sent >= 0;
    const live = v.can_guess && !pending;
    const full = ph.draft.every((c) => c != null);
    let head, sub;
    if (v.solved) { head = 'Cracked it! 🎉'; sub = `In ${plural(v.rows.length, 'guess')}${v.mode === 'race' && v.boards[v.me].place ? ` · ${ord(v.boards[v.me].place)} so far` : ''}`; }
    else if (v.done) { head = v.rows.length >= v.max_guesses ? 'Out of guesses' : 'Beaten to it'; sub = 'The code is revealed when the round ends'; }
    else if (v.mode === 'duel' && !v.can_guess) { head = `${W.name(v.turn)}’s turn`; sub = `Guessing your code · you have ${plural(left, 'guess')} left`; }
    else { head = `Guess ${v.rows.length + 1} of ${v.max_guesses}`; sub = v.rows.length ? 'Use the pins to narrow it down' : 'Tap colours to fill the row'; }
    const others = v.mode === 'race' && v.order.length > 1
      ? `<div class="mm-race">${v.order.filter((p) => p !== v.me).map((p) => {
        const b = v.boards[p];
        return `<span style="--pc:${W.color(p)}" class="${b.solved ? 'ok' : ''}"><i class="dot"></i>${W.name(p)} ${b.solved ? `✓${b.used}` : b.used}</span>`;
      }).join('')}</div>` : '';
    const compose = !v.done ? `<div class="mm-compose ${live ? '' : 'wait'}">
        <div class="mm-prow draft"><span class="mm-num">${v.rows.length + 1}</span>${slots(live)}</div>
        ${palette(live)}
        <div class="mm-btns"><button class="btn" data-a="clear" ${live && ph.draft.some((c) => c != null) ? '' : 'disabled'}>Clear</button>
        <button class="btn primary" data-a="guess" ${live && full ? '' : 'disabled'}>${pending ? 'Checking…' : 'Guess'}</button></div></div>` : '';
    const theirs = v.mode === 'duel' && v.my_code ? `<details class="mm-theirs" ${ph.openTheirs ? 'open' : ''}><summary>Your code for ${W.name(v.opp)} · ${plural(v.their_rows.length, 'guess')} so far</summary>
        <div class="mm-mycode">${code(v.my_code)}</div>${myRows(v.their_rows, { last: false })}</details>` : '';
    body = `<div class="mm-phead ${v.solved ? 'win' : ''}"><h2>${head}</h2><p>${sub}</p></div>
      ${others}
      <div class="mm-mine">${v.rows.length ? myRows(v.rows) : '<p class="mm-empty">Your guesses and their pins show here.</p>'}</div>
      ${compose}
      ${v.can_end ? `<button class="btn mm-go" data-a="end">End the round now</button>` : ''}
      ${v.done && !v.can_end ? `<div class="pill">${v.mode === 'race' ? 'Waiting for the others…' : 'Watch the main screen'}</div>` : ''}
      ${theirs}`;
  } else if (v.phase === 'reveal') {
    const r = v.reveal;
    const w = r.winner;
    const target = v.mode === 'duel' ? r.codes[v.opp] : r.secret;
    const title = w === v.me ? 'You win the round!' : w ? `${W.name(w)} wins the round` : v.mode === 'duel' ? 'A draw' : 'Nobody cracked it';
    const mine = v.solved ? `You cracked it in ${plural(v.rows.length, 'guess')}` : 'You didn’t crack it this time';
    body = `<div class="mm-result ${w === v.me ? 'good' : ''}"><div class="big">${title}</div><p>${mine}</p>
      <div class="mm-mycode">${code(target, 'big')}</div></div>
      <div class="mm-mine">${myRows(v.rows, { last: false })}</div>
      ${v.can_next ? `<button class="btn primary big mm-go" data-a="next">${v.round >= v.opts.rounds ? 'Final results' : 'Next round'}</button>`
    : `<div class="pill">${W.name(v.host)} starts the ${v.round >= v.opts.rounds ? 'final results' : 'next round'}</div>`}`;
  } else {
    const won = v.winners.includes(v.me);
    const list = standings(v);
    const place = 1 + v.order.filter((q) => (v.wins[q] > v.wins[v.me]) || (v.wins[q] === v.wins[v.me] && v.used[q] < v.used[v.me])).length;
    const title = v.order.length === 1 ? `${plural(v.wins[v.me], 'code')} cracked`
      : won ? (v.winners.length > 1 ? 'A shared win!' : 'You win! 🏆') : `${ord(place)} place`;
    body = `<div class="mm-result ${won ? 'good' : ''}"><div class="big">${title}</div>
      <p>${plural(v.wins[v.me], 'round')} won · ${v.used[v.me]} guesses in all</p></div>
      <ol class="mm-plist">${list.map((p) => `<li style="--pc:${W.color(p)}"><i class="dot"></i><b>${W.name(p)}</b><span>★ ${v.wins[p]}</span><span class="muted">${v.used[p]}</span></li>`).join('')}</ol>
      <button class="btn primary big mm-go" data-a="rematch">Rematch</button>`;
  }

  el = freshRoot(el);
  el.innerHTML = `<div class="mm-phone" style="--pc:${W.color(v.me)}">${body}</div>`;

  onTap(el, '[data-cfg]', (b) => {
    const f = b.dataset.cfg, raw = b.dataset.val;
    const val = f === 'mode' ? raw : f === 'dupes' ? raw === 'true' : +raw;
    send({ type: 'config', [f]: val });
  });
  onTap(el, '[data-c]', (b) => {
    const c = +b.dataset.c;
    let i = ph.cursor;
    if (i < 0 || i >= n) i = ph.draft.findIndex((x) => x == null);
    if (i < 0) i = n - 1;
    ph.draft[i] = c;
    const next = ph.draft.findIndex((x, k) => x == null && k > i);
    ph.cursor = next >= 0 ? next : ph.draft.findIndex((x) => x == null);
    vibrate(8, { silent: true });
    rerender();
  });
  onTap(el, '[data-slot]', (b) => {
    const i = +b.dataset.slot;
    if (ph.draft[i] != null && ph.cursor === i) ph.draft[i] = null;
    ph.cursor = i;
    rerender();
  });
  const details = el.querySelector('.mm-theirs');
  if (details) details.addEventListener('toggle', () => { ph.openTheirs = details.open; });
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'start') send({ type: 'start' });
    if (a === 'clear') { resetDraft(n); rerender(); }
    if (a === 'guess' && ph.draft.every((c) => c != null) && v.can_guess && ph.sent < 0) {
      ph.sent = v.rows.length;
      send({ type: 'guess', code: [...ph.draft] });
      resetDraft(n);
      vibrate(15, { silent: true });
      rerender();
    }
    if (a === 'random') {
      const pool = Array.from({ length: v.opts.colours }, (_, c) => c);
      ph.draft = Array.from({ length: n }, () => (v.opts.dupes ? pool[Math.floor(Math.random() * pool.length)]
        : pool.splice(Math.floor(Math.random() * pool.length), 1)[0]));
      ph.cursor = n;
      rerender();
    }
    if (a === 'setcode' && ph.draft.every((c) => c != null)) { send({ type: 'set_code', code: [...ph.draft] }); ph.editing = false; vibrate(20, { silent: true }); }
    if (a === 'edit') { ph.editing = true; ph.draft = [...v.my_code]; ph.cursor = n; rerender(); }
    if (a === 'end') send({ type: 'end_round' });
    if (a === 'next') send({ type: 'next' });
    if (a === 'rematch') send({ type: 'rematch' });
  });
}

export default {
  id: 'mastermind',
  name: 'Mastermind',
  blurb: 'Crack the hidden code with black and white pins. Race everyone at once, or duel with your own codes.',
  players: [1, 8],
  renderTV,
  renderPhone,
};
