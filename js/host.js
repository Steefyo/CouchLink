// The main screen: opens a room, keeps every player and all game state, renders the
// public table and sends each phone its private view. It also plays the
// bots: seats filled from the lobby, and seats of players who left.

import { hostRoom, randomRoomCode, useLocalTransport } from './net.js';
import { GAMES, COMING_SOON, CATEGORIES, gameById, iconFor, categoryOf } from './games/index.js';
import { loadAll, logicFor } from './logic.js';
import { esc, onTap, PLAYER_COLORS, colorById, avatar } from './ui.js';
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

const app = document.getElementById('app');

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
// Demo mode: only bots play, the main screen hops from game to game. demo = { id, at, last }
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
  // Nobody left on a phone: the room empties and goes back to the lobby.
  if (!humans().length) {
    S.players = [];
    toLobby();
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
      if (S.demo) toLobby(); // someone wants to play: the demo makes way
      let p = S.players.find((x) => x.token && x.token === m.token);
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
      if (isLead && S.screen === 'lobby') startGame(m.gameId === '*vote*' ? tallyWinner() : m.gameId);
      break;
    case 'pickmode':
      if (isLead && S.screen === 'lobby') { S.pick = S.pick === 'vote' ? 'lead' : 'vote'; S.votes = {}; }
      break;
    case 'vote':
      if (S.pick === 'vote' && S.screen === 'lobby' && gameById(m.gameId)) {
        S.votes = S.votes || {};
        S.votes[pid] = S.votes[pid] === m.gameId ? null : m.gameId; // tap again to take it back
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
      if (S.screen === 'game' && !p.bot) {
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

/** Starts a bots-only game, picking a different game than the last one. */
function startDemo(only = null) {
  const pool = GAMES.filter((g) => botsOk(g.id) && g.id !== S.demo?.id);
  const g = (only && GAMES.find((x) => x.id === only && botsOk(x.id)))
    || pool[Math.floor(Math.random() * pool.length)] || GAMES.find((x) => botsOk(x.id));
  if (!g) return;
  S.players = S.players.filter((p) => !p.demo);
  const n = Math.max(g.players[0], Math.min(g.players[1], 2 + Math.floor(Math.random() * 3)));
  const used = new Set(S.players.map((p) => p.color));
  const colors = PLAYER_COLORS.filter((c) => !used.has(c.id)).concat(PLAYER_COLORS);
  const seats = Array.from({ length: n }, (_, i) => ({
    pid: 'd' + S.nextPid++, name: BOT_NAMES[i % BOT_NAMES.length], color: colors[i % colors.length].id, bot: true, demo: true,
  }));
  S.players.push(...seats);
  S.screen = 'game';
  S.gameId = g.id;
  S.game = logicFor(g.id).setup(seats.map(({ pid, name, color }) => ({ pid, name, color, bot: true })));
  S.demo = { id: g.id, at: Date.now(), last: Date.now() };
  S.notice = null;
}

function demoTick() {
  if (!S.demo || S.screen !== 'game') return false;
  const now = Date.now();
  if (now - S.demo.last > DEMO_IDLE_MS || now - S.demo.at > DEMO_MAX_MS) {
    startDemo();
    return true;
  }
  return false;
}

// ------------------------------------------------------------------- bots

let botTimer = null;
let botCursor = 0;

function scheduleBots() {
  // Keep a pending tick: restarting it on every update would let a phone
  // that taps steadily hold the bots off forever.
  if (S.screen !== 'game') { clearTimeout(botTimer); botTimer = null; return; }
  if (botTimer) return;
  const L = logicFor(S.gameId);
  const bots = S.players.filter((p) => p.bot && inGame(p.pid));
  if (!L?.hasBots || !bots.length) return;
  botTimer = setTimeout(() => {
    botTimer = null;
    if (S.screen !== 'game' || !logicFor(S.gameId)) return;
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
        if (S.demo) S.demo.last = Date.now();
        update();
        return;
      }
    }
  }, gameById(S.gameId)?.botDelay ?? BOT_DELAY_MS);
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

function update() {
  if (S.screen === 'game') {
    view((L) => L.publicView(S.game));
    if (!gameById(S.gameId)) toLobby();
  }
  save();
  renderTV();
  const g = S.screen === 'game' ? gameById(S.gameId) : null;
  const leadPid = lead()?.pid;
  const players = S.players.map(({ pid, name, color, bot }) => ({
    pid, name, color, bot: !!bot, online: !!bot || links.has(pid), lead: pid === leadPid,
  }));
  for (const [pid, conn] of links) {
    const p = S.players.find((x) => x.pid === pid);
    const me = { pid, name: p.name, color: p.color, lead: pid === leadPid };
    if (g) {
      conn.send({ t: 'state', screen: 'game', gameId: g.id, gameName: g.name, me, players, notice: S.notice?.text, view: view((L) => L.privateView(S.game, pid)) });
    } else {
      conn.send({
        t: 'state', screen: 'lobby', room: S.room, me, players, notice: S.notice?.text, canAddBot: S.players.length < MAX_SEATS,
        cats: CATEGORIES.map(({ id, name }) => ({ id, name })),
        pick: S.pick || 'lead', myVote: S.votes?.[pid] || null, voted: connected().filter((x) => S.votes?.[x.pid]).length, voters: connected().length,
        games: GAMES.map((x) => ({
          id: x.id, icon: iconFor(x.id), name: x.name, blurb: x.blurb, min: x.players[0], max: x.players[1], cat: categoryOf(x.id),
          bots: botsOk(x.id), ok: !blockedReason(x), why: blockedReason(x), votes: votesFor(x.id).length,
        })),
      });
    }
  }
  scheduleBots();
}

// ---------------------------------------------------------------- TV view

function joinUrl() {
  const u = new URL('play.html', location.href);
  u.search = '';
  u.searchParams.set('room', S.room);
  if (useLocalTransport()) u.searchParams.set('local', '1');
  return u.href;
}

function qrSvg(text) {
  const qr = qrcode(0, 'M');
  qr.addData(text);
  qr.make();
  return qr.createSvgTag({ cellSize: 6, margin: 2, scalable: true });
}

const range = (g) => (g.players[0] === g.players[1] ? `${g.players[0]} players` : `${g.players[0]}–${g.players[1]} players`);

function renderTV() {
  if (S.screen === 'game') return renderGameTV();
  const n = connected().length;
  const url = joinUrl();
  const shortUrl = url.replace(/^https?:\/\//, '').replace(/\?.*$/, '');
  const leader = lead();

  // Every seat: people, bots, then open seats (the first one adds a bot).
  const seats = S.players.map((p) => {
    const on = p.bot || links.has(p.pid);
    const tag = p.bot ? 'Bot' : !on ? 'Reconnecting…' : leader?.pid === p.pid ? 'Picks the game' : 'Ready';
    const x = p.bot || !on ? `<button class="lb-kick" data-kick="${p.pid}" title="Remove ${esc(p.name)}">×</button>` : '';
    return `<div class="lb-seat ${on ? '' : 'off'} ${p.bot ? 'bot' : ''}" style="--pc:${colorById(p.color).hex}">
      ${p.bot ? `<span class="av" style="--pc:${colorById(p.color).hex}">🤖</span>` : avatar(p.name, p.color)}
      <div class="lb-seat-text"><b>${esc(p.name)}</b><small>${tag}</small></div>${x}
    </div>`;
  });
  for (let i = S.players.length; i < MAX_SEATS; i++) {
    seats.push(i === S.players.length && n
      ? '<button class="lb-seat empty add" data-addbot><span class="av">+</span><div class="lb-seat-text"><small>Add a bot</small></div></button>'
      : '<div class="lb-seat empty"><span class="av"></span><div class="lb-seat-text"><small>Open seat</small></div></div>');
  }

  // The catalogue: every game by category, built games first, the ones still
  // coming dimmed. The phone of the lead player does the picking.
  const row = (g) => {
    const why = blockedReason(g);
    const short = why.replace(/^Too many players \(max (\d+)\)$/, 'max $1').replace(/^Needs (\d+) more$/, '+$1');
    return `<button class="lb-row ${why ? 'wait' : 'ok'}" data-start="${g.id}" ${why ? 'disabled' : ''} title="${esc(why)}">
      <span class="lb-i">${iconFor(g.id)}</span><span class="lb-n">${esc(g.name)}</span>
      ${votesFor(g.id).map((p) => `<i class="lb-vote" style="background:${colorById(p.color).hex}" title="${esc(p.name)}"></i>`).join('')}
      <small>${why ? esc(short) : g.players[0] === g.players[1] ? g.players[0] : `${g.players[0]}–${g.players[1]}`}</small></button>`;
  };
  const soonRow = (name) => `<div class="lb-row soon"><span class="lb-i">${iconFor(name)}</span><span class="lb-n">${esc(name)}</span><small>soon</small></div>`;
  const sections = CATEGORIES.map((c) => {
    const built = GAMES.filter((g) => categoryOf(g.id) === c.id);
    const soon = COMING_SOON.filter((n) => categoryOf(n) === c.id);
    if (!built.length && !soon.length) return '';
    return `<section class="lb-cat"><h4>${esc(c.name)}</h4>${built.map(row).join('')}${soon.map(soonRow).join('')}</section>`;
  }).join('');

  app.innerHTML = `<div class="lb">
    <header class="tv-head">
      <div class="brand">Couch<b>Link</b></div>
      <div class="muted">${n ? `${n} phone${n === 1 ? '' : 's'} linked` : 'Waiting for phones'}</div>
      <button class="btn ghost" data-demo title="Bots play game after game">▶ Watch a demo</button>
      <button class="theme-btn" data-sound title="Sound on or off">${soundOn() ? '🔊' : '🔈'}</button>
      <button class="theme-btn" data-theme-toggle aria-label="Switch day or night mode"></button>
    </header>
    <aside class="lb-left">
      <section class="lb-join">
        <div class="qr">${qrSvg(url)}</div>
        <div class="lb-join-text">
          <div class="lb-kicker">Scan to join, or go to</div>
          <div class="url">${esc(shortUrl)}</div>
          <div class="lb-kicker">and enter</div>
          <div class="code">${esc(S.room)}</div>
        </div>
      </section>
      <section class="lb-table">
        <h3>At the table <span>${S.players.length} / ${MAX_SEATS}</span></h3>
        <div class="lb-seats">${seats.join('')}</div>
      </section>
    </aside>
    <section class="lb-games">
      <h3>${S.pick === 'vote' && n ? `<b>Vote on your phones</b> · ${connected().filter((p) => S.votes?.[p.pid]).length} of ${n} voted`
        : leader ? `<b>${esc(leader.name)}</b> picks a game on their phone` : 'Games'}</h3>
      <div class="lb-cats">${sections}</div>
    </section>
  </div>
  ${S.notice ? `<div class="toast">${esc(S.notice.text)}</div>` : ''}`;
}

function renderGameTV() {
  const g = gameById(S.gameId);
  app.innerHTML = `<div class="tv-game">
    <header class="tv-head slim">
      <div class="brand">Couch<b>Link</b> <span class="muted">· ${esc(g.name)}</span>${S.demo ? ' <span class="demo-tag">Demo · bots playing</span>' : ''}</div>
      <div class="muted">Room ${esc(S.room)}</div>
      <button class="theme-btn" data-sound title="Sound on or off">${soundOn() ? '🔊' : '🔈'}</button>
      <button class="theme-btn" data-theme-toggle aria-label="Switch day or night mode"></button>
      ${S.demo ? '<button class="btn ghost" data-demo>Next game</button>' : ''}
      <button class="btn ghost" data-lobby>${S.demo ? 'Stop demo' : 'End game'}</button>
    </header>
    <div id="table"></div>
    ${S.demo ? `<div class="demo-join">Join with a phone: room <b>${esc(S.room)}</b></div>` : ''}
  </div>`;
  g.renderTV(document.getElementById('table'), logicFor(S.gameId).publicView(S.game), { players: playerMap() });
  const away = humans().filter((p) => !links.has(p.pid) && inGame(p.pid));
  if (away.length) {
    const left = Math.max(0, Math.ceil((GAME_GRACE_MS - (Date.now() - Math.min(...away.map((p) => p.offSince || Date.now())))) / 1000));
    const names = away.map((p) => esc(p.name)).join(', ');
    app.insertAdjacentHTML('beforeend', `<div class="toast">Waiting for ${names} to reconnect…
      ${botsOk(S.gameId) ? `A bot steps in in ${left}s. <button class="btn" data-botnow>Bot now</button>` : ''}
      <button class="btn" data-lobby>End game</button></div>`);
  } else if (S.notice) {
    app.insertAdjacentHTML('beforeend', `<div class="toast">${esc(S.notice.text)}</div>`);
  }
}

// The main screen can also be driven with a mouse or a TV remote's OK button.
onTap(app, '[data-start]', (b) => { startGame(b.dataset.start); update(); });
onTap(app, '[data-lobby]', () => { toLobby(); update(); });
onTap(app, '[data-addbot]', () => { addBot(); update(); });
onTap(app, '[data-demo]', () => { startDemo(); update(); });
onTap(app, '[data-sound]', () => { setSound(!soundOn()); renderTV(); });
// For tests: start a demo of one game.
window.couchlinkDemo = (id) => { startDemo(id); update(); };
onTap(app, '[data-botnow]', () => {
  for (const p of humans()) if (!links.has(p.pid) && inGame(p.pid)) Object.assign(p, { bot: true, took: true });
  update();
});
onTap(app, '[data-kick]', (b) => {
  const p = S.players.find((x) => x.pid === b.dataset.kick);
  if (p && (p.bot || !links.has(p.pid))) removePlayer(p.pid);
  update();
});

// ------------------------------------------------------------------- boot

async function open() {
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
      update();
      return;
    } catch (e) {
      // Code taken by another TV (or our own previous tab): try a new one.
      if (e?.type !== 'unavailable-id') {
        app.innerHTML = `<div class="center-screen"><div class="brand big">Couch<b>Link</b></div>
          <p>Couldn't reach the link server.</p><p class="muted">${esc(e?.message || e)}</p>
          <button class="btn primary" onclick="location.reload()">Try again</button></div>`;
        return;
      }
    }
  }
}

open();
