// The phone: links to a TV by room code and acts as that player's controller.

import { joinRoom, normalizeRoomCode, useLocalTransport } from './net.js';
import { gameById } from './games/index.js';
import { esc, onTap, PLAYER_COLORS, colorById } from './ui.js';

const app = document.getElementById('app');
const params = new URLSearchParams(location.search);

let room = normalizeRoomCode(params.get('room'));
// With ?local=1 every tab is its own phone, so the identity lives per tab.
const idStore = useLocalTransport() ? sessionStorage : localStorage;
let name = idStore.getItem('couchlink-name') || '';
let token = idStore.getItem('couchlink-token');
if (!token) {
  token = (crypto.randomUUID?.() || Math.random().toString(36).slice(2) + Date.now().toString(36));
  idStore.setItem('couchlink-token', token);
}

let link = null;       // { send, close }
let last = null;       // latest state from the TV
let retry = 0;
let wantOnline = false;

// ------------------------------------------------------------- join form

function showJoin(error) {
  wantOnline = false;
  app.innerHTML = `<form class="ph-join">
    <div class="brand big">Couch<b>Link</b></div>
    <label>Room code<input name="room" value="${esc(room)}" maxlength="4" autocapitalize="characters"
      autocomplete="off" inputmode="text" placeholder="ABCD" required></label>
    <label>Your name<input name="name" value="${esc(name)}" maxlength="16" placeholder="Name" required></label>
    ${error ? `<p class="err">${esc(error)}</p>` : ''}
    <button class="btn primary big">Join</button>
  </form>`;
  const form = app.querySelector('form');
  if (!room) form.room.focus(); else if (!name) form.name.focus();
  form.addEventListener('submit', (e) => {
    e.preventDefault();
    room = normalizeRoomCode(form.room.value);
    name = form.name.value.trim().slice(0, 16);
    if (room.length !== 4) return showJoin('Room codes are 4 letters.');
    idStore.setItem('couchlink-name', name);
    const u = new URL(location.href);
    u.searchParams.set('room', room);
    history.replaceState(null, '', u);
    connect();
  });
}

// ---------------------------------------------------------------- linking

async function connect() {
  wantOnline = true;
  if (!last) app.innerHTML = `<div class="center-screen"><div class="brand big">Couch<b>Link</b></div><p class="muted">Linking to ${esc(room)}…</p></div>`;
  else showBanner('Reconnecting…');
  try {
    link = await joinRoom(room, { onMessage, onClose });
    retry = 0;
    link.send({ t: 'join', token, name });
    keepAwake();
  } catch (e) {
    link = null;
    if (last && wantOnline && retry < 20) { retry++; setTimeout(connect, 1500); return; }
    showJoin(e?.type === 'peer-unavailable' || e?.message === 'timeout'
      ? `No TV found with code ${room}. Check the code on the TV.`
      : `Couldn't link: ${e?.message || e}`);
  }
}

function onClose() {
  link = null;
  if (wantOnline) { showBanner('Connection lost — reconnecting…'); setTimeout(connect, 800); }
}

function onMessage(m) {
  if (m.t === 'full') { wantOnline = false; link?.close(); showJoin('That room is full.'); return; }
  if (m.t === 'state') { last = m; render(); }
}

function send(m) { link?.send(m); }

// Re-link when the phone wakes up or comes back to the tab.
document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'visible') {
    if (wantOnline && !link) connect();
    keepAwake();
  }
});

let wakeLock = null;
async function keepAwake() {
  try { if (!wakeLock || wakeLock.released) wakeLock = await navigator.wakeLock?.request('screen'); } catch { /* optional */ }
}

// ---------------------------------------------------------------- screens

function showBanner(text) {
  let b = document.querySelector('.ph-banner');
  if (!b) { b = document.createElement('div'); b.className = 'ph-banner'; document.body.append(b); }
  b.textContent = text;
  clearTimeout(showBanner.t);
  showBanner.t = setTimeout(() => b.remove(), 2500);
}

function shell(inner) {
  const c = colorById(last.me.color);
  document.documentElement.style.setProperty('--me', c.hex);
  document.documentElement.style.setProperty('--me-soft', c.soft);
  document.documentElement.style.setProperty('--me-ink', c.ink);
  return `<header class="ph-head">
      <span class="dot"></span><b>${esc(last.me.name)}</b>
      <span class="muted">${last.screen === 'game' ? esc(last.gameName) : 'Room ' + esc(room)}</span>
      <button class="menu-btn" data-menu aria-label="Menu">⋯</button>
    </header>
    <main id="screen">${inner}</main>`;
}

function render() {
  if (!last) return;
  if (last.screen === 'game') return renderGame();
  renderLobby();
}

function renderLobby() {
  const L = last;
  const others = L.players.filter((p) => p.pid !== L.me.pid && p.online);
  const used = new Set(L.players.map((p) => p.color));
  app.innerHTML = shell(`<div class="ph-lobby">
    <p class="muted">You're linked to the TV.</p>
    <div class="swatches">${PLAYER_COLORS.map((c) => `<button class="sw ${c.id === L.me.color ? 'on' : ''}"
      style="--c:${c.hex}" data-color="${c.id}" ${used.has(c.id) && c.id !== L.me.color ? 'disabled' : ''} aria-label="${c.id}"></button>`).join('')}</div>
    <p class="muted small">${others.length ? 'Also here: ' + others.map((p) => esc(p.name)).join(', ') : 'Waiting for more players…'}</p>
    ${L.me.lead ? `<h3>Pick a game</h3>
      <div class="ph-games">${L.games.map((g) => `<button class="game ${g.ok ? '' : 'wait'}" data-start="${g.id}" ${g.ok ? '' : 'disabled'}>
        <b>${esc(g.name)}</b><span>${esc(g.blurb)}</span>
        <small>${g.ok ? 'Tap to start' : `Needs ${g.min} players`}</small></button>`).join('')}</div>`
      : `<div class="pill">${esc(L.players.find((p) => p.lead)?.name || 'The first player')} picks the game</div>`}
  </div>`);
  bindShell();
  const scr = document.getElementById('screen');
  onTap(scr, '[data-start]', (b) => send({ t: 'start', gameId: b.dataset.start }));
  onTap(scr, '[data-color]', (b) => send({ t: 'color', color: b.dataset.color }));
}

function renderGame() {
  const g = gameById(last.gameId);
  app.innerHTML = shell('');
  bindShell();
  if (!g) { document.getElementById('screen').innerHTML = '<p>This game needs a newer version. Refresh the page.</p>'; return; }
  const players = Object.fromEntries(last.players.map((p) => [p.pid, p]));
  g.renderPhone(document.getElementById('screen'), last.view, { send: (a) => send({ t: 'act', a }), players });
}

function bindShell() {
  app.querySelector('[data-menu]').addEventListener('click', openMenu);
}

function openMenu() {
  const L = last;
  const sheet = document.createElement('div');
  sheet.className = 'sheet';
  sheet.innerHTML = `<div class="sheet-card">
    <button class="btn" data-m="rename">Change name</button>
    <button class="btn" data-m="theme">${window.couchlinkTheme?.get() === 'night' ? 'Day mode' : 'Night mode'}</button>
    ${L.me.lead && L.screen === 'game' ? '<button class="btn" data-m="lobby">Back to lobby</button>' : ''}
    <button class="btn" data-m="leave">Leave room</button>
    <button class="btn ghost" data-m="close">Close</button></div>`;
  document.body.append(sheet);
  onTap(sheet, '[data-m]', (b) => {
    const m = b.dataset.m;
    sheet.remove();
    if (m === 'rename') {
      const n = prompt('Your name', name);
      if (n && n.trim()) { name = n.trim().slice(0, 16); idStore.setItem('couchlink-name', name); send({ t: 'rename', name }); }
    }
    if (m === 'theme') window.couchlinkTheme?.toggle();
    if (m === 'lobby') send({ t: 'lobby' });
    if (m === 'leave') { wantOnline = false; last = null; link?.close(); link = null; showJoin(); }
  });
  sheet.addEventListener('click', (e) => { if (e.target === sheet) sheet.remove(); });
}

// ------------------------------------------------------------------- boot

if (room && name) connect(); else showJoin();
