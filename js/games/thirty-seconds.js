// 30 Seconds renderers. The rules live in rust/games/thirty-seconds (wasm).
// Main screen: the track with a pawn per team, the big clock, the die, how
// many words are guessed (never which), and the five words once time is up.
// Phone: the explainer's die, Start button and card of five big words to
// tick; teammates get "Guess out loud!"; other teams watch and may
// challenge a word at the end. Setup: teams, packs, track, clock and your
// own words.
//
// The rules never read a clock. Each screen runs the countdown from the
// moment it sees the turn start; the first seated phone whose countdown
// runs out sends `timeup` for that turn. A bot explainer's turn is
// fast-forwarded: its clock runs over a few bot beats.

import { esc, onTap, vibrate, sound, avatar, useGameCss } from '../ui.js';

const STORE = 'couchlink.thirty-seconds.custom';
const MAX_TEXT = 50000;
const MAX_CUSTOM = 500;
const MAX_WORD = 40;
const MAX_CAT = 30;
const BOT_DELAY = 700;
const DEMO_DELAY = 500;
const HOP = 260;
const TEAM_ID = ['red', 'blue', 'green', 'yellow', 'purple'];

const plural = (n, one, many = one + 's') => `${n} ${n === 1 ? one : many}`;
const nameOf = (players, pid) => esc(players[pid]?.name || '?');
const botMark = (players, pid) => (players[pid]?.bot ? '<span class="ts-bot" title="Bot">🤖</span>' : '');
const face = (players, pid, cls = '') => avatar(players[pid]?.name, players[pid]?.color, cls);
const teamCls = (t) => `ts-t-${TEAM_ID[t % 5]}`;
const teamName = (v, t) => esc(v.teams[t]?.name || '');
const isBot = (players, pid) => !!players[pid]?.bot;

/** The little stopwatch mark. */
const MARK = `<svg class="ts-mark" viewBox="0 0 48 48" aria-hidden="true"><rect x="19" y="2" width="10" height="5" rx="2" fill="currentColor"/><rect x="22.5" y="6" width="3" height="5" fill="currentColor"/><circle cx="24" cy="28" r="17" fill="none" stroke="currentColor" stroke-width="4.5"/><path d="M24 28 L24 16" stroke="currentColor" stroke-width="4" stroke-linecap="round"/><circle cx="24" cy="28" r="3" fill="currentColor"/></svg>`;

// ------------------------------------------------------------- own words

/** Mirrors parse_custom in the Rust rules: { words: [{word, cat}], skipped: [[line, reason]] }. */
export function parseCustom(text) {
  const t = [...String(text || '')].slice(0, MAX_TEXT).join('');
  const words = [], skipped = [], seen = new Set();
  const tidy = (s) => s.trim().split(/\s+/).filter(Boolean).join(' ');
  t.split(/\r\n|\n|\r/).forEach((raw, i) => {
    const line = tidy(raw);
    if (!line || line.startsWith('#')) return;
    const n = i + 1;
    if (words.length >= MAX_CUSTOM) { skipped.push([n, 'too many words']); return; }
    const f = line.split('|').map(tidy);
    if (f.length > 2) { skipped.push([n, 'more than one |']); return; }
    const [cat, word] = f.length === 2 ? f : ['', f[0]];
    if (!word) skipped.push([n, 'no word']);
    else if (!/[\p{L}\p{N}]/u.test(word)) skipped.push([n, 'no letters']);
    else if ([...word].length > MAX_WORD) skipped.push([n, 'too long']);
    else if ([...cat].length > MAX_CAT) skipped.push([n, 'category too long']);
    else if (seen.has(word.toLowerCase())) skipped.push([n, 'duplicate']);
    else { seen.add(word.toLowerCase()); words.push({ word, cat }); }
  });
  return { words, skipped };
}

const loadCustom = () => { try { return JSON.parse(localStorage.getItem(STORE) || 'null') || {}; } catch { return {}; } };
const saveCustom = (text, mode) => { try { localStorage.setItem(STORE, JSON.stringify({ text, mode })); } catch { /* private mode */ } };

/** "Ann's words · 40" (with the mode), or '' for built-in. */
function customLine(v, players) {
  const c = v.custom;
  if (c.mode === 'builtin') return '';
  const who = c.by ? `${nameOf(players, c.by)}'s words` : 'Own words';
  return `<b>${who}</b> · ${c.words}${c.mode === 'mine' ? ' · only these' : ' · mixed in'}`;
}

// --------------------------------------------------------------- clock

/** A clock per device: when it first saw this turn's clock start. */
function clockFor(store, v, players) {
  if (v.phase !== 'explain') { store.key = null; return null; }
  const bot = isBot(players, v.explainer);
  const key = `${v.game}:${v.turn}`;
  const now = performance.now();
  if (store.key !== key) { store.key = key; store.at = now; store.beat = v.beat; store.beatAt = now; }
  if (store.beat !== v.beat) { store.beat = v.beat; store.beatAt = now; }
  let left;
  if (bot) {
    const f = Math.min(1, (now - store.beatAt) / (tv.allBots ? DEMO_DELAY : BOT_DELAY));
    left = v.timer * Math.max(0, 1 - (v.beat + f) / v.explain_beats);
  } else {
    left = Math.max(0, v.timer - (now - store.at) / 1000);
  }
  return { left, total: v.timer, bot };
}

function ringHTML(c, cls = '') {
  const f = c ? c.left / c.total : 1;
  const secs = c ? Math.ceil(c.left) : '';
  return `<div data-clock class="ts-clock ${cls} ${c && c.left <= 5 ? 'hot' : ''}" style="--f:${f.toFixed(4)}">
    <svg viewBox="0 0 100 100" aria-hidden="true"><circle class="bg" cx="50" cy="50" r="44"/><circle class="fg" cx="50" cy="50" r="44" pathLength="100"/></svg>
    <b>${secs}</b></div>`;
}

function patchClock(root, c) {
  for (const el of root.querySelectorAll('.ts-clock')) {
    el.style.setProperty('--f', (c.left / c.total).toFixed(4));
    el.classList.toggle('hot', c.left <= 5);
    const b = el.querySelector('b');
    const s = String(Math.ceil(c.left));
    if (b.textContent !== s) b.textContent = s;
  }
  for (const el of root.querySelectorAll('.ts-bar')) el.style.setProperty('--f', (c.left / c.total).toFixed(4));
}

// ----------------------------------------------------------------- die

function dieHTML(n, cls = '') {
  const pips = n == null ? '' : n === 0 ? '<span class="ts-zero">0</span>'
    : Array.from({ length: n }, () => '<i></i>').join('');
  return `<div class="ts-die ${cls} n${n ?? 'x'}">${pips}</div>`;
}

// ----------------------------------------------------------------- board

function layout(track) {
  const cols = track <= 30 ? 6 : 8;
  const rows = Math.ceil(track / cols);
  return { cols, rows };
}

/** Grid cell (col, row from the top) of square k (1..track); 0 is the start pad. */
function cellOf(k, track) {
  const { cols, rows } = layout(track);
  const i = k - 1;
  const r = Math.floor(i / cols);
  const c = r % 2 === 0 ? i % cols : cols - 1 - (i % cols);
  return { c, r: rows - 1 - r };
}

function boardHTML(v, shown, players, moving) {
  const { cols, rows } = layout(v.track);
  let cells = '';
  for (let k = 1; k <= v.track; k++) {
    const { c, r } = cellOf(k, v.track);
    const fin = k === v.track;
    const here = v.teams.map((t, i) => ({ t: i, pos: shown[i] })).filter((x) => x.pos === k);
    const pawns = here.map((x, j) => pawnHTML(x.t, j, here.length, moving === x.t)).join('');
    cells += `<div class="ts-cell ${fin ? 'fin' : ''} ${k % 5 === 0 ? 'five' : ''}" style="grid-column:${c + 1};grid-row:${r + 1}">
      ${fin ? '<span class="ts-flag">Finish</span>' : `<span class="ts-num">${k}</span>`}${pawns}</div>`;
  }
  const atStart = v.teams.map((t, i) => ({ t: i, pos: shown[i] })).filter((x) => x.pos === 0);
  const start = `<div class="ts-start"><span>Start</span><div class="ts-start-pawns">${atStart.map((x) => pawnHTML(x.t, 0, 1, moving === x.t, true)).join('')}</div></div>`;
  return `<div class="ts-board" style="--cols:${cols};--rows:${rows}">${start}<div class="ts-grid">${cells}</div></div>`;
}

function pawnHTML(t, j, n, hop, inline = false) {
  const off = n > 1 ? `--dx:${((j - (n - 1) / 2) * 0.9).toFixed(2)};--dy:${(j % 2 ? 0.35 : -0.35).toFixed(2)}` : '--dx:0;--dy:0';
  return `<span class="ts-pawn ${teamCls(t)} ${hop ? 'hop' : ''} ${inline ? 'inline' : ''}" style="${off}"><i></i></span>`;
}

// -------------------------------------------------------------------- TV

const tv = { allBots: false, clock: { key: null }, args: null, timer: 0, wake: 0, anim: null, animTurn: undefined, rolls: undefined, rollAt: 0, seq: undefined, game: undefined, cue: new Set() };
const TUMBLE = 900;

function cue(key, name) {
  if (tv.cue.has(key)) return;
  tv.cue.add(key);
  if (tv.cue.size > 200) tv.cue = new Set([key]);
  sound(name);
}

function renderTV(el, v, ctx) {
  useGameCss('thirty-seconds');
  const { players } = ctx;
  tv.args = [el, v, ctx];
  tv.allBots = v.order.every((p) => isBot(players, p));
  clearInterval(tv.timer);
  clearTimeout(tv.wake);
  const now = performance.now();

  if (v.phase === 'setup') { el.innerHTML = tvSetup(v, players); tv.animTurn = v.last?.turn ?? null; return; }

  // Big moments, once each.
  const first = tv.seq === undefined || tv.game !== v.game;
  if (!first && v.seq !== tv.seq) {
    if (v.phase === 'review' && v.flags === 0 && v.card && !v.card.some((w) => w.flag || w.struck || w.kept)) cue(`up:${v.game}:${v.turn}`, 'alert');
    if (v.phase === 'over') cue(`win:${v.game}`, 'win');
  }
  tv.seq = v.seq; tv.game = v.game;

  // The pawn hops square by square once per move.
  if (v.last && v.last.turn !== tv.animTurn) {
    if (tv.animTurn !== undefined && v.last.to > v.last.from) tv.anim = { ...v.last, at: now };
    tv.animTurn = v.last.turn;
  }
  const shown = v.teams.map((t) => t.pos);
  let moving = null;
  if (tv.anim) {
    const k = Math.floor((now - tv.anim.at) / HOP);
    const span = tv.anim.to - tv.anim.from;
    if (k >= span) tv.anim = null;
    else { shown[tv.anim.team] = tv.anim.from + k + 1; moving = tv.anim.team; tv.wake = setTimeout(() => tvAgain(), HOP); }
    if (moving != null && k >= 0 && k < span) cue(`hop:${tv.anim.turn}:${k}`, 'card');
  }

  // The die tumbles once per roll.
  if (v.rolls !== tv.rolls) { if (tv.rolls !== undefined && v.die != null) { tv.rollAt = now; sound('dice'); } tv.rolls = v.rolls; }
  const tumbling = now - tv.rollAt < TUMBLE && v.die != null;
  if (tumbling) tv.wake = setTimeout(() => tvAgain(), TUMBLE - (now - tv.rollAt) + 20);

  const c = clockFor(tv.clock, v, players);
  el.innerHTML = `<div class="ts-tv">
    <div class="ts-main">
      <div class="ts-boardwrap">${boardHTML(v, shown, players, moving)}</div>
      ${teamStrip(v, players, shown)}
    </div>
    <aside class="ts-side">${sidePanel(v, players, c, tumbling)}</aside>
    ${v.phase === 'over' ? overBanner(v, players) : ''}
  </div>`;

  if (c) {
    const root = el;
    const tick = () => {
      if (!root.isConnected) { clearInterval(tv.timer); return; }
      const k = clockFor(tv.clock, v, players);
      if (!k) return;
      patchClock(root, k);
      const s = Math.ceil(k.left);
      if (k.left > 0 && s <= 5) cue(`tick:${v.game}:${v.turn}:${s}`, 'tick');
      const t = root.querySelector('.ts-timeup');
      if (t) t.hidden = k.left > 0;
    };
    tick();
    tv.timer = setInterval(tick, 100);
  }
}

function tvAgain() {
  if (tv.args && tv.args[0].isConnected) renderTV(...tv.args);
}

function teamStrip(v, players, shown) {
  return `<div class="ts-strip">${v.teams.map((t, i) => {
    const on = v.turn_team === i && v.phase !== 'over';
    const won = v.winner === i;
    return `<div class="ts-steam ${teamCls(i)} ${on ? 'on' : ''} ${won ? 'won' : ''}">
      <div class="ts-steam-head"><span class="ts-dot"></span><b>${esc(t.name)}</b><span class="ts-steam-pos">${shown[i]}<small>/${v.track}</small></span></div>
      <div class="ts-steam-who">${t.members.map((p) => `<span class="${p === v.explainer && on ? 'ex' : ''}">${nameOf(players, p)}${botMark(players, p)}</span>`).join('')}</div>
      <i class="ts-steam-bar" style="--p:${(shown[i] / v.track).toFixed(3)}"></i>
    </div>`;
  }).join('')}</div>`;
}

function sidePanel(v, players, c, tumbling) {
  if (v.phase === 'over') return reviewPanel(v, players, true);
  const t = v.turn_team;
  const ex = v.explainer;
  const head = `<div class="ts-turn ${teamCls(t)}">
      <span class="ts-turn-team">${teamName(v, t)} team</span>
      <div class="ts-turn-who">${face(players, ex)}<span><b>${nameOf(players, ex)}</b>${botMark(players, ex)}<small>explains</small></span></div>
    </div>`;
  const dieBox = (label) => `<div class="ts-diebox">${dieHTML(tumbling ? null : v.die, tumbling ? 'tumble' : v.die != null ? 'landed' : 'idle')}
      <span>${label}</span></div>`;
  const minus = v.die == null ? '' : v.die === 0 ? 'No handicap' : `−${plural(v.die, 'word')}`;
  if (v.phase === 'roll') {
    return `${head}<div class="ts-stage"><div class="ts-bigdie">${dieHTML(null, 'idle')}</div>
      <p class="ts-say">${nameOf(players, ex)} rolls the die${isBot(players, ex) ? '' : ' on their phone'}</p>
      <p class="ts-sub">It shows 0, 1 or 2: that many words come off the score.</p></div>`;
  }
  if (v.phase === 'ready') {
    return `${head}<div class="ts-stage"><div class="ts-bigdie">${dieHTML(tumbling ? null : v.die, tumbling ? 'tumble' : 'landed')}</div>
      <p class="ts-say">${tumbling ? 'Rolling…' : minus}</p>
      <p class="ts-sub">${tumbling ? '&nbsp;' : `Get ready, ${teamName(v, t)}! ${nameOf(players, ex)} starts the clock.`}</p></div>`;
  }
  if (v.phase === 'explain') {
    const bot = c?.bot;
    return `${head}<div class="ts-stage live">
      ${ringHTML(c, 'big')}
      <p class="ts-timeup" hidden>Time!</p>
      <div class="ts-livebar">
        <div class="ts-count"><b>${v.ticked}</b><span>of 5 guessed</span></div>
        ${dieBox(minus)}
      </div>
      <p class="ts-sub">${bot ? `${nameOf(players, ex)} 🤖 is explaining · fast-forward` : `${teamName(v, t)} team: guess out loud!`}</p>
    </div>`;
  }
  return `${head}${reviewPanel(v, players, false)}`;
}

function reviewPanel(v, players, over) {
  const card = v.card || [];
  const rows = card.map((w) => {
    const state = w.struck ? 'struck' : w.got ? 'got' : 'miss';
    const flag = w.flag ? `<em class="ts-flagged">⚑ ${nameOf(players, w.flag)}: said it!</em>` : w.kept ? '<em class="ts-kept">challenge rejected</em>' : w.struck ? '<em class="ts-kept">challenged</em>' : '';
    return `<li class="ts-rw ${state}"><span class="ts-tick">${w.struck ? '✗' : w.got ? '✓' : ''}</span>
      <span class="ts-rw-word">${esc(w.word)}${w.cat ? `<small>${esc(w.cat)}</small>` : ''}</span>${flag}</li>`;
  }).join('');
  const m = v.last;
  const sum = over && m
    ? `${plural(m.guessed, 'word')} − ${m.die} = <b>${plural(m.score, 'square')}</b>`
    : `${plural(v.guessed, 'word')} − ${v.die ?? 0} = <b>${plural(v.score, 'square')}</b>`;
  const note = over ? '' : v.flags
    ? `<p class="ts-sub hot">${nameOf(players, v.explainer)} decides on the challenge${v.flags > 1 ? 's' : ''}</p>`
    : `<p class="ts-sub">Other teams: heard a word said? Challenge it on your phone.</p>`;
  return `<div class="ts-stage review">
    <p class="ts-kicker">${over ? 'The last card' : 'Time is up!'}</p>
    <ol class="ts-reveal">${rows}</ol>
    <p class="ts-sum">${sum}</p>${note}</div>`;
}

function overBanner(v, players) {
  const w = v.winner;
  const rank = v.teams.map((t, i) => ({ t, i })).sort((a, b) => b.t.pos - a.t.pos);
  return `<div class="ts-over"><div class="ts-over-card ${teamCls(w)}">
    <span class="ts-trophy">🏆</span>
    <h2>${teamName(v, w)} team wins!</h2>
    <p>${v.teams[w].members.map((p) => nameOf(players, p)).join(' · ')}</p>
    <ol>${rank.map(({ t, i }) => `<li class="${teamCls(i)}"><span class="ts-dot"></span>${esc(t.name)}<b>${t.pos}</b></li>`).join('')}</ol>
    <small>Rematch on any phone.</small></div></div>`;
}

function tvSetup(v, players) {
  const mine = v.custom.mode === 'mine';
  const teams = v.teams.map((t, i) => `<div class="ts-steam big ${teamCls(i)}">
      <div class="ts-steam-head"><span class="ts-dot"></span><b>${esc(t.name)}</b><small>${t.members.length < 2 ? 'needs 2' : plural(t.members.length, 'player')}</small></div>
      <ul>${t.members.map((p) => `<li>${face(players, p, 'sm')}<span>${nameOf(players, p)}${botMark(players, p)}</span></li>`).join('') || '<li class="muted">Nobody yet</li>'}</ul>
    </div>`).join('');
  const packs = v.packs.filter((p) => p.on && !mine).map((p) => `<li><b>${esc(p.name)}</b><span>${p.words}</span></li>`).join('');
  const own = customLine(v, players);
  return `<div class="ts-tv ts-setup">
    <div class="ts-setup-main">
      <div class="ts-title">${MARK}<div><h1>30 Seconds</h1><p>Explain five words to your team before the clock runs out, without saying them.</p></div></div>
      <div class="ts-setup-teams">${teams}</div>
      <ol class="ts-how">
        <li><b>1</b><span>The explainer rolls the die: 0, 1 or 2 words come off the score.</span></li>
        <li><b>2</b><span>The clock runs. The explainer describes five words from their phone; the team guesses out loud.</span></li>
        <li><b>3</b><span>The words are revealed here. Other teams may challenge. The pawn moves on: first to the finish wins.</span></li>
      </ol>
    </div>
    <aside class="ts-setup-side">
      <div class="ts-deck"><b>${v.pool}</b><span>words</span></div>
      <ul class="ts-opts">${packs}${own ? `<li class="own">${own}</li>` : ''}
        <li><b>Track</b><span>${v.track} squares</span></li><li><b>Clock</b><span>${v.timer} seconds</span></li></ul>
      <p class="ts-sub">${nameOf(players, v.chooser)} sets up the game on their phone. Everyone picks a team, or the host deals random teams. Anyone can add their own words.</p>
      <p class="ts-ready ${v.can_start ? 'ok' : ''}">${v.can_start ? 'Ready to start' : 'Every team needs at least two players'}</p>
    </aside>
  </div>`;
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { seq: null, game: null, turn: null, sheet: false, text: null, mode: null, caret: null, clock: { key: null }, timer: 0, wake: 0, sent: null, rolls: undefined, rollAt: 0, buzzed: null };

function renderPhone(el, v, ctx) {
  useGameCss('thirty-seconds');
  const { players } = ctx;
  clearInterval(ui.timer);
  clearTimeout(ui.wake);
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this game on the main screen.</p>'; return; }
  const rerender = () => { if (el.isConnected) renderPhone(el, v, ctx); };

  // Buzz once per moment: your turn to explain, the clock starting for your team, time-up, a win.
  const fresh = ui.game === v.game && ui.seq !== null && v.seq !== ui.seq;
  if (fresh) {
    const k = `${v.game}:${v.turn}:${v.phase}`;
    if (ui.buzzed !== k) {
      ui.buzzed = k;
      if (v.phase === 'roll' && v.explainer && v.explainer === v.me) vibrate(60);
      if (v.phase === 'explain' && v.mate) vibrate(40);
      if (v.phase === 'review' && (v.explainer === v.me || v.mate)) vibrate([120, 60, 120], { silent: true });
      if (v.phase === 'over' && v.winner === v.team) { vibrate([90, 50, 90, 50, 260], { silent: true }); sound('win'); }
    }
  }
  ui.seq = v.seq; ui.game = v.game;
  if (v.phase !== 'setup') ui.sheet = false;

  if (v.rolls !== ui.rolls) { if (ui.rolls !== undefined && v.die != null) ui.rollAt = performance.now(); ui.rolls = v.rolls; }

  const ae = document.activeElement;
  ui.caret = ae?.classList?.contains('ts-text') ? [ae.selectionStart, ae.selectionEnd, ae.scrollTop] : null;
  const root = freshRoot(el);
  const t = v.team;
  const me = `<div class="ts-me ${t != null ? teamCls(t) : ''}">${face(players, v.me, 'sm')}<span>${nameOf(players, v.me)}</span>${t != null ? `<b class="ts-chip">${teamName(v, t)}</b>` : ''}</div>`;

  if (v.phase === 'setup') return ui.sheet ? phoneCustom(root, v, ctx, me, rerender) : phoneSetup(root, v, ctx, me, rerender);
  if (v.phase === 'over') return phoneOver(root, v, ctx, me);
  phoneTurn(root, v, ctx, me, rerender);
}

function phoneSetup(root, v, { send, players }, me, rerender) {
  const mine = v.custom.mode === 'mine';
  const teams = v.teams.map((tm, i) => `<div class="ts-pteam ${teamCls(i)} ${i === v.team ? 'mine' : ''}">
      <div class="ts-pteam-head"><span class="ts-dot"></span><b>${esc(tm.name)}</b><small>${tm.members.length < 2 ? 'needs 2' : plural(tm.members.length, 'player')}</small>
        ${i === v.team ? '<span class="ts-you">Your team</span>' : `<button class="btn ts-join" data-team="${i}">Join</button>`}</div>
      <div class="ts-pteam-who">${tm.members.map((p) => `<span>${nameOf(players, p)}${botMark(players, p)}</span>`).join('') || '<span class="muted">Nobody yet</span>'}</div>
    </div>`).join('');
  let opts = '';
  if (v.host) {
    const counts = [];
    for (let n = v.min_teams; n <= v.max_teams; n++) counts.push(n);
    const onCount = v.packs.filter((p) => p.on).length;
    opts = `<div class="ts-cap">Teams</div>
      <div class="ts-row">${counts.length > 1 ? `<div class="ts-seg">${counts.map((n) => `<button class="${n === v.teams.length ? 'on' : ''}" data-count="${n}">${n}</button>`).join('')}</div>` : ''}
        <button class="btn" data-a="shuffle">🔀 Random teams</button></div>
      <div class="ts-cap">Word packs${mine ? ' · not used with “Mine only”' : ''}</div>
      <div class="ts-toggles">${v.packs.map((p) => {
        const last = p.on && onCount === 1;
        return `<button class="ts-toggle ${p.on ? 'on' : ''}" data-pack="${esc(p.id)}" aria-pressed="${p.on}" ${last || mine ? 'disabled' : ''}>
          <span class="ts-switch"></span><span><b>${esc(p.name)}</b><small>${esc(p.description)}</small><small class="ts-n">${p.words} words</small></span></button>`;
      }).join('')}</div>
      <div class="ts-cap">Track</div>
      <div class="ts-seg wide">${v.tracks.map((n, i) => `<button class="${n === v.track ? 'on' : ''}" data-track="${n}">${i ? 'Long' : 'Short'} · ${n}</button>`).join('')}</div>
      <div class="ts-cap">Clock</div>
      <div class="ts-seg wide">${v.timers.map((n) => `<button class="${n === v.timer ? 'on' : ''}" data-timer="${n}">${n} s</button>`).join('')}</div>`;
  } else {
    opts = `<div class="pill">${nameOf(players, v.chooser)} is setting up the game</div>
      <ul class="ts-mini">${v.packs.filter((p) => p.on && !mine).map((p) => `<li><b>${esc(p.name)}</b><span>${p.words} words</span></li>`).join('')}
      <li><b>Track</b><span>${v.track} squares</span></li><li><b>Clock</b><span>${v.timer} seconds</span></li></ul>`;
  }
  const own = customLine(v, players);
  root.innerHTML = `<div class="ts-phone">${me}
    <h2 class="ts-ph-title">30 Seconds</h2>
    <p class="muted ts-ph-sub">Pick your team. Every team needs at least two players.</p>
    <div class="ts-pteams">${teams}</div>
    ${opts}
    <div class="ts-own"><span>${own || 'Add words of your own.'}</span><button class="btn" data-a="sheet">Your own words</button></div>
    ${v.host ? `<div class="ts-foot"><button class="btn primary big" data-a="start" ${v.can_start ? '' : 'disabled'}>${v.can_start ? 'Start' : 'Every team needs two players'}</button></div>` : ''}
  </div>`;
  onTap(root, '[data-team]', (b) => send({ type: 'join', team: +b.dataset.team }));
  onTap(root, '[data-count]', (b) => send({ type: 'teams', n: +b.dataset.count }));
  onTap(root, '[data-track]', (b) => send({ type: 'track', n: +b.dataset.track }));
  onTap(root, '[data-timer]', (b) => send({ type: 'timer', secs: +b.dataset.timer }));
  onTap(root, '[data-pack]', (b) => {
    if (b.disabled) return;
    const id = b.dataset.pack;
    const on = v.packs.filter((p) => p.on).map((p) => p.id);
    send({ type: 'packs', ids: on.includes(id) ? on.filter((x) => x !== id) : [...on, id] });
  });
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'shuffle') send({ type: 'shuffle' });
    if (a === 'start') send({ type: 'start' });
    if (a === 'sheet') { ui.sheet = true; rerender(); }
  });
}

function phoneCustom(root, v, { send }, me, rerender) {
  if (ui.text == null) { const saved = loadCustom(); ui.text = saved.text || ''; ui.mode = saved.mode || null; }
  const need = v.need_mine;
  const parsed = parseCustom(ui.text);
  const allowed = (m, x = parsed) => m === 'builtin' || (m === 'mine' ? x.words.length >= need : x.words.length > 0);
  let mode = ui.mode || (v.custom.mode !== 'builtin' ? v.custom.mode : 'mix');
  if (!allowed(mode)) mode = allowed('mix') ? 'mix' : 'builtin';
  const count = (x) => `${plural(x.words.length, 'word')}${x.skipped.length
    ? ` · ${x.skipped.length} skipped: ${x.skipped.slice(0, 3).map(([n, why]) => `line ${n} ${why}`).join(', ')}${x.skipped.length > 3 ? '…' : ''}` : ''}`;
  const mineSub = (x) => (x.words.length >= need ? 'Deal only from these words' : `Needs ${need} words (${x.words.length} so far)`);
  const opt = (m, label, sub) => `<label class="ts-mode ${allowed(m) ? '' : 'off'}">
    <input type="radio" name="ts-mode" value="${m}" ${mode === m ? 'checked' : ''} ${allowed(m) ? '' : 'disabled'}>
    <span><b>${label}</b><small>${sub}</small></span></label>`;
  root.innerHTML = `<div class="ts-phone">${me}
    <h2 class="ts-ph-title">Your own words</h2>
    <p class="muted ts-ph-sub">One word or phrase per line, optionally with a category in front. <code>#</code> starts a comment. Nobody sees your words until a card is revealed.</p>
    <p class="ts-format"><code>Eiffel Tower</code><code>Family | Aunt Mary's trifle</code></p>
    <textarea class="ts-text" rows="8" maxlength="${MAX_TEXT}" spellcheck="false" autocapitalize="sentences" placeholder="Eiffel Tower&#10;Family | Aunt Mary's trifle" aria-label="Your words">${esc(ui.text)}</textarea>
    <p class="ts-countline ${parsed.skipped.length ? 'bad' : ''}">${esc(count(parsed))}</p>
    <div class="ts-modes">
      ${opt('builtin', 'Built-in only', 'Just the word packs')}
      ${opt('mine', 'Mine only', mineSub(parsed))}
      ${opt('mix', 'Mix', 'Your words as one more pack')}
    </div>
    <div class="ts-foot"><button class="btn primary" data-a="use">Use these words</button><button class="btn" data-a="back">Back</button></div>
  </div>`;
  const ta = root.querySelector('.ts-text');
  if (ui.caret) { ta.focus(); ta.setSelectionRange(ui.caret[0], ui.caret[1]); ta.scrollTop = ui.caret[2]; }
  let was = [allowed('mine'), allowed('mix')].join();
  ta.addEventListener('input', () => {
    ui.text = ta.value;
    saveCustom(ui.text, ui.mode);
    const x = parseCustom(ui.text);
    const line = root.querySelector('.ts-countline');
    line.textContent = count(x);
    line.classList.toggle('bad', x.skipped.length > 0);
    root.querySelector('.ts-mode input[value="mine"]').closest('.ts-mode').querySelector('small').textContent = mineSub(x);
    const now = [allowed('mine', x), allowed('mix', x)].join();
    if (now !== was) { ui.caret = [ta.selectionStart, ta.selectionEnd, ta.scrollTop]; rerender(); }
    was = now;
  });
  root.querySelectorAll('input[name="ts-mode"]').forEach((r) => r.addEventListener('change', () => { ui.mode = r.value; saveCustom(ui.text, ui.mode); rerender(); }));
  onTap(root, '[data-a]', (b) => {
    if (b.dataset.a === 'back') { ui.sheet = false; rerender(); }
    if (b.dataset.a === 'use') {
      const m = root.querySelector('input[name="ts-mode"]:checked')?.value || 'builtin';
      ui.mode = m;
      saveCustom(ui.text, m);
      send({ type: 'custom', mode: m, text: m === 'builtin' ? '' : ui.text });
      ui.sheet = false;
      rerender();
    }
  });
}

function phoneTurn(root, v, ctx, me, rerender) {
  const { send, players } = ctx;
  const T = v.turn_team;
  const ex = v.explainer;
  const exName = nameOf(players, ex);
  const botEx = isBot(players, ex);
  const pos = `<div class="ts-ppos">${v.teams.map((tm, i) => `<span class="${teamCls(i)} ${i === T ? 'on' : ''}"><span class="ts-dot"></span>${tm.pos}</span>`).join('')}<small>/ ${v.track}</small></div>`;
  const banner = `<div class="ts-pturn ${teamCls(T)}"><span>${teamName(v, T)} team</span><b>${v.explaining ? 'You explain' : `${exName}${botMark(players, ex)} explains`}</b></div>`;
  const now = performance.now();
  const tumbling = v.die != null && now - ui.rollAt < TUMBLE;
  if (tumbling) ui.wake = setTimeout(rerender, TUMBLE - (now - ui.rollAt) + 20);
  const minus = v.die == null ? '' : v.die === 0 ? 'No words off: lucky!' : `${plural(v.die, 'word')} off the score`;
  let body = '';

  if (v.phase === 'roll') {
    body = v.explaining
      ? `<div class="ts-pstage"><p class="ts-big">Your turn to explain!</p>
          <button class="ts-tapdie" data-a="roll" aria-label="Roll the die">${dieHTML(null, 'ready')}</button>
          <p class="ts-hint">Tap the die to roll</p></div>`
      : `<div class="ts-pstage"><div class="ts-pdie">${dieHTML(null, 'idle')}</div>
          <p class="ts-big">${v.mate ? 'Get ready to guess!' : `${exName} is rolling`}</p>
          <p class="ts-hint">${v.mate ? `${exName} explains for your team.` : 'Listen in: you can challenge words at the end.'}</p></div>`;
  } else if (v.phase === 'ready') {
    body = `<div class="ts-pstage"><div class="ts-pdie">${dieHTML(tumbling ? null : v.die, tumbling ? 'tumble' : 'landed')}</div>
      <p class="ts-big">${tumbling ? 'Rolling…' : minus}</p>
      ${v.explaining
        ? `<div class="ts-facedown">${'<i></i>'.repeat(5)}<span>Five words flip when you start</span></div>
           <button class="btn primary big ts-go" data-a="go" ${tumbling ? 'disabled' : ''}>Start the clock · ${v.timer} s</button>`
        : `<p class="ts-hint">${v.mate ? `${exName} starts the clock. Guess out loud!` : `${exName} starts the clock soon.`}</p>`}</div>`;
  } else if (v.phase === 'explain') {
    const bar = `<div class="ts-bar" style="--f:1"><i></i></div>`;
    if (v.explaining) {
      const got = v.my_card.filter((w) => w.got).length;
      body = `<div class="ts-pclock">${ringHTML(null, 'small')}<span><b>${got}</b> of 5 guessed${v.die ? ` · −${v.die}` : ''}</span></div>
        <div class="ts-card">${v.my_card.map((w, i) => `<button class="ts-word ${w.got ? 'got' : ''}" data-i="${i}">
          <span>${esc(w.word)}</span>${w.cat ? `<small>${esc(w.cat)}</small>` : ''}<i>${w.got ? '✓' : ''}</i></button>`).join('')}</div>
        <p class="ts-hint">Describe each word without saying it. Tap it when your team guesses it; tap again to undo.</p>`;
    } else if (botEx) {
      body = `<div class="ts-pstage">${ringHTML(null, 'mid')}
        <p class="ts-big">${exName} 🤖 is explaining</p>
        <p class="ts-hint">Bots can't talk: this turn is played out on its own, fast-forward. <b>${v.ticked}</b> of 5 guessed so far.</p></div>`;
    } else if (v.mate) {
      body = `<div class="ts-pstage shout">${ringHTML(null, 'mid')}<p class="ts-shout">Guess out loud!</p>
        <p class="ts-hint"><b>${v.ticked}</b> of 5 guessed</p></div>`;
    } else {
      body = `<div class="ts-pstage">${ringHTML(null, 'mid')}<p class="ts-big">Listen closely…</p>
        <p class="ts-hint">If ${exName} says one of the words, challenge it when time is up. <b>${v.ticked}</b> of 5 guessed.</p></div>`;
    }
    body += bar;
  } else if (v.phase === 'review') {
    const card = v.card || [];
    const rows = card.map((w, i) => {
      const st = w.struck ? 'struck' : w.got ? 'got' : 'miss';
      let act = '';
      if (v.explaining && w.flag) act = `<span class="ts-flagq">${nameOf(players, w.flag)}: said it!</span><button class="btn ts-mini-btn" data-accept="${i}">Fair, drop it</button><button class="btn ts-mini-btn" data-dismiss="${i}">Keep it</button>`;
      else if (w.flag) act = `<span class="ts-flagq">⚑ ${nameOf(players, w.flag)}</span>`;
      else if (v.can_flag.includes(i)) act = `<button class="btn ts-mini-btn" data-flag="${i}">⚑ Said it!</button>`;
      else if (w.struck) act = '<span class="ts-flagq">dropped</span>';
      else if (w.kept) act = '<span class="ts-flagq">kept</span>';
      return `<li class="ts-prw ${st}"><span class="ts-tick">${w.struck ? '✗' : w.got ? '✓' : ''}</span><span class="ts-prw-word">${esc(w.word)}</span><span class="ts-prw-act">${act}</span></li>`;
    }).join('');
    const sum = `${plural(v.guessed, 'word')} − ${v.die ?? 0} = <b>${plural(v.score, 'square')}</b>`;
    body = `<div class="ts-pstage review"><p class="ts-big">Time is up!</p>
      <ol class="ts-preveal">${rows}</ol><p class="ts-psum">${sum}</p>
      ${v.explaining ? `<button class="btn primary big" data-a="done">Move ${plural(v.score, 'square')}</button>`
        : v.can_flag.length ? '<p class="ts-hint">Did they say a word, or part of it? Tap <b>Said it!</b> and the explainer decides.</p>'
        : `<p class="ts-hint">${exName} moves the pawn.</p>`}</div>`;
  }
  root.innerHTML = `<div class="ts-phone">${me}${banner}${body}${pos}</div>`;

  // The clock: patched in place; at zero this phone tells the rules (once).
  const c = clockFor(ui.clock, v, players);
  if (c) {
    const tick = () => {
      if (!root.isConnected) { clearInterval(ui.timer); return; }
      const k = clockFor(ui.clock, v, players);
      if (!k) return;
      patchClock(root, k);
      const key = `${v.game}:${v.turn}`;
      if (!k.bot && k.left <= 0 && ui.sent !== key) { ui.sent = key; send({ type: 'timeup', turn: v.turn }); }
    };
    tick();
    ui.timer = setInterval(tick, 100);
  }

  onTap(root, '[data-i]', (b) => { vibrate(15, { silent: true }); send({ type: 'got', i: +b.dataset.i }); });
  onTap(root, '[data-flag]', (b) => send({ type: 'flag', i: +b.dataset.flag }));
  onTap(root, '[data-accept]', (b) => send({ type: 'accept', i: +b.dataset.accept }));
  onTap(root, '[data-dismiss]', (b) => send({ type: 'dismiss', i: +b.dataset.dismiss }));
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'roll') { sound('dice'); vibrate(30, { silent: true }); send({ type: 'roll' }); }
    if (a === 'go') send({ type: 'go' });
    if (a === 'done') send({ type: 'done' });
  });
}

function phoneOver(root, v, { send, players }, me) {
  const w = v.winner;
  const won = v.team === w;
  const rank = v.teams.map((t, i) => ({ t, i })).sort((a, b) => b.t.pos - a.t.pos);
  root.innerHTML = `<div class="ts-phone">${me}
    <div class="ts-pwin ${teamCls(w)}"><span class="ts-trophy">🏆</span><h2>${won ? 'Your team wins!' : `${teamName(v, w)} team wins`}</h2>
      <p>${v.teams[w].members.map((p) => nameOf(players, p)).join(' · ')}</p></div>
    <ol class="ts-prank">${rank.map(({ t, i }) => `<li class="${teamCls(i)}"><span class="ts-dot"></span>${esc(t.name)}<b>${t.pos}</b></li>`).join('')}</ol>
    <div class="ts-foot"><button class="btn primary big" data-a="rematch">Rematch</button><button class="btn" data-a="regroup">Change teams</button></div>
  </div>`;
  onTap(root, '[data-a]', (b) => send({ type: b.dataset.a }));
}

export default {
  id: 'thirty-seconds',
  name: '30 Seconds',
  blurb: 'Explain five words to your team in thirty seconds, without saying them. The die takes some away.',
  players: [4, 10],
  // Bot turns are fast-forwarded in quick beats, quicker still at a table
  // of bots (a demo game then fits in a few minutes).
  get botDelay() { return tv.allBots ? DEMO_DELAY : BOT_DELAY; },
  renderTV,
  renderPhone,
};
