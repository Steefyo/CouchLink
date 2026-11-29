// The phone: links to a TV by room code and acts as that player's controller.

import { joinRoom, normalizeRoomCode, useLocalTransport, relayConfigured } from './net.js';
import { gameById } from './games/index.js';
import { esc, onTap, PLAYER_COLORS, colorById, avatar } from './ui.js';
import { soundOn, setSound } from './sound.js';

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
let connecting = false; // one link attempt at a time
let lastHeard = 0;      // when the main screen last said anything (it answers our pings)
const QUIET_MS = 12000;

// Heartbeat: a link can look open while nothing gets through (a locked phone,
// a Wi-Fi switch). If the main screen stops answering, drop the link and link again.
setInterval(() => {
  if (!link) return;
  if (Date.now() - lastHeard > QUIET_MS) { dropLink(); return; }
  link.send({ t: 'ping' });
}, 4000);

function dropLink() {
  const l = link;
  link = null;
  try { l?.close(); } catch { /* already gone */ }
  if (wantOnline) { showBanner('Reconnecting…'); connect(); }
}
let last = null;       // latest state from the main screen
let retry = 0;
let wantOnline = false;

// ------------------------------------------------------------- join form

function showJoin(error) {
  wantOnline = false;
  app.innerHTML = `<form class="ph-join" autocomplete="off">
    <div class="pj-top">
      <div class="brand big">Couch<b>Link</b></div>
      <p class="muted">The main screen is the table. Your phone is your hand.</p>
    </div>
    <div class="pj-card">
      <label>Room code
        <input class="pj-code" name="room" value="${esc(room)}" maxlength="4" autocapitalize="characters"
          autocomplete="off" inputmode="text" placeholder="ABCD" spellcheck="false" required>
      </label>
      <label>Your name
        <span class="pj-name">${avatar(name || '?', 'blue', 'pj-av')}
          <input name="name" value="${esc(name)}" maxlength="16" placeholder="Your name" required></span>
      </label>
      ${error ? `<p class="err">${esc(error)}</p>` : ''}
      <button class="btn primary big">Join the table</button>
    </div>
    <p class="muted small center">The code is on the main screen. Scanning its QR code fills it in for you.</p>
  </form>`;
  const form = app.querySelector('form');
  const av = form.querySelector('.pj-av');
  form.name.addEventListener('input', () => { av.textContent = (form.name.value.trim()[0] || '?').toUpperCase(); });
  form.room.addEventListener('input', () => { form.room.value = form.room.value.toUpperCase().replace(/[^A-Z]/g, ''); });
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
  // A second attempt would give the main screen two links for one phone; the main screen then
  // drops the older one, which used to start an endless reconnect loop.
  if (connecting || link) return;
  connecting = true;
  if (!last) app.innerHTML = `<div class="center-screen"><div class="brand big">Couch<b>Link</b></div><p class="muted">Linking to ${esc(room)}…</p></div>`;
  else showBanner('Reconnecting…');
  try {
    const mine = {};
    mine.link = await joinRoom(room, {
      onMessage: (m) => { if (link === mine.link) { lastHeard = Date.now(); onMessage(m); } },
      onClose: () => onClose(mine.link),
    });
    connecting = false;
    if (!wantOnline) { mine.link.close(); return; }
    link = mine.link;
    lastHeard = Date.now();
    retry = 0;
    link.send({ t: 'join', token, name });
    keepAwake();
  } catch (e) {
    connecting = false;
    if (!wantOnline) return;
    if (last && retry < 20) { retry++; setTimeout(connect, 1500); return; }
    showJoin(e?.type === 'peer-unavailable' || e?.message === 'timeout'
      ? `No main screen found with code ${room}. Check the code on the main screen.`
      : `Couldn't link: ${e?.message || e}`);
  }
}

function onClose(which) {
  if (which !== link) return; // an old link closing; the current one is fine
  link = null;
  if (wantOnline) { showBanner('Connection lost — reconnecting…'); setTimeout(connect, 800); }
}

/** Leave the room for good: the main screen frees the seat (or gives it to a bot). */
function leaveRoom(message) {
  wantOnline = false;
  const l = link;
  link = null;
  last = null;
  l?.send({ t: 'leave' });
  setTimeout(() => l?.close(), 300); // let the goodbye arrive first
  showJoin(message);
}

// Closing the tab: tell the main screen right away instead of letting it wait.
addEventListener('pagehide', (e) => { if (!e.persisted) link?.send({ t: 'away' }); });

function onMessage(m) {
  if (m.t === 'full') { wantOnline = false; link?.close(); showJoin('That room is full.'); return; }
  if (m.t === 'bye') { leaveRoom('You left the room.'); return; }
  if (m.t === 'state') {
    const fresh = m.notice && m.notice !== last?.notice;
    last = m;
    render();
    if (fresh) showBanner(m.notice);
  }
}

function send(m) { link?.send(m); }

// Re-link when the phone wakes up or comes back to the tab.
document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'visible') {
    if (wantOnline && !link && !connecting) connect();
    else if (link && Date.now() - lastHeard > 6000) dropLink(); // woke up on a stale link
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

let renaming = false;
const ui = { search: '' };

function renderLobby() {
  const L = last;
  const searching = document.activeElement?.classList.contains('pl-search') ? document.activeElement.selectionStart : null;
  const others = L.players.filter((p) => p.pid !== L.me.pid);
  const owner = new Map(L.players.map((p) => [p.color, p]));
  const leader = L.players.find((p) => p.lead);

  const typed = document.querySelector('.pl-rename input')?.value; // survive re-renders while typing
  const meCard = renaming
    ? `<form class="pl-me pl-rename">${avatar(L.me.name, L.me.color, 'big')}
        <input name="n" value="${esc(typed ?? L.me.name)}" maxlength="16" required>
        <button class="btn primary">Save</button></form>`
    : `<div class="pl-me">${avatar(L.me.name, L.me.color, 'big')}
        <div class="pl-me-text"><b>${esc(L.me.name)}</b><span class="muted small">Linked to the main screen · room ${esc(room)}</span></div>
        <button class="link" data-rename>Edit</button></div>`;

  const swatches = PLAYER_COLORS.map((c) => {
    const o = owner.get(c.id);
    const mine = c.id === L.me.color;
    const taken = o && !mine;
    return `<button class="sw ${mine ? 'on' : ''} ${taken ? 'taken' : ''}" style="--c:${c.hex}" data-color="${c.id}"
      ${taken ? 'disabled' : ''} aria-label="${c.id}${taken ? ` (${esc(o.name)})` : ''}">${taken ? esc(o.name[0]?.toUpperCase() || '') : ''}</button>`;
  }).join('');

  const chip = (p) => p.bot
    ? `<span class="pl-chip bot"><span class="av" style="--pc:${colorById(p.color).hex}">🤖</span>${esc(p.name)}${L.me.lead ? `<button class="pl-x" data-rmbot="${p.pid}" aria-label="Remove ${esc(p.name)}">×</button>` : ''}</span>`
    : `<span class="pl-chip ${p.online ? '' : 'off'}">${avatar(p.name, p.color)}${esc(p.name)}</span>`;
  const people = (others.length ? others.map(chip).join('') : '<span class="muted small">Nobody else yet. Scan the main screen, or play against bots.</span>')
    + (L.me.lead && L.canAddBot ? '<button class="pl-chip pl-add" data-addbot>+ Add a bot</button>' : '');

  // Games by category, playable ones first, with a search box on top.
  const q = (ui.search || '').trim().toLowerCase();
  const voting = L.pick === 'vote';
  const gameBtn = (g) => `<button class="pl-game ${g.ok ? '' : 'wait'} ${voting && L.myVote === g.id ? 'voted' : ''}"
      ${voting ? `data-vote="${g.id}"` : `data-start="${g.id}"`} ${g.ok ? '' : 'disabled'}>
      <span class="pl-icon">${g.icon || '🎲'}</span>
      <span class="pl-game-text"><b>${esc(g.name)}</b><span>${esc(g.blurb)}</span></span>
      <small>${voting && g.votes ? `<b class="pl-votes">${g.votes} ✓</b> ` : ''}${g.ok ? (g.min === g.max ? `${g.min}p` : `${g.min}–${g.max}p`) : esc(g.why || `Needs ${g.min}`)}${g.bots ? ' · 🤖' : ''}</small>
    </button>`;
  const shown = L.games.filter((g) => !q || g.name.toLowerCase().includes(q) || g.blurb.toLowerCase().includes(q));
  const games = (L.cats || [{ id: null, name: '' }]).map((c) => {
    const list = shown.filter((g) => !c.id || g.cat === c.id).sort((a, b) => (b.ok - a.ok) || a.name.localeCompare(b.name));
    return list.length ? `<h4 class="pl-cat">${esc(c.name)}</h4>${list.map(gameBtn).join('')}` : '';
  }).join('') || '<p class="muted small">No game matches.</p>';

  app.innerHTML = shell(`<div class="ph-lobby">
    ${meCard}
    <section><h3 class="pl-h">Your colour</h3><div class="swatches">${swatches}</div></section>
    <section><h3 class="pl-h">At the table</h3><div class="pl-people">${people}</div></section>
    ${L.me.lead ? `<div class="pl-mode"><button class="${voting ? '' : 'on'}" data-pickmode="lead">I pick</button><button class="${voting ? 'on' : ''}" data-pickmode="vote">Everyone votes</button></div>` : ''}
    ${voting ? `<div class="pill">${L.myVote ? `You voted · ${L.voted} of ${L.voters} in` : 'Tap the game you want to play'}${L.me.lead && L.voted ? ' <button class="link" data-start="*vote*">Start the winner now</button>' : ''}</div>` : ''}
    ${L.me.lead || voting
      ? `<section><h3 class="pl-h">${voting ? 'Vote for a game' : 'Pick a game'}</h3>
          <input class="pl-search" type="search" placeholder="Search ${L.games.length} games" value="${esc(ui.search || '')}" autocomplete="off">
          <div class="ph-games">${games}</div></section>`
      : `<div class="pl-wait"><span class="pl-dots"><i></i><i></i><i></i></span>
          <b>${esc(leader?.name || 'The first player')} is picking a game</b>
          <span class="muted small">Keep an eye on the main screen</span></div>`}
  </div>`);
  bindShell();
  const scr = document.getElementById('screen');
  onTap(scr, '[data-start]', (b) => send({ t: 'start', gameId: b.dataset.start }));
  onTap(scr, '[data-color]', (b) => send({ t: 'color', color: b.dataset.color }));
  onTap(scr, '[data-addbot]', () => send({ t: 'addbot' }));
  onTap(scr, '[data-vote]', (b) => send({ t: 'vote', gameId: b.dataset.vote }));
  onTap(scr, '[data-pickmode]', (b) => { if ((b.dataset.pickmode === 'vote') !== voting) send({ t: 'pickmode' }); });
  const search = scr.querySelector('.pl-search');
  if (searching != null && search) { search.focus(); search.setSelectionRange(searching, searching); }
  search?.addEventListener('input', () => {
    ui.search = search.value;
    const pos = search.selectionStart;
    renderLobby();
    const again = document.querySelector('.pl-search');
    again?.focus();
    again?.setSelectionRange(pos, pos);
  });
  onTap(scr, '[data-rmbot]', (b) => send({ t: 'rmbot', pid: b.dataset.rmbot }));
  onTap(scr, '[data-rename]', () => { renaming = true; renderLobby(); document.querySelector('.pl-rename input')?.select(); });
  if (renaming && typed !== undefined) document.querySelector('.pl-rename input')?.focus();
  scr.querySelector('.pl-rename')?.addEventListener('submit', (e) => {
    e.preventDefault();
    const n = e.target.n.value.trim().slice(0, 16);
    renaming = false;
    if (n) { name = n; idStore.setItem('couchlink-name', name); send({ t: 'rename', name }); }
    renderLobby();
  });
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
    <button class="btn" data-m="sound">${soundOn() ? 'Sound off' : 'Sound on'}</button>
    <button class="btn" data-m="theme">${window.couchlinkTheme?.get() === 'night' ? 'Day mode' : 'Night mode'}</button>
    ${L.me.lead && L.screen === 'game' ? '<button class="btn" data-m="lobby">Back to lobby</button>' : ''}
    <button class="btn" data-m="leave">Leave room</button>
    <button class="btn ghost" data-m="close">Close</button>
    <p class="muted small center" data-route></p></div>`;
  document.body.append(sheet);
  // How this phone reaches the main screen: handy when checking mobile data.
  link?.route?.().then((r) => {
    const el = sheet.querySelector('[data-route]');
    if (!el || !r) return;
    el.textContent = r === 'relay' ? 'Linked to the main screen through a relay (TURN).'
      : `Linked to the main screen directly.${relayConfigured() ? '' : ' No relay is set up, so mobile data may not work.'}`;
  });
  onTap(sheet, '[data-m]', (b) => {
    const m = b.dataset.m;
    sheet.remove();
    if (m === 'rename') {
      const n = prompt('Your name', name);
      if (n && n.trim()) { name = n.trim().slice(0, 16); idStore.setItem('couchlink-name', name); send({ t: 'rename', name }); }
    }
    if (m === 'theme') window.couchlinkTheme?.toggle();
    if (m === 'sound') setSound(!soundOn());
    if (m === 'lobby') send({ t: 'lobby' });
    if (m === 'leave') leaveRoom();
  });
  sheet.addEventListener('click', (e) => { if (e.target === sheet) sheet.remove(); });
}

// ------------------------------------------------------------------- boot

if (room && name) connect(); else showJoin();
