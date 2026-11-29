// Yahtzee renderers. The rules live in rust/games/yahtzee (wasm).
// The main screen is the table: the current dice, big, with the held ones ringed,
// and the full scorecard of every player, where the current player's open
// boxes show what the dice would score. The phone is the dice cup: tap (or
// shake) to roll, tap dice to hold them, then pick a box. Thrown dice
// tumble on the main screen and on the phone at the same time. A Yahtzee, a large
// straight and the bonuses get a fanfare on the main screen and a buzz on the phone.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const CATS = ['ones', 'twos', 'threes', 'fours', 'fives', 'sixes', 'three_kind', 'four_kind', 'full_house',
  'small_straight', 'large_straight', 'yahtzee', 'chance'];
const LABEL = ['Ones', 'Twos', 'Threes', 'Fours', 'Fives', 'Sixes', '3 of a kind', '4 of a kind', 'Full house',
  'Small straight', 'Large straight', 'Yahtzee', 'Chance'];
const SHORT = ['Ones', 'Twos', 'Threes', 'Fours', 'Fives', 'Sixes', '3 of a kind', '4 of a kind', 'Full house',
  'Sm. straight', 'Lg. straight', 'Yahtzee', 'Chance'];
const HINT = [null, null, null, null, null, null, 'total', 'total', '25', '30', '40', '50', 'total'];
const label = (cat) => LABEL[CATS.indexOf(cat)] || cat;

// How long thrown dice tumble (ms), on both screens; how long a fanfare stays.
const TUMBLE = 900;
const MOMENT = 2800;

const PIPS = { 1: [4], 2: [2, 6], 3: [2, 4, 6], 4: [0, 2, 6, 8], 5: [0, 2, 4, 6, 8], 6: [0, 2, 3, 5, 6, 8] };
function face(n) {
  const on = new Set(PIPS[n] || []);
  let h = '';
  for (let i = 0; i < 9; i++) h += `<i class="${on.has(i) ? 'on' : ''}"></i>`;
  return h;
}
const randFace = () => 1 + Math.floor(Math.random() * 6);
function die(n, cls = '', attrs = '') {
  return `<span class="yz-die ${cls}" ${attrs}>${face(n)}</span>`;
}

/** Spins the faces of every tumbling die under root until they stop. */
function spin(root) {
  const t = setInterval(() => {
    const dice = root.querySelectorAll('.yz-die.tumble');
    if (!root.isConnected || !dice.length) { clearInterval(t); return; }
    for (const d of dice) d.innerHTML = face(randFace());
  }, 85);
}

/** Inline style that keeps a CSS animation in step across re-renders. */
const since = (t0) => `animation-delay:${-Math.max(0, Math.round(performance.now() - t0))}ms`;

/** The fanfare for the latest roll or score, if any. */
function momentOf(v, rollEvt, scoreEvt, name) {
  if (scoreEvt?.yahtzee_bonus) return { kind: 'yahtzee', big: '+100', small: `Yahtzee bonus for ${name(scoreEvt.by)}` };
  if (scoreEvt?.upper_bonus) return { kind: 'bonus', big: '+35', small: `${name(scoreEvt.by)} made the upper bonus` };
  if (rollEvt?.moment === 'yahtzee') return { kind: 'yahtzee', big: 'YAHTZEE!', small: `Five ${['', 'ones', 'twos', 'threes', 'fours', 'fives', 'sixes'][rollEvt.dice[0]]} for ${name(rollEvt.by)}` };
  if (rollEvt?.moment === 'large') return { kind: 'large', big: 'Large straight!', small: `${name(rollEvt.by)} rolled ${[...rollEvt.dice].sort().join(' · ')}` };
  return null;
}

/**
 * Follows a view's events over time: when the latest roll arrived (so its
 * dice tumble for TUMBLE ms) and when the latest fanfare started. A screen
 * that opens mid-game does not replay what already happened.
 */
function tracker() {
  return { game: null, seq: -1, rollSeq: -1, rollAt: 0, scoreSeq: -1, scoreAt: 0, timer: 0 };
}
function track(t, v) {
  const now = performance.now();
  const fresh = t.game !== v.game || v.seq < t.seq || t.seq < 0;
  if (fresh) {
    t.game = v.game;
    t.rollSeq = v.last_roll?.seq ?? -1; t.rollAt = -1e9;
    t.scoreSeq = v.last_score?.seq ?? -1; t.scoreAt = -1e9;
  }
  if (v.last_roll && v.last_roll.seq !== t.rollSeq) { t.rollSeq = v.last_roll.seq; t.rollAt = now; }
  if (v.last_score && v.last_score.seq !== t.scoreSeq) { t.scoreSeq = v.last_score.seq; t.scoreAt = now; }
  t.seq = v.seq;
  return { fresh };
}
/** Whether the latest roll is still tumbling (it is the current turn's). */
function tumbling(t, v, now) {
  return !!v.last_roll && v.rolls > 0 && now - t.rollAt < TUMBLE;
}
/** The fanfare showing now, with its start time. */
function activeMoment(t, v, now, name) {
  const scoreNew = v.last_score && now - t.scoreAt < MOMENT;
  const rollLanded = v.last_roll && now - t.rollAt >= TUMBLE && now - t.rollAt < TUMBLE + MOMENT;
  const m = momentOf(v, rollLanded ? v.last_roll : null, scoreNew ? v.last_score : null, name);
  if (!m) return null;
  const at = scoreNew && (v.last_score.yahtzee_bonus || v.last_score.upper_bonus) ? t.scoreAt : t.rollAt + TUMBLE;
  return { ...m, at };
}
/** Re-renders when the next timed thing (landing, fanfare end) happens. */
function wake(t, now, fn) {
  clearTimeout(t.timer);
  const ends = [t.rollAt + TUMBLE, t.rollAt + TUMBLE + MOMENT, t.scoreAt + MOMENT].filter((x) => x > now);
  if (ends.length) t.timer = setTimeout(fn, Math.min(...ends) - now + 20);
}

// -------------------------------------------------------------------- TV

const tv = { ...tracker(), args: null };

function renderTV(el, v, ctx) {
  useGameCss('yahtzee');
  tv.args = [el, v, ctx];
  const before = { roll: tv.rollSeq, score: tv.scoreSeq };
  const { fresh } = track(tv, v);
  // Sounds once per event: the throw, a fanfare when the dice land, a score.
  if (!fresh && tv.rollSeq !== before.roll) {
    sound('dice');
    if (v.last_roll?.moment) setTimeout(() => sound('win'), TUMBLE);
  }
  if (!fresh && tv.scoreSeq !== before.score) {
    const S = v.last_score;
    sound(S?.yahtzee_bonus || S?.upper_bonus ? 'win' : 'tick');
  }
  if (v.phase === 'over' && tv.playing) setTimeout(() => sound('win'), 400);
  tv.playing = v.phase !== 'over';
  drawTV();
}

function drawTV() {
  const [el, v, { players }] = tv.args;
  if (!el.isConnected) return;
  const now = performance.now();
  const name = (pid) => esc(players[pid]?.name || '?');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const isBot = (pid) => !!players[pid]?.bot;
  const cur = v.turn;
  const over = v.phase === 'over';
  const rolling = tumbling(tv, v, now);
  const moment = activeMoment(tv, v, now, name);
  const landed = v.last_roll && v.rolls > 0 && !rolling && now - tv.rollAt < TUMBLE + 500;

  // ---- the stage: whose turn, the dice, the story
  let title, sub;
  if (over) {
    const best = v.sheets[v.winners[0]]?.total ?? 0;
    title = v.winners.length > 1 ? `${v.winners.map(name).join(' & ')} tie` : `${name(v.winners[0])} wins`;
    sub = `${best} points · Rematch on any phone`;
  } else if (rolling) {
    title = `${name(cur)} is rolling…`;
    sub = `Roll ${v.rolls} of 3`;
  } else if (v.rolls === 0) {
    title = `${name(cur)}'s turn`;
    const L = v.last_score;
    sub = L ? `${name(L.by)} scored <b>${L.points}</b> in ${label(L.cat)}${L.points === 0 ? ' (scratched)' : ''}` : `${isBot(cur) ? 'The bot rolls' : 'Tap Roll on your phone'}`;
  } else {
    title = `${name(cur)} · roll ${v.rolls} of 3`;
    sub = v.rolls < 3 ? 'Held dice stay put. The others tumble on the next roll.' : 'Last roll: pick a box';
  }
  const rolled = v.last_roll?.rolled || [true, true, true, true, true];
  const diceRow = v.dice.map((n, i) => {
    const held = v.rolls > 0 && v.held[i];
    const spinning = rolling && rolled[i];
    const cls = [spinning ? 'tumble' : '', held ? 'held' : '', v.rolls === 0 || over ? 'idle' : '',
      landed && rolled[i] ? 'land' : ''].join(' ');
    return `<div class="yz-slot">${die(spinning ? randFace() : n, cls, landed && rolled[i] ? `style="${since(tv.rollAt + TUMBLE)}"` : '')}
      <span class="yz-tag ${held ? 'on' : ''}">held</span></div>`;
  }).join('');
  const pips = [1, 2, 3].map((k) => `<i class="${k <= v.rolls ? 'used' : ''}"></i>`).join('');

  // ---- the scorecard
  const showPot = !over && v.rolls > 0 && !rolling;
  let bestPot = -1;
  if (showPot) for (const p of v.potential) if (p != null && p > bestPot) bestPot = p;
  const head = v.order.map((p) => `<th class="${p === cur && !over ? 'cur' : ''} ${over && v.winners.includes(p) ? 'won' : ''}" style="--pc:${color(p)}">
      <span class="yz-who"><i></i><b>${name(p)}</b>${isBot(p) ? '<small title="Bot">🤖</small>' : ''}</span></th>`).join('');
  const freshScore = v.last_score && now - tv.scoreAt < 1600 ? v.last_score : null;
  const cell = (p, i) => {
    const s = v.sheets[p];
    const val = s.boxes[i];
    const isCur = p === cur && !over;
    if (val != null) {
      const flash = freshScore && freshScore.by === p && freshScore.cat === CATS[i];
      return `<td class="${isCur ? 'cur' : ''} ${val === 0 ? 'zero' : ''} ${flash ? 'fresh' : ''}" ${flash ? `style="${since(tv.scoreAt)}"` : ''}>${val}</td>`;
    }
    // Only boxes worth points show, unless every box would be a scratch.
    if (isCur && showPot && v.potential[i] != null && (v.potential[i] > 0 || bestPot === 0)) {
      const pt = v.potential[i];
      return `<td class="cur pot ${pt === 0 ? 'nil' : ''} ${pt === bestPot && pt > 0 ? 'top' : ''}"><span>${pt}</span></td>`;
    }
    return `<td class="${isCur ? 'cur' : ''} open"></td>`;
  };
  const row = (i) => `<tr><th class="yz-cat">${i < 6 ? die(i + 1, 'mini') : ''}<span>${SHORT[i]}</span>${HINT[i] && HINT[i] !== 'total' ? `<em>${HINT[i]}</em>` : ''}</th>
    ${v.order.map((p) => cell(p, i)).join('')}</tr>`;
  const sumRow = (lbl, fn, cls = '') => `<tr class="${cls}"><th class="yz-cat"><span>${lbl}</span></th>${v.order.map((p) => {
    const r = fn(v.sheets[p], p);
    return `<td class="${p === cur && !over ? 'cur' : ''} ${r.cls || ''}">${r.html}</td>`;
  }).join('')}</tr>`;
  const leaders = (() => {
    const max = Math.max(...v.order.map((p) => v.sheets[p].total));
    return max > 0 ? v.order.filter((p) => v.sheets[p].total === max) : [];
  })();

  const card = `<table class="yz-card n${v.order.length}">
    <thead><tr><th class="yz-corner">Round <b>${over ? 13 : v.round}</b> / 13</th>${head}</tr></thead>
    <tbody>
      ${[0, 1, 2, 3, 4, 5].map(row).join('')}
      ${sumRow('Upper · bonus at 63', (s) => ({ html: `${s.upper}${s.bonus ? '' : `<small>/63</small>`}`, cls: s.bonus ? 'made' : '' }), 'sum')}
      ${sumRow('Bonus', (s) => ({ html: s.bonus ? '+35' : '', cls: s.bonus ? 'made' : '' }), 'sum bonus')}
      ${[6, 7, 8, 9, 10, 11, 12].map(row).join('')}
      ${sumRow('Yahtzee bonus', (s) => ({ html: s.yahtzee_bonus ? `+${s.yahtzee_bonus * 100}` : '', cls: s.yahtzee_bonus ? 'made' : '' }), 'sum ybonus')}
      ${sumRow('Total', (s, p) => ({ html: `${s.total}${leaders.includes(p) && s.total > 0 ? (over ? ' 🏆' : '') : ''}`, cls: leaders.includes(p) ? 'lead' : '' }), 'total')}
    </tbody></table>`;

  const ranked = [...v.order].sort((a, b) => v.sheets[b].total - v.sheets[a].total);
  const standings = `<ol class="yz-standings">${ranked.map((p) => {
    const place = 1 + v.order.filter((q) => v.sheets[q].total > v.sheets[p].total).length;
    return `<li class="${place === 1 ? 'first' : ''}" style="--pc:${color(p)}"><span class="pl">${place === 1 ? '🏆' : place}</span>
      <i></i><b>${name(p)}</b>${isBot(p) ? '<small>🤖</small>' : ''}<span class="pts">${v.sheets[p].total}</span></li>`;
  }).join('')}</ol>`;
  const pc = color(over ? v.winners[0] : cur);
  el.innerHTML = `<div class="yz-tv">
    <section class="yz-stage" style="--pc:${pc}">
      <div class="yz-turn">
        <div class="yz-title">${title}</div>
        <div class="yz-sub">${sub}</div>
      </div>
      ${over ? standings : `<div class="yz-dice">${diceRow}</div>
      <div class="yz-rolls"><span>Rolls</span>${pips}</div>`}
      ${v.bonus_now && !rolling ? '<div class="yz-chip">Joker rules · +100 bonus when scored</div>' : ''}
      ${moment ? `<div class="yz-moment ${moment.kind}" style="${since(moment.at)}">
        <div class="yz-burst">${[...Array(14).keys()].map((k) => `<i style="--k:${k};${since(moment.at)}"></i>`).join('')}</div>
        <div class="big">${moment.big}</div><div class="small">${moment.small}</div></div>` : ''}
    </section>
    <section class="yz-cardwrap">${card}</section>
  </div>`;
  if (rolling) spin(el);
  wake(tv, now, () => { if (tv.args) drawTV(); });
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ph = { ...tracker(), args: null, tapAt: 0, sel: null, selRoll: -1, hold: null, turnSeen: null, buzzRoll: -1, buzzScore: -1, shake: false, lastShake: 0 };

function rerenderPhone() {
  if (ph.args && ph.args[0].isConnected) renderPhone(...ph.args);
}

function sendRoll() {
  const [, v, { send }] = ph.args;
  ph.tapAt = performance.now();
  ph.hold = null;
  vibrate(25, { silent: true });
  sound('dice');
  send({ type: 'roll' });
  rerenderPhone();
}

function listenForShake() {
  if (ph.shake || typeof window === 'undefined' || !('DeviceMotionEvent' in window)) return;
  // iOS asks for permission first: there it is tap only.
  if (typeof window.DeviceMotionEvent.requestPermission === 'function') return;
  ph.shake = true;
  window.addEventListener('devicemotion', (e) => {
    const a = e.accelerationIncludingGravity;
    if (!a || !ph.args) return;
    const g = Math.hypot(a.x || 0, a.y || 0, a.z || 0);
    const now = performance.now();
    if (g < 24 || now - ph.lastShake < 1500) return;
    const v = ph.args[1];
    if (v.can_roll && !busy(v, now)) { ph.lastShake = now; sendRoll(); }
  });
}

/** Waiting for the main screen's answer to a roll, or the dice still tumbling. */
function waitingReply(now) { return ph.tapAt > 0 && now - ph.tapAt < 2000 && ph.rollAt < ph.tapAt; }
function busy(v, now) { return waitingReply(now) || tumbling(ph, v, now); }

function renderPhone(el, v, ctx) {
  useGameCss('yahtzee');
  ph.args = [el, v, ctx];
  const { send, players } = ctx;
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this game on the main screen.</p>'; return; }
  listenForShake();
  track(ph, v);
  const now = performance.now();
  const name = (pid) => esc(players[pid]?.name || '?');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const me = v.me;
  const sheet = v.sheets[me];
  const over = v.phase === 'over';
  const wait = waitingReply(now);
  const rolling = tumbling(ph, v, now) || wait;
  clearTimeout(ph.timer);
  if (wait) ph.timer = setTimeout(rerenderPhone, Math.max(0, ph.tapAt + 2000 - now) + 20);
  else wake(ph, now, rerenderPhone);

  // Buzzes: your turn, and your own big moments when the dice land.
  if (v.my_turn && v.rolls === 0 && ph.turnSeen !== v.seq) vibrate(40);
  ph.turnSeen = v.my_turn ? v.seq : null;
  const R = v.last_roll;
  if (R && R.by === me && R.moment && R.seq !== ph.buzzRoll && ph.rollAt > 0 && now - ph.rollAt < TUMBLE + 400) {
    ph.buzzRoll = R.seq;
    const left = Math.max(0, ph.rollAt + TUMBLE - now);
    setTimeout(() => { vibrate(R.moment === 'yahtzee' ? [150, 70, 150, 70, 500] : [60, 50, 60, 50, 160], { silent: true }); sound('win'); }, left);
  }
  const S = v.last_score;
  if (S && S.by === me && (S.yahtzee_bonus || S.upper_bonus) && S.seq !== ph.buzzScore && now - ph.scoreAt < 500) {
    ph.buzzScore = S.seq;
    vibrate(S.yahtzee_bonus ? [150, 70, 150, 70, 500] : [80, 60, 200], { silent: true });
    sound('win');
  }
  // The end of the game, once: a fanfare for the winner.
  if (over && ph.playing) sound(v.winners.includes(me) ? 'win' : 'lose');
  ph.playing = !over;

  // The selection belongs to one roll.
  if (ph.selRoll !== (R?.seq ?? -1) || !v.my_turn) { ph.sel = null; ph.selRoll = R?.seq ?? -1; }
  // Optimistic holds until the main screen agrees (or a moment passes).
  if (ph.hold && (now - ph.hold.at > 1500 || ph.hold.mask.every((h, i) => h === v.held[i]) || !v.can_hold)) ph.hold = null;
  const held = ph.hold ? ph.hold.mask : v.held;

  const canRoll = v.can_roll && !rolling;
  const canHold = v.can_hold && !rolling;
  const canScore = v.can_score && !rolling;
  const watching = !v.my_turn && !over;
  const rolled = R?.rolled || [true, true, true, true, true];

  let head, sub;
  if (over) {
    const won = v.winners.includes(me);
    const rank = 1 + v.order.filter((p) => v.sheets[p].total > sheet.total).length;
    head = won ? (v.winners.length > 1 ? 'A shared win!' : 'You win! 🏆') : `${v.winners.map(name).join(' & ')} ${v.winners.length > 1 ? 'win' : 'wins'}`;
    sub = `You scored ${sheet.total} · ${rank}${['st', 'nd', 'rd'][rank - 1] || 'th'} of ${v.order.length}`;
  } else if (v.my_turn) {
    head = rolling ? 'Rolling…' : v.rolls === 0 ? 'Your turn' : `Roll ${v.rolls} of 3`;
    sub = rolling ? 'Watch the main screen' : v.rolls === 0 ? `Round ${v.round} of 13` : canHold ? 'Tap a die to hold it' : 'Pick a box to score';
  } else {
    head = `${name(v.turn)}'s turn${players[v.turn]?.bot ? ' 🤖' : ''}`;
    sub = v.rolls ? `Roll ${v.rolls} of 3` : 'About to roll';
    // What you just scored stays in view until the next score.
    if (S && S.by === me) {
      const extra = S.yahtzee_bonus ? ' · +100 Yahtzee bonus!' : S.upper_bonus ? ' · +35 upper bonus!' : '';
      sub = `You scored <b>${S.points}</b> in ${label(S.cat)}${S.points === 0 ? ' (scratched)' : ''}${extra} · ${sub}`;
    }
  }

  const diceRow = v.dice.map((n, i) => {
    const h = v.rolls > 0 && held[i];
    const spinning = rolling && (wait ? !held[i] : rolled[i]);
    const cls = [spinning ? 'tumble' : '', h ? 'held' : '', v.rolls === 0 && !wait ? 'idle' : ''].join(' ');
    return `<button class="yz-pdie ${canHold ? 'live' : ''}" data-i="${i}" ${canHold ? '' : 'disabled'} aria-label="Die ${i + 1}: ${n}${h ? ', held' : ''}">
      ${die(spinning ? randFace() : n, cls)}<span class="yz-tag ${h ? 'on' : ''}">held</span></button>`;
  }).join('');

  const left = 3 - v.rolls;
  let cup = '';
  if (v.my_turn) {
    cup = canRoll
      ? `<button class="yz-cup live" data-a="roll"><span class="yz-wave">〰 ⇆ 〰</span><b>${v.rolls === 0 ? 'Roll the dice' : 'Roll again'}</b>
          <small>Tap${ph.shake ? ' or shake' : ''} · ${left} roll${left === 1 ? '' : 's'} left</small></button>`
      : `<div class="yz-cup">${rolling ? '<b>Rolling…</b><small>The dice land on the main screen</small>' : '<b>No rolls left</b><small>Score the dice in a box</small>'}</div>`;
  }

  // The scorecard: upper on the left, lower on the right.
  const pot = v.my_turn && v.rolls > 0 && !rolling ? v.potential : null;
  const box = (i) => {
    const val = sheet.boxes[i];
    const p = pot ? pot[i] : null;
    const sel = ph.sel === CATS[i];
    const pick = canScore && p != null;
    let cls = 'yz-box', shown = '';
    if (val != null) { cls += ' done'; shown = `${val}`; }
    else if (pick) { cls += ` pick ${p === 0 ? 'nil' : ''} ${v.best === CATS[i] ? 'best' : ''} ${sel ? 'sel' : ''}`; shown = `${p}`; }
    else { cls += ' open'; shown = '–'; }
    return `<button class="${cls}" data-cat="${CATS[i]}" ${pick ? '' : 'disabled'}>
      ${i < 6 ? die(i + 1, 'mini') : ''}<span class="lbl">${SHORT[i]}</span><b>${shown}</b></button>`;
  };
  const upperNote = sheet.bonus ? '<b class="made">+35 bonus</b>' : `<b>${sheet.upper}</b>/63`;
  const card = `<div class="yz-pcard">
    <div class="col">${[0, 1, 2, 3, 4, 5].map(box).join('')}<div class="yz-sumbox">Upper ${upperNote}</div></div>
    <div class="col">${[6, 7, 8, 9, 10, 11, 12].map(box).join('')}</div>
  </div>`;

  let foot = '';
  if (over) {
    foot = '<button class="btn primary" data-a="rematch">Rematch</button>';
  } else if (v.my_turn && pot) {
    const i = CATS.indexOf(ph.sel);
    foot = i >= 0
      ? `<button class="btn primary" data-a="score">${pot[i] === 0 ? `Scratch ${LABEL[i]} for 0` : `Score ${pot[i]} in ${LABEL[i]}`}</button>`
      : `<div class="yz-hint">${v.best ? `Tip: ${LABEL[CATS.indexOf(v.best)]} looks best` : 'Pick a box'}</div>`;
  }

  el = freshRoot(el);
  el.innerHTML = `<div class="yz-phone ${watching ? 'watch' : ''}" style="--pc:${color(v.my_turn || over ? me : v.turn)}">
    <div class="yz-phead"><h2>${head}</h2><p>${sub}</p></div>
    <div class="yz-pdice">${diceRow}</div>
    ${cup}
    ${card}
    <div class="yz-ptotal"><span>Total</span><b>${sheet.total}</b>${sheet.yahtzee_bonus ? `<small>incl. +${sheet.yahtzee_bonus * 100} Yahtzee bonus</small>` : ''}</div>
    ${foot ? `<div class="yz-foot">${foot}</div>` : ''}
  </div>`;
  if (rolling) spin(el);

  onTap(el, '.yz-pdie', (b) => {
    if (!canHold) return;
    const i = +b.dataset.i;
    const mask = [...held];
    mask[i] = !mask[i];
    ph.hold = { mask, at: performance.now() };
    vibrate(10, { silent: true });
    sound('tick');
    send({ type: 'hold', i });
    rerenderPhone();
  });
  onTap(el, '[data-cat]', (b) => {
    if (!canScore) return;
    ph.sel = ph.sel === b.dataset.cat ? null : b.dataset.cat;
    rerenderPhone();
  });
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'roll' && canRoll) sendRoll();
    if (a === 'score' && ph.sel && canScore) { send({ type: 'score', cat: ph.sel }); ph.sel = null; }
    if (a === 'rematch') send({ type: 'rematch' });
  });
}

export default {
  id: 'yahtzee',
  name: 'Yahtzee',
  blurb: 'Your phone is the dice cup: roll, hold, score. The dice land big on the main screen.',
  players: [1, 8],
  renderTV,
  renderPhone,
};
