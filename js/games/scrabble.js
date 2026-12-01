// Scrabble renderers. The rules, the word list and the bots live in
// rust/games/scrabble (wasm).
// TV: the full board, scores, the bag and the last play, which lands letter
// by letter with its premium squares popping.
// Phone: your rack and a private, zoomable copy of the board. Tap a tile
// then a square (or a square then a tile, or drag), see the score live,
// then submit. Unknown words go to a vote on the other phones.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const N = 15;
const PREM = ['', 'DL', 'TL', 'DW', 'TW'];
const PREM_LONG = ['', 'Double letter', 'Triple letter', 'Double word', 'Triple word'];
const VALUES = { A: 1, B: 3, C: 3, D: 2, E: 1, F: 4, G: 2, H: 4, I: 1, J: 8, K: 5, L: 1, M: 3, N: 1, O: 1, P: 3, Q: 10, R: 1, S: 1, T: 1, U: 1, V: 4, W: 4, X: 8, Y: 4, Z: 10 };
const CENTRE = 7 * N + 7;

const cellAt = (v, k) => v.board[k];
const plural = (n, w) => `${n} ${w}${n === 1 ? '' : 's'}`;

/** One board tile: letter and value (a blank shows its letter, worth 0). */
function tileHtml(ch, cls = '') {
  const blank = ch >= 'a' && ch <= 'z';
  const L = ch.toUpperCase();
  return `<span class="sc-t ${blank ? 'blank' : ''} ${cls}"><b>${L}</b><sub>${blank ? '' : VALUES[L] ?? ''}</sub></span>`;
}

function premLabel(p, k) {
  if (k === CENTRE) return '<span class="sc-star">★</span>';
  return p ? `<span class="sc-pl">${PREM[p]}</span>` : '';
}

// -------------------------------------------------------------------- TV

let tv = { seq: -1, at: 0, moment: null };

function eventText(e, name) {
  const who = `<b>${name(e.by)}</b>`;
  switch (e.kind) {
    case 'play': return `${who} played <span class="sc-w">${esc(e.word)}</span> <span class="sc-pts">+${e.score}</span>${e.bingo ? ' <span class="sc-tag">Bingo</span>' : ''}${e.voted ? ' <span class="sc-tag soft">voted in</span>' : ''}`;
    case 'exchange': return `${who} swapped ${plural(e.count, 'tile')}`;
    case 'pass': return `${who} passed`;
    case 'rejected': return `${who}'s <span class="sc-w">${esc(e.word)}</span> was voted down`;
    default: return '';
  }
}

function renderTV(el, v, { players }) {
  useGameCss('scrabble');
  const name = (pid) => esc(players[pid]?.name || '?');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const bot = (pid) => (players[pid]?.bot ? ' <span class="sc-bot" title="Bot">🤖</span>' : '');

  const lastSeq = v.last?.seq ?? 0;
  if (tv.seq !== -1 && lastSeq !== tv.seq && v.last) {
    tv.at = Date.now();
    const L = v.last;
    tv.moment = L.eval.bingo ? 'bingo' : L.triple ? 'triple' : null;
    sound(tv.moment ? 'win' : 'card');
  }
  if (tv.seq !== -1 && v.phase === 'over' && tv.phase !== 'over') sound('win');
  tv.phase = v.phase;
  if (tv.seq === -1) tv.at = 0;
  tv.seq = lastSeq;
  const since = (Date.now() - tv.at) / 1000; // seconds since the last play landed
  const animating = v.last && since < 4;

  // Squares of the last play, in reading order, for the letter-by-letter landing.
  const lastCells = new Map();
  if (v.last) {
    [...v.last.eval.cells].sort((a, b) => a.r - b.r || a.c - b.c).forEach((c, i) => lastCells.set(c.r * N + c.c, i));
  }
  const pend = new Map();
  if (v.pending) for (const c of v.pending.eval.cells) pend.set(c.r * N + c.c, c.blank ? c.l.toLowerCase() : c.l);

  let cells = '';
  for (let k = 0; k < N * N; k++) {
    const p = +v.premiums[k];
    const ch = cellAt(v, k);
    let inner = '';
    let cls = `p${p}`;
    if (ch !== '.') {
      const li = lastCells.get(k);
      let tcls = '';
      let style = '';
      if (li !== undefined) {
        tcls = 'last';
        if (animating) {
          tcls += ' land' + (p ? ' popper' : '');
          style = ` style="--d:${(li * 0.22 - since).toFixed(2)}s"`;
        }
      }
      inner = `<span class="sc-cellwrap"${style}>${tileHtml(ch, tcls)}</span>`;
      cls += ' full';
    } else if (pend.has(k)) {
      inner = tileHtml(pend.get(k), 'pending');
      cls += ' full';
    } else {
      inner = premLabel(p, k);
    }
    cells += `<div class="sc-c ${cls}">${inner}</div>`;
  }

  const seats = v.players.map((p) => {
    const turn = v.phase === 'play' && p.pid === v.turn;
    const win = v.phase === 'over' && v.winners.includes(p.pid);
    const gained = animating && v.last.by === p.pid;
    return `<div class="sc-seat ${turn ? 'turn' : ''} ${win ? 'win' : ''}" style="--pc:${color(p.pid)}">
      <i></i><span class="nm">${name(p.pid)}${bot(p.pid)}</span>
      <span class="ct">${plural(p.tiles, 'tile')}</span>
      <b class="sc-score ${gained ? 'pop' : ''}" ${gained ? `style="animation-delay:${(-since).toFixed(2)}s"` : ''}>${p.score}</b></div>`;
  }).join('');

  let now;
  if (v.phase === 'vote' && v.pending) {
    const P = v.pending;
    const unknown = P.eval.words.filter((w) => !w.known).map((w) => esc(w.word)).join(', ');
    const votes = P.voters.map((pid) => {
      const x = P.votes[pid];
      return `<span class="sc-vote ${x === true ? 'yes' : x === false ? 'no' : ''}" style="--pc:${color(pid)}">${name(pid)} ${x === true ? '✓' : x === false ? '✗' : '…'}</span>`;
    }).join('');
    now = `<div class="sc-now vote"><small>Table vote</small>
      <div><b>${name(P.by)}</b> wants to play <span class="sc-w big">${unknown}</span></div>
      <div class="sc-muted">Not in the word list · ${P.eval.score} points if accepted</div>
      <div class="sc-votes">${votes}</div></div>`;
  } else if (v.phase === 'play') {
    now = `<div class="sc-now" style="--pc:${color(v.turn)}"><small>${v.board.includes('.') && v.board.replace(/\./g, '').length ? 'Now playing' : 'Opening move'}</small>
      <div><b>${name(v.turn)}</b> ${v.placing ? 'is placing tiles…' : 'is thinking…'}</div></div>`;
  } else {
    now = '';
  }

  let lastCard = '<div class="sc-lastcard empty">No words yet. The first one covers the ★.</div>';
  if (v.last) {
    const L = v.last;
    const words = L.eval.words.map((w, i) => `<span class="${i === 0 ? 'main' : ''}">${esc(w.word)} <em>${w.score}</em></span>`).join('');
    lastCard = `<div class="sc-lastcard ${animating ? 'fresh' : ''}" style="--pc:${color(L.by)};${animating ? `animation-delay:${(-since).toFixed(2)}s` : ''}">
      <small>${name(L.by)}${v.log.find((e) => e.seq === L.seq)?.voted ? ' · <span class="sc-tag soft">voted in</span>' : ''}</small>
      <div class="sc-lastrow"><span class="sc-w big">${esc(L.eval.words[0].word)}</span><b class="sc-total">+${L.eval.score}</b></div>
      ${L.eval.words.length > 1 || L.eval.bingo ? `<div class="sc-words">${words}${L.eval.bingo ? '<span class="bingo">Bingo <em>50</em></span>' : ''}</div>` : ''}
    </div>`;
  }

  const log = [...v.log].reverse().filter((e) => e.seq !== v.last?.seq).slice(0, 4).map((e) => `<li>${eventText(e, name)}</li>`).join('');

  let moment = '';
  if (animating && tv.moment && since < 3.8) {
    const L = v.last;
    const big = tv.moment === 'bingo' ? 'Bingo!' : 'Triple word!';
    moment = `<div class="sc-moment ${tv.moment}" style="--d:${(-since).toFixed(2)}s"><small>${name(L.by)} · ${esc(L.eval.words[0].word)}</small><b>${big}</b><span>+${L.eval.score}</span></div>`;
  }

  let over = '';
  if (v.phase === 'over' && v.end) {
    const E = v.end;
    const rows = [...v.players].sort((a, b) => b.score - a.score).map((p) => `<tr class="${v.winners.includes(p.pid) ? 'win' : ''}">
      <td><i style="background:${color(p.pid)}"></i>${name(p.pid)}</td><td>${E.left[p.pid]}</td>
      <td>${E.delta[p.pid] > 0 ? '+' : E.delta[p.pid] < 0 ? '−' : '±'}${Math.abs(E.delta[p.pid])}</td><td><b>${p.score}</b></td></tr>`).join('');
    const why = E.reason === 'out'
      ? `${name(E.out)} went out and collects the tiles left on the other racks`
      : 'Six scoreless turns in a row: every rack counts against its owner';
    over = `<div class="sc-over"><h2>${v.winners.map((w) => `<span style="color:${color(w)}">${name(w)}</span>`).join(' & ')} win${v.winners.length > 1 ? '' : 's'}!</h2>
      <p class="sc-muted">${why}.</p>
      <table><thead><tr><th></th><th>Left on rack</th><th>Final</th><th>Total</th></tr></thead><tbody>${rows}</tbody></table>
      <p class="sc-muted">Tap <b>Rematch</b> on a phone to play again</p></div>`;
  }

  el.innerHTML = `<div class="sc-tv" data-seq="${v.seq}">
    <div class="sc-boardwrap"><div class="sc-board tv">${cells}</div>${moment}${over}</div>
    <aside class="sc-side">
      ${now}
      <div class="sc-seats">${seats}</div>
      <div class="sc-cap">Last play</div>
      ${lastCard}
      ${log ? `<ol class="sc-log">${log}</ol>` : ''}
      <div class="sc-bagline"><span class="sc-bag"><b>${v.bag}</b> in the bag</span>${v.scoreless >= 3 && v.phase !== 'over' ? `<span class="sc-muted">${v.scoreless} of 6 scoreless turns</span>` : ''}</div>
    </aside>
  </div>`;
  fitLog(el.querySelector('.sc-log'));
}

/** Drops the oldest log lines that don't fit, so no line is ever cut in half
 * (again whenever the window shrinks, until the next redraw). */
const trimLog = (ol) => {
  while (ol.children.length > 1 && ol.scrollHeight > ol.clientHeight + 1) ol.lastElementChild.remove();
};
const logWatch = typeof ResizeObserver === 'function' ? new ResizeObserver((es) => es.forEach((e) => trimLog(e.target))) : null;
function fitLog(ol) {
  logWatch?.disconnect();
  if (!ol) return;
  trimLog(ol);
  logWatch?.observe(ol);
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = {
  key: null, order: [], placed: [], sel: null, square: null, zoom: false, exch: null, blankFor: null,
  sent: '[]', wasTurn: false, buzz: null, drag: null, args: null, lastJson: null,
};

const placeJson = (ps) => JSON.stringify(ps.map((p) => (p.l ? { i: p.i, r: p.r, c: p.c, l: p.l } : { i: p.i, r: p.r, c: p.c })));

function syncPreview(send) {
  const j = placeJson(ui.placed);
  if (j !== ui.sent) {
    ui.sent = j;
    send({ type: 'preview', tiles: JSON.parse(j) });
  }
}

function renderPhone(el, v, ctx) {
  useGameCss('scrabble');
  ui.args = [el, v, ctx];
  if (ui.drag) return; // redraw once the tile is dropped
  const { send, players } = ctx;
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this game on the main screen.</p>'; return; }
  const name = (pid) => esc(players[pid]?.name || '?');

  // Buzz: my turn starts, or my word was voted down.
  if (v.my_turn && !ui.wasTurn) vibrate(40);
  if (ui.buzz != null && v.buzz > ui.buzz) vibrate([120, 60, 120, 60, 220]);
  ui.wasTurn = v.my_turn;
  ui.buzz = v.buzz;
  // Your own word landing clicks once; the end of the game, once.
  const myLast = [...v.log].reverse().find((e) => e.by === v.me);
  if (ui.mySeq !== undefined && myLast && myLast.seq !== ui.mySeq && myLast.kind === 'play') sound('card');
  ui.mySeq = myLast?.seq ?? null;
  if (v.phase === 'over' && ui.over === false) sound(v.winners.includes(v.me) ? 'win' : 'lose');
  ui.over = v.phase === 'over';

  // A new rack (or a new game) drops the local layout.
  const key = `${v.round}|${v.rack.join('')}`;
  if (key !== ui.key) {
    ui.key = key;
    ui.order = v.rack.map((_, i) => i);
    ui.placed = [];
    ui.sel = null;
    ui.exch = null;
    ui.blankFor = null;
  }
  // Squares someone else just filled push my tiles back to the rack.
  ui.placed = ui.placed.filter((p) => v.board[p.r * N + p.c] === '.' && p.i < v.rack.length);
  if (v.phase === 'over') ui.placed = [];
  if (v.phase !== 'vote' || v.pending?.by !== v.me) syncPreview(send);

  el = freshRoot(el);
  const rerender = () => renderPhone(el.parentNode, v, ctx);

  if (v.phase === 'over') return renderOver(el, v, ctx, name);

  const me = v.players.find((p) => p.pid === v.me);
  const onBoard = new Map(ui.placed.map((p) => [p.r * N + p.c, p]));
  const usedIdx = new Set(ui.placed.map((p) => p.i));
  const pv = v.preview && placeJson(v.preview.tiles) === placeJson(ui.placed) ? v.preview : null;
  const iVoting = v.phase === 'vote' && v.pending;
  const mine = iVoting && v.pending.by === v.me;

  // ---- head
  let head;
  if (iVoting && v.can_vote) {
    const P = v.pending;
    const unknown = P.eval.words.filter((w) => !w.known).map((w) => esc(w.word)).join(', ');
    el.innerHTML = `<div class="sc-phone"><div class="sc-votecard">
      <small>Table vote</small>
      <h2><b>${name(P.by)}</b> plays</h2>
      <div class="sc-voteword">${P.eval.cells.length ? unknown : ''}</div>
      <p class="muted">Not in the word list. Is it a real word? ${P.eval.score} points if it stands.</p>
      <div class="sc-mini"><div class="sc-board phone">${voteCells(v)}</div></div>
      <div class="sc-voterow">
        <button class="btn sc-no" data-v="0">Reject</button>
        <button class="btn primary sc-yes" data-v="1">Accept</button>
      </div></div></div>`;
    onTap(el, '[data-v]', (b) => send({ type: 'vote', accept: b.dataset.v === '1' }));
    return;
  }
  if (iVoting) {
    head = mine
      ? `<h2>The table is voting…</h2><p class="muted">${esc(v.pending.eval.words.filter((w) => !w.known).map((w) => w.word).join(', '))} is not in the word list.</p>`
      : `<h2>Waiting for the vote…</h2><p class="muted">You voted ${v.my_vote ? 'accept' : 'reject'}.</p>`;
  } else if (v.my_turn) {
    head = `<h2>Your turn</h2>`;
  } else {
    head = `<h2>${name(v.turn)} is playing</h2><p class="muted">Plan ahead: lay tiles to try words.</p>`;
  }
  // What your last move did stays on your phone until your next one.
  if (!v.my_turn && !mine && myLast) {
    const t = myLast.kind === 'play'
      ? `You played <span class="sc-w">${esc(myLast.word)}</span> <span class="sc-pts">+${myLast.score}</span>${myLast.bingo ? ' <span class="sc-tag">Bingo</span>' : ''}${myLast.voted ? ' <span class="sc-tag soft">voted in</span>' : ''}`
      : myLast.kind === 'rejected' ? `<span class="sc-w">${esc(myLast.word)}</span> was voted down: your tiles are back`
        : myLast.kind === 'exchange' ? `You swapped ${plural(myLast.count, 'tile')}` : 'You passed';
    head += `<div class="sc-mine">${t}</div>`;
  }

  // ---- preview line
  let prev = '';
  if (ui.exch) {
    prev = `<div class="sc-prev"><span class="muted">Tap the tiles to swap · ${ui.exch.size} picked</span></div>`;
  } else if (ui.placed.length) {
    if (!pv) prev = '<div class="sc-prev"><span class="muted">Scoring…</span></div>';
    else if (pv.error) prev = `<div class="sc-prev bad">${esc(pv.error)}</div>`;
    else {
      const E = pv.eval;
      const extra = E.words.slice(1).map((w) => `<span class="${w.known ? '' : 'sc-unkw'}">${esc(w.word)} ${w.score}</span>`).join('');
      const unk = E.words.some((w) => !w.known);
      prev = `<div class="sc-prev ok">
        <span class="sc-pw ${E.words[0].known ? '' : 'sc-unkw'}">${esc(E.words[0].word)}</span><b>${E.score}</b>
        ${extra || E.bingo ? `<span class="sc-px">${extra}${E.bingo ? '<span class="bingo">Bingo +50</span>' : ''}</span>` : ''}
        ${unk ? '<span class="sc-unk">Not in the word list: the table will vote</span>' : ''}</div>`;
    }
  } else if (v.my_turn) {
    prev = `<div class="sc-prev"><span class="muted">${v.board.replace(/\./g, '').length ? 'Tap a tile, then a square (or drag it)' : 'Start on the ★ in the middle'}</span></div>`;
  }

  // ---- board
  const sq = ui.square;
  let cells = '';
  for (let k = 0; k < N * N; k++) {
    const p = +v.premiums[k];
    const ch = v.board[k];
    const mineHere = onBoard.get(k);
    let cls = `p${p}`;
    let inner;
    if (ch !== '.') {
      const last = v.last?.eval.cells.some((c) => c.r * N + c.c === k);
      inner = tileHtml(ch, last ? 'last' : '');
      cls += ' full';
    } else if (mineHere) {
      const L = v.rack[mineHere.i] === '?' ? (mineHere.l || '?').toLowerCase() : v.rack[mineHere.i];
      inner = tileHtml(L, 'mine');
      cls += ' full placed';
    } else {
      inner = premLabel(p, k);
      if (sq === k) cls += ' sq';
    }
    cells += `<div class="sc-c ${cls}" data-k="${k}">${inner}</div>`;
  }

  // ---- rack
  const rack = ui.order.map((i) => {
    if (usedIdx.has(i)) return '<span class="sc-rslot"></span>';
    const t = v.rack[i];
    const cls = [ui.sel === i ? 'sel' : '', ui.exch?.has(i) ? 'swap' : '', t === '?' ? 'blank' : ''].join(' ');
    return `<button class="sc-rt ${cls}" data-i="${i}" aria-label="${t === '?' ? 'Blank' : t}">
      <b>${t === '?' ? '' : t}</b><sub>${t === '?' ? '' : v.values[i]}</sub></button>`;
  }).join('');

  // ---- buttons
  let foot;
  if (ui.exch) {
    foot = `<button class="btn" data-a="exch-cancel">Cancel</button>
      <button class="btn primary" data-a="exch-go" ${ui.exch.size ? '' : 'disabled'}>Swap ${ui.exch.size || ''}</button>`;
  } else {
    const ok = v.my_turn && pv?.eval;
    const label = ok ? `Submit ${pv.eval.score}` : 'Submit';
    foot = `<button class="btn" data-a="${ui.placed.length ? 'recall' : 'shuffle'}">${ui.placed.length ? 'Recall' : 'Shuffle'}</button>
      <button class="btn primary sc-submit" data-a="play" ${ok ? '' : 'disabled'}>${label}</button>`;
  }
  const extra = v.my_turn && !ui.exch
    ? `<div class="sc-extra">
        <button class="link" data-a="exch" ${v.can_exchange ? '' : 'disabled'}>${v.can_exchange ? 'Exchange tiles' : 'Exchange (bag under 7)'}</button>
        <button class="link" data-a="pass">Pass</button>
      </div>`
    : '';

  const chips = v.players.map((p) => `<span class="${p.pid === v.turn && v.phase === 'play' ? 'turn' : ''}" style="--pc:${colorById(players[p.pid]?.color).hex}"><i></i>${p.pid === v.me ? 'You' : name(p.pid)} <b>${p.score}</b></span>`).join('');

  let picker = '';
  if (ui.blankFor) {
    picker = `<div class="sc-picker"><div class="sc-pickcard"><h3>Blank tile: which letter?</h3>
      <div class="sc-letters">${'ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split('').map((L) => `<button data-l="${L}">${L}</button>`).join('')}</div>
      <button class="btn" data-a="blank-cancel">Cancel</button></div></div>`;
  }

  el.innerHTML = `<div class="sc-phone">
    <div class="sc-head">${head}</div>
    <div class="sc-chips">${chips}<span class="bag">${v.bag} in bag</span></div>
    <div class="sc-mini ${ui.zoom ? 'zoom' : ''}"><div class="sc-board phone">${cells}</div></div>
    <div class="sc-zoomrow"><button class="link" data-a="zoom">${ui.zoom ? '− Whole board' : '+ Zoom in'}</button>${me ? `<span class="muted">Score ${me.score}</span>` : ''}</div>
    ${prev}
    <div class="sc-rack">${rack}</div>
    <div class="sc-foot">${foot}</div>
    ${extra}
    ${picker}
  </div>`;

  // Keep the zoomed view near the action.
  if (ui.zoom) {
    const mini = el.querySelector('.sc-mini');
    const focus = ui.placed[ui.placed.length - 1] || v.last?.eval.cells[0] || { r: 7, c: 7 };
    const cell = mini.querySelector(`[data-k="${focus.r * N + focus.c}"]`);
    if (ui.scroll) { mini.scrollLeft = ui.scroll[0]; mini.scrollTop = ui.scroll[1]; } else if (cell) {
      requestAnimationFrame(() => {
        mini.scrollLeft = cell.offsetLeft - mini.clientWidth / 2;
        mini.scrollTop = cell.offsetTop - mini.clientHeight / 2;
      });
    }
    mini.addEventListener('scroll', () => { ui.scroll = [mini.scrollLeft, mini.scrollTop]; }, { passive: true });
  }

  const canLay = !iVoting;
  const placeAt = (i, k) => {
    if (!canLay || v.board[k] !== '.' || onBoard.has(k)) return;
    if (v.rack[i] === '?') { ui.blankFor = { i, k }; ui.sel = null; ui.square = null; rerender(); return; }
    ui.placed.push({ i, r: Math.floor(k / N), c: k % N });
    ui.sel = null;
    ui.square = null;
    syncPreview(send);
    rerender();
  };

  onTap(el, '.sc-c', (c) => {
    if (ui.exch || !canLay) return;
    const k = +c.dataset.k;
    if (onBoard.has(k)) { // take my tile back
      ui.placed = ui.placed.filter((p) => p.r * N + p.c !== k);
      syncPreview(send);
      rerender();
      return;
    }
    if (v.board[k] !== '.') return;
    if (ui.sel != null) { placeAt(ui.sel, k); return; }
    ui.square = ui.square === k ? null : k;
    rerender();
  });
  onTap(el, '.sc-rt', (b) => {
    const i = +b.dataset.i;
    if (ui.exch) {
      if (ui.exch.has(i)) ui.exch.delete(i); else ui.exch.add(i);
      rerender();
      return;
    }
    if (ui.dragged) { ui.dragged = false; return; }
    if (ui.square != null) { placeAt(i, ui.square); return; }
    ui.sel = ui.sel === i ? null : i;
    rerender();
  });
  onTap(el, '[data-l]', (b) => {
    const { i, k } = ui.blankFor;
    ui.blankFor = null;
    ui.placed.push({ i, r: Math.floor(k / N), c: k % N, l: b.dataset.l });
    syncPreview(send);
    rerender();
  });
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'zoom') { ui.zoom = !ui.zoom; ui.scroll = null; rerender(); }
    if (a === 'shuffle') {
      for (let j = ui.order.length - 1; j > 0; j--) { const x = Math.floor(Math.random() * (j + 1)); [ui.order[j], ui.order[x]] = [ui.order[x], ui.order[j]]; }
      ui.sel = null;
      rerender();
    }
    if (a === 'recall') { ui.placed = []; ui.sel = null; syncPreview(send); rerender(); }
    if (a === 'play' && pv?.eval) send({ type: 'play', tiles: JSON.parse(placeJson(ui.placed)) });
    if (a === 'exch') { ui.placed = []; ui.sel = null; ui.exch = new Set(); syncPreview(send); rerender(); }
    if (a === 'exch-cancel') { ui.exch = null; rerender(); }
    if (a === 'exch-go' && ui.exch?.size) { send({ type: 'exchange', idx: [...ui.exch] }); ui.exch = null; }
    if (a === 'pass') { ui.placed = []; syncPreview(send); send({ type: 'pass' }); }
    if (a === 'blank-cancel') { ui.blankFor = null; rerender(); }
  });

  if (canLay && !ui.exch) bindDrag(el, placeAt, rerender);
}

/** The board with a play waiting for the vote marked. */
function voteCells(v) {
  const pend = new Map(v.pending.eval.cells.map((c) => [c.r * N + c.c, c.blank ? c.l.toLowerCase() : c.l]));
  let h = '';
  for (let k = 0; k < N * N; k++) {
    const p = +v.premiums[k];
    const ch = v.board[k];
    const inner = ch !== '.' ? tileHtml(ch) : pend.has(k) ? tileHtml(pend.get(k), 'last') : premLabel(p, k);
    h += `<div class="sc-c p${p}">${inner}</div>`;
  }
  return h;
}

/** Drag a rack tile onto the board with a finger (or a mouse). */
function bindDrag(el, placeAt) {
  el.querySelectorAll('.sc-rt').forEach((b) => {
    b.addEventListener('pointerdown', (e) => {
      const i = +b.dataset.i;
      const start = { x: e.clientX, y: e.clientY };
      let ghost = null;
      const move = (ev) => {
        if (!ghost && Math.hypot(ev.clientX - start.x, ev.clientY - start.y) < 8) return;
        if (!ghost) {
          ui.drag = true;
          ghost = b.cloneNode(true);
          ghost.classList.add('sc-ghost');
          document.body.append(ghost);
          b.classList.add('lifted');
        }
        ghost.style.left = `${ev.clientX}px`;
        ghost.style.top = `${ev.clientY}px`;
        ev.preventDefault();
      };
      const up = (ev) => {
        document.removeEventListener('pointermove', move);
        document.removeEventListener('pointerup', up);
        document.removeEventListener('pointercancel', up);
        if (!ghost) return;
        ghost.remove();
        ui.drag = false;
        ui.dragged = true;
        setTimeout(() => { ui.dragged = false; }, 0);
        const target = document.elementFromPoint(ev.clientX, ev.clientY)?.closest('.sc-c');
        if (target && el.contains(target)) placeAt(i, +target.dataset.k);
        else if (ui.args) renderPhone(...ui.args);
      };
      document.addEventListener('pointermove', move, { passive: false });
      document.addEventListener('pointerup', up);
      document.addEventListener('pointercancel', up);
    });
  });
}

function renderOver(el, v, { send }, name) {
  const E = v.end;
  const won = v.winners.includes(v.me);
  const rows = [...v.players].sort((a, b) => b.score - a.score).map((p) => `<li class="${p.pid === v.me ? 'me' : ''}">
    <span>${p.pid === v.me ? 'You' : name(p.pid)}</span><span class="muted">${E.delta[p.pid] > 0 ? '+' : E.delta[p.pid] < 0 ? '−' : '±'}${Math.abs(E.delta[p.pid])}</span><b>${p.score}</b></li>`).join('');
  el.innerHTML = `<div class="sc-phone sc-end">
    <h2>${won ? (v.winners.length > 1 ? 'A shared win!' : 'You win!') : `${v.winners.map(name).join(' & ')} win${v.winners.length > 1 ? '' : 's'}`}</h2>
    <p class="muted">${E.reason === 'out' ? `${E.out === v.me ? 'You' : name(E.out)} went out.` : 'Six scoreless turns ended the game.'}</p>
    <ol class="sc-final">${rows}</ol>
    <div class="sc-foot"><button class="btn primary" data-a="rematch">Rematch</button></div>
  </div>`;
  onTap(el, '[data-a]', () => send({ type: 'rematch' }));
}

export default {
  id: 'scrabble',
  name: 'Scrabble',
  blurb: 'Lay words on your phone, watch them land on the main screen. Unknown words go to a table vote.',
  players: [2, 4],
  botDelay: 1400,
  renderTV,
  renderPhone,
};
