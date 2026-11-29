// Connect 4 renderers. The rules live in rust/games/connect-four (wasm).
// TV: the big upright board; discs drop in and bounce, popped columns slide
// down, and the winning four lights up with a line through it. Phone: the
// same board with a big column picker: tap a column to see where your disc
// lands, tap again (or the button) to drop it. The loser's phone buzzes.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const COLS = 7;
const ROWS = 6;
const idx = (r, c) => r * COLS + c;
const plural = (n, one, many = one + 's') => `${n} ${n === 1 ? one : many}`;

/** How long a disc dropped to row r takes to land and settle, in ms. */
const dropMs = (r) => 330 + 55 * r;
const BOUNCE_MS = 260;

const discColor = (players, pid) => colorById(players[pid]?.color).hex;

function disc(color, cls = '', style = '') {
  return `<i class="c4-disc ${cls}" style="--c:${color};${style}"></i>`;
}

/** Runs of four or more along one direction, as [from, to] cell pairs. */
function segments(line) {
  const set = new Set(line);
  const out = [];
  for (const [dr, dc] of [[0, 1], [1, 0], [1, 1], [1, -1]]) {
    for (const i of line) {
      const r = Math.floor(i / COLS), c = i % COLS;
      const pr = r - dr, pc = c - dc;
      if (pr >= 0 && pr < ROWS && pc >= 0 && pc < COLS && set.has(idx(pr, pc))) continue;
      let n = 1;
      const inside = (k) => r + dr * k < ROWS && c + dc * k >= 0 && c + dc * k < COLS;
      while (inside(n) && set.has(idx(r + dr * n, c + dc * n))) n++;
      if (n >= 4) out.push([[r, c], [r + dr * (n - 1), c + dc * (n - 1)]]);
    }
  }
  return out;
}

/**
 * The board. opts:
 *   anim     animate the last move (drop bounce, or the pop slide)
 *   ghost    { col, row, color } where a picked drop would land (phone)
 *   popsel   column whose bottom disc a picked pop would pull (phone)
 *   cols     Set of tappable columns (phone, your turn)
 *   pops     Set of columns you may pop (phone, your turn)
 *   sel      the picked column
 *   win      light up the winning line (after the drop when animated)
 */
function boardHtml(v, players, opts = {}) {
  const { anim, ghost, popsel, cols, pops, sel, cls = '' } = opts;
  const L = v.last;
  const color = (seat) => discColor(players, v.order[seat]);
  const line = new Set(v.line);
  const over = v.phase === 'over';
  const landed = anim && L ? (L.kind === 'drop' ? dropMs(L.row) : 520) : 0;
  const winDelay = anim ? landed + 120 : 0;
  let discs = '';
  for (let r = 0; r < ROWS; r++) {
    for (let c = 0; c < COLS; c++) {
      const s = v.board[idx(r, c)];
      if (s < 0) continue;
      let k = '';
      let st = `--r:${r};--col:${c};`;
      if (anim && L) {
        if (L.kind === 'drop' && L.col === c && L.row === r) {
          k += ' drop';
          st += `--fall:${r + 1.3};animation-duration:${dropMs(r) + BOUNCE_MS}ms;`;
        } else if (L.kind === 'pop' && L.col === c) {
          k += ' sink';
        }
      }
      if (L && L.col === c && L.row === r && L.kind === 'drop' && !over) k += ' last';
      if (over && v.winner) {
        if (line.has(idx(r, c))) k += ' win';
        else k += ' dim';
        st += `--wd:${winDelay}ms;`;
      }
      if (popsel === c && r === ROWS - 1) k += ' popsel';
      discs += disc(color(s), 'cell' + k, st);
    }
  }
  if (anim && L?.kind === 'pop') {
    // The popped disc slides out of the bottom.
    discs += disc(color(L.seat), 'cell out', `--r:${ROWS - 1};--col:${L.col};`);
  }
  if (ghost) discs += disc(ghost.color, 'cell ghost', `--r:${ghost.row};--col:${ghost.col};`);

  let svg = '';
  if (over && v.winner && v.line.length) {
    const segs = segments(v.line);
    const pt = ([r, c]) => [(c + 0.5) * 100, (r + 0.5) * 100];
    svg = `<svg class="c4-line" viewBox="0 0 ${COLS * 100} ${ROWS * 100}" preserveAspectRatio="none" style="--wd:${winDelay + 350}ms">
      ${segs.map(([a, b]) => { const [x1, y1] = pt(a), [x2, y2] = pt(b); return `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" pathLength="1"/>`; }).join('')}</svg>`;
  }

  let hits = '';
  if (cols) {
    hits = '<div class="c4-hits">' + Array.from({ length: COLS }, (_, c) =>
      `<button class="c4-hit ${cols.has(c) ? 'open' : ''} ${sel?.col === c && sel.kind === 'drop' ? 'sel' : ''}" data-col="${c}" ${cols.has(c) ? '' : 'disabled'} aria-label="Column ${c + 1}"></button>`).join('') + '</div>';
  }
  let popRow = '';
  if (pops) {
    popRow = '<div class="c4-pops">' + Array.from({ length: COLS }, (_, c) => pops.has(c)
      ? `<button class="c4-popbtn ${sel?.col === c && sel.kind === 'pop' ? 'sel' : ''}" data-pop="${c}" aria-label="Pop column ${c + 1}">⏏</button>`
      : '<span></span>').join('') + '</div>';
  }
  return `<div class="c4-board ${cls}">
    <div class="c4-inner">
      <div class="c4-back"></div>
      ${discs}
      <div class="c4-holes"></div>
      ${svg}
      ${hits}
    </div>
    <i class="c4-foot l"></i><i class="c4-foot r"></i>
  </div>${popRow}`;
}

function nameOf(players, pid) {
  return esc(players[pid]?.name || '?');
}

function botTag(v, players, pid) {
  if (!players[pid]?.bot) return '';
  const lv = v.levels?.[pid];
  return ` <span class="c4-bot" title="Bot">🤖${lv ? ` ${lv === 'easy' ? 'Easy' : 'Normal'}` : ''}</span>`;
}

function endText(v) {
  switch (v.end) {
    case 'four': return 'Four in a row';
    case 'full': return 'The board is full';
    case 'repeat': return 'Same position three times';
    case 'limit': return 'Move limit reached';
    default: return '';
  }
}

function optionsText(v, players) {
  const st = v.settings.starter === 'random' ? 'Random' : nameOf(players, v.settings.starter);
  return { starter: st, pop: v.settings.pop_out ? 'On' : 'Off' };
}

// -------------------------------------------------------------------- TV

let tvSeen = -1;
let tvSound = -1;

function renderTV(el, v, { players }) {
  useGameCss('connect-four');
  const L = v.last;
  const animate = !!L && L.seq !== tvSeen && L.seq === v.seq;
  tvSeen = v.seq;
  if (animate && tvSound !== L.seq) {
    tvSound = L.seq;
    const ms = L.kind === 'drop' ? dropMs(L.row) : 400;
    setTimeout(() => sound(v.winner ? 'win' : 'tick'), ms);
  }
  const over = v.phase === 'over';
  const setup = v.phase === 'setup';
  const opts = optionsText(v, players);

  let head;
  if (setup) {
    head = `<div class="c4-head"><span><b>${nameOf(players, v.host)}</b> is choosing the options…</span></div>`;
  } else if (over && v.winner) {
    const delay = animate ? dropMs(L?.row ?? 5) + 200 : 0;
    head = `<div class="c4-head win" style="--c:${discColor(players, v.winner)};animation-delay:${delay}ms">
      ${disc(discColor(players, v.winner))}<span><b>${nameOf(players, v.winner)}</b> wins!</span><small>${endText(v)}</small></div>`;
  } else if (over) {
    head = `<div class="c4-head draw"><span><b>Draw</b></span><small>${endText(v)}</small></div>`;
  } else {
    head = `<div class="c4-head" style="--c:${discColor(players, v.turn)}">${disc(discColor(players, v.turn), 'bob')}<span><b>${nameOf(players, v.turn)}</b> to move</span></div>`;
  }

  let veil = '';
  if (setup) {
    veil = `<div class="c4-veil"><h2>Connect 4</h2>
      <p>Drop discs, get four in a row: across, up or diagonally.</p>
      <div class="c4-optlist"><span>Starts: <b>${opts.starter}</b></span><span>Pop Out: <b>${opts.pop}</b></span></div></div>`;
  }

  const seats = v.order.map((pid) => {
    const turn = pid === v.turn;
    const won = over && v.winner === pid;
    return `<div class="c4-seat ${turn ? 'turn' : ''} ${won ? 'won' : ''}" style="--c:${discColor(players, pid)}">
      ${disc(discColor(players, pid))}
      <div class="who"><b>${nameOf(players, pid)}</b><small>${botTag(v, players, pid)}${turn ? ' To move' : won ? ' Winner' : v.first === pid && !over ? ' Started' : ''}</small></div>
      <span class="n" title="Games won">${v.wins[pid] || 0}</span>
    </div>`;
  }).join('');

  let lastMove = '<div class="c4-muted">No moves yet</div>';
  if (L) {
    const what = L.kind === 'drop' ? `dropped in column ${L.col + 1}` : `popped column ${L.col + 1}`;
    lastMove = `<div class="c4-last ${animate ? 'fresh' : ''}">${disc(discColor(players, L.by))}<div><b>${nameOf(players, L.by)}</b> ${what}</div></div>`;
  }

  let status;
  if (setup) status = `<div class="c4-status">Waiting for <b>${nameOf(players, v.host)}</b> to start</div>`;
  else if (over) status = `<div class="c4-status">Tap <b>Play again</b> on a phone</div>`;
  else status = `<div class="c4-status">${plural(42 - v.board.filter((x) => x >= 0).length, 'hole')} left · move ${v.moves + 1}</div>`;

  el.innerHTML = `<div class="c4-tv">
    <div class="c4-stage">
      ${head}
      <div class="c4-wrap">${boardHtml(v, players, { anim: animate, cls: 'tv' + (over ? ' over' : '') })}${veil}</div>
    </div>
    <aside class="c4-side">
      <div class="c4-lab">Players${v.round > 1 ? ` · game ${v.round}` : ''}</div>
      <div class="c4-seats">${seats}</div>
      ${v.draws ? `<div class="c4-muted">${plural(v.draws, 'draw')}</div>` : ''}
      <div class="c4-lab">Options</div>
      <div class="c4-chips"><span class="c4-chip">Starts: ${opts.starter}</span><span class="c4-chip ${v.settings.pop_out ? 'on' : ''}">Pop Out ${opts.pop.toLowerCase()}</span></div>
      <div class="c4-lab">Last move</div>
      ${lastMove}
      <div class="c4-push"></div>
      ${status}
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

const ui = { sel: null, seq: -1, anim: -1, turnSeen: -1, overSeen: -1 };

function renderPhone(el, v, ctx) {
  useGameCss('connect-four');
  const { send, players } = ctx;
  if (v.spectator) {
    el = freshRoot(el);
    el.innerHTML = `<div class="c4-phone"><h2>Watching</h2><p class="muted">This table is full. Follow the game on the main screen.</p>
      ${boardHtml(v, players, { cls: 'phone' })}</div>`;
    return;
  }
  if (v.phase === 'setup') return renderSetup(el, v, ctx);

  // New move or game: forget the pick, animate once, buzz once.
  const fresh = v.seq !== ui.seq;
  if (fresh) { ui.sel = null; ui.seq = v.seq; }
  const animate = fresh && !!v.last && v.last.seq === v.seq && ui.anim !== v.seq;
  if (animate) ui.anim = v.seq;
  if (v.my_turn && ui.turnSeen !== v.seq) { ui.turnSeen = v.seq; vibrate(40); }
  const over = v.phase === 'over';
  if (over && ui.overSeen !== v.seq) {
    ui.overSeen = v.seq;
    const ms = v.last ? (v.last.kind === 'drop' ? dropMs(v.last.row) : 400) : 0;
    if (v.winner === v.me) setTimeout(() => sound('win'), ms);
    else if (v.winner) setTimeout(() => { vibrate([250, 80, 250, 80, 500], { silent: true }); sound('lose'); }, ms);
  }

  const me = v.me;
  const myColor = discColor(players, me);
  const dropAt = new Map(v.drops.map((d) => [d.col, d.row]));
  const pops = new Set(v.pops);
  if (ui.sel && !(ui.sel.kind === 'drop' ? dropAt.has(ui.sel.col) : pops.has(ui.sel.col))) ui.sel = null;
  const sel = ui.sel;

  const chips = v.order.map((pid) => `<div class="c4-pchip ${pid === v.turn ? 'turn' : ''}" style="--c:${discColor(players, pid)}">
    ${disc(discColor(players, pid))}<span>${pid === me ? 'You' : nameOf(players, pid)}${pid === me ? '' : botTag(v, players, pid)}</span><b>${v.wins[pid] || 0}</b></div>`).join('');

  let head, sub, foot;
  if (over) {
    if (!v.winner) { head = 'Draw'; sub = `${endText(v)}. Nobody wins this one.`; }
    else if (v.winner === me) { head = 'You win!'; sub = `${endText(v)}. Look at the main screen.`; }
    else { head = `${nameOf(players, v.winner)} wins`; sub = `${endText(v)}. Better luck next game.`; }
    foot = `<button class="btn primary" data-a="rematch">Play again</button>
      ${v.is_host ? '<button class="btn" data-a="settings">Change options</button>' : ''}`;
  } else if (v.my_turn) {
    head = 'Your turn';
    sub = v.settings.pop_out
      ? 'Tap a column to drop, or ⏏ under one of your bottom discs to pop it.'
      : 'Tap a column to see where your disc lands.';
    if (sel?.kind === 'drop') foot = `<button class="btn primary" data-a="go">Drop in column ${sel.col + 1}</button>`;
    else if (sel?.kind === 'pop') foot = `<button class="btn primary" data-a="go">Pop out column ${sel.col + 1}</button>`;
    else foot = `<button class="btn primary" disabled>Pick a column</button>`;
  } else {
    head = `${nameOf(players, v.turn)} is thinking…`;
    const L = v.last;
    sub = L ? `${L.by === me ? 'You' : nameOf(players, L.by)} ${L.kind === 'drop' ? 'dropped in' : 'popped'} column ${L.col + 1}.` : 'Watch the main screen.';
    foot = `<div class="pill">Look at the main screen</div>`;
  }

  // The picker above the board: a big arrow per column; the picked one holds your disc.
  let picker = '';
  if (v.my_turn) {
    picker = `<div class="c4-picker">${Array.from({ length: COLS }, (_, c) => {
      const open = dropAt.has(c);
      const on = sel?.kind === 'drop' && sel.col === c;
      return `<button class="c4-arrow ${on ? 'on' : ''}" data-col="${c}" ${open ? '' : 'disabled'} aria-label="Column ${c + 1}">${on ? disc(myColor, 'hover') : '<span>▼</span>'}</button>`;
    }).join('')}</div>`;
  }

  const ghost = sel?.kind === 'drop' ? { col: sel.col, row: dropAt.get(sel.col), color: myColor } : null;
  el = freshRoot(el);
  el.innerHTML = `<div class="c4-phone" style="--me-disc:${myColor}">
    <div class="c4-pchips">${chips}</div>
    <h2>${head}</h2>
    <p class="muted c4-sub">${sub}</p>
    <div class="c4-pboard ${v.my_turn ? 'mine' : ''}">
      ${picker}
      ${boardHtml(v, players, {
        anim: animate, ghost, popsel: sel?.kind === 'pop' ? sel.col : null, sel,
        cols: v.my_turn ? new Set(dropAt.keys()) : null, pops: v.my_turn && v.settings.pop_out ? pops : null,
        cls: 'phone' + (over ? ' over' : ''),
      })}
    </div>
    <div class="c4-pfoot">${foot}</div>
  </div>`;

  const go = () => {
    if (!ui.sel) return;
    send({ type: ui.sel.kind, col: ui.sel.col });
    ui.sel = null;
  };
  const pick = (kind, col) => {
    if (ui.sel && ui.sel.kind === kind && ui.sel.col === col) return go();
    ui.sel = { kind, col };
    vibrate(12, { silent: true });
    sound('tick');
    renderPhone(el.parentNode, v, ctx);
  };
  if (v.my_turn) {
    onTap(el, '[data-col]', (b) => { if (!b.disabled) pick('drop', +b.dataset.col); });
    onTap(el, '[data-pop]', (b) => pick('pop', +b.dataset.pop));
  }
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'go') go();
    if (a === 'rematch') send({ type: 'rematch' });
    if (a === 'settings') send({ type: 'settings' });
  });
}

function seg(key, opts, cur, enabled) {
  return `<div class="c4-seg">${opts.map(([val, label]) => `<button class="${val === cur ? 'on' : ''}" data-k="${key}" data-v="${esc(val)}" ${enabled ? '' : 'disabled'}>${label}</button>`).join('')}</div>`;
}

function renderSetup(el, v, { send, players }) {
  const host = v.is_host;
  const hostName = nameOf(players, v.host);
  const S = v.settings;
  const who = [['random', 'Random'], ...v.order.map((pid) => [pid, pid === v.me ? 'You' : nameOf(players, pid)])];
  el = freshRoot(el);
  el.innerHTML = `<div class="c4-phone setup">
    <div class="c4-you">${disc(discColor(players, v.me))}<span>Your discs</span></div>
    <h2>${host ? 'Set up the game' : 'Connect 4'}</h2>
    <p class="muted c4-sub">${host ? 'Four in a row wins: across, up or diagonally.' : `${hostName} is choosing the options.`}</p>
    <div class="c4-opts">
      <label>Who starts</label>${seg('starter', who, S.starter, host)}
      <label>Pop Out</label>${seg('pop_out', [['false', 'Off'], ['true', 'On']], String(S.pop_out), host)}
      <p class="c4-note">${S.pop_out
        ? 'Pop Out: on your turn you may instead pull one of your own discs out of the bottom row. Everything above it drops down.'
        : 'Classic rules: drop one disc per turn. A full board is a draw.'}</p>
    </div>
    <div class="c4-pfoot">${host
      ? '<button class="btn primary" data-a="start">Start</button>'
      : `<div class="pill">${hostName} starts the game</div>`}</div>
  </div>`;
  if (!host) return;
  onTap(el, '[data-k]', (b) => {
    const k = b.dataset.k, raw = b.dataset.v;
    send({ type: 'config', [k]: k === 'pop_out' ? raw === 'true' : raw });
  });
  onTap(el, '[data-a="start"]', () => send({ type: 'start' }));
}

export default {
  id: 'connect-four',
  name: 'Connect 4',
  blurb: 'Drop your discs and line up four before they do.',
  players: [2, 2],
  renderTV,
  renderPhone,
};
