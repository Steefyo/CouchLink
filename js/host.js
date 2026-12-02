// The main screen: opens a room, keeps every player and all game state, renders the
// public table and sends each phone its private view. It also plays the
// bots: seats filled from the lobby, and seats of players who left.

import { hostRoom, randomRoomCode, useLocalTransport } from './net.js';
import { GAMES, COMING_SOON, CATEGORIES, gameById, iconFor, categoryOf } from './games/index.js';
import { loadAll, logicFor } from './logic.js';
import { esc, onTap, PLAYER_COLORS, colorById, avatar, gameShot } from './ui.js';
import { soundOn, setSound } from './sound.js';

const SAVE_KEY = 'couchlink-host';
const MAX_SEATS = 10;
const LOBBY_GRACE_MS = 20000; // a phone gone this long leaves the lobby
const GAME_GRACE_MS = 45000; // …or hands its seat to a bot mid-game
const BOT_DELAY_MS = 1100;
const SILENT_MS = 15000; // phones ping every few seconds; silence this long means gone // pause between bot moves so people can follow
const BOT_NAMES = ['Robo', 'Beep', 'Bolt', 'Pixel', 'Chip', 'Gizmo', 'Sparky', 'Widget', 'Sprocket', 'Dynamo'];
const DEMO_IDLE_MS = 12000; // a demo game with no bot move this long is over (or stuck)
const DEMO_MAX_MS = 180000; // and no demo game runs longer than this
const demoLimits = { idle: DEMO_IDLE_MS, max: DEMO_MAX_MS }; // tests shorten these

const app = document.getElementById('app');
// Slow coloured light drifting behind the lobby (still with reduced motion).
document.body.insertAdjacentHTML('afterbegin', '<div class="ambient" aria-hidden="true"><i></i><i></i><i></i></div>');

// ------------------------------------------------------------------ state
//
// S.players: { pid, name, color, token?, bot?, took?, offSince? }
//   bot   the main screen plays this seat
//   took  a bot took over a human's seat; that phone can reclaim it
//   offSince  when the phone dropped (for the grace periods above)

let S = load() || { room: null, players: [], screen: 'lobby', gameId: null, game: null, nextPid: 1, notice: null };
const links = new Map(); // pid -> conn

function load() {
  try { return JSON.parse(sessionStorage.getItem(SAVE_KEY)); } catch { return null; }
}
function save() {
  try { sessionStorage.setItem(SAVE_KEY, JSON.stringify(S)); } catch { /* storage full or blocked */ }
}

const humans = () => S.players.filter((p) => !p.bot);
// Demo mode: only bots play. demo = { id, mode, round, at, last }; mode 'shuffle'
// hops from game to game, 'loop' replays one game with new bots.
const demoBots = () => S.players.filter((p) => p.demo);
const connected = () => humans().filter((p) => links.has(p.pid));
const seated = () => S.players.filter((p) => p.bot || links.has(p.pid));
const lead = () => connected()[0];
const inGame = (pid) => S.screen === 'game' && !!S.game?.order?.includes(pid);
const botsOk = (id) => !!logicFor(id)?.hasBots;
const playerMap = () => Object.fromEntries(S.players.map((p) => [p.pid, { name: p.name, color: p.color, bot: !!p.bot }]));

function freeColor() {
  const used = new Set(S.players.map((p) => p.color));
  return (PLAYER_COLORS.find((c) => !used.has(c.id)) || PLAYER_COLORS[S.players.length % PLAYER_COLORS.length]).id;
}

function cleanName(n) {
  return String(n || '').replace(/\s+/g, ' ').trim().slice(0, 16) || 'Player';
}

function notice(text) {
  S.notice = { text, at: Date.now() };
}

/** How many seats a game would get right now (bots only count if it has them). */
function seatsFor(g) {
  return botsOk(g.id) ? seated().length : connected().length;
}

// ----------------------------------------------------------------- voting
//
// S.pick: 'lead' (the lead phone picks) or 'vote' (everyone votes on their
// phone; when every phone has voted, the most-voted game starts).

const votesFor = (id) => humans().filter((p) => links.has(p.pid) && S.votes?.[p.pid] === id);

function tallyWinner() {
  const counts = {};
  for (const p of connected()) {
    const v = S.votes?.[p.pid];
    if (v) counts[v] = (counts[v] || 0) + 1;
  }
  const best = Math.max(0, ...Object.values(counts));
  const top = Object.keys(counts).filter((id) => counts[id] === best && !blockedReason(gameById(id)));
  return top.length ? top[Math.floor(Math.random() * top.length)] : null;
}

function maybeStartVote() {
  if (S.pick !== 'vote' || S.screen !== 'lobby') return;
  const voters = connected();
  if (!voters.length || voters.some((p) => !S.votes?.[p.pid])) return;
  const id = tallyWinner();
  if (id) {
    notice(`The table voted for ${gameById(id).name}.`);
    startGame(id);
  }
}

/** Why a game can't start right now, or '' when it can. Bots beyond the
 *  game's maximum simply sit out; too many people means it can't start. */
function blockedReason(g) {
  if (!playable(g)) return 'Rules did not load';
  const people = connected().length;
  if (people > g.players[1]) return `Too many players (max ${g.players[1]})`;
  const need = g.players[0] - Math.min(seatsFor(g), g.players[1]);
  if (need > 0) return `Needs ${need} more`;
  return '';
}

/** How many bots a game still needs to start, when bots can fill the gap
 *  (0 when it can start, or when bots can't help). */
function botsNeeded(g) {
  if (!g || !playable(g) || !botsOk(g.id) || connected().length > g.players[1]) return 0;
  const need = g.players[0] - Math.min(seatsFor(g), g.players[1]);
  return need > 0 && S.players.length + need <= MAX_SEATS ? need : 0;
}

/** Adds just enough bots for a game and starts it. */
function fillAndStart(id) {
  const g = gameById(id);
  const need = botsNeeded(g);
  if (!need || S.screen !== 'lobby') return;
  for (let i = 0; i < need; i++) addBot();
  startGame(id);
}

// ---------------------------------------------------------------- players

function addBot() {
  if (S.players.length >= MAX_SEATS || S.screen !== 'lobby') return;
  const used = new Set(S.players.map((p) => p.name));
  const name = BOT_NAMES.find((n) => !used.has(n)) || `Bot ${S.nextPid}`;
  S.players.push({ pid: 'b' + S.nextPid++, name, color: freeColor(), bot: true });
}

function removePlayer(pid) {
  S.players = S.players.filter((p) => p.pid !== pid);
  if (S.votes) delete S.votes[pid];
  links.get(pid)?.close?.();
  links.delete(pid);
  // Nobody left on a phone: the room empties and goes back to the lobby
  // (a running demo keeps its bots and goes on).
  if (!humans().length) {
    S.players = S.players.filter((x) => x.demo);
    if (!S.demo) toLobby();
  }
}

/** A human gives up their seat: in a game a bot takes it, if the game has bots. */
function leave(pid, why) {
  const p = S.players.find((x) => x.pid === pid);
  if (!p) return;
  if (inGame(pid)) {
    if (botsOk(S.gameId) && humans().length > 1) {
      Object.assign(p, { bot: true, took: false, token: null, offSince: null });
      links.get(pid)?.close?.();
      links.delete(pid);
      notice(`${p.name} ${why}. A bot plays their seat.`);
      return;
    }
    notice(`${p.name} ${why}, so the game ended.`);
    toLobby();
  }
  removePlayer(pid);
}

/** Grace periods for phones that dropped without saying goodbye. */
function sweep() {
  const now = Date.now();
  let changed = false;
  // A link that went quiet (locked phone, lost Wi-Fi) is as good as closed.
  for (const [pid, conn] of [...links]) {
    if (now - (conn.lastSeen || now) > SILENT_MS) {
      links.delete(pid);
      conn.close?.();
      const p = S.players.find((x) => x.pid === pid);
      if (p) p.offSince = conn.lastSeen;
      changed = true;
    }
  }
  for (const p of [...S.players]) {
    if (p.bot || links.has(p.pid) || !p.offSince) continue;
    const gone = now - p.offSince;
    if (inGame(p.pid)) {
      if (gone > GAME_GRACE_MS && botsOk(S.gameId) && connected().length) {
        Object.assign(p, { bot: true, took: true });
        notice(`${p.name} is away. A bot plays for them until they're back.`);
        changed = true;
      }
    } else if (gone > LOBBY_GRACE_MS) {
      removePlayer(p.pid);
      changed = true;
    }
  }
  if (demoTick()) changed = true;
  // Everyone gone for good: forget the table (a running demo keeps going).
  if (!S.demo && S.players.length && !connected().length && humans().every((p) => p.offSince && now - p.offSince > GAME_GRACE_MS)) {
    S.players = [];
    toLobby();
    changed = true;
  }
  if (S.notice && now - S.notice.at > 8000) { S.notice = null; changed = true; }
  if (changed) update();
  else if (S.screen === 'game' && humans().some((p) => !links.has(p.pid) && inGame(p.pid))) renderTV(); // countdowns
}
setInterval(sweep, 1000);

// --------------------------------------------------------------- messages

function onConnection(conn) {
  let pid = null;
  conn.lastSeen = Date.now();
  conn.onMessage((m) => {
    if (!m || typeof m !== 'object') return;
    conn.lastSeen = Date.now();
    if (m.t === 'ping') { conn.send({ t: 'pong' }); return; }
    if (m.t === 'join') {
      let p = S.players.find((x) => x.token && x.token === m.token);
      if (S.demo && !p) toLobby(); // someone new wants to play: the demo makes way
      if (!p) {
        if (S.players.length >= MAX_SEATS) {
          // A lobby bot gives its seat to a person.
          const bot = S.screen === 'lobby' && S.players.find((x) => x.bot);
          if (!bot) { conn.send({ t: 'full' }); return; }
          S.players = S.players.filter((x) => x !== bot);
        }
        p = { pid: 'p' + S.nextPid++, token: String(m.token).slice(0, 40), name: cleanName(m.name), color: freeColor() };
        S.players.push(p);
      } else {
        if (m.name && !p.took) p.name = cleanName(m.name);
        if (p.took) { notice(`${p.name} is back.`); }
        Object.assign(p, { bot: false, took: false });
      }
      p.offSince = null;
      const old = links.get(p.pid);
      if (old && old !== conn) old.close?.();
      pid = p.pid;
      links.set(pid, conn);
      update();
      return;
    }
    if (!pid) return;
    handle(pid, m, conn);
  });
  conn.onClose(() => {
    if (pid && links.get(pid) === conn) {
      links.delete(pid);
      const p = S.players.find((x) => x.pid === pid);
      if (p) p.offSince = Date.now();
      update();
    }
  });
}

function handle(pid, m, conn) {
  const p = S.players.find((x) => x.pid === pid);
  if (!p) return;
  const isLead = lead()?.pid === pid;
  switch (m.t) {
    case 'rename': p.name = cleanName(m.name); break;
    case 'color':
      if (PLAYER_COLORS.some((c) => c.id === m.color) && !S.players.some((x) => x.color === m.color)) p.color = m.color;
      break;
    case 'start':
      if (isLead && (S.screen === 'lobby' || S.demo)) {
        if (S.demo) toLobby();
        startGame(m.gameId === '*vote*' ? tallyWinner() : m.gameId);
      }
      break;
    case 'fillstart':
      if (isLead && S.screen === 'lobby') fillAndStart(m.gameId);
      break;
    case 'demo':
      // The lead phone starts a demo: one game on a loop, or a shuffle of all.
      if (isLead && (S.screen === 'lobby' || S.demo)) startDemo(m.gameId || null, m.gameId && m.mode !== 'shuffle' ? 'loop' : 'shuffle');
      break;
    case 'demomode':
      if (isLead && S.demo && (m.mode === 'loop' || m.mode === 'shuffle')) S.demo.mode = m.mode;
      break;
    case 'peek':
      // The lead phone opened a game's details: preview it on the main screen.
      if (isLead && S.screen === 'lobby') {
        ui.hero = gameById(m.gameId) ? { id: m.gameId, kind: 'peek', who: p.name } : (ui.hero?.kind === 'peek' ? null : ui.hero);
        renderTV();
      }
      return;
    case 'pickmode':
      if (isLead && S.screen === 'lobby') { S.pick = S.pick === 'vote' ? 'lead' : 'vote'; S.votes = {}; }
      break;
    case 'vote':
      if (S.pick === 'vote' && S.screen === 'lobby' && gameById(m.gameId)) {
        S.votes = S.votes || {};
        S.votes[pid] = S.votes[pid] === m.gameId ? null : m.gameId; // tap again to take it back
        const top = topVoted();
        ui.hero = top ? { id: top, kind: 'vote' } : null;
        maybeStartVote();
      }
      break;
    case 'lobby':
      if (isLead) toLobby();
      break;
    case 'addbot':
      if (isLead) addBot();
      break;
    case 'rmbot':
      if (isLead && S.screen === 'lobby' && S.players.find((x) => x.pid === m.pid)?.bot) S.players = S.players.filter((x) => x.pid !== m.pid);
      break;
    case 'leave':
      conn.send({ t: 'bye' });
      leave(pid, 'left');
      break;
    case 'away':
      // The phone is closing its tab: start the grace period now.
      if (links.get(pid) === conn) { links.delete(pid); p.offSince = Date.now(); }
      break;
    case 'act':
      if (S.screen === 'game' && !p.bot && !S.demo) {
        try {
          S.game = logicFor(S.gameId).action(S.game, pid, m.a);
        } catch (e) {
          console.warn('[couchlink] action rejected', m.a, e);
        }
      }
      break;
    default: return;
  }
  update();
}

function startGame(id) {
  const g = gameById(id);
  const L = logicFor(id);
  if (!g || !L) return;
  if (blockedReason(g)) return;
  const pool = botsOk(id) ? seated() : connected();
  // People first, then bots, up to the game's maximum.
  const ordered = [...pool.filter((p) => !p.bot), ...pool.filter((p) => p.bot)].slice(0, g.players[1]);
  const seats = ordered.map(({ pid, name, color, bot }) => ({ pid, name, color, bot: !!bot }));
  S.screen = 'game';
  S.gameId = id;
  S.game = L.setup(seats);
  S.votes = {};
}

function toLobby() {
  S.screen = 'lobby';
  S.gameId = null;
  S.game = null;
  S.demo = null;
  S.players = S.players.filter((p) => !p.demo);
  // Seats that bots took over mid-game are freed again.
  S.players = S.players.filter((p) => !(p.bot && (p.took || p.pid.startsWith('p'))));
}

// ------------------------------------------------------------------- demo

/** Games that can run a demo: only bots play them. */
const demoGames = () => GAMES.filter((g) => botsOk(g.id));

const shuffled = (a) => {
  const b = [...a];
  for (let i = b.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [b[i], b[j]] = [b[j], b[i]]; }
  return b;
};

/** Starts a bots-only game. With `only`, that game (a game without bots
 *  starts nothing); without, a different game than the last one.
 *  mode: 'loop' replays the same game after each one ends, 'shuffle' moves on. */
function startDemo(only = null, mode = only ? 'loop' : 'shuffle') {
  const ok = demoGames();
  let g = only ? ok.find((x) => x.id === only) : null;
  if (only && !g) return false;
  if (!g) {
    const pool = ok.filter((x) => x.id !== S.demo?.id);
    g = pool[Math.floor(Math.random() * pool.length)] || ok[0];
  }
  if (!g) return false;
  const round = S.demo?.id === g.id ? (S.demo.round || 1) + 1 : 1;
  S.players = S.players.filter((p) => !p.demo);
  const n = Math.max(g.players[0], Math.min(g.players[1], 2 + Math.floor(Math.random() * 3)));
  const used = new Set(S.players.map((p) => p.color));
  const colors = shuffled(PLAYER_COLORS.filter((c) => !used.has(c.id))).concat(PLAYER_COLORS);
  const names = shuffled(BOT_NAMES); // new bots every round
  const seats = Array.from({ length: n }, (_, i) => ({
    pid: 'd' + S.nextPid++, name: names[i % names.length], color: colors[i % colors.length].id, bot: true, demo: true,
  }));
  S.players.push(...seats);
  S.screen = 'game';
  S.gameId = g.id;
  S.game = logicFor(g.id).setup(seats.map(({ pid, name, color }) => ({ pid, name, color, bot: true })));
  S.demo = { id: g.id, mode: mode === 'loop' ? 'loop' : 'shuffle', round, at: Date.now(), last: Date.now() };
  S.notice = null;
  return true;
}

/** A demo game that stopped moving (it ended, or got stuck) or ran too long
 *  is replayed on a loop, or makes way for the next game in a shuffle. */
function demoTick() {
  if (!S.demo || S.screen !== 'game') return false;
  const now = Date.now();
  if (now - S.demo.last > demoLimits.idle || now - S.demo.at > demoLimits.max) {
    if (!startDemo(S.demo.mode === 'loop' ? S.demo.id : null, S.demo.mode)) startDemo();
    return true;
  }
  return false;
}

// ------------------------------------------------------------------- bots

let botTimer = null;
let botCursor = 0;
const BOT_SETTLE_MAX_MS = 12000; // the longest a bot waits for the main screen to finish animating
const BOT_READ_MS = 450; // and the pause after the last animation, so people can read the result
// For tests: bot moves made, how many waited for animations, and how many gave up waiting.
window.couchlinkBotStats = { moves: 0, waited: 0, capped: 0 };

// Is the main screen still showing the last move? Running animations with an
// end (a card flip, a sliding piece, a staggered reveal still in its delay)
// count; endless decorative loops don't, and neither do clocks (anything
// inside [data-clock]: bots act while a countdown runs). A game can also mark
// an element data-busy while it animates.
// Games also animate from JS (a pawn hopping square by square, a wheel spun
// with requestAnimationFrame). While a game draws the main screen, the short
// timers and frames it schedules, and the ones those schedule in turn, are
// tracked; until they have run, the screen counts as busy.
const ANIM_TIMER_MAX_MS = 8000; // longer timers are clocks or reminders, not animation
const animTimers = new Map(); // timer id -> when it fires
const animFrames = new Set();
const realTimeout = window.setTimeout.bind(window);
const realClearTimeout = window.clearTimeout.bind(window);
const realFrame = window.requestAnimationFrame.bind(window);
const realCancelFrame = window.cancelAnimationFrame.bind(window);
let tracking = 0;
function trackAnimations(fn) {
  if (tracking++ === 0) {
    window.setTimeout = (cb, ms = 0, ...rest) => {
      if (typeof cb !== 'function' || ms > ANIM_TIMER_MAX_MS) return realTimeout(cb, ms, ...rest);
      const id = realTimeout((...a) => { animTimers.delete(id); trackAnimations(() => cb(...a)); }, ms, ...rest);
      animTimers.set(id, Date.now() + ms);
      return id;
    };
    window.clearTimeout = (id) => { animTimers.delete(id); realClearTimeout(id); };
    window.requestAnimationFrame = (cb) => {
      const id = realFrame((t) => { animFrames.delete(id); trackAnimations(() => cb(t)); });
      animFrames.add(id);
      return id;
    };
    window.cancelAnimationFrame = (id) => { animFrames.delete(id); realCancelFrame(id); };
  }
  try { return fn(); } finally {
    if (--tracking === 0) {
      window.setTimeout = realTimeout;
      window.requestAnimationFrame = realFrame;
      // clearTimeout / cancelAnimationFrame stay wrapped: a game may cancel a tracked one later.
    }
  }
}
function jsBusy() {
  const now = Date.now();
  for (const [id, at] of animTimers) if (at + 50 < now) animTimers.delete(id); // fired or lost
  return animTimers.size > 0 || animFrames.size > 0;
}

function tableBusy() {
  const t = document.getElementById('table');
  if (!t || document.hidden) return false;
  if (t.querySelector('[data-busy]') || jsBusy()) return true;
  return t.getAnimations({ subtree: true }).some((a) => a.playState === 'running'
    && Number.isFinite(a.effect?.getComputedTiming?.().endTime ?? Infinity)
    && !a.effect?.target?.closest?.('[data-clock]'));
}

function scheduleBots() {
  // Keep a pending tick: restarting it on every update would let a phone
  // that taps steadily hold the bots off forever.
  if (S.screen !== 'game') { clearTimeout(botTimer); botTimer = null; return; }
  if (botTimer) return;
  const L = logicFor(S.gameId);
  const bots = S.players.filter((p) => p.bot && inGame(p.pid));
  if (!L?.hasBots || !bots.length) return;
  const delay = gameById(S.gameId)?.botDelay ?? BOT_DELAY_MS;
  const armed = Date.now();
  let sawBusy = false;
  botTimer = setTimeout(function tick() {
    botTimer = null;
    if (S.screen !== 'game' || !logicFor(S.gameId)) return;
    // Let the last move finish on the main screen before the next one starts.
    const stats = window.couchlinkBotStats;
    if (Date.now() - armed < delay + BOT_SETTLE_MAX_MS) {
      if (tableBusy()) { sawBusy = true; botTimer = setTimeout(tick, 120); return; }
      if (sawBusy) { sawBusy = false; stats.waited++; botTimer = setTimeout(tick, BOT_READ_MS); return; }
    } else if (tableBusy()) stats.capped++;
    const L = logicFor(S.gameId);
    const bots = S.players.filter((p) => p.bot && inGame(p.pid));
    if (!bots.length) return;
    // Ask the bots in turn, starting one further each tick, so no bot seat
    // is starved by another that always has something to do.
    botCursor = (botCursor + 1) % bots.length;
    for (const b of [...bots.slice(botCursor), ...bots.slice(0, botCursor)]) {
      let next = null;
      try { next = L.botStep(S.game, b.pid); } catch (e) { console.warn('[couchlink] bot failed', b.pid, e); }
      if (next) {
        S.game = next;
        stats.moves++;
        if (S.demo) S.demo.last = Date.now();
        update();
        return;
      }
    }
  }, delay);
}

// ----------------------------------------------------------------- update

// Runs a view function; if the saved state no longer fits the rules (e.g.
// after an update), the game ends instead of breaking the main screen.
function view(fn) {
  try {
    return fn(logicFor(S.gameId));
  } catch (e) {
    console.warn('[couchlink] game state unusable, back to the lobby', e);
    toLobby();
    return null;
  }
}

const playable = (g) => !!logicFor(g.id);

/** How a game fits the table right now, for the lobby: why it can't start,
 *  or how many it seats. */
function fitText(g) {
  const why = blockedReason(g);
  if (why) return why;
  const all = seatsFor(g);
  const n = Math.min(all, g.players[1]);
  const out = all - n;
  return `Fits your ${n} player${n === 1 ? '' : 's'}${out > 0 ? ` · ${out} bot${out === 1 ? '' : 's'} sit${out === 1 ? 's' : ''} out` : ''}`;
}

function topVoted() {
  let best = null;
  let most = 0;
  for (const g of GAMES) {
    const v = votesFor(g.id).length;
    if (v > most) { best = g.id; most = v; }
  }
  return best;
}

function update() {
  if (S.screen === 'game') {
    view((L) => L.publicView(S.game));
    if (!gameById(S.gameId)) toLobby();
  }
  save();
  renderTV();
  const g = S.screen === 'game' ? gameById(S.gameId) : null;
  const leadPid = lead()?.pid;
  const players = S.players.filter((p) => !p.demo).map(({ pid, name, color, bot }) => ({
    pid, name, color, bot: !!bot, online: !!bot || links.has(pid), lead: pid === leadPid,
  }));
  for (const [pid, conn] of links) {
    const p = S.players.find((x) => x.pid === pid);
    const me = { pid, name: p.name, color: p.color, lead: pid === leadPid };
    if (g && S.demo) {
      // Phones watch a demo on the main screen; the lead phone steers it.
      conn.send({
        t: 'state', screen: 'demo', room: S.room, me, players, notice: S.notice?.text,
        gameId: g.id, gameName: g.name, icon: iconFor(g.id), blurb: g.blurb, cat: categoryOf(g.id),
        mode: S.demo.mode, round: S.demo.round || 1, ok: !blockedReason(g), why: blockedReason(g),
      });
    } else if (g) {
      conn.send({ t: 'state', screen: 'game', gameId: g.id, gameName: g.name, me, players, notice: S.notice?.text, view: view((L) => L.privateView(S.game, pid)) });
    } else {
      conn.send({
        t: 'state', screen: 'lobby', room: S.room, me, players, notice: S.notice?.text, canAddBot: S.players.length < MAX_SEATS,
        cats: CATEGORIES.map(({ id, name }) => ({ id, name })),
        pick: S.pick || 'lead', myVote: S.votes?.[pid] || null, voted: connected().filter((x) => S.votes?.[x.pid]).length, voters: connected().length,
        games: GAMES.map((x) => ({
          id: x.id, icon: iconFor(x.id), name: x.name, blurb: x.blurb, min: x.players[0], max: x.players[1], cat: categoryOf(x.id),
          bots: botsOk(x.id), ok: !blockedReason(x), why: blockedReason(x), fit: fitText(x), votes: votesFor(x.id).length, fill: botsNeeded(x),
        })),
      });
    }
  }
  scheduleBots();
}

// ---------------------------------------------------------------- TV view
//
// The main screen is drawn in regions (header, join card, seats, preview,
// catalogue…) that are only rewritten when their HTML changes, so focus,
// hover, open menus and animations survive the frequent updates.

// Lobby state that only the main screen has (not saved):
//   hero  the game in the preview: { id, kind: 'sel' | 'peek' | 'vote', who? }
//   tab   'all' (by category), 'az' or a category id;  q  the search text
const ui = { hero: null, tab: 'all', q: '', featured: 0, featuredAt: Date.now() };
const seenAt = new Map(); // pid -> when the seat first showed (the "joined" pop)
let shellKind = null;

function joinUrl() {
  const u = new URL('play.html', location.href);
  u.search = '';
  u.searchParams.set('room', S.room);
  if (useLocalTransport()) u.searchParams.set('local', '1');
  return u.href;
}

const qrCache = new Map();
function qrSvg(text) {
  if (!qrCache.has(text)) {
    const qr = qrcode(0, 'M');
    qr.addData(text);
    qr.make();
    qrCache.set(text, qr.createSvgTag({ cellSize: 6, margin: 2, scalable: true }));
  }
  return qrCache.get(text);
}

const range = (g) => (g.players[0] === g.players[1] ? `${g.players[0]} players` : `${g.players[0]}–${g.players[1]} players`);
const sortKey = (name) => name.toLowerCase().replace(/^the /, '');
const catName = (id) => CATEGORIES.find((c) => c.id === id)?.name || '';

/** Rewrites an element only when its HTML changed, keeping keyboard focus
 *  on the same control (marked with data-k) across the rewrite. */
function patch(el, html) {
  if (!el || el._html === html) return false;
  const a = document.activeElement;
  const key = a && el.contains(a) ? a.dataset.k : null;
  el.innerHTML = html;
  el._html = html;
  if (key) el.querySelector(`[data-k="${CSS.escape(key)}"]`)?.focus({ preventScroll: true });
  return true;
}

function renderTV() {
  document.body.classList.toggle('in-lobby', S.screen !== 'game');
  // Games are laid out in rem for 1280×720; scale the rem with the window (css: .tv-scale).
  document.documentElement.classList.toggle('tv-scale', S.screen === 'game');
  if (S.screen === 'game') return renderGameTV();
  if (shellKind !== 'lobby') {
    shellKind = 'lobby';
    app.innerHTML = `<div class="lb">
      <header class="tv-head" id="lb-head"></header>
      <aside class="lb-left">
        <section class="lb-join" id="lb-join"></section>
        <section class="lb-table" id="lb-table"></section>
        <div class="lb-keys" id="lb-keys"></div>
      </aside>
      <main class="lb-main">
        <section class="lb-hero" id="lb-hero" aria-live="polite"></section>
        <div class="lb-tools">
          <div class="lb-tabs" id="lb-tabs" role="tablist"></div>
          <label class="lb-search"><span aria-hidden="true">⌕</span><input id="lb-q" type="search" placeholder="Search games" autocomplete="off" spellcheck="false" data-k="q"></label>
        </div>
        <div class="lb-grid" id="lb-grid"></div>
      </main>
    </div>
    <div id="lb-toast"></div>`;
    const q = document.getElementById('lb-q');
    q.value = ui.q;
    q.addEventListener('input', () => { ui.q = q.value; renderTV(); });
  }
  const n = connected().length;
  const leader = lead();
  app.querySelector('.lb').classList.toggle('empty', !n);

  const voted = connected().filter((p) => S.votes?.[p.pid]).length;
  const status = S.pick === 'vote' && n ? `<b>Vote on your phones</b> · ${voted} of ${n} voted`
    : leader ? `<b>${esc(leader.name)}</b> picks a game on their phone`
      : 'Scan the code to join';
  patch(document.getElementById('lb-head'), `
    <div class="brand">Couch<b>Link</b></div>
    <div class="lb-status"><span class="lb-live ${n ? 'on' : ''}"></span>${n ? `${n} phone${n === 1 ? '' : 's'} linked` : 'Waiting for phones'}<span class="lb-sep"></span><span>${status}</span></div>
    <button class="btn ghost" data-demo data-k="demo" title="Bots play game after game">▶ Watch a demo</button>
    <button class="theme-btn" data-sound data-k="sound" title="Sound on or off">${soundOn() ? '🔊' : '🔈'}</button>
    <button class="theme-btn" data-theme-toggle data-k="theme" aria-label="Switch day or night mode"></button>`);

  const url = joinUrl();
  const shortUrl = url.replace(/^https?:\/\//, '').replace(/\?.*$/, '');
  patch(document.getElementById('lb-join'), `
    <div class="qr">${qrSvg(url)}</div>
    <div class="lb-join-text">
      <div class="lb-join-title">${n ? 'Join the table' : 'Grab your phone'}</div>
      <div class="lb-kicker">Scan the code, or go to <span class="url">${esc(shortUrl)}</span> and enter</div>
      <div class="code">${esc(S.room)}</div>
    </div>`);

  // Every seat: people, bots, then open seats (the first one adds a bot).
  const now = Date.now();
  const seats = S.players.map((p) => {
    if (!seenAt.has(p.pid)) seenAt.set(p.pid, now);
    const fresh = now - seenAt.get(p.pid) < 1500;
    const on = p.bot || links.has(p.pid);
    const isLead = leader?.pid === p.pid;
    const tag = p.bot ? 'Bot' : !on ? 'Reconnecting…' : isLead ? 'Picks the game' : S.pick === 'vote' && S.votes?.[p.pid] ? 'Voted' : 'Ready';
    const x = p.bot || !on ? `<button class="lb-kick" data-kick="${p.pid}" data-k="kick-${p.pid}" title="Remove ${esc(p.name)}">×</button>` : '';
    return `<div class="lb-seat ${on ? '' : 'off'} ${p.bot ? 'bot' : ''} ${isLead ? 'lead' : ''} ${fresh ? 'fresh' : ''}" style="--pc:${colorById(p.color).hex}">
      ${p.bot ? `<span class="av" style="--pc:${colorById(p.color).hex}">🤖</span>` : avatar(p.name, p.color)}
      <div class="lb-seat-text"><b>${esc(p.name)}</b><small>${isLead ? '<i class="lb-crown">★</i> ' : ''}${tag}</small></div>${x}
    </div>`;
  });
  for (const pid of seenAt.keys()) if (!S.players.some((p) => p.pid === pid)) seenAt.delete(pid);
  for (let i = S.players.length; i < MAX_SEATS; i++) {
    seats.push(i === S.players.length && n
      ? '<button class="lb-seat empty add" data-addbot data-k="addbot"><span class="av">+</span><div class="lb-seat-text"><small>Add a bot</small></div></button>'
      : '<div class="lb-seat empty"><span class="av"></span><div class="lb-seat-text"><small>Open seat</small></div></div>');
  }
  patch(document.getElementById('lb-table'), `
    <h3>At the table <span>${S.players.length} / ${MAX_SEATS}</span></h3>
    <div class="lb-seats">${seats.join('')}</div>`);
  if (S.players.some((p) => now - seenAt.get(p.pid) < 1500)) setTimeout(() => S.screen !== 'game' && renderTV(), 1600);

  renderCatalogue();
  renderHero();
  patch(document.getElementById('lb-toast'), S.notice ? `<div class="toast">${esc(S.notice.text)}</div>` : '');
}

/** The games, filtered by the tab and search, as tiles. */
function catalogueList() {
  const q = ui.q.trim().toLowerCase();
  const order = CATEGORIES.map((c) => c.id);
  const items = [
    ...GAMES.map((g) => ({ g, id: g.id, name: g.name, cat: categoryOf(g.id) })),
    ...COMING_SOON.map((name) => ({ soon: true, id: name, name, cat: categoryOf(name) })),
  ].filter((x) => (ui.tab === 'all' || ui.tab === 'az' || x.cat === ui.tab)
    && (!q || x.name.toLowerCase().includes(q) || x.g?.blurb.toLowerCase().includes(q)));
  return items.sort((a, b) => (ui.tab === 'az' ? 0 : order.indexOf(a.cat) - order.indexOf(b.cat))
    || (a.soon ? 1 : 0) - (b.soon ? 1 : 0) || sortKey(a.name).localeCompare(sortKey(b.name)));
}

function renderCatalogue() {
  const tabs = [{ id: 'all', name: 'All' }, { id: 'az', name: 'A–Z' }, ...CATEGORIES.map(({ id, name }) => ({ id, name, cat: true }))];
  patch(document.getElementById('lb-tabs'), tabs.map((t) => `<button class="lb-tab ${t.cat ? `cat-${t.id}` : ''} ${ui.tab === t.id ? 'on' : ''}" role="tab"
    aria-selected="${ui.tab === t.id}" data-tab="${t.id}" data-k="tab-${t.id}">${t.cat ? '<i></i>' : ''}${esc(t.name.replace(/^Card games$/, 'Cards').replace(/ games$/, ''))}</button>`).join(''));

  const list = catalogueList();
  const tile = (x) => {
    if (x.soon) {
      return `<div class="lb-tile soon cat-${x.cat}"><div class="lb-pick"><span class="lb-ic">${iconFor(x.id)}</span>
        <span class="lb-tt"><b>${esc(x.name)}</b><small>Coming soon</small></span></div></div>`;
    }
    const g = x.g;
    // Nobody at the table yet: only a game that can't load is greyed out.
    const why = connected().length || !playable(g) ? blockedReason(g) : '';
    const short = why.replace(/^Too many players \(max (\d+)\)$/, 'Max $1 players');
    const votes = votesFor(g.id);
    return `<div class="lb-tile cat-${x.cat} ${why ? 'wait' : 'ok'} ${votes.length ? 'voted' : ''}" data-game="${g.id}">
      <button class="lb-pick" data-pick="${g.id}" data-k="t-${g.id}" ${why ? `aria-disabled="true" title="${esc(why)}"` : ''}>
        <span class="lb-ic">${iconFor(g.id)}</span>
        <span class="lb-tt"><b>${esc(g.name)}</b><small>${why ? esc(short) : range(g)}</small><span class="lb-bl">${esc(g.blurb)}</span></span>
        ${votes.length ? `<span class="lb-votes">${votes.map((p) => `<i class="lb-vote" style="background:${colorById(p.color).hex}" title="${esc(p.name)}"></i>`).join('')}</span>` : ''}
      </button>
      ${botsOk(g.id) ? `<button class="lb-demo" data-demo-id="${g.id}" tabindex="-1" title="Watch bots play ${esc(g.name)}">▶ Demo</button>` : ''}
    </div>`;
  };
  // Fewer games (a category, a search) get bigger cards.
  const density = list.length > 28 ? 'dense' : list.length > 12 ? 'mid' : 'roomy';
  const cols = density === 'dense' ? Math.min(8, Math.max(6, Math.ceil(list.length / 10))) : density === 'mid' ? 4 : 3;
  const grid = document.getElementById('lb-grid');
  grid.className = `lb-grid ${density}`;
  grid.style.setProperty('--cols', cols);
  grid.style.setProperty('--rows', Math.max(1, Math.ceil(list.length / cols)));
  patch(grid, list.length ? list.map(tile).join('') : `<p class="lb-none">No game matches “${esc(ui.q)}”.</p>`);
  patch(document.getElementById('lb-keys'), '<span><kbd>←</kbd><kbd>→</kbd><kbd>↑</kbd><kbd>↓</kbd> browse</span><span><kbd>Enter</kbd> preview</span><span><kbd>D</kbd> demo</span><span><kbd>/</kbd> search</span>');
}

/** The game in the preview: the latest pick (main screen, lead phone or
 *  vote), else a featured game that changes every few seconds. */
function heroGame() {
  if (ui.hero && gameById(ui.hero.id)) return { g: gameById(ui.hero.id), ...ui.hero };
  const top = topVoted();
  if (top) return { g: gameById(top), kind: 'vote' };
  const pool = GAMES.filter((g) => playable(g) && (!connected().length || !blockedReason(g)));
  const list = pool.length ? pool : GAMES;
  return { g: list[ui.featured % list.length], kind: 'featured' };
}

function renderHero() {
  const h = heroGame();
  if (!h.g || shellKind !== 'lobby' || S.screen === 'game') return;
  const g = h.g;
  const cat = categoryOf(g.id);
  const why = blockedReason(g);
  const n = connected().length;
  const votes = votesFor(g.id);
  const kicker = {
    sel: 'Selected',
    peek: `${esc(h.who || 'The lead player')} is looking at`,
    vote: votes.length ? `Leading the vote · ${votes.length} vote${votes.length === 1 ? '' : 's'}` : 'Selected',
    featured: 'Featured',
  }[h.kind];
  const fit = !n ? `<span class="lb-fit idle">For ${range(g)}</span>`
    : `<span class="lb-fit ${why ? (why.startsWith('Needs') ? 'need' : 'no') : 'ok'}">${why ? '' : '✓ '}${esc(fitText(g))}</span>`;
  const shot = gameShot(g.id, () => S.screen !== 'game' && renderHero());
  const act = `${n && botsNeeded(g) ? `<button class="btn primary" data-fillstart="${g.id}" data-k="h-fill">🤖 Fill with ${botsNeeded(g)} bot${botsNeeded(g) === 1 ? '' : 's'} &amp; start</button>`
    : n ? `<button class="btn primary" data-start="${g.id}" data-k="h-start" ${why ? 'disabled' : ''}>Play now</button>` : ''}
    ${botsOk(g.id) ? `<button class="btn" data-demo-id="${g.id}" data-k="h-demo">▶ Watch a demo</button>` : ''}`;
  patch(document.getElementById('lb-hero'), `<div class="lb-hero-in cat-${cat}" data-hero="${g.id}">
    <div class="lb-hero-text">
      <div class="lb-hero-top"><div class="lb-hero-name"><div class="lb-hero-kick">${kicker}</div>
        <h2><span class="lb-hero-ic">${iconFor(g.id)}</span><span>${esc(g.name)}</span></h2></div>
        <div class="lb-hero-act">${act}</div></div>
      <p>${esc(g.blurb)}</p>
      <div class="lb-hero-meta">${fit}<span class="lb-chip cat-${cat}"><i></i>${esc(catName(cat))}</span>
        <span class="lb-chip">${range(g)}</span>${botsOk(g.id) ? '<span class="lb-chip">🤖 Bots can play</span>' : ''}
        ${votes.map((p) => `<span class="lb-chip vote" style="--pc:${colorById(p.color).hex}"><i></i>${esc(p.name)}</span>`).join('')}</div>
    </div>
    <div class="lb-shot ${shot ? 'has' : ''}">${shot ? `<img src="${shot}" alt="${esc(g.name)} on the main screen" decoding="async">`
      : `<span class="lb-shot-ic">${iconFor(g.id)}</span>`}</div>
  </div>`);
  const grid = document.getElementById('lb-grid');
  for (const t of grid.querySelectorAll('.lb-tile[data-game]')) t.classList.toggle('sel', t.dataset.game === g.id && h.kind !== 'featured');
}

// The featured game moves on every few seconds while nothing is picked.
setInterval(() => {
  if (S.screen === 'game' || ui.hero || topVoted() || Date.now() - ui.featuredAt < 9000) return;
  ui.featured++;
  ui.featuredAt = Date.now();
  renderHero();
}, 1000);

function renderGameTV() {
  const g = gameById(S.gameId);
  const d = S.demo;
  if (shellKind !== 'game') {
    shellKind = 'game';
    app.innerHTML = `<div class="tv-game">
      <header class="tv-head slim" id="g-head"></header>
      <div id="table"></div>
      <div id="g-foot"></div>
    </div>
    <div id="g-toast"></div>`;
  }
  app.querySelector('.tv-game').classList.toggle('is-demo', !!d);
  const sound = `<button class="theme-btn" data-sound data-k="sound" title="Sound on or off">${soundOn() ? '🔊' : '🔈'}</button>
    <button class="theme-btn" data-theme-toggle data-k="theme" aria-label="Switch day or night mode"></button>`;
  if (d) {
    const loop = d.mode === 'loop';
    const options = [...demoGames()].sort((a, b) => sortKey(a.name).localeCompare(sortKey(b.name)))
      .map((x) => `<option value="${x.id}" ${x.id === g.id ? 'selected' : ''}>${iconFor(x.id)}  ${esc(x.name)}</option>`).join('');
    patch(document.getElementById('g-head'), `
      <div class="brand">Couch<b>Link</b> <span class="muted">· ${esc(g.name)}</span></div>
      <span class="demo-tag">Demo · ${loop ? `Loop this game · game ${d.round || 1}` : 'Shuffle'}</span>
      <div class="demo-modes" role="radiogroup" aria-label="Demo mode">
        <button class="${loop ? '' : 'on'}" role="radio" aria-checked="${!loop}" data-demo-mode="shuffle" data-k="m-shuffle">⤮ Shuffle</button>
        <button class="${loop ? 'on' : ''}" role="radio" aria-checked="${loop}" data-demo-mode="loop" data-k="m-loop">↻ Loop</button>
      </div>
      <label class="demo-pick" title="Pick a game"><span class="sr">Pick a game</span><select data-demo-pick data-k="pick">${options}</select></label>
      ${loop ? '<button class="btn ghost" data-demo-replay data-k="replay">↻ Replay</button>' : '<button class="btn ghost" data-demo-next data-k="next">Next game ›</button>'}
      <button class="btn ghost" data-lobby data-k="stop">■ Stop demo</button>
      ${sound}`);
    patch(document.getElementById('g-foot'), `<div class="demo-join"><div class="qr">${qrSvg(joinUrl())}</div>
      <span>Want to play? Scan the code or go to ${esc(joinUrl().replace(/^https?:\/\//, '').replace(/\?.*$/, ''))} and enter</span><b>${esc(S.room)}</b></div>`);
  } else {
    patch(document.getElementById('g-head'), `
      <div class="brand">Couch<b>Link</b> <span class="muted">· ${esc(g.name)}</span></div>
      <div class="muted">Room ${esc(S.room)}</div>
      ${sound}
      <button class="btn ghost" data-lobby data-k="end">End game</button>`);
    patch(document.getElementById('g-foot'), '');
  }
  // The game draws into a fresh table every time, as it always has.
  const table = document.createElement('div');
  table.id = 'table';
  document.getElementById('table').replaceWith(table);
  trackAnimations(() => g.renderTV(table, logicFor(S.gameId).publicView(S.game), { players: playerMap() }));
  const away = humans().filter((p) => !links.has(p.pid) && inGame(p.pid));
  let toast = '';
  if (away.length) {
    const left = Math.max(0, Math.ceil((GAME_GRACE_MS - (Date.now() - Math.min(...away.map((p) => p.offSince || Date.now())))) / 1000));
    const names = away.map((p) => esc(p.name)).join(', ');
    toast = `<div class="toast">Waiting for ${names} to reconnect…
      ${botsOk(S.gameId) ? `A bot steps in in ${left}s. <button class="btn" data-botnow>Bot now</button>` : ''}
      <button class="btn" data-lobby>End game</button></div>`;
  } else if (S.notice) {
    toast = `<div class="toast">${esc(S.notice.text)}</div>`;
  }
  patch(document.getElementById('g-toast'), toast);
}

// The main screen can also be driven with a mouse, a keyboard or a TV remote.
const pickHero = (id) => { if (gameById(id)) { ui.hero = { id, kind: 'sel' }; renderHero(); } };
onTap(app, '[data-start]', (b) => { startGame(b.dataset.start); update(); });
onTap(app, '[data-pick]', (b) => pickHero(b.dataset.pick));
onTap(app, '[data-fillstart]', (b) => { fillAndStart(b.dataset.fillstart); update(); });
onTap(app, '[data-tab]', (b) => { ui.tab = b.dataset.tab; renderTV(); });
onTap(app, '[data-lobby]', () => { toLobby(); update(); });
onTap(app, '[data-addbot]', () => { addBot(); update(); });
onTap(app, '[data-demo]', () => { startDemo(null, 'shuffle'); update(); });
onTap(app, '[data-demo-id]', (b) => { startDemo(b.dataset.demoId, 'loop'); update(); });
onTap(app, '[data-demo-next]', () => { startDemo(null, 'shuffle'); update(); });
onTap(app, '[data-demo-replay]', () => { if (S.demo) startDemo(S.demo.id, 'loop'); update(); });
onTap(app, '[data-demo-mode]', (b) => { if (S.demo) { S.demo.mode = b.dataset.demoMode; update(); } });
app.addEventListener('change', (e) => {
  if (e.target.matches('[data-demo-pick]') && S.demo) { startDemo(e.target.value, S.demo.mode); update(); }
});
app.addEventListener('focusin', (e) => {
  const b = e.target.closest?.('[data-pick]');
  if (b && ui.hero?.id !== b.dataset.pick) pickHero(b.dataset.pick);
});
onTap(app, '[data-sound]', () => { setSound(!soundOn()); renderTV(); });
window.couchlinkTheme?.onChange(() => { if (S.screen !== 'game' && shellKind === 'lobby') renderHero(); });

// For tests and links: a demo of one game (mode 'loop' by default, or 'shuffle'),
// or a shuffle of all games without an id. A game without bots ends the demo.
// Games that measure the window (card sizes, boards) redraw when it changes size.
let resizeTimer = 0;
addEventListener('resize', () => {
  clearTimeout(resizeTimer);
  resizeTimer = setTimeout(() => { if (S.screen === 'game') renderTV(); }, 150);
});

window.couchlinkDemo = (id, mode) => {
  if (!startDemo(id || null, mode || (id ? 'loop' : 'shuffle')) && S.demo) toLobby();
  update();
};
window.couchlinkDemoState = () => (S.demo ? { ...S.demo } : null);
window.couchlinkDemoLimits = (idle = DEMO_IDLE_MS, max = DEMO_MAX_MS) => Object.assign(demoLimits, { idle, max });

onTap(app, '[data-botnow]', () => {
  for (const p of humans()) if (!links.has(p.pid) && inGame(p.pid)) Object.assign(p, { bot: true, took: true });
  update();
});
onTap(app, '[data-kick]', (b) => {
  const p = S.players.find((x) => x.pid === b.dataset.kick);
  if (p && (p.bot || !links.has(p.pid))) removePlayer(p.pid);
  update();
});

// Keyboard and remote: arrows browse the games (and the tabs above them),
// Enter previews, D starts a demo of the game in focus, / searches.
function moveIn(list, cur, dir) {
  const r = cur.getBoundingClientRect();
  if (dir === 'ArrowLeft' || dir === 'ArrowRight') {
    const same = list.filter((t) => Math.abs(t.getBoundingClientRect().top - r.top) < r.height / 2);
    return same[same.indexOf(cur) + (dir === 'ArrowLeft' ? -1 : 1)] || null;
  }
  const down = dir === 'ArrowDown';
  const cx = r.left + r.width / 2;
  let best = null;
  let score = Infinity;
  for (const t of list) {
    if (t === cur) continue;
    const q = t.getBoundingClientRect();
    const dy = down ? q.top - r.bottom : r.top - q.bottom;
    if (dy < -2) continue;
    const s = dy * 4 + Math.abs(q.left + q.width / 2 - cx);
    if (s < score) { score = s; best = t; }
  }
  return best;
}

document.addEventListener('keydown', (e) => {
  if (e.altKey || e.ctrlKey || e.metaKey) return;
  const a = document.activeElement;
  if (S.screen === 'game') {
    if (!S.demo || a?.tagName === 'SELECT') return;
    if (e.key === 'Escape') { toLobby(); update(); }
    else if (e.key === 'n' || e.key === 'N') { startDemo(null, 'shuffle'); update(); }
    else if (e.key === 'r' || e.key === 'R') { startDemo(S.demo.id, 'loop'); update(); }
    return;
  }
  const grid = document.getElementById('lb-grid');
  const search = document.getElementById('lb-q');
  if (!grid) return;
  const tiles = [...grid.querySelectorAll('[data-pick]')];
  const tabs = [...app.querySelectorAll('[data-tab]')];
  const home = () => (tiles.find((t) => t.dataset.pick === ui.hero?.id) || tiles[0])?.focus();
  if (a === search) {
    if (e.key === 'Escape') { search.value = ''; ui.q = ''; renderTV(); search.blur(); }
    else if (e.key === 'ArrowDown' || e.key === 'Enter') { e.preventDefault(); tiles[0]?.focus(); }
    return;
  }
  if (a?.tagName === 'INPUT' || a?.tagName === 'SELECT') return;
  if (['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(e.key)) {
    e.preventDefault();
    if (tabs.includes(a)) {
      if (e.key === 'ArrowDown') { home(); return; }
      if (e.key === 'ArrowUp') return;
      const next = tabs[tabs.indexOf(a) + (e.key === 'ArrowLeft' ? -1 : 1)];
      if (next) { ui.tab = next.dataset.tab; renderTV(); app.querySelector(`[data-tab="${next.dataset.tab}"]`)?.focus(); }
      return;
    }
    if (!tiles.includes(a)) { home(); return; }
    const next = moveIn(tiles, a, e.key);
    if (next) next.focus();
    else if (e.key === 'ArrowUp') app.querySelector('[data-tab].on')?.focus();
    return;
  }
  if (e.key === 'd' || e.key === 'D') {
    const id = (tiles.includes(a) && a.dataset.pick) || ui.hero?.id || heroGame().g?.id;
    if (id && botsOk(id)) { startDemo(id, 'loop'); update(); }
  } else if (e.key === '/') {
    e.preventDefault();
    search?.focus();
  } else if (e.key === 'Escape' && ui.hero) {
    ui.hero = null;
    renderHero();
  }
});

// ------------------------------------------------------------------- boot

async function open() {
  shellKind = null;
  app.innerHTML = '<div class="center-screen"><div class="brand big">Couch<b>Link</b></div><p class="muted">Opening a room…</p></div>';
  await loadAll(GAMES.map((g) => g.id));
  // After a TV refresh every phone has to link again.
  for (const p of S.players) if (!p.bot && !p.offSince) p.offSince = Date.now();
  const saved = S.room;
  for (let attempt = 0; attempt < 6; attempt++) {
    // After a TV refresh the broker may hold the old code for a few seconds,
    // so retry it once before giving the room a new code.
    if (attempt === 1 && saved) await new Promise((r) => setTimeout(r, 4000));
    if (!S.room || attempt > 1 || (attempt === 1 && !saved)) S.room = randomRoomCode();
    try {
      await hostRoom(S.room, { onConnection, onError: (e) => console.warn('[couchlink]', e) });
      // host.html?demo=<id> loops a demo of that game; ?demo=1 shuffles them all.
      const demo = new URLSearchParams(location.search).get('demo');
      if (demo && !connected().length) {
        const all = demo === '1' || demo === 'shuffle' || demo === 'all';
        if (!startDemo(all ? null : demo, all ? 'shuffle' : 'loop')) notice(`No demo for “${demo}”: that game has no bots.`);
      }
      update();
      return;
    } catch (e) {
      // Code taken by another TV (or our own previous tab): try a new one.
      if (e?.type !== 'unavailable-id') {
        shellKind = null;
      app.innerHTML = `<div class="center-screen"><div class="brand big">Couch<b>Link</b></div>
          <p>Couldn't reach the link server.</p><p class="muted">${esc(e?.message || e)}</p>
          <button class="btn primary" onclick="location.reload()">Try again</button></div>`;
        return;
      }
    }
  }
}

open();
