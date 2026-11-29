// Trivia renderers. The rules live in rust/games/trivia (wasm).
// The main screen is the quiz show: the question and four colour-and-shape coded
// answers, big, with a countdown ring and who has locked in. Then the
// reveal: the right answer stays lit, every answer shows who picked it, and
// the points fly up the leaderboard. A scoreboard reshuffles between
// questions. The phone is a four-button buzzer with the answer texts; it
// buzzes on a right or wrong answer.
//
// The countdown is only a pacing aid: the rules move on when everyone has
// answered, or when the host seat taps "Reveal now".

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const SHAPES = ['▲', '◆', '●', '■'];
const SLOT = ['Red', 'Blue', 'Yellow', 'Green'];
const CATS = {
  general: { icon: '💡', name: 'General knowledge' },
  geography: { icon: '🌍', name: 'Geography' },
  science: { icon: '🔬', name: 'Science' },
  history: { icon: '🏛️', name: 'History' },
  sport: { icon: '⚽', name: 'Sport' },
  music: { icon: '🎵', name: 'Music' },
  film: { icon: '🎬', name: 'Film & TV' },
  food: { icon: '🍝', name: 'Food & drink' },
  nature: { icon: '🌿', name: 'Nature' },
  tech: { icon: '💻', name: 'Technology' },
};
const cat = (c) => CATS[c] || { icon: '❓', name: c };
const TIME = 20; // seconds on the (purely visual) countdown
const ord = (n) => `${n}${[, 'st', 'nd', 'rd'][n % 100 > 10 && n % 100 < 14 ? 0 : n % 10] || 'th'}`;

/** Inline style that keeps a CSS animation in step across re-renders. */
const since = (t0) => `animation-delay:${-Math.max(0, Math.round(performance.now() - t0))}ms`;

function who(players) {
  return {
    name: (pid) => esc(players[pid]?.name || '?'),
    color: (pid) => colorById(players[pid]?.color).hex,
    bot: (pid) => !!players[pid]?.bot,
  };
}

function av(players, pid, cls = '', style = '') {
  const p = players[pid] || {};
  const initial = p.bot ? '🤖' : esc((String(p.name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="tq-av ${cls} ${p.bot ? 'bot' : ''}" style="--pc:${colorById(p.color).hex};${style}" title="${esc(p.name || '')}">${initial}</span>`;
}

/** Players from first to last; ties keep seat order. */
const ranked = (v) => [...v.order].sort((a, b) => v.scores[a].rank - v.scores[b].rank);

/** The order before the latest reveal, for the reshuffle. */
const rankedBefore = (v) => [...v.order].sort((a, b) =>
  (v.scores[b].points - v.scores[b].gain) - (v.scores[a].points - v.scores[a].gain));

// -------------------------------------------------------------------- TV

// When this TV first saw the current question, reveal and scoreboard.
const tv = { key: null, qAt: 0, revealAt: 0, boardAt: 0, phase: null, timer: 0, inAt: new Map(), secs: null, init: false };

function track(t, v) {
  const key = `${v.game}:${v.q}`;
  const now = performance.now();
  if (t.key !== key) { t.key = key; t.qAt = now; t.revealAt = -1e9; t.boardAt = -1e9; t.seenReveal = false; t.seenBoard = false; }
  if (v.phase === 'question' && t.phase !== 'question') t.qAt = now;
  if (v.reveal && !t.seenReveal) {
    t.seenReveal = true; t.revealAt = now;
    if (t.init) sound(v.order.some((p) => v.reveal.gains[p] > 0) ? 'win' : 'lose');
  }
  if (v.phase === 'board' && !t.seenBoard) { t.seenBoard = true; t.boardAt = now; if (t.init) sound('card'); }
  if (v.phase === 'over' && t.phase !== 'over' && t.init) sound('win');
  // When each player locked in, so their dot pops once.
  if (v.phase === 'question') for (const p of v.answered) if (!t.inAt.has(`${key}:${p}`)) t.inAt.set(`${key}:${p}`, now);
  if (t.inAt.size > 80) t.inAt.delete(t.inAt.keys().next().value);
  t.phase = v.phase;
  t.init = true;
}

/** Updates the countdown text without re-rendering the page. */
function tick() {
  const clock = document.querySelector('.tq-clock');
  if (!clock) return;
  const left = Math.max(0, TIME - (performance.now() - tv.qAt) / 1000);
  const b = clock.querySelector('b');
  const txt = `0:${String(Math.ceil(left)).padStart(2, '0')}`;
  if (b && b.textContent !== txt) b.textContent = txt;
  clock.classList.toggle('low', left <= 5 && left > 0);
  // The last five seconds tick.
  const sec = Math.ceil(left);
  if (sec <= 5 && sec > 0 && tv.secs !== sec) sound('tick');
  tv.secs = sec;
  const done = left <= 0;
  if (clock.classList.contains('done') !== done) {
    clock.classList.toggle('done', done);
    document.querySelector('.tq-status')?.classList.toggle('late', done);
  }
}

function answerTile(v, i, players, reveal) {
  const text = esc(v.question.answers[i]);
  let extra = '', cls = '';
  if (reveal) {
    const right = reveal.correct === i;
    cls = right ? 'right' : 'dim';
    const pickers = v.order.filter((p) => reveal.picks[p] === i);
    extra = `<span class="tq-pickers">${pickers.map((p) => av(players, p, 'sm')).join('')}</span>
      <span class="tq-count">${reveal.counts[i]}</span>`;
  }
  const t0 = -Math.round(performance.now() - (reveal ? tv.revealAt : tv.qAt));
  return `<div class="tq-ans tq-s${i} ${cls}" style="--k:${i};--t0:${t0}ms">
    <span class="tq-shape">${SHAPES[i]}</span><span class="tq-atext">${text}</span>${extra}
    ${reveal && reveal.correct === i ? '<span class="tq-tick">✓</span>' : ''}</div>`;
}

function sideBoard(v, players, { flying = false } = {}) {
  const W = who(players);
  const rows = ranked(v).map((p) => {
    const s = v.scores[p];
    const locked = v.phase === 'question' && v.answered.includes(p);
    const gain = flying && s.gain > 0 ? `<span class="tq-fly" style="${since(tv.revealAt + 600)}">+${s.gain}</span>` : '';
    const miss = flying && v.reveal && s.gain === 0 ? '<span class="tq-miss">✗</span>' : '';
    return `<li class="${locked ? 'locked' : ''}" style="--pc:${W.color(p)}">
      <span class="tq-rk">${s.rank}</span>${av(players, p)}<b>${W.name(p)}</b>
      ${locked ? '<span class="tq-lock" title="Locked in">🔒</span>' : ''}${miss}
      <span class="tq-pts">${s.points}</span>${gain}</li>`;
  }).join('');
  return `<aside class="tq-side"><h3>Leaderboard</h3><ol class="tq-lb">${rows}</ol></aside>`;
}

function renderTV(el, v, ctx) {
  useGameCss('trivia');
  track(tv, v);
  const { players } = ctx;
  const W = who(players);
  clearInterval(tv.timer);
  let stage = '', side = '', cls = '';
  const counter = `<span class="tq-qnum">Question <b>${v.q}</b> of ${v.count}</span>`;

  if (v.phase === 'setup') {
    cls = 'wide';
    const catChips = Object.values(CATS).map((c) => `<span class="tq-cchip">${c.icon} ${esc(c.name)}</span>`).join('');
    stage = `<div class="tq-title">
      <div class="tq-logo">Trivia<i>?</i></div>
      <p class="tq-lead"><b>${W.name(v.host)}</b> sets up the quiz on their phone</p>
      <div class="tq-setup">
        <div class="tq-opt"><small>Questions</small><b>${v.count}</b></div>
        <div class="tq-opt"><small>Categories</small><b>${v.pick_mode ? 'Pick each round' : 'Mixed'}</b></div>
        <div class="tq-opt"><small>Scoring</small><b>100 <em>+50 · +30 · +15 fastest</em></b></div>
      </div>
      <div class="tq-cats">${catChips}</div>
      <div class="tq-seats">${v.order.map((p) => `<span class="tq-seat" style="--pc:${W.color(p)}">${av(players, p)}<b>${W.name(p)}</b></span>`).join('')}</div>
    </div>`;
  } else if (v.phase === 'pick') {
    const cards = v.choices.map((c, i) => `<div class="tq-pcard" style="--k:${i}"><span>${cat(c).icon}</span><b>${esc(cat(c).name)}</b></div>`).join('');
    stage = `<div class="tq-stage">
      <div class="tq-top">${counter}</div>
      <div class="tq-pickwrap">
        <div class="tq-q">${av(players, v.picker, 'big')} <span><b>${W.name(v.picker)}</b> picks the category</span></div>
        <div class="tq-pcards">${cards}</div>
      </div></div>`;
    side = sideBoard(v, players);
  } else if (v.phase === 'question' || v.phase === 'reveal') {
    const reveal = v.phase === 'reveal' ? v.reveal : null;
    const c = cat(v.question.cat);
    const n = v.answered.length, total = v.order.length;
    const clock = reveal ? '' : `<div class="tq-clock" style="--t:${TIME}s">
        <svg viewBox="0 0 44 44"><circle class="bg" cx="22" cy="22" r="19"/><circle class="fg" cx="22" cy="22" r="19" pathLength="100" style="${since(tv.qAt)}"/></svg>
        <b>0:${TIME}</b></div>`;
    let status;
    if (reveal) {
      const right = v.order.filter((p) => reveal.gains[p] > 0);
      const best = Math.max(0, ...right.map((x) => reveal.gains[x]));
      const fastest = right.find((p) => reveal.gains[p] === best);
      status = right.length
        ? `<div class="tq-status reveal"><span>${right.length} of ${total} got it right</span>${fastest && total > 1 ? `<span class="tq-fast" style="--pc:${W.color(fastest)}">⚡ ${W.name(fastest)} was fastest</span>` : ''}</div>`
        : `<div class="tq-status reveal"><span>Nobody got this one</span></div>`;
    } else {
      const dots = v.order.map((p) => {
        const at = tv.inAt.get(`${tv.key}:${p}`);
        return av(players, p, at != null ? 'in' : 'out', at != null ? since(at) : '');
      }).join('');
      status = `<div class="tq-status"><span class="tq-lbl">Locked in</span><span class="tq-dots">${dots}</span>
        <span class="tq-n"><b>${n}</b> of ${total}</span>
        <span class="tq-hint">${players[v.host]?.bot ? 'Answer on your phones' : `${W.name(v.host)} can reveal now`}</span></div>`;
    }
    stage = `<div class="tq-stage ${reveal ? 'revealed' : ''}">
      <div class="tq-top">${counter}<span class="tq-cat">${c.icon} ${esc(c.name)}</span>${clock}</div>
      <div class="tq-q ${v.question.text.length > 80 ? 'long' : ''}">${esc(v.question.text)}</div>
      <div class="tq-grid">${[0, 1, 2, 3].map((i) => answerTile(v, i, players, reveal)).join('')}</div>
      ${status}
    </div>`;
    side = sideBoard(v, players, { flying: !!reveal });
  } else if (v.phase === 'board') {
    cls = 'wide';
    const before = rankedBefore(v);
    const rows = ranked(v).map((p, idx) => {
      const s = v.scores[p];
      const from = before.indexOf(p);
      const moved = s.prev_rank - s.rank;
      const max = Math.max(1, ...v.order.map((x) => v.scores[x].points));
      return `<li style="--pc:${W.color(p)};--d:${from - idx};--w:${(s.points / max) * 100}%;${since(tv.boardAt)}">
        <span class="tq-rk">${s.rank}</span>${av(players, p)}<b>${W.name(p)}</b>
        <span class="tq-bar"><i style="${since(tv.boardAt)}"></i></span>
        ${s.gain ? `<span class="tq-gain">+${s.gain}</span>` : '<span class="tq-gain zero">+0</span>'}
        <span class="tq-move ${moved > 0 ? 'up' : moved < 0 ? 'down' : ''}">${moved > 0 ? `▲${moved}` : moved < 0 ? `▼${-moved}` : '–'}</span>
        <span class="tq-pts">${s.points}</span></li>`;
    }).join('');
    stage = `<div class="tq-board">
      <div class="tq-top">${counter}<span class="tq-cat">Scores after ${v.q} of ${v.count}</span></div>
      <ol class="tq-rows n${v.order.length}">${rows}</ol>
      <p class="tq-next">${players[v.host]?.bot ? 'Next question coming up…' : `${W.name(v.host)} starts the next question`}</p>
    </div>`;
  } else {
    cls = 'wide';
    const list = ranked(v);
    const win = v.winners;
    const title = win.length > 1 ? `${win.map(W.name).join(' & ')} share the win!` : `${W.name(win[0])} wins!`;
    const podium = list.slice(0, 3);
    const place = [1, 0, 2].filter((i) => podium[i]).map((i) => {
      const p = podium[i], s = v.scores[p];
      return `<div class="tq-pod p${s.rank}" style="--pc:${W.color(p)}">${av(players, p, 'big')}<b>${W.name(p)}</b>
        <span class="tq-pts">${s.points}</span><div class="tq-step">${s.rank === 1 ? '🏆' : s.rank}</div></div>`;
    }).join('');
    const rest = list.slice(3).map((p) => `<li style="--pc:${W.color(p)}"><span class="tq-rk">${v.scores[p].rank}</span>${av(players, p)}<b>${W.name(p)}</b><span class="tq-pts">${v.scores[p].points}</span></li>`).join('');
    stage = `<div class="tq-over">
      <div class="tq-confetti">${[...Array(18).keys()].map((k) => `<i style="--k:${k}"></i>`).join('')}</div>
      <div class="tq-win">${title}</div>
      <p class="tq-lead">${v.count} questions · ${v.scores[win[0]].right} right for the winner · Rematch on any phone</p>
      <div class="tq-podium">${place}</div>
      ${rest ? `<ol class="tq-lb rest">${rest}</ol>` : ''}
    </div>`;
  }

  el.innerHTML = `<div class="tq-tv ${cls}">${stage}${side}</div>`;
  if (v.phase === 'question') { tick(); tv.timer = setInterval(tick, 250); }
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ph = { buzzed: null, pending: null, shown: null };

function renderPhone(el, v, ctx) {
  useGameCss('trivia');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = `<div class="tq-phone"><div class="tq-card"><h2>Watching</h2><p class="muted">This quiz is under way. You can join the next one from the lobby.</p></div></div>`;
    return;
  }
  const W = who(players);
  const key = `${v.game}:${v.q}`;
  if (ph.pending && (ph.pending.key !== key || v.my_choice != null || v.phase !== 'question')) ph.pending = null;
  const mine = v.my_choice ?? (ph.pending ? ph.pending.choice : null);
  const place = `${ord(v.rank)} place`;
  const status = v.phase === 'setup' ? '' : `<div class="tq-me"><span>${v.points} points</span><span>${v.order.length > 1 ? place : ''}</span></div>`;

  // Buzz once per reveal: right or wrong.
  if (v.reveal && ph.buzzed !== key) {
    ph.buzzed = key;
    if (v.reveal.gains[v.me] > 0) { vibrate([60, 50, 60, 50, 120], { silent: true }); sound('win'); }
    else { if (v.reveal.picks[v.me] != null) vibrate(400, { silent: true }); sound('lose'); }
  }

  let body = '';
  if (v.phase === 'setup') {
    if (v.can_config) {
      body = `<div class="tq-card"><h2>Set up the quiz</h2>
        <div class="tq-field"><small>Questions</small><div class="tq-seg">${v.counts.map((n) =>
          `<button class="${n === v.count ? 'on' : ''}" data-count="${n}">${n}</button>`).join('')}</div></div>
        <div class="tq-field"><small>Categories</small><div class="tq-seg two">
          <button class="${v.pick_mode ? '' : 'on'}" data-pick="0">Mixed</button>
          <button class="${v.pick_mode ? 'on' : ''}" data-pick="1">Pick each round</button></div>
          <p class="muted small">${v.pick_mode ? 'Each round a player picks one of three categories.' : 'Questions mix all ten categories.'}</p></div>
        </div>
        <button class="btn primary big tq-go" data-a="start">Start the quiz</button>`;
    } else {
      body = `<div class="tq-card"><h2>Get ready</h2><p class="muted"><b>${W.name(v.host)}</b> is setting up: ${v.count} questions, ${v.pick_mode ? 'a category pick each round' : 'mixed categories'}.</p>
        <p class="muted small">Answer on this phone. Right answers score 100, and the fastest right answers get +50, +30 and +15.</p></div>`;
    }
  } else if (v.phase === 'pick') {
    if (v.can_pick) {
      body = `<p class="tq-sub">Question ${v.q} of ${v.count}</p><h2 class="tq-h">${v.picker === v.me ? 'Pick the category' : `Pick for ${W.name(v.picker)}`}</h2>
        <div class="tq-pbtns">${v.choices.map((c) => `<button class="tq-pbtn" data-cat="${c}"><span>${cat(c).icon}</span>${esc(cat(c).name)}</button>`).join('')}</div>`;
    } else {
      body = `<div class="tq-card"><h2>${W.name(v.picker)} is picking…</h2><p class="muted">${v.choices.map((c) => `${cat(c).icon} ${esc(cat(c).name)}`).join(' · ')}</p></div>`;
    }
  } else if (v.phase === 'question') {
    const locked = mine != null;
    const c = cat(v.question.cat);
    const btns = [0, 1, 2, 3].map((i) => `<button class="tq-btn tq-s${i} ${locked ? (mine === i ? 'chosen' : 'off') : ''}" data-choice="${i}"
        ${locked ? 'disabled' : ''} aria-label="${SLOT[i]} ${SHAPES[i]}: ${esc(v.question.answers[i])}">
        <span class="tq-shape">${SHAPES[i]}</span><span class="tq-atext">${esc(v.question.answers[i])}</span></button>`).join('');
    const n = v.answered.length + (ph.pending && v.my_choice == null ? 1 : 0);
    body = `<p class="tq-sub">Question ${v.q} of ${v.count} · ${c.icon} ${esc(c.name)}</p>
      <h2 class="tq-h">${locked ? 'Locked in!' : 'Pick an answer'}</h2>
      <div class="tq-btns">${btns}</div>
      <p class="tq-wait">${locked ? `Eyes on the main screen · ${n} of ${v.order.length} answered` : 'Shapes match the main screen. Faster right answers score more.'}</p>
      ${v.can_reveal ? `<button class="btn tq-reveal" data-a="reveal">Reveal now <small>${n} of ${v.order.length} answered</small></button>` : ''}`;
  } else if (v.phase === 'reveal' || v.phase === 'board') {
    const r = v.reveal;
    const gain = r?.gains[v.me] ?? 0;
    const picked = r?.picks[v.me];
    const right = r ? `<span class="tq-mini tq-s${r.correct}">${SHAPES[r.correct]}</span> ${esc(v.question.answers[r.correct])}` : '';
    let card;
    if (v.phase === 'board') {
      card = `<div class="tq-card"><h2>You're ${ord(v.rank)}</h2><p class="muted">${gain > 0 ? `+${gain} on that one · ` : ''}${v.points} points after ${v.q} of ${v.count} questions</p></div>`;
    } else if (gain > 0) {
      card = `<div class="tq-result good"><div class="tq-big">Right!</div><div class="tq-plus">+${gain}</div>
        <p>${gain > 100 ? `Speed bonus +${gain - 100}` : 'No speed bonus this time'}</p></div>`;
    } else if (picked != null) {
      const said = `<span class="tq-mini tq-s${picked}">${SHAPES[picked]}</span> ${esc(v.question.answers[picked])}`;
      card = `<div class="tq-result bad"><div class="tq-big">Not quite</div><p>You said ${said} · +0</p><p>It was ${right}</p></div>`;
    } else {
      card = `<div class="tq-result none"><div class="tq-big">Too late</div><p>It was ${right}</p></div>`;
    }
    const last = v.q >= v.count;
    body = `<p class="tq-sub">Question ${v.q} of ${v.count}</p>${card}
      ${v.can_next ? `<button class="btn primary big tq-go" data-a="next">${v.phase === 'reveal' ? (last ? 'Final results' : 'Show the scores') : 'Next question'}</button>`
    : `<p class="tq-wait">${W.name(v.host)} moves on</p>`}`;
  } else {
    const won = v.winners.includes(v.me);
    body = `<div class="tq-result ${won ? 'good' : 'none'}"><div class="tq-big">${won ? (v.winners.length > 1 ? 'Shared win!' : 'You win! 🏆') : `${ord(v.rank)} place`}</div>
      <p>${v.points} points · ${v.scores[v.me].right} of ${v.count} right</p></div>
      <button class="btn primary big tq-go" data-a="rematch">Rematch</button>`;
  }

  // The result card pops in once per question, not on every re-render.
  const shownKey = `${key}:${v.phase}`;
  if (ph.shown === shownKey) body = body.replace('class="tq-result ', 'class="tq-result seen ');
  ph.shown = shownKey;

  el = freshRoot(el);
  el.innerHTML = `<div class="tq-phone">${status}${body}</div>`;

  onTap(el, '[data-choice]', (b) => {
    if (mine != null || !v.can_answer) return;
    const choice = +b.dataset.choice;
    ph.pending = { key, choice };
    vibrate(20, { silent: true });
    sound('tick');
    send({ type: 'answer', choice, q: v.q - 1 });
    renderPhone(el.parentNode, v, ctx);
  });
  onTap(el, '[data-count]', (b) => send({ type: 'config', count: +b.dataset.count }));
  onTap(el, '[data-pick]', (b) => send({ type: 'config', pick: b.dataset.pick === '1' }));
  onTap(el, '[data-cat]', (b) => send({ type: 'pick', cat: b.dataset.cat }));
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'start') send({ type: 'start' });
    if (a === 'reveal') send({ type: 'reveal', q: v.q - 1 });
    if (a === 'next') send({ type: 'next', q: v.q - 1 });
    if (a === 'rematch') send({ type: 'rematch' });
  });
}

export default {
  id: 'trivia',
  name: 'Trivia',
  blurb: 'A quiz show: questions on the main screen, your phone is the buzzer. Fast and right wins.',
  players: [1, 8],
  renderTV,
  renderPhone,
  // Bots answer one by one at a human-ish pace, and a bot host lets the
  // reveal and the scoreboard sink in before moving on.
  get botDelay() {
    if (tv.phase === 'question') return 1200 + Math.random() * 1800;
    if (tv.phase === 'reveal') return 5500;
    if (tv.phase === 'board') return 4000;
    if (tv.phase === 'pick') return 2500;
    return 1500;
  },
};
