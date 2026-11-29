// Wordle renderers. The rules live in rust/games/wordle (wasm).
// The main screen is the race: one card per player with their colour rows but no
// letters (like a share grid), guesses used and who has solved it, plus
// the leaderboard. When the round ends the word flips in big and every
// card fills in its letters. The phone is your own board and a keyboard
// coloured by what you have learned; it shakes on a word that isn't in the
// list and buzzes when you solve it.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const KEYS = ['qwertyuiop', 'asdfghjkl', '+zxcvbnm<'];
const MARK = ['no', 'near', 'yes'];
const ord = (n) => `${n}${[, 'st', 'nd', 'rd'][n % 100 > 10 && n % 100 < 14 ? 0 : n % 10] || 'th'}`;
/** Inline style that keeps a CSS animation in step across re-renders. */
const since = (t0, extra = 0) => `animation-delay:${Math.round(extra - (performance.now() - t0))}ms`;

function who(players) {
  return {
    name: (pid) => esc(players[pid]?.name || '?'),
    color: (pid) => colorById(players[pid]?.color).hex,
    bot: (pid) => !!players[pid]?.bot,
  };
}

function av(players, pid, cls = '') {
  const p = players[pid] || {};
  const initial = p.bot ? '🤖' : esc((String(p.name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="wd-av ${cls} ${p.bot ? 'bot' : ''}" style="--pc:${colorById(p.color).hex}" title="${esc(p.name || '')}">${initial}</span>`;
}

const ranked = (v) => [...v.order].sort((a, b) => v.scores[a].rank - v.scores[b].rank);

/** Remembers when each thing (row, reveal…) was first seen, so animations
 *  play once and continue smoothly through re-renders. */
function firstSeen(store, key) {
  if (!store.has(key)) store.set(key, performance.now());
  return store.get(key);
}

/** One row of tiles. letters: string or ''; marks: "20110" or ''. */
function tiles(letters, marks, { cls = '', t0 = null, step = 0 } = {}) {
  let h = `<div class="wd-row ${cls}">`;
  for (let i = 0; i < 5; i++) {
    const l = letters ? letters[i] || '' : '';
    const m = marks ? MARK[+marks[i]] : '';
    const anim = t0 != null && marks ? ` flip" style="${since(t0, i * step)}` : '';
    h += `<span class="wd-t ${m || (l ? 'typed' : '')}${anim}">${esc(l.toUpperCase())}</span>`;
  }
  return h + '</div>';
}

// -------------------------------------------------------------------- TV

const tv = { key: null, seen: new Map(), phase: null };

function boardCard(v, pid, players, open) {
  const W = who(players);
  const b = v.boards[pid];
  const key = `${v.game}:${v.round}`;
  let rows = '';
  for (let i = 0; i < v.max_guesses; i++) {
    const m = b.marks[i];
    const l = open && b.letters ? b.letters[i] : '';
    if (m) {
      const t0 = firstSeen(tv.seen, `${key}:${pid}:${i}${open ? ':open' : ''}`);
      rows += tiles(l, m, { t0, step: open ? 90 : 70 });
    } else rows += tiles('', '', { cls: b.done ? 'unused' : '' });
  }
  let badge;
  if (b.solved) badge = `<span class="wd-badge win">${b.solved <= 3 ? ['🥇', '🥈', '🥉'][b.solved - 1] : '✓'} ${ord(b.solved)} · ${b.used}/6</span>`;
  else if (b.done) badge = `<span class="wd-badge out">${open ? 'Missed' : 'Out of guesses'}</span>`;
  else badge = `<span class="wd-badge go">${b.used}/6 <i class="wd-dots"><b></b><b></b><b></b></i></span>`;
  const gain = open ? `<span class="wd-gain ${b.gain ? '' : 'zero'}" style="${since(firstSeen(tv.seen, `${key}:gain`), 900)}">+${b.gain}</span>` : '';
  return `<div class="wd-card ${b.solved ? 'solved' : b.done ? 'failed' : ''}" style="--pc:${W.color(pid)}">
    <div class="wd-chead">${av(players, pid)}<b>${W.name(pid)}</b>${gain}</div>
    <div class="wd-grid ${open ? 'open' : ''}">${rows}</div>
    <div class="wd-cfoot">${badge}</div>
  </div>`;
}

function sideBoard(v, players) {
  const W = who(players);
  const rows = ranked(v).map((p) => {
    const s = v.scores[p];
    return `<li style="--pc:${W.color(p)}"><span class="wd-rk">${s.rank}</span>${av(players, p)}<b>${W.name(p)}</b><span class="wd-pts">${s.points}</span></li>`;
  }).join('');
  const past = v.history.slice(-6).map((h) => `<span class="wd-pastw">${esc(h.word.toUpperCase())}</span>`).join('');
  return `<aside class="wd-side"><h3>Leaderboard</h3><ol class="wd-lb">${rows}</ol>
    ${past ? `<h3>Words so far</h3><div class="wd-past">${past}</div>` : ''}</aside>`;
}

function logo(word = 'WORDLE', marks = '202120') {
  return `<div class="wd-logo">${[...word].map((c, i) => `<span class="wd-t ${MARK[+marks[i]]}" style="--k:${i}">${c}</span>`).join('')}</div>`;
}

function renderTV(el, v, ctx) {
  useGameCss('wordle');
  const { players } = ctx;
  const W = who(players);
  const key = `${v.game}:${v.round}`;
  if (tv.key !== key) { tv.key = key; tv.seen = new Map(); }
  tv.phase = v.phase;
  let html;

  if (v.phase === 'setup') {
    html = `<div class="wd-tv wide"><div class="wd-title">
      ${logo()}
      <p class="wd-lead"><b>${W.name(v.host)}</b> sets up the game on their phone</p>
      <div class="wd-opts">
        <div class="wd-opt"><small>Rounds</small><b>${v.rounds}</b></div>
        <div class="wd-opt"><small>Guesses</small><b>6 each</b></div>
        <div class="wd-opt"><small>Scoring</small><b>600 → 100 <em>+50 · +30 · +15 first solvers</em></b></div>
      </div>
      <div class="wd-how">
        <span class="wd-t yes">T</span><span>right place</span>
        <span class="wd-t near">R</span><span>in the word</span>
        <span class="wd-t no">X</span><span>not in it</span>
      </div>
      <div class="wd-seats">${v.order.map((p) => `<span class="wd-seat" style="--pc:${W.color(p)}">${av(players, p)}<b>${W.name(p)}</b></span>`).join('')}</div>
    </div></div>`;
  } else if (v.phase === 'play' || v.phase === 'reveal') {
    const open = v.phase === 'reveal';
    const n = v.order.length;
    const done = v.order.filter((p) => v.boards[p].done).length;
    let top;
    if (open) {
      const t0 = firstSeen(tv.seen, `${key}:word`);
      const word = (v.word || '').toUpperCase();
      const solvers = v.order.filter((p) => v.boards[p].solved).length;
      top = `<div class="wd-top reveal">
        <span class="wd-rnum">Round <b>${v.round}</b> of ${v.rounds}</span>
        <div class="wd-word">${[...word].map((c, i) => `<span class="wd-t yes flip big" style="${since(t0, i * 220)}">${c}</span>`).join('')}</div>
        <span class="wd-sum">${solvers ? `${solvers} of ${n} solved it` : 'Nobody got it'}</span>
      </div>`;
    } else {
      top = `<div class="wd-top">
        <span class="wd-rnum">Round <b>${v.round}</b> of ${v.rounds}</span>
        <span class="wd-hint">Guess the five-letter word on your phones</span>
        <span class="wd-sum"><b>${v.solvers}</b> solved · ${done - v.solvers} out · ${n - done} guessing</span>
      </div>`;
    }
    const cards = v.order.map((p) => boardCard(v, p, players, open)).join('');
    const foot = open ? `<p class="wd-next">${players[v.host]?.bot ? (v.round >= v.rounds ? 'Final scores coming up…' : 'Next round coming up…') : `${W.name(v.host)} ${v.round >= v.rounds ? 'shows the final scores' : 'starts the next round'}`}</p>` : '';
    html = `<div class="wd-tv"><div class="wd-stage">${top}<div class="wd-cards n${n}">${cards}</div>${foot}</div>${sideBoard(v, players)}</div>`;
  } else {
    const list = ranked(v);
    const win = v.winners;
    const title = win.length > 1 ? `${win.map(W.name).join(' & ')} share the win!` : `${W.name(win[0])} wins!`;
    const rows = list.map((p, i) => {
      const s = v.scores[p];
      const avg = s.solved ? (s.tries / s.solved).toFixed(1) : '–';
      const grid = v.history.map((h) => {
        const t = h.tries[p];
        return `<span class="wd-hcell ${t ? 'yes' : 'no'}" title="${esc(h.word)}">${t || '✗'}</span>`;
      }).join('');
      return `<li class="${win.includes(p) ? 'top' : ''}" style="--pc:${W.color(p)};--k:${i}">
        <span class="wd-rk">${s.rank === 1 ? '🏆' : s.rank}</span>${av(players, p)}<b>${W.name(p)}</b>
        <span class="wd-hist">${grid}</span>
        <span class="wd-stat">${s.solved}/${v.history.length} solved · avg ${avg}</span>
        <span class="wd-pts">${s.points}</span></li>`;
    }).join('');
    const wordsRow = v.history.map((h) => `<span class="wd-pastw">${esc(h.word.toUpperCase())}</span>`).join('');
    html = `<div class="wd-tv wide"><div class="wd-over">
      ${logo(win.length > 1 ? 'TIED' : 'WIN', win.length > 1 ? '2222' : '222')}
      <div class="wd-win">${title}</div>
      <ol class="wd-final">${rows}</ol>
      <div class="wd-past center">${wordsRow}</div>
      <p class="wd-lead">Rematch on any phone</p>
    </div></div>`;
  }
  el.innerHTML = html;
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

// Typing lives on the phone until Enter sends it.
const ph = { key: null, typed: '', rows: 0, rejects: null, shakeAt: -1e9, msg: '', msgAt: 0, buzzed: null, seen: new Map(), last: null, sending: false, sentAt: 0, timer: 0 };

function renderPhone(el, v, ctx) {
  useGameCss('wordle');
  ph.last = { el, v, ctx };
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = `<div class="wd-phone"><div class="wd-card1"><h2>Watching</h2><p class="muted">This game is under way. You can join the next one from the lobby.</p></div></div>`;
    return;
  }
  const W = who(players);
  const key = `${v.game}:${v.round}`;
  if (ph.key !== key) {
    ph.key = key; ph.typed = ''; ph.rows = v.rows?.length || 0; ph.rejects = v.rejects; ph.msg = ''; ph.seen = new Map(); ph.sending = false;
  }
  // A guess came back: clear the typing row.
  if (v.rows && v.rows.length > ph.rows) { ph.rows = v.rows.length; ph.typed = ''; ph.msg = ''; ph.sending = false; }
  // Not in the list: shake.
  if (ph.rejects != null && v.rejects > ph.rejects) {
    ph.shakeAt = performance.now();
    ph.msg = `${(v.last_reject || '').toUpperCase()} isn't in the word list`;
    ph.msgAt = performance.now();
    ph.sending = false;
    vibrate([40, 40, 40], { silent: true });
    sound('lose');
  }
  ph.rejects = v.rejects;
  // Buzz once when this phone finishes a round.
  if (v.phase === 'play' && v.done && ph.buzzed !== key) {
    ph.buzzed = key;
    if (v.solved) { vibrate([60, 50, 60, 50, 140], { silent: true }); sound('win'); }
    else vibrate(350);
  }

  const status = v.phase === 'setup' ? ''
    : `<div class="wd-me"><span>Round ${v.round} of ${v.rounds}</span><span>${v.points} points${v.order.length > 1 ? ` · ${ord(v.rank)}` : ''}</span></div>`;
  let body = '';

  if (v.phase === 'setup') {
    if (v.can_config) {
      body = `<div class="wd-card1">${logo()}<h2>Set up the game</h2>
        <div class="wd-field"><small>Rounds</small><div class="wd-seg">${v.round_options.map((n) =>
          `<button class="${n === v.rounds ? 'on' : ''}" data-rounds="${n}">${n}</button>`).join('')}</div></div>
        <p class="muted wd-small">Everyone guesses the same word at once. Fewer guesses score more, and the first three to solve get a bonus.</p>
      </div>
      <button class="btn primary big wd-go" data-a="start">Start</button>`;
    } else {
      body = `<div class="wd-card1">${logo()}<h2>Get ready</h2><p class="muted"><b>${W.name(v.host)}</b> is setting up: ${v.rounds} rounds.</p>
        <p class="muted wd-small">Guess the hidden five-letter word in six tries on this phone. Only you see your letters until the round ends.</p></div>`;
    }
  } else if (v.phase === 'play' || v.phase === 'reveal') {
    const open = v.phase === 'reveal';
    const rows = [];
    for (let i = 0; i < 6; i++) {
      const r = v.rows[i];
      if (r) rows.push(tiles(r.word, r.marks, { t0: firstSeen(ph.seen, `${key}:${i}`), step: 160 }));
      else if (i === v.rows.length && v.can_guess) {
        const shake = performance.now() - ph.shakeAt < 600 ? `shake" style="${since(ph.shakeAt)}` : '';
        rows.push(tiles(ph.typed, '', { cls: `cur ${shake}` }));
      } else rows.push(tiles('', ''));
    }
    let note = '';
    if (open) {
      const b = v.boards[v.me];
      note = `<div class="wd-result ${v.solved ? 'good' : 'bad'}">
        <div class="wd-word sm">${[...(v.word || '').toUpperCase()].map((c) => `<span class="wd-t yes">${c}</span>`).join('')}</div>
        <p>${v.solved ? `Solved in ${v.rows.length} · <b>+${b.gain}</b>` : 'Not this time · +0'}</p></div>
        ${v.can_next ? `<button class="btn primary big wd-go" data-a="next">${v.round >= v.rounds ? 'Final scores' : 'Next round'}</button>` : `<p class="wd-wait">${W.name(v.host)} moves on</p>`}`;
    } else if (v.done) {
      const left = v.order.filter((p) => !v.boards[p].done).length;
      note = `<div class="wd-result ${v.solved ? 'good' : 'bad'}"><div class="wd-big">${v.solved ? (v.solved === 1 ? 'First! 🥇' : `Solved! ${ord(v.solved)}`) : 'Out of guesses'}</div>
        <p>${v.solved ? `In ${v.rows.length} ${v.rows.length === 1 ? 'guess' : 'guesses'}.` : 'The word is revealed on the main screen.'} ${left ? `Waiting for ${left} more…` : ''}</p></div>
        ${v.can_end ? '<button class="btn wd-end" data-a="end">End the round now</button>' : ''}`;
    } else {
      const fresh = ph.msg && performance.now() - ph.msgAt < 2500;
      note = `<p class="wd-msg ${fresh ? 'show' : ''}">${fresh ? esc(ph.msg) : `${6 - v.rows.length} ${6 - v.rows.length === 1 ? 'guess' : 'guesses'} left · ${v.solvers} solved`}</p>`;
    }
    const kb = v.can_guess ? keyboard(v.keys) : '';
    body = `<div class="wd-board">${rows.join('')}</div>${note}${kb}
      ${!v.done && v.can_end ? '<button class="btn wd-end" data-a="end">End the round now</button>' : ''}`;
  } else {
    const won = v.winners.includes(v.me);
    const s = v.scores[v.me];
    body = `<div class="wd-result ${won ? 'good' : 'none'}"><div class="wd-big">${won ? (v.winners.length > 1 ? 'Shared win!' : 'You win! 🏆') : `${ord(v.rank)} place`}</div>
      <p>${v.points} points · solved ${s.solved} of ${v.history.length}</p></div>
      <div class="wd-past center">${v.history.map((h) => `<span class="wd-pastw ${h.tries[v.me] ? 'got' : ''}">${esc(h.word.toUpperCase())}</span>`).join('')}</div>
      <button class="btn primary big wd-go" data-a="rematch">Rematch</button>`;
  }

  // Let a message fade even when nothing else changes.
  clearTimeout(ph.timer);
  if (ph.msg && v.phase === 'play') ph.timer = setTimeout(() => ph.last && renderPhone(ph.last.el, ph.last.v, ph.last.ctx), 2600);

  el = freshRoot(el);
  el.innerHTML = `<div class="wd-phone ${v.phase}">${status}${body}</div>`;

  onTap(el, '[data-key]', (b) => press(b.dataset.key));
  onTap(el, '[data-rounds]', (b) => send({ type: 'config', rounds: +b.dataset.rounds }));
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'start') send({ type: 'start' });
    if (a === 'next') send({ type: 'next', round: v.round });
    if (a === 'end') send({ type: 'end', round: v.round });
    if (a === 'rematch') send({ type: 'rematch' });
  });
}

function keyboard(keys) {
  const state = (c) => {
    const k = keys[c.charCodeAt(0) - 97];
    return k === '-' ? '' : MARK[+k];
  };
  return `<div class="wd-kb">${KEYS.map((row) => `<div class="wd-krow">${[...row].map((c) => {
    if (c === '+') return '<button class="wd-k wide" data-key="enter">Enter</button>';
    if (c === '<') return '<button class="wd-k wide" data-key="back" aria-label="Delete">⌫</button>';
    return `<button class="wd-k ${state(c)}" data-key="${c}">${c.toUpperCase()}</button>`;
  }).join('')}</div>`).join('')}</div>`;
}

/** One key press on the phone (on-screen or a real keyboard). */
function press(k) {
  if (!ph.last) return;
  const { el, v, ctx } = ph.last;
  if (v.spectator || !v.can_guess) return;
  const busy = ph.sending && performance.now() - ph.sentAt < 4000;
  if (k === 'back' && !busy) ph.typed = ph.typed.slice(0, -1);
  else if (k === 'enter') {
    if (ph.typed.length < 5) {
      ph.shakeAt = performance.now();
      ph.msg = 'Five letters, please';
      ph.msgAt = performance.now();
      vibrate(30, { silent: true });
    } else if (!busy) {
      ph.sending = true;
      ph.sentAt = performance.now();
      ctx.send({ type: 'guess', word: ph.typed, round: v.round });
    }
  } else if (busy) {
    return;
  } else if (/^[a-z]$/.test(k) && ph.typed.length < 5) {
    ph.typed += k;
  } else return;
  renderPhone(el, v, ctx);
}

let keysHooked = false;
function hookKeys() {
  if (keysHooked || typeof document === 'undefined') return;
  keysHooked = true;
  document.addEventListener('keydown', (e) => {
    if (!ph.last || !document.querySelector('.wd-kb') || e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.target.closest?.('input, textarea')) return;
    const k = e.key === 'Enter' ? 'enter' : e.key === 'Backspace' ? 'back' : e.key.toLowerCase();
    if (k === 'enter' || k === 'back' || /^[a-z]$/.test(k)) { e.preventDefault(); press(k); }
  });
}

export default {
  id: 'wordle',
  name: 'Wordle',
  blurb: 'Everyone races to guess the same five-letter word on their phones. The main screen shows only the colours.',
  players: [1, 8],
  renderTV,
  renderPhone(el, v, ctx) { hookKeys(); renderPhone(el, v, ctx); },
  // Bots think in small steps between guesses (paced by the rules); a bot
  // host lets the reveal sink in before moving on.
  get botDelay() {
    if (tv.phase === 'reveal') return 6000;
    if (tv.phase === 'setup') return 1500;
    return 1100;
  },
};
