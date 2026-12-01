// The phone: links to a TV by room code and acts as that player's controller.

import { joinRoom, normalizeRoomCode, useLocalTransport, relayConfigured } from './net.js';
import { gameById } from './games/index.js';
import { esc, onTap, PLAYER_COLORS, colorById, avatar, gameShot } from './ui.js';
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
  app.innerHTML = `<div class="ph-ambient" aria-hidden="true"><i></i><i></i><i></i></div>
  <form class="ph-join" autocomplete="off">
    <div class="pj-top">
      <img class="pj-logo" src="icon.svg" alt="" width="64" height="64">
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
      <button class="btn primary big">Join the table <span aria-hidden="true">→</span></button>
    </div>
    <p class="muted small center pj-hint"><span aria-hidden="true">📷</span> The code is on the main screen. Scanning its QR code fills it in for you.</p>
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
      <span class="muted">${last.screen === 'game' ? esc(last.gameName) : last.screen === 'demo' ? `Demo · ${esc(last.gameName)}` : 'Room ' + esc(room)}</span>
      <button class="menu-btn" data-menu aria-label="Menu">⋯</button>
    </header>
    <main id="screen">${inner}</main>`;
}

function render() {
  if (!last) return;
  if (last.screen !== 'lobby') closeDetail(false);
  if (last.screen === 'game') return renderGame();
  if (last.screen === 'demo') return renderDemo();
  renderLobby();
}

let renaming = false;
// Phone-only picker state: search text, category chip ('all', 'az' or a
// category id) and the game whose details are open.
const ui = { search: '', cat: 'all', detail: null };

const fitClass = (g) => (g.ok ? 'ok' : /^Needs/.test(g.why) ? 'need' : 'no');
const rangeText = (g) => (g.min === g.max ? `${g.min} players` : `${g.min}–${g.max} players`);
const sortKey = (name) => name.toLowerCase().replace(/^the /, '');

function renderLobby() {
  const L = last;
  const searching = document.activeElement?.classList.contains('pl-search') ? document.activeElement.selectionStart : null;
  const chipScroll = document.querySelector('.pl-chips')?.scrollLeft || 0;
  const others = L.players.filter((p) => p.pid !== L.me.pid);
  const owner = new Map(L.players.map((p) => [p.color, p]));
  const leader = L.players.find((p) => p.lead);

  const typed = document.querySelector('.pl-rename input')?.value; // survive re-renders while typing
  const meCard = renaming
    ? `<form class="pl-me pl-rename">${avatar(L.me.name, L.me.color, 'big')}
        <input name="n" value="${esc(typed ?? L.me.name)}" maxlength="16" required>
        <button class="btn primary">Save</button></form>`
    : `<div class="pl-me">${avatar(L.me.name, L.me.color, 'big')}
        <div class="pl-me-text"><b>${esc(L.me.name)}</b><span class="muted small">${L.me.lead ? 'You pick the game' : 'Linked to the main screen'} · room ${esc(room)}</span></div>
        <button class="link" data-rename>Edit</button></div>`;

  const swatches = PLAYER_COLORS.map((c) => {
    const o = owner.get(c.id);
    const mine = c.id === L.me.color;
    const taken = o && !mine;
    return `<button class="sw ${mine ? 'on' : ''} ${taken ? 'taken' : ''}" style="--c:${c.hex}" data-color="${c.id}"
      ${taken ? 'disabled' : ''} aria-pressed="${mine}" aria-label="${c.id}${taken ? ` (${esc(o.name)})` : mine ? ' (yours)' : ''}">${taken ? esc(o.name[0]?.toUpperCase() || '') : mine ? '✓' : ''}</button>`;
  }).join('');

  const chip = (p) => p.bot
    ? `<span class="pl-chip bot"><span class="av" style="--pc:${colorById(p.color).hex}">🤖</span>${esc(p.name)}${L.me.lead ? `<button class="pl-x" data-rmbot="${p.pid}" aria-label="Remove ${esc(p.name)}">×</button>` : ''}</span>`
    : `<span class="pl-chip ${p.online ? '' : 'off'}">${avatar(p.name, p.color)}${esc(p.name)}${p.lead ? ' <i class="pl-crown">★</i>' : ''}</span>`;
  const people = (others.length ? others.map(chip).join('') : '<span class="muted small">Nobody else yet. Scan the main screen, or play against bots.</span>')
    + (L.me.lead && L.canAddBot ? '<button class="pl-chip pl-add" data-addbot>+ Add a bot</button>' : '');

  // Games by category (or A to Z), playable ones first, with a search box
  // and category chips on top. A card's Play / Vote button acts at once;
  // the rest of the card opens its details.
  const q = (ui.search || '').trim().toLowerCase();
  const voting = L.pick === 'vote';
  const cats = L.cats || [];
  const card = (g) => `<div class="pl-game cat-${g.cat} ${g.ok ? '' : 'wait'} ${voting && L.myVote === g.id ? 'voted' : ''}">
      <button class="pl-open" data-open="${g.id}" aria-label="About ${esc(g.name)}">
        <span class="pl-icon">${g.icon || '🎲'}</span>
        <span class="pl-game-text"><b>${esc(g.name)}${voting && g.votes ? ` <i class="pl-votes">${g.votes} ✓</i>` : ''}</b>
          <span>${esc(g.blurb)}</span>
          <em class="pl-fit ${fitClass(g)}">${g.ok ? '✓ ' : ''}${esc(g.fit || g.why || '')}${g.ok || /^Too many/.test(g.why) ? '' : ` · ${rangeText(g)}`}${g.bots ? ' · 🤖' : ''}</em></span>
      </button>
      ${voting
    ? `<button class="pl-play" data-vote="${g.id}" ${g.ok ? '' : 'disabled'}>${L.myVote === g.id ? '✓ Voted' : 'Vote'}</button>`
    : !g.ok && g.fill ? `<button class="pl-play fill" data-fillstart="${g.id}" aria-label="Fill with ${g.fill} bot${g.fill === 1 ? '' : 's'} and start">+${g.fill} 🤖</button>`
      : `<button class="pl-play" data-start="${g.id}" ${g.ok ? '' : 'disabled'}>Play</button>`}
    </div>`;
  const shown = L.games.filter((g) => (!q || g.name.toLowerCase().includes(q) || g.blurb.toLowerCase().includes(q))
    && (ui.cat === 'all' || ui.cat === 'az' || g.cat === ui.cat));
  const byFit = (a, b) => (b.ok - a.ok) || sortKey(a.name).localeCompare(sortKey(b.name));
  const games = ui.cat === 'az'
    ? shown.sort((a, b) => sortKey(a.name).localeCompare(sortKey(b.name))).map(card).join('')
    : (cats.length ? cats : [{ id: null, name: '' }]).map((c) => {
      const list = shown.filter((g) => !c.id || g.cat === c.id).sort(byFit);
      return list.length ? `<h4 class="pl-cat cat-${c.id}"><i></i>${esc(c.name)}<span>${list.length}</span></h4>${list.map(card).join('')}` : '';
    }).join('');
  const chips = [{ id: 'all', name: 'All' }, { id: 'az', name: 'A–Z' }, ...cats.map((c) => ({ ...c, cat: true }))]
    .map((c) => `<button class="pl-catchip ${c.cat ? `cat-${c.id}` : ''} ${ui.cat === c.id ? 'on' : ''}" data-cat="${c.id}">${c.cat ? '<i></i>' : ''}${esc(c.name)}</button>`).join('');
  const anyBots = L.games.some((g) => g.bots);
  const pct = L.voters ? Math.round((L.voted / L.voters) * 100) : 0;

  app.innerHTML = shell(`<div class="ph-lobby">
    ${meCard}
    <section class="pl-card"><h3 class="pl-h">Your colour</h3><div class="swatches">${swatches}</div></section>
    <section><h3 class="pl-h">At the table · ${L.players.length}</h3><div class="pl-people">${people}</div></section>
    ${L.me.lead ? `<div class="pl-mode"><button class="${voting ? '' : 'on'}" data-pickmode="lead">I pick</button><button class="${voting ? 'on' : ''}" data-pickmode="vote">Everyone votes</button></div>` : ''}
    ${voting ? `<div class="pl-voting"><div class="pl-bar"><i style="width:${pct}%"></i></div>
        <span>${L.myVote ? 'You voted' : 'Tap Vote on the game you want'} · <b>${L.voted} of ${L.voters}</b> in</span>
        ${L.me.lead && L.voted ? '<button class="link" data-start="*vote*">Start the winner now</button>' : ''}</div>` : ''}
    ${L.me.lead || voting
    ? `<section class="pl-picker"><div class="pl-pick-head"><h3 class="pl-h">${voting ? 'Vote for a game' : 'Pick a game'}</h3>
          ${L.me.lead && anyBots ? '<button class="pl-shuffle" data-demo-all>▶ Watch a demo</button>' : ''}</div>
          <label class="pl-searchbox"><span aria-hidden="true">⌕</span><input class="pl-search" type="search" placeholder="Search ${L.games.length} games" value="${esc(ui.search || '')}" autocomplete="off"></label>
          <div class="pl-chips">${chips}</div>
          <div class="ph-games">${games || '<p class="muted small center">No game matches.</p>'}</div></section>`
    : `<div class="pl-wait"><span class="pl-dots"><i></i><i></i><i></i></span>
          <b>${esc(leader?.name || 'The first player')} is picking a game</b>
          <span class="muted small">Keep an eye on the main screen</span></div>`}
  </div>`);
  bindShell();
  const scr = document.getElementById('screen');
  const chipRow = scr.querySelector('.pl-chips');
  if (chipRow) chipRow.scrollLeft = chipScroll;
  onTap(scr, '[data-start]', (b) => send({ t: 'start', gameId: b.dataset.start }));
  onTap(scr, '[data-color]', (b) => send({ t: 'color', color: b.dataset.color }));
  onTap(scr, '[data-addbot]', () => send({ t: 'addbot' }));
  onTap(scr, '[data-vote]', (b) => send({ t: 'vote', gameId: b.dataset.vote }));
  onTap(scr, '[data-fillstart]', (b) => send({ t: 'fillstart', gameId: b.dataset.fillstart }));
  onTap(scr, '[data-open]', (b) => openDetail(b.dataset.open));
  onTap(scr, '[data-cat]', (b) => { ui.cat = b.dataset.cat; renderLobby(); });
  onTap(scr, '[data-demo-all]', () => send({ t: 'demo', mode: 'shuffle' }));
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
  renderDetail();
}

// A game's details: the main screen's look, how it fits the table, and the
// buttons to play it, vote for it or watch bots play it on the main screen.
function openDetail(id) {
  ui.detail = id;
  if (last?.me.lead) send({ t: 'peek', gameId: id });
  renderDetail();
}

function closeDetail(tell = true) {
  if (!ui.detail) return;
  ui.detail = null;
  if (tell && last?.me.lead) send({ t: 'peek', gameId: null });
  document.querySelector('.pl-sheet')?.remove();
}

/** A screenshot of the game on the main screen, or its icon when there is none. */
function shotHtml(id, icon, onReady) {
  const src = gameShot(id, onReady);
  return src ? `<img src="${src}" alt="" decoding="async">` : `<span class="pd-ic">${icon || '🎲'}</span>`;
}

function renderDetail() {
  const g = ui.detail && last?.screen === 'lobby' && last.games.find((x) => x.id === ui.detail);
  let sheet = document.querySelector('.pl-sheet');
  if (!g) { sheet?.remove(); return; }
  const L = last;
  const voting = L.pick === 'vote';
  const cat = L.cats?.find((c) => c.id === g.cat)?.name || '';
  const html = `<div class="sheet-card pd-card cat-${g.cat}" role="dialog" aria-label="${esc(g.name)}">
    <div class="pd-shot">${shotHtml(g.id, g.icon, () => renderDetail())}</div>
    <div class="pd-head"><span class="pl-icon">${g.icon || '🎲'}</span>
      <div><h2>${esc(g.name)}</h2><span class="muted small">${esc(cat)} · ${rangeText(g)}${g.bots ? ' · 🤖 bots can play' : ''}</span></div></div>
    <p class="pd-blurb">${esc(g.blurb)}</p>
    <div class="pl-fit pd-fit ${fitClass(g)}">${g.ok ? '✓ ' : ''}${esc(g.fit || g.why || '')}</div>
    ${voting
    ? `<button class="btn primary big" data-vote="${g.id}" ${g.ok ? '' : 'disabled'}>${L.myVote === g.id ? '✓ Voted · tap to take back' : `Vote for ${esc(g.name)}`}</button>`
    : L.me.lead && g.fill ? `<button class="btn primary big" data-fillstart="${g.id}">🤖 Fill with ${g.fill} bot${g.fill === 1 ? '' : 's'} &amp; start</button>`
      : L.me.lead ? `<button class="btn primary big" data-start="${g.id}" ${g.ok ? '' : 'disabled'}>Play ${esc(g.name)}</button>` : ''}
    ${L.me.lead && g.bots ? `<button class="btn big" data-demo-id="${g.id}">▶ Watch a demo</button>
      <p class="muted small center pd-note">Bots play ${esc(g.name)} on the main screen, game after game.</p>` : ''}
    <button class="btn ghost" data-close>Close</button>
  </div>`;
  if (!sheet) {
    sheet = document.createElement('div');
    sheet.className = 'sheet pl-sheet';
    document.body.append(sheet);
    sheet.addEventListener('click', (e) => { if (e.target === sheet) closeDetail(); });
    onTap(sheet, '[data-close]', () => closeDetail());
    onTap(sheet, '[data-start]', (b) => send({ t: 'start', gameId: b.dataset.start }));
    onTap(sheet, '[data-fillstart]', (b) => send({ t: 'fillstart', gameId: b.dataset.fillstart }));
    onTap(sheet, '[data-vote]', (b) => { send({ t: 'vote', gameId: b.dataset.vote }); closeDetail(); });
    onTap(sheet, '[data-demo-id]', (b) => { send({ t: 'demo', gameId: b.dataset.demoId, mode: 'loop' }); closeDetail(false); });
  }
  if (sheet._html !== html) { sheet.innerHTML = html; sheet._html = html; }
}

// During a demo the phones show what the main screen is playing; the lead
// phone steers it, or turns it into a real game.
function renderDemo() {
  const L = last;
  const loop = L.mode === 'loop';
  const leader = L.players.find((p) => p.lead);
  app.innerHTML = shell(`<div class="pl-demo cat-${L.cat}">
    <div class="pd-shot">${shotHtml(L.gameId, L.icon, () => last?.screen === 'demo' && renderDemo())}<span class="pd-live"><i></i>Demo on the main screen</span></div>
    <div class="pd-head"><span class="pl-icon">${L.icon || '🎲'}</span>
      <div><h2>${esc(L.gameName)}</h2><span class="muted small">${loop ? `Loop this game · game ${L.round}` : 'Shuffle · a new game each time'}</span></div></div>
    <p class="pd-blurb">${esc(L.blurb || '')}</p>
    ${L.me.lead ? `
      <button class="btn primary big" data-start="${L.gameId}" ${L.ok ? '' : 'disabled'}>Play ${esc(L.gameName)} for real</button>
      ${L.ok ? '' : `<p class="pl-fit pd-fit ${/^Needs/.test(L.why) ? 'need' : 'no'}">${esc(L.why)}</p>`}
      <div class="pl-mode"><button class="${loop ? '' : 'on'}" data-demomode="shuffle">⤮ Shuffle</button><button class="${loop ? 'on' : ''}" data-demomode="loop">↻ Loop this game</button></div>
      <div class="pd-row"><button class="btn" data-demo-again>${loop ? '↻ Replay' : 'Next game ›'}</button><button class="btn" data-lobby>■ Stop demo</button></div>`
    : `<div class="pl-wait"><span class="pl-dots"><i></i><i></i><i></i></span>
        <b>Bots are playing a demo</b><span class="muted small">${esc(leader?.name || 'The lead player')} can stop it and start a game</span></div>`}
  </div>`);
  bindShell();
  const scr = document.getElementById('screen');
  onTap(scr, '[data-start]', (b) => send({ t: 'start', gameId: b.dataset.start }));
  onTap(scr, '[data-demomode]', (b) => send({ t: 'demomode', mode: b.dataset.demomode }));
  onTap(scr, '[data-demo-again]', () => send(loop ? { t: 'demo', gameId: L.gameId, mode: 'loop' } : { t: 'demo', mode: 'shuffle' }));
  onTap(scr, '[data-lobby]', () => send({ t: 'lobby' }));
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
    ${L.me.lead && L.screen === 'demo' ? '<button class="btn" data-m="lobby">Stop the demo</button>' : ''}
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

// The game previews follow Day / Night.
window.couchlinkTheme?.onChange(() => { if (last && last.screen !== 'game') render(); });

// ------------------------------------------------------------------- boot

if (room && name) connect(); else showJoin();
