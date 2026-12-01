// Risk renderers. The rules live in rust/games/risk (wasm).
// TV: the world map with owners and armies, the dice battles, and how many
// cards each player holds. Phone: your territory cards and your controls;
// it is also your dice (tap to roll the attack, or the defence).

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const KIND_ICON = ['♟', '♞', '✹', '★']; // infantry, cavalry, artillery, wild
const CONT_SHORT = ['N. America', 'S. America', 'Europe', 'Africa', 'Asia', 'Australia'];
const CONT_LABEL = [[205, 22], [128, 548], [470, 32], [430, 548], [780, 22], [905, 548]];
const DEF_TIMEOUT = 9000;   // the defender's phone rolls by itself after this
const ATT_TIMEOUT = 14000;  // then the attacker's phone rolls for an absent defender
const BATTLE_SHOW = 3200;   // how long the main screen keeps the big battle card
// Screenshots can keep it up longer with window.rkHoldBattle = true.
const showFor = () => (globalThis.rkHoldBattle ? 1e9 : BATTLE_SHOW);

const plural = (n, one, many = one + 's') => `${n} ${n === 1 ? one : many}`;
const pc = (players, pid) => colorById(players[pid]?.color);
const pname = (players, pid) => esc(players[pid]?.name || '?');

function die(n, cls = '', style = '') {
  const pips = { 1: [5], 2: [3, 7], 3: [3, 5, 7], 4: [1, 3, 7, 9], 5: [1, 3, 5, 7, 9], 6: [1, 3, 4, 6, 7, 9] }[n] || [];
  let h = '';
  for (let i = 1; i <= 9; i++) h += `<i class="${pips.includes(i) ? 'on' : ''}"></i>`;
  return `<span class="rsk-die ${cls}" style="${style}">${h}</span>`;
}

/** Marks which dice lost their comparison. */
function diceRow(att, def) {
  const lostA = att.map((x, i) => i < def.length && x <= def[i]);
  const lostD = def.map((y, i) => i < att.length && att[i] > y);
  return { lostA, lostD };
}

// ------------------------------------------------------------------- map

function mapSvg(v, players, { hot = new Map(), conquered = null } = {}) {
  const M = v.map;
  const focus = v.focus || {};
  const P = v.pending;
  let h = `<svg class="rsk-map" viewBox="-6 -4 1022 578" preserveAspectRatio="xMidYMid meet">
    <defs><marker id="rsk-arrow" viewBox="0 0 10 10" refX="7" refY="5" markerWidth="5" markerHeight="5" orient="auto-start-reverse">
      <path d="M0 0 L10 5 L0 10 z" class="rsk-arrowhead"/></marker></defs>`;
  // Land: one group per continent so overlapping blobs read as one shape.
  for (let c = 0; c < M.conts.length; c++) {
    h += `<g class="rsk-land c${c}">`;
    M.xy.forEach(([x, y], t) => { if (M.cont[t] === c) h += `<circle cx="${x}" cy="${y}" r="50"/>`; });
    h += '</g>';
  }
  M.conts.forEach(([name, bonus], c) => {
    const [x, y] = CONT_LABEL[c];
    const owner = v.players.find((p) => p.continents.includes(c));
    h += `<text class="rsk-cont" x="${x}" y="${y}" text-anchor="middle">${esc(name.toUpperCase())} <tspan class="rsk-bonus">+${bonus}</tspan></text>`;
    if (owner) h += `<circle cx="${x + (name.length * 4.6) + 22}" cy="${y - 4.5}" r="5" style="fill:${pc(players, owner.pid).hex}"/>`;
  });
  h += '<g class="rsk-edges">';
  for (const [a, b] of M.edges) {
    const [x1, y1] = M.xy[a], [x2, y2] = M.xy[b];
    if ((a === 0 && b === 29) || (a === 29 && b === 0)) {
      h += `<line class="sea" x1="${x1}" y1="${y1}" x2="-6" y2="${y1 - 8}"/><line class="sea" x1="${x2}" y1="${y2}" x2="1016" y2="${y2 - 6}"/>`;
      continue;
    }
    h += `<line class="${M.cont[a] !== M.cont[b] ? 'sea' : ''}" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}"/>`;
  }
  h += '</g>';
  // Arrows: the pending attack, or what the current player is pointing at.
  const arrow = P ? [P.from, P.to, 'pending'] : (focus.from != null && focus.to != null ? [focus.from, focus.to, ''] : null);
  const nodes = [];
  v.terr.forEach((T, t) => {
    const [x, y] = M.xy[t];
    const r = 13 + Math.min(9, Math.sqrt(T.armies) * 2);
    const c = pc(players, T.owner);
    const cls = [
      t === focus.from || (P && t === P.from) ? 'src' : '',
      t === focus.to || (P && t === P.to) ? 'tgt' : '',
      hot.has(t) ? 'hot' : '',
      t === conquered ? 'won' : '',
    ].join(' ');
    const age = hot.has(t) ? `style="--d:${-(Date.now() - hot.get(t))}ms"` : '';
    nodes.push(`<g class="rsk-t ${cls}" data-t="${t}" ${age}>
      <circle class="halo" cx="${x}" cy="${y}" r="${r + 7}"/>
      <circle class="body" cx="${x}" cy="${y}" r="${r}" style="fill:${c.hex}"/>
      <text class="n" x="${x}" y="${y + 5.5}" text-anchor="middle">${T.armies}</text>
      <text class="l" x="${x}" y="${y + r + 12}" text-anchor="middle">${esc(M.names[t])}</text></g>`);
  });
  h += nodes.join('');
  if (arrow) {
    const [a, b, cls] = arrow;
    const [x1, y1] = M.xy[a];
    let [x2, y2] = M.xy[b];
    let pad = 30;
    // Alaska and Kamchatka meet across the date line: point off the edge.
    if (Math.abs(x2 - x1) > 600) { x2 = x2 > x1 ? -10 : 1020; y2 = y1 - 6; pad = 0; }
    const d = Math.hypot(x2 - x1, y2 - y1) || 1;
    const sx = x1 + (x2 - x1) * (24 / d), sy = y1 + (y2 - y1) * (24 / d);
    const tx = x2 - (x2 - x1) * (pad / d), ty = y2 - (y2 - y1) * (pad / d);
    h += `<line class="rsk-arrowline ${cls}" x1="${sx}" y1="${sy}" x2="${tx}" y2="${ty}" marker-end="url(#rsk-arrow)"/>`;
  }
  return h + '</svg>';
}

// -------------------------------------------------------------------- TV

const tv = { prev: null, battleSeq: 0, battleAt: 0, tradeSeq: 0, tradeAt: 0, hot: new Map() };

function renderTV(el, v, { players }) {
  useGameCss('risk');
  const name = (pid) => pname(players, pid);
  const col = (pid) => pc(players, pid).hex;
  const now = Date.now();

  // Territories whose armies or owner changed pulse for a moment.
  if (tv.prev && tv.prev.length === v.terr.length) {
    v.terr.forEach((T, t) => {
      const o = tv.prev[t];
      if (o.armies !== T.armies || o.owner !== T.owner) tv.hot.set(t, now);
    });
  }
  // Sounds, once per event (never for what was already there on the first draw).
  if (tv.prev) {
    if (v.last && v.last.seq !== tv.battleSeq) sound(v.last.eliminated ? 'alert' : 'dice');
    if (v.traded && v.traded.seq !== tv.tradeSeq) sound('card');
    if (v.phase === 'over' && tv.phase !== 'over') sound('win');
  }
  tv.phase = v.phase;
  tv.prev = v.terr.map((T) => ({ ...T }));
  for (const [t, at] of tv.hot) if (now - at > 1600) tv.hot.delete(t);
  if (v.last && v.last.seq !== tv.battleSeq) { tv.battleSeq = v.last.seq; tv.battleAt = now; }
  if (v.traded && v.traded.seq !== tv.tradeSeq) { tv.tradeSeq = v.traded.seq; tv.tradeAt = now; }

  const L = v.last;
  const battleAge = now - tv.battleAt;
  const showBattle = L && battleAge < showFor() && v.phase !== 'setup';
  const map = mapSvg(v, players, { hot: tv.hot, conquered: showBattle && L.conquered ? L.to : null });

  // Status card.
  const me = v.turn;
  let status;
  if (v.phase === 'setup') {
    const left = v.players.reduce((a, p) => a + p.setup_left, 0);
    status = `<div class="rsk-status"><div class="rsk-kicker">Deployment</div>
      <div class="rsk-big">Place your armies on your phones</div>
      <div class="muted">${plural(left, 'army', 'armies')} still to deploy</div></div>`;
  } else if (v.phase === 'over') {
    status = `<div class="rsk-status win" style="--pc:${col(v.winner)}"><div class="rsk-kicker">Game over</div>
      <div class="rsk-big"><b>${name(v.winner)}</b> conquers the world!</div>
      <div class="muted">Rematch from a phone</div></div>`;
  } else {
    const what = {
      reinforce: v.resume_attack ? 'Trading captured cards' : `Reinforcing · <b>${v.to_place}</b> to place`,
      attack: 'Attacking',
      occupy: 'Moving into the conquered land',
      fortify: 'Fortifying',
    }[v.phase];
    status = `<div class="rsk-status" style="--pc:${col(me)}"><div class="rsk-kicker">Turn ${v.turn_no}</div>
      <div class="rsk-big"><i class="rsk-dot" style="background:${col(me)}"></i><b>${name(me)}</b></div>
      <div class="rsk-phase">${what}</div></div>`;
  }

  // Battle card: pending attack, else the last battle.
  let battle = '';
  if (v.pending) {
    const P = v.pending;
    battle = `<div class="rsk-battle pending">
      <div class="rsk-kicker">Attack!</div>
      <div class="rsk-vs"><span style="--pc:${col(P.attacker)}">${esc(v.map.names[P.from])} <b>${v.terr[P.from].armies}</b></span>
        <em>→</em><span style="--pc:${col(P.defender)}">${esc(v.map.names[P.to])} <b>${v.terr[P.to].armies}</b></span></div>
      <div class="rsk-dice">${Array.from({ length: P.dice }, (_, i) => die(0, 'att wait', `--pc:${col(P.attacker)};animation-delay:${i * 120}ms`)).join('')}
        <span class="rsk-vs-sep">vs</span>${Array.from({ length: P.max_def }, (_, i) => die(0, 'def wait', `--pc:${col(P.defender)};animation-delay:${i * 120}ms`)).join('')}</div>
      <div class="rsk-wait"><b>${name(P.defender)}</b>, roll your defence on your phone</div></div>`;
  } else if (L && v.phase !== 'setup') {
    const { lostA, lostD } = diceRow(L.att, L.def);
    const fresh = battleAge < BATTLE_SHOW;
    const delay = fresh ? -battleAge : -5000; // keep the animation going across re-renders
    const result = L.conquered
      ? `<b>${name(L.attacker)}</b> conquers ${esc(v.map.names[L.to])}!`
      : `${name(L.attacker)} loses ${L.a_loss} · ${name(L.defender)} loses ${L.d_loss}`;
    battle = `<div class="rsk-battle ${fresh ? 'fresh' : ''}" data-seq="${L.seq}" style="--d:${delay}ms">
      <div class="rsk-kicker">${L.blitz ? `Blitz · ${plural(L.rounds, 'round')}` : 'Last battle'}</div>
      <div class="rsk-vs"><span style="--pc:${col(L.attacker)}">${esc(v.map.names[L.from])}</span><em>→</em><span style="--pc:${col(L.defender)}">${esc(v.map.names[L.to])}</span></div>
      <div class="rsk-dice">${L.att.map((d, i) => die(d, `att ${lostA[i] ? 'lost' : ''}`, `--pc:${col(L.attacker)};--i:${i}`)).join('')}
        <span class="rsk-vs-sep">vs</span>${L.def.map((d, i) => die(d, `def ${lostD[i] ? 'lost' : ''}`, `--pc:${col(L.defender)};--i:${i}`)).join('')}</div>
      <div class="rsk-result ${L.conquered ? 'won' : ''}">${result}</div>
      ${L.blitz ? `<div class="muted small">In all: ${name(L.attacker)} lost ${L.a_loss} · ${name(L.defender)} lost ${L.d_loss}</div>` : ''}
      ${L.eliminated ? `<div class="rsk-elim">${name(L.eliminated)} is eliminated!</div>` : ''}</div>`;
  }

  // Players.
  const rows = v.players.map((p) => {
    const cards = Array.from({ length: Math.min(p.cards, 6) }, () => '<i class="rsk-card-back"></i>').join('');
    const conts = p.continents.map((c) => `<span class="rsk-chip">${CONT_SHORT[c]}</span>`).join('');
    const extra = v.phase === 'setup'
      ? (p.setup_left ? `${p.setup_left} to deploy` : 'Ready ✓')
      : `${plural(p.terr, 'land')} · ${p.armies} armies`;
    return `<div class="rsk-player ${p.pid === me && v.phase !== 'setup' && v.phase !== 'over' ? 'cur' : ''} ${p.alive ? '' : 'dead'}" style="--pc:${col(p.pid)}">
      <i class="rsk-dot"></i><div class="rsk-pmain"><b>${name(p.pid)}${players[p.pid]?.bot ? ' <span title="Bot">🤖</span>' : ''}</b><span>${extra}</span>${conts ? `<span class="rsk-chips">${conts}</span>` : ''}</div>
      <div class="rsk-pcards" title="${p.cards} cards">${cards}${p.cards > 6 ? '+' : ''}<small>${p.cards}</small></div></div>`;
  }).join('');

  // A trade is a big moment too.
  const T = v.traded;
  const tradeBanner = T && now - tv.tradeAt < BATTLE_SHOW
    ? `<div class="rsk-toast" style="--pc:${col(T.by)};--d:${-(now - tv.tradeAt)}ms"><b>${name(T.by)}</b> trades in a set for <b>${T.armies}</b> armies${T.bonus_on != null ? ` · +2 on ${esc(v.map.names[T.bonus_on])}` : ''}</div>`
    : '';
  const elimBanner = showBattle && L.eliminated
    ? `<div class="rsk-toast big" style="--pc:${col(L.attacker)};--d:${-battleAge}ms"><b>${name(L.eliminated)}</b> is eliminated by ${name(L.attacker)}</div>` : '';

  // The dice battle, big on the map: waiting for the defence, then the roll.
  let clash = '';
  if (v.pending) {
    const P = v.pending;
    clash = `<div class="rsk-clash wait">
      <div class="rsk-clash-side" style="--pc:${col(P.attacker)}"><small>${name(P.attacker)} · ${esc(v.map.names[P.from])}</small>
        <div class="rsk-dice">${Array.from({ length: P.dice }, () => die(0, 'att wait')).join('')}</div></div>
      <em>vs</em>
      <div class="rsk-clash-side" style="--pc:${col(P.defender)}"><small>${name(P.defender)} · ${esc(v.map.names[P.to])}</small>
        <div class="rsk-dice">${Array.from({ length: P.max_def }, () => die(0, 'def wait')).join('')}</div></div>
      <div class="rsk-clash-msg"><b>${name(P.defender)}</b>, roll your defence!</div></div>`;
  } else if (showBattle) {
    const { lostA, lostD } = diceRow(L.att, L.def);
    clash = `<div class="rsk-clash" style="--d:${-battleAge}ms">
      <div class="rsk-clash-side" style="--pc:${col(L.attacker)}"><small>${name(L.attacker)} · ${esc(v.map.names[L.from])}</small>
        <div class="rsk-dice">${L.att.map((d, i) => die(d, `att ${lostA[i] ? 'lost' : ''}`, `--i:${i}`)).join('')}<b class="rsk-loss">${L.a_loss ? `−${L.a_loss}` : ''}</b></div></div>
      <em>vs</em>
      <div class="rsk-clash-side" style="--pc:${col(L.defender)}"><small>${name(L.defender)} · ${esc(v.map.names[L.to])}</small>
        <div class="rsk-dice">${L.def.map((d, i) => die(d, `def ${lostD[i] ? 'lost' : ''}`, `--i:${i}`)).join('')}<b class="rsk-loss">${L.d_loss ? `−${L.d_loss}` : ''}</b></div></div>
      ${L.conquered ? `<div class="rsk-clash-msg won">${esc(v.map.names[L.to])} falls to ${name(L.attacker)}!</div>`
        : L.blitz ? `<div class="rsk-clash-msg">Blitz · ${plural(L.rounds, 'round')}</div>` : ''}</div>`;
  }

  el.innerHTML = `<div class="rsk-tv" data-phase="${v.phase}" data-turn="${esc(v.turn)}">
    <div class="rsk-board">${map}${elimBanner || tradeBanner}${clash}</div>
    <aside class="rsk-side">
      ${status}
      ${battle}
      <div class="rsk-players">${rows}</div>
      <div class="rsk-foot muted">Next set: <b>${v.next_trade}</b> armies · ${plural(v.deck, 'card')} in the deck</div>
      <div class="rsk-log">${v.log.slice(-3).map((l) => `<div>${esc(l)}</div>`).join('')}</div>
    </aside></div>`;

  // Re-render once the big moments have played, so their highlights clear.
  clearTimeout(tv.timer);
  const pending = [tv.battleAt + showFor(), tv.tradeAt + BATTLE_SHOW, ...[...tv.hot.values()].map((x) => x + 1700)]
    .filter((x) => x > now && x - now < 1e8);
  if (pending.length) {
    tv.timer = setTimeout(() => { if (el.isConnected) renderTV(el, v, { players }); }, Math.min(...pending) - now + 30);
  }
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = {
  key: null, sel: null, tgt: null, dice: null, amount: 1, cards: [],
  buzz: null, ouch: null, turnSeen: null, defSeq: null, defAt: 0, attSeq: null, attAt: 0, timer: null, ctx: null,
};

function resetSelection() {
  ui.sel = null; ui.tgt = null; ui.dice = null; ui.amount = 1; ui.cards = [];
}

// Phones count down to an automatic defence roll so an attack never stalls.
function tick() {
  const c = ui.ctx;
  if (!c) return;
  const v = c.v;
  const now = Date.now();
  let left = null;
  if (v.defend && v.pending && ui.defSeq === v.pending.seq) {
    left = DEF_TIMEOUT - (now - ui.defAt);
    if (left <= 0) { ui.defSeq = -v.pending.seq; c.send({ type: 'autodefend', seq: v.pending.seq }); }
  } else if (v.pending && v.pending.attacker === v.me && ui.attSeq === v.pending.seq) {
    left = ATT_TIMEOUT - (now - ui.attAt);
    if (left <= 0) { ui.attSeq = -v.pending.seq; c.send({ type: 'autodefend', seq: v.pending.seq }); }
  }
  const out = document.querySelector('.rsk-count');
  if (out && left != null) out.textContent = Math.max(0, Math.ceil(left / 1000));
}

function renderPhone(el, v, ctx) {
  useGameCss('risk');
  const { send, players } = ctx;
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this game on the main screen.</p>'; return; }
  const name = (pid) => pname(players, pid);
  const N = v.map.names;
  const terrName = (t) => esc(N[t]);
  const again = () => renderPhone(el, v, ctx);

  // A battle you fought rattles the dice on your phone, once.
  const fought = v.last && (v.last.attacker === v.me || v.last.defender === v.me) ? v.last.seq : null;
  const rolled = fought != null && ui.battleSeen !== undefined && ui.battleSeen !== fought;
  if (rolled) sound('dice');
  if (ui.battleSeen !== (v.last?.seq ?? null)) ui.battleTurn = v.turn_no; // the turn it was fought in
  ui.battleSeen = v.last?.seq ?? null;
  // Vibrate: losing armies, losing a territory (longer), your turn, being attacked.
  // After your own dice, the buzz stays quiet: the result is on screen.
  if (ui.ouch != null && v.ouch > ui.ouch) vibrate([220, 80, 220], { silent: rolled && !v.last?.conquered });
  else if (ui.buzz != null && v.buzz > ui.buzz) vibrate([90, 50, 90], { silent: rolled });
  const overKey = v.phase === 'over' ? `${v.round}` : null;
  if (overKey && ui.overSeen !== overKey && ui.overSeen !== undefined) sound(v.winner === v.me ? 'win' : 'lose');
  ui.overSeen = overKey;
  ui.buzz = v.buzz; ui.ouch = v.ouch;
  const turnKey = v.my_turn ? v.turn_no : null;
  if (turnKey != null && ui.turnSeen !== turnKey && v.phase === 'reinforce') vibrate(50);
  ui.turnSeen = turnKey;

  // Reset picks when the phase or turn moves on.
  const key = `${v.phase}|${v.turn}|${v.turn_no}|${v.round}`;
  if (key !== ui.key) { ui.key = key; resetSelection(); }

  // Defence / attack countdowns.
  if (v.defend && v.pending && ui.defSeq !== v.pending.seq && ui.defSeq !== -v.pending.seq) {
    ui.defSeq = v.pending.seq; ui.defAt = Date.now(); vibrate([60, 40, 60]);
  }
  if (v.pending && v.pending.attacker === v.me && Math.abs(ui.attSeq ?? 0) !== v.pending.seq) { ui.attSeq = v.pending.seq; ui.attAt = Date.now(); }
  ui.ctx = { v, send };
  clearInterval(ui.timer);
  if (v.pending) ui.timer = setInterval(tick, 250);

  const focus = (from, to) => send({ type: 'focus', from, to });
  const color = (pid) => pc(players, pid).hex;
  const row = (t, right, { sel = false, attr = 'data-t' } = {}) => {
    const T = v.terr[t];
    return `<button class="rsk-row ${sel ? 'on' : ''}" ${attr}="${t}" data-armies="${T.armies}">
      <i class="rsk-dot" style="background:${color(T.owner)}"></i>
      <span class="rsk-rname"><b>${terrName(t)}</b><small>${CONT_SHORT[v.map.cont[t]]}${T.owner !== v.me ? ' · ' + name(T.owner) : ''}</small></span>
      ${right ?? `<span class="rsk-armies">${T.armies}</span>`}</button>`;
  };
  const byCont = (list) => [...list].sort((a, b) => v.map.cont[a] - v.map.cont[b] || N[a].localeCompare(N[b]));

  let head = '', body = '', foot = '';
  const P = v.pending;
  const L = v.last;

  if (v.phase === 'over') {
    const won = v.winner === v.me;
    head = `<h2>${won ? 'World domination!' : 'Defeated'}</h2>
      <p class="muted">${won ? 'Every territory is yours.' : `${name(v.winner)} conquered the world.`}</p>`;
    foot = '<button class="btn primary" data-a="rematch">Rematch</button>';
  } else if (v.defend && P) {
    // You are the dice: roll the defence.
    head = `<div class="rsk-alarm" style="--pc:${color(P.attacker)}"><div class="rsk-kicker">You're under attack</div>
      <h2>${name(P.attacker)} attacks ${terrName(P.to)}</h2>
      <p>from ${terrName(P.from)} (${v.terr[P.from].armies}) with ${plural(P.dice, 'die', 'dice')}</p></div>`;
    body = `<div class="rsk-defend">
      ${v.defend >= 2 ? `<button class="rsk-roll" data-def="2">${die(6, 'big')}${die(5, 'big')}<b>Roll 2 dice</b></button>` : ''}
      <button class="rsk-roll ${v.defend >= 2 ? 'alt' : ''}" data-def="1">${die(6, 'big')}<b>Roll 1 die</b></button>
      <p class="muted small">Rolling for you in <b class="rsk-count">${Math.ceil(DEF_TIMEOUT / 1000)}</b>s with ${plural(v.defend, 'die', 'dice')}.</p></div>`;
  } else if (!v.my_turn && v.phase !== 'setup') {
    head = `<h2>${name(v.turn)}'s turn</h2><p class="muted">${{
      reinforce: 'Reinforcing', attack: P ? `Attacking ${terrName(P.to)}` : 'Attacking', occupy: 'Moving in', fortify: 'Fortifying',
    }[v.phase] || ''}</p>`;
    if (L && (L.defender === v.me || L.attacker === v.me)) {
      body = lastRoll(v, players);
    }
    body += mySummary(v, players);
    foot = '<div class="pill">Look at the main screen</div>';
  } else if (v.phase === 'setup') {
    ({ head, body, foot } = placeScreen(v, {
      left: v.setup_left, title: v.setup_left ? `Deploy ${plural(v.setup_left, 'army', 'armies')}` : 'All deployed',
      hint: v.setup_left ? 'Tap a territory, then add armies. Everyone deploys at once.' : 'Waiting for the others to finish deploying…',
      setup: true,
    }));
  } else if (v.phase === 'reinforce') {
    const must = v.must_trade;
    ({ head, body, foot } = placeScreen(v, {
      left: v.to_place,
      title: v.resume_attack ? 'Trade captured cards' : v.to_place ? `Place ${plural(v.to_place, 'army', 'armies')}` : 'Reinforced',
      hint: must ? 'You hold 5 or more cards: trade a set first.' : v.to_place ? 'Tap a territory, then add armies.' : 'Ready to attack.',
    }));
    foot += v.to_place || must
      ? `<button class="btn" data-a="next" disabled hidden></button>`
      : `<button class="btn primary" data-a="next">${v.resume_attack ? 'Back to attacking' : 'Done · attack'}</button>`;
  } else if (v.phase === 'attack' && P) {
    head = `<h2>${name(P.defender)} is rolling…</h2><p class="muted">${terrName(P.from)} → ${terrName(P.to)} with ${plural(P.dice, 'die', 'dice')}</p>`;
    body = `<div class="rsk-waitdice">${Array.from({ length: P.dice }, () => die(0, 'big wait', `--pc:var(--me)`)).join('')}</div>
      <p class="muted small center">If they don't roll, your phone rolls for them in <b class="rsk-count">${Math.ceil(ATT_TIMEOUT / 1000)}</b>s.</p>`;
    foot = `<button class="btn" data-a="retreat">Call off the attack</button>`;
  } else if (v.phase === 'attack') {
    ({ head, body, foot } = attackScreen(v, players, { row, byCont, terrName, name }));
  } else if (v.phase === 'occupy') {
    const o = v.occupy;
    ui.amount = Math.min(Math.max(ui.amount, o.min), o.max);
    if (ui.amount === 1 && o.min > 1) ui.amount = o.min;
    head = `<div class="rsk-alarm won"><div class="rsk-kicker">Conquered!</div><h2>${terrName(o.to)} is yours</h2>
      <p>Move armies in from ${terrName(o.from)}</p></div>`;
    body = stepper(ui.amount, o.min, o.max, `${o.min}–${o.max} armies; at least as many as dice rolled`);
    foot = `<button class="btn primary" data-a="occupy">Move ${plural(ui.amount, 'army', 'armies')} in</button>`;
  } else if (v.phase === 'fortify') {
    ({ head, body, foot } = fortifyScreen(v, { row, byCont, terrName }));
  }

  const root = freshRoot(el);
  root.innerHTML = `<div class="rsk-phone">${head}${body}${handPanel(v)}<div class="rsk-pfoot">${foot}</div></div>`;

  onTap(root, '[data-t]', (b) => {
    const t = +b.dataset.t;
    if (v.phase === 'setup' || v.phase === 'reinforce') {
      ui.sel = ui.sel === t ? null : t;
      if (v.phase === 'reinforce' && ui.sel != null) focus(ui.sel, null);
    } else if (v.phase === 'attack' || v.phase === 'fortify') {
      ui.sel = t; ui.tgt = null; ui.dice = null; ui.amount = 1;
      focus(t, null);
    }
    again();
  });
  onTap(root, '[data-to]', (b) => {
    ui.tgt = +b.dataset.to;
    if (v.phase === 'fortify') ui.amount = (v.fortify.find((s) => s.t === ui.sel)?.max) || 1;
    focus(ui.sel, ui.tgt);
    again();
  });
  onTap(root, '[data-dice]', (b) => { ui.dice = +b.dataset.dice; again(); });
  onTap(root, '[data-def]', (b) => { ui.defSeq = -(P?.seq ?? 0); send({ type: 'defend', dice: +b.dataset.def }); });
  onTap(root, '[data-card]', (b) => {
    const id = +b.dataset.card;
    if (!v.can_trade) return;
    ui.cards = ui.cards.includes(id) ? ui.cards.filter((x) => x !== id) : [...ui.cards, id].slice(-3);
    again();
  });
  onTap(root, '[data-step]', (b) => { ui.amount += +b.dataset.step; again(); });
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'rematch') send({ type: 'rematch' });
    if (a === 'next') { resetSelection(); send({ type: 'next' }); }
    if (a === 'autoplace') send({ type: 'autoplace' });
    if (a.startsWith('put')) {
      const left = v.phase === 'setup' ? v.setup_left : v.to_place;
      const n = a === 'put-all' ? left : +a.slice(4);
      if (ui.sel != null) send({ type: 'place', t: ui.sel, n });
    }
    if (a === 'unpick') { resetSelection(); focus(null, null); again(); }
    if (a === 'untarget') { ui.tgt = null; ui.dice = null; focus(ui.sel, null); again(); }
    if (a === 'roll') send({ type: 'attack', from: ui.sel, to: ui.tgt, dice: ui.dice });
    if (a === 'blitz') send({ type: 'blitz', from: ui.sel, to: ui.tgt });
    if (a === 'retreat') send({ type: 'retreat' });
    if (a === 'occupy') { send({ type: 'occupy', n: ui.amount }); ui.amount = 1; }
    if (a === 'fortify') { send({ type: 'fortify', from: ui.sel, to: ui.tgt, n: ui.amount }); resetSelection(); }
    if (a === 'best') { ui.cards = [...(v.best_set || [])]; again(); }
    if (a === 'trade' && ui.cards.length === 3) { send({ type: 'trade', cards: ui.cards }); ui.cards = []; }
  });

  // ----- screens (closures over v) -----

  function placeScreen(v, { left, title, hint, setup }) {
    const list = byCont(v.place.length ? v.place : v.terr.map((_, t) => t).filter((t) => v.terr[t].owner === v.me));
    if (ui.sel != null && !list.includes(ui.sel)) ui.sel = null;
    const head = `<h2>${title}</h2><p class="muted">${hint}</p>`;
    const body = `<div class="rsk-list">${list.map((t) => row(t, null, { sel: t === ui.sel })).join('')}</div>`;
    let foot = '';
    if (left > 0) {
      foot = ui.sel != null
        ? `<div class="rsk-putbar"><span><b>${terrName(ui.sel)}</b></span>
            <button class="btn" data-a="put-1">+1</button>${left > 3 ? '<button class="btn" data-a="put-3">+3</button>' : ''}
            <button class="btn primary" data-a="put-all">All ${left}</button></div>`
        : '<div class="pill">Pick a territory</div>';
      if (setup) foot += '<button class="link" data-a="autoplace">Auto-place the rest</button>';
    } else if (setup) {
      const waiting = v.players.filter((p) => p.setup_left > 0).map((p) => name(p.pid));
      foot = `<div class="pill">Waiting for ${waiting.join(', ') || 'the others'}</div>`;
    }
    return { head, body, foot };
  }

  function attackScreen(v, players, { row, terrName, name }) {
    const srcs = v.attack;
    const src = srcs.find((s) => s.t === ui.sel);
    if (!src) { ui.sel = null; ui.tgt = null; }
    if (src && ui.tgt != null && !src.targets.includes(ui.tgt)) ui.tgt = null;
    // Only this turn's battle: last turn's dice would be old news.
    const recent = L && L.attacker === v.me && ui.battleTurn === v.turn_no ? lastRoll(v, players) : '';
    let head, body;
    const foot = '<button class="btn" data-a="next">End attacks · fortify</button>';
    if (!src) {
      head = `<h2>Attack</h2><p class="muted">${srcs.length ? 'Pick a territory to attack from (2+ armies).' : 'No attacks possible. End your attacks.'}</p>`;
      body = recent + `<div class="rsk-list">${byCont(srcs.map((s) => s.t)).map((t) => {
        const s = srcs.find((x) => x.t === t);
        return row(t, `<span class="rsk-armies">${v.terr[t].armies}</span><span class="rsk-go">${s.targets.length} ›</span>`);
      }).join('')}</div>`;
    } else if (ui.tgt == null) {
      head = `<h2>Attack from ${terrName(src.t)}</h2><p class="muted">${v.terr[src.t].armies} armies · pick a neighbour</p>`;
      body = recent + `<div class="rsk-list">${src.targets.map((t) => row(t, null, { attr: 'data-to' })).join('')}</div>
        <button class="link" data-a="unpick">‹ Other territory</button>`;
    } else {
      if (ui.dice == null || ui.dice > src.max) ui.dice = src.max;
      const D = v.terr[ui.tgt];
      head = `<div class="rsk-match"><div style="--pc:var(--me)"><small>${terrName(src.t)}</small><b>${v.terr[src.t].armies}</b></div>
        <em>⚔</em><div style="--pc:${pc(players, D.owner).hex}"><small>${terrName(ui.tgt)} · ${name(D.owner)}</small><b>${D.armies}</b></div></div>`;
      body = recent + `<div class="rsk-kicker center">Attack with</div>
        <div class="rsk-dicepick">${[1, 2, 3].map((n) => `<button class="${ui.dice === n ? 'on' : ''}" data-dice="${n}" ${n > src.max ? 'disabled' : ''}>
          <b>${n}</b><small>${n === 1 ? 'die' : 'dice'}</small></button>`).join('')}</div>
        <button class="rsk-roll" data-a="roll">${Array.from({ length: ui.dice }, (_, i) => die([6, 4, 5][i], 'big')).join('')}<b>Tap to roll</b></button>
        <div class="rsk-row2"><button class="btn" data-a="blitz">Blitz</button><button class="btn" data-a="untarget">‹ Back</button></div>
        <p class="muted small center">Blitz keeps rolling with the most dice until you win or have 1 army left.</p>`;
    }
    return { head, body, foot };
  }

  function fortifyScreen(v, { row, terrName }) {
    const srcs = v.fortify;
    const src = srcs.find((s) => s.t === ui.sel);
    if (!src) { ui.sel = null; ui.tgt = null; }
    const foot = '<button class="btn" data-a="next">Skip · end turn</button>';
    let head, body;
    if (!src) {
      head = `<h2>Fortify</h2><p class="muted">${srcs.length ? 'One move along your own territories, then your turn ends.' : 'Nothing to move. End your turn.'}</p>`;
      body = `<div class="rsk-list">${byCont(srcs.map((s) => s.t)).map((t) => row(t)).join('')}</div>`;
    } else if (ui.tgt == null) {
      head = `<h2>Move from ${terrName(src.t)}</h2><p class="muted">Up to ${plural(src.max, 'army', 'armies')} · pick where to</p>`;
      body = `<div class="rsk-list">${byCont(src.targets).map((t) => row(t, null, { attr: 'data-to' })).join('')}</div>
        <button class="link" data-a="unpick">‹ Other territory</button>`;
    } else {
      ui.amount = Math.min(Math.max(ui.amount, 1), src.max);
      head = `<h2>${terrName(src.t)} → ${terrName(ui.tgt)}</h2><p class="muted">How many armies march?</p>`;
      body = stepper(ui.amount, 1, src.max, 'At least one army stays behind') +
        `<button class="rsk-wide btn primary" data-a="fortify">Move ${plural(ui.amount, 'army', 'armies')} · end turn</button>
        <button class="link" data-a="untarget">‹ Back</button>`;
    }
    return { head, body, foot };
  }
}

function stepper(n, min, max, note) {
  return `<div class="rsk-stepper">
    <button class="btn" data-step="${min - n}" ${n <= min ? 'disabled' : ''}>Min</button>
    <button class="btn" data-step="-1" ${n <= min ? 'disabled' : ''}>−</button>
    <b>${n}</b>
    <button class="btn" data-step="1" ${n >= max ? 'disabled' : ''}>+</button>
    <button class="btn" data-step="${max - n}" ${n >= max ? 'disabled' : ''}>Max</button></div>
    <p class="muted small center">${note}</p>`;
}

function lastRoll(v, players) {
  const L = v.last;
  if (!L) return '';
  const { lostA, lostD } = diceRow(L.att, L.def);
  const youAtt = L.attacker === v.me;
  const mineLost = youAtt ? L.a_loss : L.d_loss;
  const theirsLost = youAtt ? L.d_loss : L.a_loss;
  const other = pname(players, youAtt ? L.defender : L.attacker);
  const msg = L.conquered
    ? (youAtt ? `You took ${esc(v.map.names[L.to])}!` : `You lost ${esc(v.map.names[L.to])}`)
    : `You lost ${mineLost} · ${other} lost ${theirsLost}`;
  return `<div class="rsk-lastroll ${L.conquered ? (youAtt ? 'good' : 'bad') : ''}">
    <div class="rsk-dice small">${L.att.map((d, i) => die(d, `att ${lostA[i] ? 'lost' : ''}`, `--pc:${pc(players, L.attacker).hex}`)).join('')}
      <span class="rsk-vs-sep">vs</span>${L.def.map((d, i) => die(d, `def ${lostD[i] ? 'lost' : ''}`, `--pc:${pc(players, L.defender).hex}`)).join('')}</div>
    <span>${L.blitz ? `Blitz, ${plural(L.rounds, 'round')}: ` : ''}${msg}</span></div>`;
}

function mySummary(v) {
  const me = v.players.find((p) => p.pid === v.me);
  if (!me) return '';
  return `<div class="rsk-summary"><div><b>${me.terr}</b><small>territories</small></div><div><b>${me.armies}</b><small>armies</small></div>
    <div><b>${me.income}</b><small>next income</small></div></div>`;
}

function handPanel(v) {
  const hand = v.hand || [];
  const trading = v.can_trade && hand.length >= 3;
  const cards = hand.map((c) => `<button class="rsk-card k${c.kind} ${ui.cards.includes(c.id) ? 'on' : ''}" data-card="${c.id}" ${trading ? '' : 'disabled'}>
      <span class="ico">${KIND_ICON[c.kind]}</span><b>${esc(c.kind_name)}</b><small>${c.name ? esc(c.name) : 'Any set'}</small>
      ${c.owned ? '<em>+2</em>' : ''}</button>`).join('');
  const sel = ui.cards.length === 3;
  return `<section class="rsk-hand">
    <div class="rsk-handhead"><b>Your cards</b><span class="muted small">${hand.length ? `next set ${v.next_trade} armies` : 'Conquer a territory to earn one per turn'}</span></div>
    ${hand.length ? `<div class="rsk-cards">${cards}</div>` : ''}
    ${trading ? `<div class="rsk-row2"><button class="btn" data-a="best" ${v.best_set ? '' : 'disabled'}>${v.best_set ? 'Pick best set' : 'No set yet'}</button>
      <button class="btn ${sel ? 'primary' : ''}" data-a="trade" ${sel ? '' : 'disabled'}>Trade for ${v.next_trade}</button></div>` : ''}
    <p class="muted small">Sets: three alike, one of each, or any two with a wild.</p></section>`;
}

export default {
  id: 'risk',
  name: 'Risk',
  blurb: 'Conquer the world. Your cards stay on your phone, and so do your dice.',
  players: [2, 6],
  renderTV,
  renderPhone,
};
