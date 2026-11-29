// Stratego renderers. The rules live in rust/games/stratego (wasm).
// TV: the blind board. Every piece is a blank tile in its team colour until
// it fights; battles flip both ranks big in the middle of the table.
// Phone: your own ranks, board turned so your army is at the bottom.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const N = 10;
const FLAG = 0, SPY = 1, SCOUT = 2, MINER = 3, MARSHAL = 10, BOMB = 11;
const NAMES = ['Flag', 'Spy', 'Scout', 'Miner', 'Sergeant', 'Lieutenant', 'Captain', 'Major', 'Colonel', 'General', 'Marshal', 'Bomb'];
const ARMY = [[10, 1], [9, 1], [8, 2], [7, 3], [6, 4], [5, 4], [4, 4], [3, 5], [2, 8], [1, 1], [11, 6], [0, 1]];
const LAKES = [[4, 2], [4, 6]]; // top-left corner of each 2x2 lake

const ICON = {
  bomb: '<svg viewBox="0 0 24 24" class="st-ico" aria-hidden="true"><circle cx="11" cy="14.5" r="6.8" fill="currentColor"/><path d="M15.2 9.6 17.6 7.2" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/><path d="M18.6 3.6v2M20.6 6.2h-2M17.4 4.4l-.6-.6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>',
  flag: '<svg viewBox="0 0 24 24" class="st-ico" aria-hidden="true"><path d="M6.5 21.5V3" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/><path d="M7.5 3.8h11l-2.8 4.2 2.8 4.2h-11z" fill="currentColor"/></svg>',
  back: '<svg viewBox="0 0 24 24" class="st-back" aria-hidden="true"><path d="M12 3.2 18.6 6v5.2c0 4.6-2.8 7.7-6.6 9.6-3.8-1.9-6.6-5-6.6-9.6V6z" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M12 8v7M8.8 11.5h6.4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>',
};

const glyph = (r) => r === BOMB ? ICON.bomb : r === FLAG ? ICON.flag : r === SPY ? 'S' : String(r);
const isLake = (i) => { const r = Math.floor(i / N), c = i % N; return (r === 4 || r === 5) && (c === 2 || c === 3 || c === 6 || c === 7); };

/** A piece tile. rank == null shows the blank back. */
function piece(hex, rank, { cls = '', name = true } = {}) {
  const face = rank == null ? ICON.back
    : `<b>${glyph(rank)}</b>${name ? `<small>${NAMES[rank]}</small>` : ''}`;
  return `<div class="st-pc ${rank == null ? 'back' : 'known'} ${cls}" style="--pc:${hex}">${face}</div>`;
}

/**
 * The 10x10 board. cellFn(i) -> { cls, html }. With flip the board is turned
 * 180° (seat 2's phone). Lakes are drawn as two 2x2 blocks.
 */
function board(cellFn, { flip = false, cls = '' } = {}) {
  const pos = (r, c) => flip ? [N - 1 - r, N - 1 - c] : [r, c];
  let h = `<div class="st-board ${cls}">`;
  for (const [r, c] of LAKES) {
    const [a, b] = pos(r, c), [a2, b2] = pos(r + 1, c + 1);
    h += `<div class="st-lake" style="grid-area:${Math.min(a, a2) + 1}/${Math.min(b, b2) + 1}/span 2/span 2"></div>`;
  }
  for (let i = 0; i < N * N; i++) {
    if (isLake(i)) continue;
    const [dr, dc] = pos(Math.floor(i / N), i % N);
    const v = cellFn(i);
    const alt = (Math.floor(i / N) + (i % N)) % 2 ? ' alt' : '';
    h += `<div class="st-sq${alt} ${v.cls || ''}" data-i="${i}" data-r="${dr}" style="grid-area:${dr + 1}/${dc + 1}">${v.html || ''}</div>`;
  }
  return h + '</div>';
}

function battleText(b) {
  const A = NAMES[b.a], D = NAMES[b.d];
  if (b.result === 'attacker') {
    if (b.d === FLAG) return 'The Flag is captured!';
    if (b.d === BOMB) return 'The Miner defuses the Bomb.';
    if (b.a === SPY && b.d === MARSHAL) return 'The Spy takes down the Marshal!';
    return `${A} wins. ${D} is removed.`;
  }
  if (b.result === 'defender') {
    if (b.d === BOMB) return `Boom! The ${A} hits a Bomb.`;
    return `${D} holds. ${A} is removed.`;
  }
  return 'Equal ranks. Both pieces fall.';
}

const losers = (b) => b.result === 'attacker' ? ['d'] : b.result === 'defender' ? ['a'] : ['a', 'd'];

// -------------------------------------------------------------------- TV

let tvSeenSeq = 0, tvOverSeen = null;

function renderTV(el, v, { players }) {
  useGameCss('stratego');
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');
  const hex = (pid) => colorById(players[pid]?.color).hex;
  const L = v.last;
  const fresh = !!L && L.seq !== tvSeenSeq;
  if (L) tvSeenSeq = L.seq;
  const B = L?.battle;
  // Sounds once per event: the game's end, else a battle flipping its cards.
  if (v.phase === 'over') {
    if (tvOverSeen !== v.round) { tvOverSeen = v.round; sound('win'); }
  } else if (fresh && B) sound('card');
  const LB = v.last_battle?.battle; // stays on the side panel
  const [bottom, top] = v.order;

  const cellFn = (i) => {
    const p = v.board[i];
    let cls = '', html = '';
    if (L && L.from === i) cls += ' from';
    if (L && L.to === i) cls += B ? ` clash${fresh ? ' fresh' : ''}` : ' to';
    if (p) html = piece(hex(p.owner), p.rank, { cls: p.revealed ? 'rev' : '' });
    if (fresh && B && L.to === i) {
      // The loser fades out where the battle was.
      for (const k of losers(B)) {
        const owner = k === 'a' ? B.attacker : B.defender;
        html += piece(hex(owner), B[k], { cls: 'ghost', name: false });
      }
    }
    return { cls, html };
  };

  let status;
  if (v.phase === 'setup') {
    status = `<div class="st-status"><h2>Deploy your armies</h2><p class="muted">Arrange your pieces on your phone, then tap Ready.</p></div>`;
  } else if (v.phase === 'over') {
    const why = v.reason === 'flag' ? 'captured the Flag' : v.reason === 'stuck'
      ? `${name(v.order.find((p) => p !== v.winner))} has no movable pieces left` : '';
    status = v.winner
      ? `<div class="st-status over" style="--pc:${hex(v.winner)}"><h2><b>${name(v.winner)}</b> wins!</h2><p class="muted">${why}</p></div>`
      : `<div class="st-status over"><h2>Draw</h2><p class="muted">${v.reason === 'quiet' ? `${v.quiet_limit} moves without a battle` : 'Neither army can move'}</p></div>`;
  } else {
    status = `<div class="st-status" style="--pc:${hex(v.turn)}"><h2><i></i><b>${name(v.turn)}</b> to move</h2>
      <p class="muted">Move ${v.plies + 1}${v.quiet >= v.quiet_limit / 2 ? ` · ${v.quiet_limit - v.quiet} moves left to force a battle` : ''}</p></div>`;
  }

  const card = (pid, rank, cls) => `<div class="st-card ${cls}" style="--pc:${hex(pid)}">
      <b>${glyph(rank)}</b><span>${NAMES[rank]}</span><small>${name(pid)}</small></div>`;
  let battle = '<div class="st-side-cap">Battle reveal</div>';
  if (LB) {
    const lost = losers(LB);
    const f = fresh && !!B;
    battle += `<div class="st-duel ${f ? 'fresh' : ''}">
        ${card(LB.attacker, LB.a, lost.includes('a') ? 'lost' : 'won')}<div class="st-vs">vs</div>${card(LB.defender, LB.d, lost.includes('d') ? 'lost' : 'won')}
      </div><div class="st-verdict ${f ? 'fresh' : ''}">${battleText(LB)}</div>`;
  } else {
    battle += `<div class="st-duel empty"><div class="st-card blank"></div><div class="st-vs">vs</div><div class="st-card blank"></div></div>
      <div class="st-verdict muted">${v.phase === 'setup' ? 'Ranks stay hidden until two pieces collide.' : 'No battles yet.'}</div>`;
  }

  const army = (pid) => {
    const lost = v.lost[pid] || [];
    let chips;
    if (v.phase === 'setup') chips = `<span class="st-ready ${v.ready[pid] ? 'on' : ''}">${v.ready[pid] ? 'Ready ✓' : 'Deploying…'}</span>`;
    else chips = lost.length ? lost.map((r) => `<span class="st-chip" style="--pc:${hex(pid)}">${glyph(r)}</span>`).join('') : '<span class="muted small">none lost</span>';
    return `<div class="st-army"><div class="st-army-head"><i style="background:${hex(pid)}"></i><b>${name(pid)}</b>
      <span class="muted">${v.alive[pid]} on the board</span></div><div class="st-chips">${chips}</div></div>`;
  };

  let moment = '';
  if (fresh && B && v.phase !== 'setup') {
    const lost = losers(B);
    moment = `<div class="st-moment"><div class="st-moment-card">
      <div class="st-duel big">${card(B.attacker, B.a, lost.includes('a') ? 'lost' : 'won')}<div class="st-vs">vs</div>${card(B.defender, B.d, lost.includes('d') ? 'lost' : 'won')}</div>
      <div class="st-verdict">${battleText(B)}</div></div></div>`;
  }

  const strip = (pid, where) => `<div class="st-strip ${where} ${v.phase === 'play' && v.turn === pid ? 'turn' : ''}" style="--pc:${hex(pid)}">
    <i></i>${name(pid)}${v.phase === 'play' && v.turn === pid ? '<span>to move</span>' : ''}</div>`;

  el.innerHTML = `<div class="st-tv">
    <div class="st-table">
      ${strip(top, 'top')}
      <div class="st-frame">${board(cellFn, { cls: 'tv' })}${moment}</div>
      ${strip(bottom, 'bottom')}
    </div>
    <aside class="st-side">
      ${status}
      <div class="st-panel">${battle}</div>
      <div class="st-panel"><div class="st-side-cap">${v.phase === 'setup' ? 'Armies' : 'Fallen'}</div>${army(top)}${army(bottom)}</div>
    </aside>
  </div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

// drawn: the last move this phone has drawn, so its pulse plays once.
const ui = { sel: null, seq: null, turnSeen: null, round: null, drawn: null, over: null };

function renderPhone(el, v, ctx) {
  useGameCss('stratego');
  const { send, players } = ctx;
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this battle on the main screen.</p>'; return; }
  const hex = (pid) => colorById(players[pid]?.color).hex;
  const oppName = esc(players[v.opp]?.name || 'Opponent');
  const L = v.last, B = L?.battle;

  if (ui.round !== v.round) { ui.round = v.round; ui.sel = null; }
  // Buzz: the game ending, a battle involving me (long if I lost a piece),
  // or my turn starting.
  const seq = L?.seq ?? 0;
  if (v.phase === 'over') {
    if (ui.over !== v.round) {
      if (ui.over !== null || ui.seq !== null) { vibrate(v.winner === v.me ? 60 : [90, 50, 180], { silent: true }); sound(v.winner === v.me ? 'win' : 'lose'); }
      ui.over = v.round;
    }
  } else if (ui.seq !== null && seq !== ui.seq && B && (B.attacker === v.me || B.defender === v.me)) {
    const iLost = losers(B).some((k) => (k === 'a' ? B.attacker : B.defender) === v.me);
    if (iLost) vibrate([90, 50, 180]);
    else { vibrate(60, { silent: true }); sound('card'); }
  } else if (ui.seq !== null && seq !== ui.seq && v.phase === 'play' && v.turn === v.me) {
    vibrate(40);
  }
  ui.seq = seq;

  if (v.phase === 'setup') return renderSetup(el, v, ctx);

  const myTurn = v.phase === 'play' && v.turn === v.me;
  const movable = new Set(v.moves.map((m) => m[0]));
  if (!myTurn || !movable.has(ui.sel)) ui.sel = null;
  const dests = new Set(v.moves.filter((m) => m[0] === ui.sel).map((m) => m[1]));
  // The last move's square pulses on the render that first shows it, not on
  // every redraw (taps, the other player's updates).
  const pulse = !!L && ui.drawn !== L.seq;
  if (L) ui.drawn = L.seq;

  const cellFn = (i) => {
    const p = v.board[i];
    const own = v.ranks[i];
    let cls = '', html = '';
    if (p) html = piece(hex(p.owner), own ?? p.rank, { cls: (p.owner === v.me ? 'mine' : 'foe') + (p.revealed ? ' rev' : ''), name: false });
    if (L && (L.from === i || L.to === i)) cls += L.to === i ? (B ? ` clash${pulse ? ' fresh' : ''}` : ' to') : ' from';
    if (myTurn && movable.has(i)) cls += ' can';
    if (ui.sel === i) cls += ' sel';
    if (dests.has(i)) cls += p ? ' dest hit' : ' dest';
    return { cls, html };
  };

  let head, foot;
  const sel = ui.sel != null ? NAMES[v.ranks[ui.sel]] : null;
  if (v.phase === 'over') {
    const won = v.winner === v.me;
    head = `<h2>${!v.winner ? 'Draw' : won ? 'Victory!' : 'Defeated'}</h2>
      <p class="muted">${v.reason === 'flag' ? (won ? `You captured ${oppName}'s Flag.` : `${oppName} captured your Flag.`)
        : v.reason === 'stuck' ? (won ? `${oppName} cannot move.` : v.winner ? 'You have no movable pieces left.' : 'Neither army can move.')
          : `${v.quiet_limit} moves without a battle.`} All ranks are revealed.</p>`;
    foot = '<button class="btn primary" data-a="rematch">Rematch</button>';
  } else if (myTurn) {
    head = `<h2>${sel ? `Move your ${sel}` : 'Your move'}</h2><p class="muted">${sel
      ? (v.ranks[ui.sel] === SCOUT ? 'Scouts run any distance in a straight line.' : 'Tap a highlighted square. A ring means attack.')
      : 'Tap one of your pieces.'}</p>`;
    foot = '<div class="pill">Your turn</div>';
  } else {
    head = `<h2>${oppName} is moving…</h2><p class="muted">Your ranks only. ${oppName}'s pieces stay blank.</p>`;
    foot = '<div class="pill">Look at the main screen</div>';
  }

  // The outcome of the last move that involved me stays until the next move.
  let duel = '';
  if (B && (B.attacker === v.me || B.defender === v.me)) {
    const mine = B.attacker === v.me ? 'a' : 'd', theirs = mine === 'a' ? 'd' : 'a';
    const lost = losers(B);
    const verdict = lost.length === 2 ? 'Both fell' : lost.includes(mine) ? 'You lost' : 'You won';
    const what = mine === 'a'
      ? `Your ${NAMES[B.a]} attacked a ${NAMES[B.d]}`
      : `A ${NAMES[B.a]} attacked your ${NAMES[B.d]}`;
    duel = `<div class="st-mini ${lost.length === 2 ? 'even' : lost.includes(mine) ? 'bad' : 'good'}">
      <span class="muted">${what}</span>
      ${piece(hex(v.me), B[mine], { name: false, cls: lost.includes(mine) ? 'out' : '' })}
      <span class="st-x">vs</span>
      ${piece(hex(v.opp), B[theirs], { name: false, cls: lost.includes(theirs) ? 'out' : '' })}
      <b>${verdict}</b></div><p class="st-why">${battleText(B)}</p>`;
  } else if (L && L.by === v.me && v.ranks[L.to] != null) {
    duel = `<div class="st-mini">
      <span class="muted">You moved your ${NAMES[v.ranks[L.to]]}</span>
      ${piece(hex(v.me), v.ranks[L.to], { name: false })}<b>No battle</b></div>`;
  }

  el = freshRoot(el);
  el.innerHTML = `<div class="st-phone">${head}${duel}
    ${board(cellFn, { flip: v.flip, cls: `phone ${myTurn ? 'live' : ''}` })}
    <div class="foot">${foot}</div></div>`;

  if (myTurn) {
    onTap(el, '.st-sq', (c) => {
      const i = +c.dataset.i;
      if (ui.sel != null && dests.has(i)) {
        send({ type: 'move', from: ui.sel, to: i });
        ui.sel = null;
        return;
      }
      ui.sel = movable.has(i) && ui.sel !== i ? i : null;
      renderPhone(el.parentNode, v, ctx);
    });
  }
  onTap(el, '[data-a="rematch"]', () => { ui.sel = null; send({ type: 'rematch' }); });
}

function renderSetup(el, v, ctx) {
  const { send, players } = ctx;
  const hex = (pid) => colorById(players[pid]?.color).hex;
  const zone = new Set(v.zone);
  if (v.ready || !zone.has(ui.sel)) ui.sel = null;

  const cellFn = (i) => {
    const p = v.board[i];
    if (!p) return {};
    const mine = p.owner === v.me;
    let cls = mine ? (v.ready ? '' : ' can') : '';
    if (ui.sel === i) cls += ' sel';
    else if (ui.sel != null && mine) cls += ' swap';
    return { cls, html: piece(hex(p.owner), mine ? v.ranks[i] : null, { cls: mine ? 'mine' : 'foe', name: false }) };
  };

  const sel = ui.sel != null ? NAMES[v.ranks[ui.sel]] : null;
  const help = v.ready ? `Waiting for ${esc(players[v.opp]?.name || 'your opponent')}…`
    : sel ? `${sel} picked — tap another piece to swap` : 'Tap two of your pieces to swap them';
  const legend = ARMY.map(([r, n]) => `<span class="st-leg" style="--pc:${hex(v.me)}"><i>${glyph(r)}</i>${NAMES[r]}${n > 1 ? ` ×${n}` : ''}</span>`).join('');

  el = freshRoot(el);
  el.innerHTML = `<div class="st-phone">
    <h2>${v.ready ? 'Army locked in' : 'Deploy your army'}</h2>
    <p class="muted">${help}</p>
    ${board(cellFn, { flip: v.flip, cls: `phone setup ${v.ready ? 'locked' : ''}` })}
    <div class="st-legend">${legend}</div>
    <div class="row"><button class="btn" data-a="shuffle" ${v.ready ? 'disabled' : ''}>Shuffle</button></div>
    <div class="foot"><button class="btn ${v.ready ? '' : 'primary'}" data-a="ready">${v.ready ? 'Change army' : 'Ready'}</button></div>
  </div>`;

  onTap(el, '.st-sq', (c) => {
    if (v.ready) return;
    const i = +c.dataset.i;
    if (!zone.has(i) || v.ranks[i] == null) return;
    if (ui.sel == null || ui.sel === i) { ui.sel = ui.sel === i ? null : i; renderSetup(el.parentNode, v, ctx); return; }
    send({ type: 'swap', a: ui.sel, b: i });
    ui.sel = null;
  });
  onTap(el, '[data-a]', (b) => {
    ui.sel = null;
    send({ type: b.dataset.a });
  });
}

export default {
  id: 'stratego',
  name: 'Stratego',
  blurb: 'Only your phone knows your ranks. Battles flip on the main screen.',
  players: [2, 2],
  renderTV,
  renderPhone,
};
