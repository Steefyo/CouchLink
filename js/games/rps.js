// Rock Paper Scissors tournament renderers. The rules live in rust/games/rps (wasm).
// The main screen shows the bracket and the live match. Picks stay on the phones: the
// TV only shows "locked in" until both have thrown, then plays the countdown
// (Rock… Paper… Scissors… Shoot!) and reveals both hands at once. The phone is
// three huge buttons; it buzzes on each beat, and the loser's buzzes again.
//
// One match is live at a time, so the whole room watches every throw.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

// ------------------------------------------------------------- timeline

// Ms after a throw resolves. The phone and the main screen use the same numbers.
const BEAT = 420; // Rock… Paper… Scissors… Shoot!
const REVEAL = BEAT * 4 - 40; // both hands appear
const SETTLE = REVEAL + 2100; // the result stays up, then the next throw
const HOLD = REVEAL + 3300; // a finished match stays on the main screen this long
const PHONE_READY = REVEAL + 1100; // the phone's buttons come back
const WORDS = ['Rock…', 'Paper…', 'Scissors…', 'Shoot!'];
const BUZZ = [40, BEAT - 40, 40, BEAT - 40, 40, BEAT - 40, 160];

/** The countdown's beats as sounds: tick, tick, tick, snap on Shoot!, then
 *  (optionally) a result sound when the hands show. Once per throw. */
function beats(timers, end) {
  timers.forEach(clearTimeout);
  timers.length = 0;
  for (let i = 0; i < 3; i++) timers.push(setTimeout(() => sound('tick'), i * BEAT));
  timers.push(setTimeout(() => sound('card'), 3 * BEAT));
  if (end) timers.push(setTimeout(() => sound(end), REVEAL + 120));
}

const HAND_NAME = { rock: 'Rock', paper: 'Paper', scissors: 'Scissors', lizard: 'Lizard', spock: 'Spock' };

// Line icons on a 40×40 grid, drawn with currentColor.
const PATHS = {
  rock: '<path d="M7 29 L10 17 L19 9 L30 12 L35 24 L29 33 L13 34 Z"/><path d="M19 9 L21 18 L30 21"/><path d="M21 18 L15 25"/>',
  paper: '<rect x="10" y="6" width="22" height="30" rx="2"/><line x1="15" y1="14" x2="27" y2="14"/><line x1="15" y1="20" x2="27" y2="20"/><line x1="15" y1="26" x2="23" y2="26"/>',
  scissors: '<circle cx="12" cy="30" r="5"/><circle cx="28" cy="30" r="5"/><line x1="15" y1="26" x2="30" y2="6"/><line x1="25" y1="26" x2="10" y2="6"/>',
  lizard: '<circle cx="29" cy="9" r="3.5"/><path d="M27 12 Q20 18 20 25 Q20 33 10 35"/><path d="M24 17 l6 3"/><path d="M22.5 18 l-6 -2"/><path d="M20.5 26 l6 3"/><path d="M20 27 l-6 -1"/>',
  spock: '<rect x="11" y="21" width="19" height="14" rx="5"/><line x1="13" y1="21" x2="9" y2="8"/><line x1="17.5" y1="21" x2="16" y2="6"/><line x1="23.5" y1="21" x2="25" y2="6"/><line x1="28" y1="21" x2="32" y2="8"/><line x1="11" y1="28" x2="5" y2="22"/>',
};
const icon = (h, cls = '') => `<svg class="rps-ico ${cls}" viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${PATHS[h] || ''}</svg>`;
const LOCK = '<svg class="rps-ico" viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="10" y="18" width="20" height="16" rx="3"/><path d="M14 18 v-5 a6 6 0 0 1 12 0 v5"/><circle cx="20" cy="26" r="2"/></svg>';
const TROPHY = '<svg class="rps-trophy" viewBox="0 0 64 64" aria-hidden="true"><path d="M18 8h28v14a14 14 0 0 1-28 0z" fill="currentColor"/><path d="M18 12H9v4a10 10 0 0 0 10 10M46 12h9v4a10 10 0 0 1-10 10" fill="none" stroke="currentColor" stroke-width="4" stroke-linecap="round"/><rect x="29" y="35" width="6" height="10" fill="currentColor"/><rect x="20" y="45" width="24" height="8" rx="2" fill="currentColor"/></svg>';

// Animations restart on every render, so each one is delayed relative to the
// throw: an element rendered late simply starts part-way through.
const at = (ms, el) => `style="--d:${Math.round(ms - el)}ms"`;

function helpers(players) {
  const p = (pid) => players[pid] || {};
  const name = (pid) => esc(p(pid).name || '?');
  const color = (pid) => colorById(p(pid).color).hex;
  const bot = (pid) => (p(pid).bot ? '<span class="rps-bot" title="Bot">🤖</span>' : '');
  return { name, color, bot };
}

/** Score before a throw (the main screen keeps it until the hands are shown). */
const before = (L) => L.score.map((w, i) => (L.win === i ? w - 1 : w));

/** "goes to the final" / "wins the tournament" for a match the throw ended. */
function outcome(v, L) {
  const total = v.rounds.length;
  if (L.round + 1 >= total) return 'wins the tournament!';
  const next = v.rounds[L.round + 1].name;
  return next === 'Final' ? 'goes to the final!' : `is through to the ${next.toLowerCase()}!`;
}

// -------------------------------------------------------------------- TV

const tv = { seq: null, at: 0, timer: null, args: null, init: false, beats: [], lockAt: new Map() };

function renderTV(el, v, ctx) {
  useGameCss('rps');
  tv.args = [el, v, ctx];
  const now = Date.now();
  const L = v.last;
  if (L && L.seq !== tv.seq) {
    tv.seq = L.seq; tv.at = now;
    if (tv.init) beats(tv.beats, L.match_over ? 'win' : null);
  }
  tv.init = true;
  const elapsed = L ? now - tv.at : Infinity;
  const H = helpers(ctx.players);

  // The throw that just happened stays in focus until it has played out.
  const showing = L && elapsed < (L.match_over ? HOLD : SETTLE) ? L : null;
  const hide = showing && showing.match_over && elapsed < REVEAL ? showing : null;

  let stage;
  if (v.phase === 'setup') stage = setupStage(v, H);
  else if (showing) stage = throwStage(v, showing, elapsed, H);
  else if (v.phase === 'over') stage = champStage(v, H);
  else stage = liveStage(v, H);

  el.innerHTML = `<div class="rps-tv">
    <section class="rps-bracket-wrap">${v.phase === 'setup' ? entrants(v, H) : bracket(v, hide, H)}</section>
    <section class="rps-stage-wrap">${stage}${footer(v, H)}</section>
  </div>`;

  // Re-render at the next step of the timeline.
  clearTimeout(tv.timer);
  if (showing) {
    const steps = [REVEAL, showing.match_over ? HOLD : SETTLE].filter((t) => t > elapsed);
    if (steps.length) {
      tv.timer = setTimeout(() => { if (tv.args?.[0].isConnected) renderTV(...tv.args); }, steps[0] - elapsed + 30);
    }
  }
}

function entrants(v, H) {
  return `<h3 class="rps-h">Entrants <span>${v.order.length}</span></h3>
    <div class="rps-entrants">${v.order.map((pid) => `<div class="rps-entrant" style="--pc:${H.color(pid)}"><i></i><b>${H.name(pid)}</b>${H.bot(pid)}</div>`).join('')}</div>`;
}

function bracket(v, hide, H) {
  const cols = v.rounds.map((round, r) => {
    const matches = round.matches.map((m, i) => {
      const hidden = hide && hide.round === r && hide.idx === i;
      const wins = hidden ? before(hide) : m.wins;
      const winner = hidden ? null : m.winner;
      const slot = (pid, k) => {
        // A slot filled by the match whose result is still being revealed.
        if (hide && r === hide.round + 1 && i === Math.floor(hide.idx / 2) && k === hide.idx % 2) pid = null;
        if (!pid) {
          return `<div class="rps-slot ${m.bye && k === 1 ? 'bye' : 'tbd'}"><i></i><b>${m.bye && k === 1 ? 'bye' : '?'}</b></div>`;
        }
        const st = winner ? (winner === pid ? 'won' : 'lost') : '';
        const score = m.bye ? '' : `<em>${wins[k]}</em>`;
        return `<div class="rps-slot ${st}" style="--pc:${H.color(pid)}"><i></i><b>${H.name(pid)}</b>${H.bot(pid)}${score}</div>`;
      };
      return `<div class="rps-m ${m.live ? 'live' : ''} ${m.bye ? 'is-bye' : ''}">${slot(m.a, 0)}${slot(m.b, 1)}</div>`;
    }).join('');
    return `<div class="rps-col"><div class="rps-col-h">${esc(round.name)}</div><div class="rps-col-body">${matches}</div></div>`;
  }).join('');
  const champ = hide ? null : v.champion;
  const crown = `<div class="rps-col champ"><div class="rps-col-h">Champion</div><div class="rps-col-body">
    <div class="rps-m crown ${champ ? 'done' : ''}">${champ
      ? `<div class="rps-slot won" style="--pc:${H.color(champ)}"><i></i><b>${H.name(champ)}</b>🏆</div>`
      : '<div class="rps-slot tbd"><i></i><b>🏆</b></div>'}</div></div></div>`;
  return `<div class="rps-bracket" style="--cols:${v.rounds.length + 1}">${cols}${crown}</div>`;
}

const kicker = (v, name, score) => `${esc(name)} · ${v.best_of === 1 ? 'one throw' : `best of ${v.best_of}`}${score ? ` · ${score[0]}–${score[1]}` : ''}`;

function pips(v, wins) {
  if (v.best_of === 1) return '';
  return `<div class="rps-pips">${Array.from({ length: v.need }, (_, i) => `<i class="${i < wins ? 'on' : ''}"></i>`).join('')}</div>`;
}

function history(throws, side, upto = throws.length) {
  const t = throws.slice(Math.max(0, upto - 6), upto);
  if (!t.length) return '<div class="rps-hist"></div>';
  return `<div class="rps-hist">${t.map((x) => {
    const h = side === 0 ? x.a : x.b;
    const r = x.win == null ? 'tie' : x.win === side ? 'w' : 'l';
    return `<span class="${r}" title="${HAND_NAME[h]}">${icon(h)}</span>`;
  }).join('')}</div>`;
}

function throwStage(v, L, el, H) {
  const m = v.rounds[L.round].matches[L.idx];
  const shown = el >= REVEAL;
  const score = shown ? L.score : before(L);
  const k = m.throws.length; // throws so far, this one included
  const side = (pid, hand, i) => {
    const res = L.win == null ? 'tie' : L.win === i ? 'won' : 'lost';
    return `<div class="rps-side ${res}" style="--pc:${H.color(pid)}">
      <div class="rps-card reveal" ${at(REVEAL, el)}>
        <span class="rps-fist" ${at(0, el)}>${icon('rock')}</span>
        <span class="rps-hand" ${at(REVEAL, el)}>${icon(hand)}</span>
      </div>
      <div class="rps-name"><i></i>${H.name(pid)}${H.bot(pid)}</div>
      <div class="rps-what"><span class="rps-pop" ${at(REVEAL, el)}>${HAND_NAME[hand]}</span></div>
      ${pips(v, score[i])}
      ${history(m.throws, i, shown ? k : k - 1)}
    </div>`;
  };
  const words = WORDS.map((w, i) => `<span class="rps-word ${i === 3 ? 'shoot' : ''}" ${at(i * BEAT, el)}>${w}</span>`).join('');
  let call;
  if (L.win == null) call = `${esc(L.text)}. Throw again!`;
  else if (L.match_over) call = `${esc(L.text)}. <b style="color:${H.color(L.winner)}">${H.name(L.winner)}</b> ${outcome(v, L)}`;
  else call = `${esc(L.text)}. Point to <b style="color:${H.color(L.winner)}">${H.name(L.winner)}</b>.`;
  return `<div class="rps-stage">
    <div class="rps-kicker">${kicker(v, v.rounds[L.round].name, score)}</div>
    <div class="rps-duel">${side(L.a, L.ha, 0)}<div class="rps-vs">vs</div>${side(L.b, L.hb, 1)}</div>
    <div class="rps-call-wrap"><div class="rps-words">${words}</div>
      <div class="rps-call ${L.match_over ? 'big' : ''}" ${at(REVEAL + 150, el)}>${call}</div></div>
  </div>`;
}

function liveStage(v, H) {
  const c = v.current;
  if (!c) return '<div class="rps-stage"></div>';
  const m = v.rounds[c.round].matches[c.idx];
  const both = c.locked[0] && c.locked[1];
  // The lock-in pop plays once, not on every re-render.
  const lockStyle = (i) => {
    if (!c.locked[i]) return '';
    const k = `${v.tournament}:${c.round}:${c.idx}:${c.throws}:${i}`;
    if (!tv.lockAt.has(k)) tv.lockAt.set(k, Date.now());
    if (tv.lockAt.size > 40) tv.lockAt.delete(tv.lockAt.keys().next().value);
    return ` style="animation-delay:${-(Date.now() - tv.lockAt.get(k))}ms"`;
  };
  const side = (pid, i) => `<div class="rps-side ${c.locked[i] ? 'locked' : ''}" style="--pc:${H.color(pid)}">
      <div class="rps-card"${lockStyle(i)}>${c.locked[i] ? LOCK : '<span class="rps-q">?</span>'}</div>
      <div class="rps-name"><i></i>${H.name(pid)}${H.bot(pid)}</div>
      <div class="rps-what">${c.locked[i] ? 'Locked in' : 'Choosing…'}</div>
      ${pips(v, c.wins[i])}
      ${history(m.throws, i)}
    </div>`;
  const L = v.last;
  const prev = L && L.round === c.round && L.idx === c.idx ? `<div class="rps-prev">Last throw: ${esc(L.text)}${L.win == null ? ' (tie)' : ''}</div>` : '';
  const first = !c.throws ? (c.name === 'Final' ? 'The final!' : 'Next up') : '';
  return `<div class="rps-stage">
    <div class="rps-kicker">${first === 'Next up' ? '<b>Next up</b> · ' : ''}${first === 'The final!' ? `<b>The final!</b> · ${kicker(v, '', null).slice(3)}` : kicker(v, c.name, c.throws ? c.wins : null)}</div>
    <div class="rps-duel">${side(c.a, 0)}<div class="rps-vs">vs</div>${side(c.b, 1)}</div>
    <div class="rps-call-wrap"><div class="rps-call steady">${both ? 'Both locked in…' : 'Pick your throw on your phone'}</div>${prev}</div>
  </div>`;
}

function setupStage(v, H) {
  return `<div class="rps-stage setup">
    <div class="rps-title">${icon('rock')}${icon('paper')}${icon('scissors')}${v.lizard ? icon('lizard') + icon('spock') : ''}</div>
    <h2 class="rps-big">Rock Paper Scissors${v.lizard ? ' Lizard Spock' : ''}</h2>
    <div class="rps-chips"><span>${v.best_of === 1 ? 'One throw per match' : `Best of ${v.best_of}`}</span><span>${v.order.length} players</span><span>Knockout bracket</span></div>
    <p class="rps-sub">Pick the rules on a phone, then start the tournament.</p>
  </div>`;
}

function champStage(v, H) {
  const c = v.champion;
  const bits = Array.from({ length: 28 }, (_, i) => `<i style="--x:${(i * 37) % 100}%;--d:${(i * 0.23) % 2.6}s;--c:${['#FFD54A', '#E8742A', '#2F6FEB', '#2E9E5B', '#E0569B', '#8B5CF6'][i % 6]}"></i>`).join('');
  return `<div class="rps-stage champ" style="--pc:${H.color(c)}">
    <div class="rps-confetti">${bits}</div>
    ${TROPHY}
    <div class="rps-kicker">Champion</div>
    <h2 class="rps-champ-name">${H.name(c)}${H.bot(c)}</h2>
    <p class="rps-sub">${v.lizard ? 'Rock Paper Scissors Lizard Spock' : 'Rock Paper Scissors'} · ${v.order.length} players. Start a new tournament on any phone.</p>
  </div>`;
}

function footer(v, H) {
  const pts = Object.entries(v.points).filter(([, n]) => n > 0).sort((a, b) => b[1] - a[1]);
  const backs = {};
  for (const [who, pick] of Object.entries(v.predictions)) (backs[pick] ||= []).push(who);
  let left = '';
  if (v.phase === 'play' && v.current) {
    const c = v.current;
    const line = [c.a, c.b].filter((p) => backs[p]).map((p) => `${backs[p].map(H.name).join(', ')} back${backs[p].length === 1 ? 's' : ''} <b style="color:${H.color(p)}">${H.name(p)}</b>`).join(' · ');
    left = line || (c.predicting && v.order.length > 2 ? 'Not playing? Predict the winner on your phone.' : '');
  }
  const right = pts.length ? `<span class="rps-pts">Prediction points: ${pts.map(([p, n]) => `${H.name(p)} <b>${n}</b>`).join(' · ')}</span>` : '';
  if (!left && !right) return '';
  return `<div class="rps-foot"><span>${left}</span>${right}</div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ph = { seq: null, at: 0, pending: null, timer: null, args: null, champ: null, beats: [] };

function renderPhone(el, v, ctx) {
  useGameCss('rps');
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching the tournament on the main screen.</p>'; return; }
  ph.args = [el, v, ctx];
  const { send, players } = ctx;
  const H = helpers(players);
  const now = Date.now();
  const L = v.last;
  const mine = L && (L.a === v.me || L.b === v.me);
  if (L && L.seq !== ph.seq) {
    const first = ph.seq === null;
    ph.seq = L.seq;
    ph.at = first ? 0 : now;
    ph.pending = null;
    if (!first && mine) {
      const lost = L.loser === v.me;
      vibrate(lost ? [...BUZZ, 260, L.match_over ? 700 : 400] : BUZZ, { silent: true });
      beats(ph.beats, L.win == null ? 'tick' : lost ? 'lose' : 'win');
    }
  }
  if (!v.in_match) ph.pending = null;
  const elapsed = now - ph.at;
  const root = freshRoot(el);

  clearTimeout(ph.timer);
  const later = (ms) => { ph.timer = setTimeout(() => { if (ph.args?.[0].isConnected) renderPhone(...ph.args); }, ms + 30); };

  const where = v.current ? esc(v.current.name.toLowerCase()) : '';
  let html;
  if (v.status === 'setup') html = phoneSetup(v, H);
  else if (mine && elapsed < PHONE_READY) { html = phoneThrow(v, L, elapsed, H); later(PHONE_READY - elapsed); }
  else if (v.status === 'playing') html = phonePick(v, H, where);
  else if (v.phase === 'over') html = phoneOver(v, H);
  else html = phoneWatch(v, H);
  root.innerHTML = `<div class="rps-phone">${html}</div>`;

  onTap(root, '[data-hand]', (b) => {
    if (v.pick || ph.pending || !v.in_match) return;
    ph.pending = b.dataset.hand;
    send({ type: 'throw', hand: b.dataset.hand });
    vibrate(30, { silent: true });
    sound('tick');
    renderPhone(...ph.args);
  });
  onTap(root, '[data-predict]', (b) => { if (v.predicted !== b.dataset.predict) send({ type: 'predict', pick: b.dataset.predict }); });
  onTap(root, '[data-bestof]', (b) => send({ type: 'bestof', n: +b.dataset.bestof }));
  onTap(root, '[data-twist]', (b) => send({ type: 'twist', on: b.dataset.twist === '1' }));
  onTap(root, '[data-a]', (b) => send({ type: b.dataset.a }));
}

function phoneSetup(v, H) {
  const seg = (attr, opts, cur) => `<div class="rps-seg">${opts.map(([val, label]) => `<button class="${String(cur) === String(val) ? 'on' : ''}" data-${attr}="${val}">${label}</button>`).join('')}</div>`;
  return `<div class="rps-ph-top"><span>${v.order.length} players · knockout</span><h2>Tournament rules</h2></div>
    <div class="rps-field"><span>Each match</span>${seg('bestof', [[1, 'One throw'], [3, 'Best of 3'], [5, 'Best of 5']], v.best_of)}</div>
    <div class="rps-field"><span>Hands</span>${seg('twist', [[0, 'Classic'], [1, '+ Lizard &amp; Spock']], v.lizard ? 1 : 0)}</div>
    <p class="rps-note">${v.lizard ? 'Scissors cuts paper, paper covers rock, rock crushes lizard, lizard poisons Spock, Spock smashes scissors… each hand beats two and loses to two.' : 'Rock beats scissors, scissors beats paper, paper beats rock. Ties are thrown again.'}</p>
    <div class="rps-ph-foot"><button class="btn primary rps-go" data-a="start">Start the tournament</button></div>`;
}

function phonePick(v, H, where) {
  const c = v.current;
  const opp = v.opp;
  const mySide = v.side;
  const pick = v.pick || ph.pending;
  const oppLocked = c.locked[1 - mySide];
  const btns = v.hands.map((h) => `<button class="rps-btn ${pick === h ? 'on' : ''} ${pick && pick !== h ? 'off' : ''}" data-hand="${h}" ${pick ? 'disabled' : ''}>${icon(h)}<span>${HAND_NAME[h]}</span></button>`).join('');
  const status = pick
    ? `<b>Locked in.</b> ${oppLocked ? 'Both picked, look at the main screen!' : `${H.name(opp)} is choosing…`}`
    : oppLocked ? `${H.name(opp)} has picked. Your turn!` : 'Your pick stays secret until both have thrown.';
  const score = v.best_of === 1 ? '' : ` · ${c.wins[mySide]}–${c.wins[1 - mySide]}`;
  return `<div class="rps-ph-top"><span>${esc(c.name)} vs <b style="color:${H.color(opp)}">${H.name(opp)}</b>${score}</span>
      <h2>${pick ? 'Locked in' : 'Pick your throw'}</h2></div>
    <div class="rps-btns ${v.hands.length > 3 ? 'five' : ''}">${btns}</div>
    <div class="rps-status">${status}</div>
    ${lastMine(v, H, (L) => L.round === c.round && L.idx === c.idx)}`;
}

/** Your last throw's result, kept on the phone until the next one. */
function lastMine(v, H, same) {
  const L = v.last;
  if (!L || (L.a !== v.me && L.b !== v.me) || !same(L)) return '';
  const side = L.a === v.me ? 0 : 1;
  const mineH = side === 0 ? L.ha : L.hb;
  const oppH = side === 0 ? L.hb : L.ha;
  const res = L.win == null ? 'tie' : L.win === side ? 'won' : 'lost';
  const what = res === 'tie' ? 'Tie' : res === 'won' ? 'You won' : 'You lost';
  return `<div class="rps-last ${res}">${icon(mineH)}<span>Last throw: <b>${what}</b> · ${HAND_NAME[mineH]} vs ${HAND_NAME[oppH]}</span></div>`;
}

function phoneThrow(v, L, el, H) {
  const side = L.a === v.me ? 0 : 1;
  const mineH = side === 0 ? L.ha : L.hb;
  const oppH = side === 0 ? L.hb : L.ha;
  const opp = side === 0 ? L.b : L.a;
  const won = L.win === side;
  const words = WORDS.map((w, i) => `<span class="rps-word ${i === 3 ? 'shoot' : ''}" ${at(i * BEAT, el)}>${w}</span>`).join('');
  let head;
  if (L.win == null) head = 'Tie! Throw again';
  else if (L.match_over && won) head = L.round + 1 >= v.rounds.length ? 'You\'re the champion!' : 'You win the match!';
  else if (L.match_over) head = 'Knocked out';
  else head = won ? 'You win the throw!' : `${H.name(opp)} wins the throw`;
  const res = L.win == null ? 'tie' : won ? 'won' : 'lost';
  return `<div class="rps-ph-countdown"><div class="rps-words">${words}</div>
    <div class="rps-ph-result ${res}" ${at(REVEAL, el)}>
      <div class="rps-vsrow"><span class="me">${icon(mineH)}<small>You</small></span><b>vs</b><span>${icon(oppH)}<small>${H.name(opp)}</small></span></div>
      <h2>${head}</h2><p>${esc(L.text)}.</p>
    </div></div>`;
}

function predictBox(v, H) {
  const c = v.current;
  if (!c || (!v.can_predict && !v.predicted)) return '';
  const opt = (pid) => `<button class="rps-pred ${v.predicted === pid ? 'on' : ''}" style="--pc:${H.color(pid)}" data-predict="${pid}" ${v.can_predict ? '' : 'disabled'}><i></i>${H.name(pid)}</button>`;
  return `<div class="rps-card-ph"><div class="rps-cap">${v.can_predict ? `Who wins ${H.name(c.a)} vs ${H.name(c.b)}?` : 'Your prediction'}</div>
    <div class="rps-preds">${opt(c.a)}${opt(c.b)}</div>
    <small class="muted">${v.can_predict ? 'A right guess scores a prediction point. Open until the first point is won.' : 'Predictions are closed for this match.'}</small></div>`;
}

function phoneWatch(v, H) {
  const c = v.current;
  const out = v.status === 'out';
  const msg = out
    ? `<h2>Knocked out</h2><p class="muted">You went out in the ${esc((v.reached || '').toLowerCase())}. You can still predict winners.</p>`
    : `<h2>You're in the ${esc((v.reached || '').toLowerCase())}</h2><p class="muted">${c ? `Now playing: ${H.name(c.a)} vs ${H.name(c.b)}. Your match comes up soon.` : ''}</p>`;
  const L = v.last;
  const beat = L && L.match_over && L.winner === v.me
    ? `<div class="rps-last won">${icon(L.a === v.me ? L.ha : L.hb)}<span>You beat <b>${H.name(L.loser)}</b> · ${esc(L.text)}</span></div>` : '';
  return `<div class="rps-ph-top">${msg}</div>${beat}${predictBox(v, H)}
    <div class="rps-ptsline">Prediction points: <b>${v.points}</b></div>`;
}

function phoneOver(v, H) {
  const champ = v.status === 'champion';
  if (champ && ph.champ !== v.tournament) { ph.champ = v.tournament; vibrate([100, 60, 100, 60, 400], { silent: true }); }
  return `<div class="rps-ph-over ${champ ? 'me' : ''}" style="--pc:${H.color(v.champion)}">
      ${TROPHY}
      <h2>${champ ? 'You\'re the champion!' : `${H.name(v.champion)} is the champion`}</h2>
      <p class="muted">${champ ? 'Unbeaten. Take a bow.' : `You went out in the ${esc((v.reached || '').toLowerCase())}.`}</p>
      ${v.points ? `<p class="rps-ptsline">Prediction points: <b>${v.points}</b></p>` : ''}
    </div>
    <div class="rps-ph-foot"><button class="btn primary rps-go" data-a="rematch">New tournament</button></div>`;
}

export default {
  id: 'rps',
  name: 'Rock Paper Scissors',
  blurb: 'A knockout tournament. Pick in secret, reveal on the main screen.',
  players: [2, 8],
  botDelay: 1700,
  renderTV,
  renderPhone,
};
