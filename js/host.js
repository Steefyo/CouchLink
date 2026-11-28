// The TV: opens a room, keeps every player and all game state, renders the
// public table and sends each phone its private view.

import { hostRoom, randomRoomCode, useLocalTransport } from './net.js';
import { GAMES, COMING_SOON, gameById, iconFor } from './games/index.js';
import { loadAll, logicFor } from './logic.js';
import { esc, onTap, PLAYER_COLORS, colorById, avatar } from './ui.js';

const SAVE_KEY = 'couchlink-host';
const app = document.getElementById('app');

// ------------------------------------------------------------------ state

let S = load() || { room: null, players: [], screen: 'lobby', gameId: null, game: null, nextPid: 1 };
const links = new Map(); // pid -> conn

function load() {
  try { return JSON.parse(sessionStorage.getItem(SAVE_KEY)); } catch { return null; }
}
function save() {
  try { sessionStorage.setItem(SAVE_KEY, JSON.stringify(S)); } catch { /* storage full or blocked */ }
}

const connected = () => S.players.filter((p) => links.has(p.pid));
const lead = () => connected()[0];
const playerMap = () => Object.fromEntries(S.players.map((p) => [p.pid, { name: p.name, color: p.color }]));

function freeColor() {
  const used = new Set(S.players.map((p) => p.color));
  return (PLAYER_COLORS.find((c) => !used.has(c.id)) || PLAYER_COLORS[S.players.length % PLAYER_COLORS.length]).id;
}

function cleanName(n) {
  return String(n || '').replace(/\s+/g, ' ').trim().slice(0, 16) || 'Player';
}

// --------------------------------------------------------------- messages

function onConnection(conn) {
  let pid = null;
  conn.onMessage((m) => {
    if (!m || typeof m !== 'object') return;
    if (m.t === 'join') {
      let p = S.players.find((x) => x.token === m.token);
      if (!p) {
        if (S.players.length >= 8) { conn.send({ t: 'full' }); return; }
        p = { pid: 'p' + S.nextPid++, token: String(m.token).slice(0, 40), name: cleanName(m.name), color: freeColor() };
        S.players.push(p);
      } else if (m.name) {
        p.name = cleanName(m.name);
      }
      const old = links.get(p.pid);
      if (old && old !== conn) old.close?.();
      pid = p.pid;
      links.set(pid, conn);
      update();
      return;
    }
    if (!pid) return;
    handle(pid, m);
  });
  conn.onClose(() => {
    if (pid && links.get(pid) === conn) { links.delete(pid); update(); }
  });
}

function handle(pid, m) {
  const p = S.players.find((x) => x.pid === pid);
  if (!p) return;
  const isLead = lead()?.pid === pid;
  switch (m.t) {
    case 'rename': p.name = cleanName(m.name); break;
    case 'color':
      if (PLAYER_COLORS.some((c) => c.id === m.color) && !S.players.some((x) => x.color === m.color)) p.color = m.color;
      break;
    case 'start':
      if (isLead && S.screen === 'lobby') startGame(m.gameId);
      break;
    case 'lobby':
      if (isLead) toLobby();
      break;
    case 'act':
      if (S.screen === 'game') {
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
  const ps = connected();
  if (!g || !L || ps.length < g.players[0]) return;
  const seats = ps.slice(0, g.players[1]).map(({ pid, name, color }) => ({ pid, name, color }));
  S.screen = 'game';
  S.gameId = id;
  S.game = L.setup(seats);
}

function toLobby() {
  S.screen = 'lobby';
  S.gameId = null;
  S.game = null;
}

// ----------------------------------------------------------------- update

// Runs a view function; if the saved state no longer fits the rules (e.g.
// after an update), the game ends instead of breaking the TV.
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
  const players = S.players.map(({ pid, name, color }) => ({ pid, name, color, online: links.has(pid), lead: pid === leadPid }));
  const n = connected().length;
  for (const [pid, conn] of links) {
    const p = S.players.find((x) => x.pid === pid);
    const me = { pid, name: p.name, color: p.color, lead: pid === leadPid };
    if (g) {
      conn.send({ t: 'state', screen: 'game', gameId: g.id, gameName: g.name, me, players, view: view((L) => L.privateView(S.game, pid)) });
    } else {
      conn.send({
        t: 'state', screen: 'lobby', room: S.room, me, players,
        games: GAMES.map((x) => ({ id: x.id, icon: iconFor(x.id), name: x.name, blurb: x.blurb, min: x.players[0], max: x.players[1], ok: n >= x.players[0] && playable(x) })),
      });
    }
  }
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

  // Seats: everyone who joined, then a few open seats to invite more.
  const open = Math.max(0, Math.min(8, Math.max(4, S.players.length + 1)) - S.players.length);
  const seats = S.players.map((p) => {
    const on = links.has(p.pid);
    const tag = !on ? 'Reconnecting…' : leader?.pid === p.pid ? 'Picks the game' : 'Ready';
    return `<div class="lb-seat ${on ? '' : 'off'}" style="--pc:${colorById(p.color).hex}">
      ${avatar(p.name, p.color)}
      <div class="lb-seat-text"><b>${esc(p.name)}</b><small>${tag}</small></div>
      ${on ? '' : `<button class="lb-kick" data-kick="${p.pid}" title="Remove ${esc(p.name)}">×</button>`}
    </div>`;
  }).join('') + '<div class="lb-seat empty"><span class="av"></span><div class="lb-seat-text"><small>Open seat</small></div></div>'.repeat(open);

  const tiles = GAMES.map((g) => {
    const loaded = playable(g);
    const need = g.players[0] - n;
    const ok = loaded && need <= 0;
    const note = !loaded ? 'Rules did not load' : need > 0 ? `Needs ${need} more` : n > g.players[1] ? `First ${g.players[1]} play` : 'Ready to play';
    return `<button class="lb-tile ${ok ? 'ok' : 'wait'}" data-start="${g.id}" ${ok ? '' : 'disabled'}>
      <span class="lb-icon">${iconFor(g.id)}</span>
      <b>${esc(g.name)}</b>
      <span class="lb-blurb">${esc(g.blurb)}</span>
      <span class="lb-meta"><span class="lb-chip">${range(g)}</span><span class="lb-note">${note}</span></span>
    </button>`;
  }).join('');

  app.innerHTML = `<div class="lb">
    <header class="tv-head">
      <div class="brand">Couch<b>Link</b></div>
      <div class="muted">${n ? `${n} phone${n === 1 ? '' : 's'} linked` : 'Waiting for phones'}</div>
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
        <h3>At the table <span>${S.players.length} / 8</span></h3>
        <div class="lb-seats">${seats}</div>
      </section>
    </aside>
    <section class="lb-games">
      <h3>${leader ? `<b>${esc(leader.name)}</b> picks a game on their phone` : 'Games'}</h3>
      <div class="lb-grid">${tiles}</div>
      ${COMING_SOON.length ? `<div class="lb-soon"><span>Coming soon</span>${COMING_SOON.map((name) => `<i>${iconFor(name)} ${esc(name)}</i>`).join('')}</div>` : ''}
    </section>
  </div>`;
}

function renderGameTV() {
  const g = gameById(S.gameId);
  app.innerHTML = `<div class="tv-game">
    <header class="tv-head slim">
      <div class="brand">Couch<b>Link</b> <span class="muted">· ${esc(g.name)}</span></div>
      <div class="muted">Room ${esc(S.room)}</div>
      <button class="theme-btn" data-theme-toggle aria-label="Switch day or night mode"></button>
      <button class="btn ghost" data-lobby>End game</button>
    </header>
    <div id="table"></div>
  </div>`;
  g.renderTV(document.getElementById('table'), logicFor(S.gameId).publicView(S.game), { players: playerMap() });
  const offline = S.players.filter((p) => !links.has(p.pid) && S.game?.order?.includes(p.pid));
  if (offline.length) {
    app.insertAdjacentHTML('beforeend', `<div class="toast">Waiting for ${offline.map((p) => esc(p.name)).join(', ')} to reconnect…</div>`);
  }
}

// The TV can also be driven with a mouse or a TV remote's OK button.
onTap(app, '[data-start]', (b) => { startGame(b.dataset.start); update(); });
onTap(app, '[data-lobby]', () => { toLobby(); update(); });
onTap(app, '[data-kick]', (b) => {
  S.players = S.players.filter((p) => p.pid !== b.dataset.kick || links.has(p.pid));
  update();
});

// ------------------------------------------------------------------- boot

async function open() {
  app.innerHTML = '<div class="center-screen"><div class="brand big">Couch<b>Link</b></div><p class="muted">Opening a room…</p></div>';
  await loadAll(GAMES.map((g) => g.id));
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
