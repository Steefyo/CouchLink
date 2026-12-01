// Game Show renderers. The rules live in rust/games/game-show (wasm).
// TV: the studio board, the clue big with its four options, a flash in the
// buzz winner's colour, the answer once it is revealed, and a podium per
// contestant with score and buzz order.
// Phone: the board to pick from when you are in control, a giant BUZZ
// button, then your answer pad; private wagers and the secret final answer.
// Before the first clue any phone can paste its own board ("Your own clues",
// kept in localStorage); the main screen only shows whose and how many.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';
import { packToggles, bindPackToggles, packChips } from '../packs.js';

const L = ['A', 'B', 'C', 'D'];
const fmt = (n) => (n < 0 ? '−' : '') + Math.abs(n).toLocaleString('en-US');
const signed = (n) => (n < 0 ? '−' : '+') + Math.abs(n).toLocaleString('en-US');
const list = (xs) => xs.length <= 1 ? xs.join('') : `${xs.slice(0, -1).join(', ')} and ${xs[xs.length - 1]}`;
const ORD = ['1st', '2nd', '3rd', '4th', '5th', '6th', '7th', '8th'];
const plural = (n, w) => `${n} ${w}${n === 1 ? '' : 's'}`;

// ------------------------------------------------------- your own clues
//
// Mirrors rust/games/game-show/src/custom.rs for the live preview; the
// rules check the pasted text again and have the last word.

const ROWS = 5;
const MAX_TEXT = 50000;
const MAX_CLUES = 500;
const MAX_CAT = 40;
const MAX_Q = 200;
const MAX_ANSWER = 40;
export const MIN_MINE = 2;
const STORE = 'couchlink.game-show.custom';

const len = (x) => [...x].length;
const clean = (x) => x.trim().split(/\s+/).filter(Boolean).join(' ');

function clueOf(f) {
  if (f.some((x) => !x)) return 'a field is empty';
  if (len(f[0]) > MAX_Q) return 'the question is too long';
  if (f.slice(1).some((x) => len(x) > MAX_ANSWER)) return 'an answer is too long';
  if (new Set(f.slice(1).map((x) => x.toLowerCase())).size !== f.length - 1) return 'the answers must all differ';
  return { q: f[0], a: f[1], w: f.slice(2) };
}

/** { cats: [{ name, clues }], finals: [{ cat, clue }], skipped: [reason] } */
export function parseBoard(text) {
  const t = [...String(text || '')].slice(0, MAX_TEXT).join('');
  const out = { cats: [], finals: [], skipped: [] };
  const cats = [];
  let kept = 0;
  t.split(/\r?\n/).forEach((raw, n) => {
    const line = raw.trim();
    if (!line || line.startsWith('#')) return;
    const skip = (why) => out.skipped.push(`Line ${n + 1}: ${why}`);
    const f = line.split('|').map(clean);
    const fin = f[0].toLowerCase() === 'final';
    const body = fin ? f.slice(1) : f;
    if (body.length < 5 || body.length > 6) return skip(fin ? 'needs Final | Category | Question | right | 2 or 3 wrong' : 'needs Category | Question | right | 2 or 3 wrong');
    if (kept >= MAX_CLUES) return skip('over the 500-clue limit');
    const cat = body[0];
    if (!cat) return skip('the category is empty');
    if (len(cat) > MAX_CAT) return skip('the category name is too long');
    const c = clueOf(body.slice(1));
    if (typeof c === 'string') return skip(c);
    if (fin) {
      if (out.finals.some((x) => x.clue.q.toLowerCase() === c.q.toLowerCase())) return skip('the same final clue twice');
      out.finals.push({ cat, clue: c });
      kept++;
      return;
    }
    let oc = cats.find((x) => x.key === cat.toLowerCase());
    if (!oc) { oc = { key: cat.toLowerCase(), name: cat, clues: [] }; cats.push(oc); }
    if (oc.clues.length >= ROWS) return skip(`${oc.name} already has ${ROWS} clues`);
    if (oc.clues.some((x) => x.q.toLowerCase() === c.q.toLowerCase())) return skip('the same clue twice');
    oc.clues.push(c);
    kept++;
  });
  for (const c of cats) {
    if (c.clues.length === ROWS) out.cats.push({ name: c.name, clues: c.clues });
    else out.skipped.push(`${c.name}: ${c.clues.length} of ${ROWS} clues, so it is left out`);
  }
  return out;
}

const enough = (mode, p) => mode === 'builtin' || (mode === 'mine' ? p.cats.length >= MIN_MINE : p.cats.length > 0 || p.finals.length > 0);

const loadOwn = () => {
  try { return JSON.parse(localStorage.getItem(STORE) || 'null') || {}; } catch { return {}; }
};
const saveOwn = (text, mode) => {
  try { localStorage.setItem(STORE, JSON.stringify({ text, mode })); } catch { /* private mode */ }
};

const catsN = (n) => `${n} ${n === 1 ? 'category' : 'categories'}`;

/** "Built-in clues", "Ann's clues · 6 categories, 30 clues + final" or
 *  "Mix · Ann's 2 categories + built-in". `whose(pid)` is "Ann's" or "Your". */
function listLine(list, whose) {
  const by = list.by ? whose(list.by) : 'Own';
  const fin = list.finals ? `${list.finals === 1 ? 'final' : `${list.finals} finals`}` : '';
  const what = [list.cats ? `${catsN(list.cats)}, ${list.clues} clues` : '', fin].filter(Boolean).join(' + ');
  if (list.mode === 'mine') return `<b>${by} clues</b> · ${what}`;
  if (list.mode === 'mix') return `<b>Mix</b> · ${by.toLowerCase() === 'own' ? '' : `${by} `}${what} + built-in`;
  return '<b>Built-in clues</b>';
}

// ------------------------------------------------------------- timing
//
// The main screen redraws on every update (bots tick about once a second), so each
// animation is keyed to the moment its event was first seen and resumes
// with a negative delay instead of restarting.

function since(store, key) {
  if (store.key !== key) {
    // The first thing a freshly loaded screen sees is old news.
    store.at = store.key === undefined ? performance.now() - 1e6 : performance.now();
    store.key = key;
  }
  return (performance.now() - store.at) / 1000;
}

/** True the first time key shows up, except on a freshly loaded screen. */
function once(store, key) {
  if (store.key === key) return false;
  const first = store.key === undefined;
  store.key = key;
  return !first;
}

const REVEAL_S = 4.5; // how long the main screen shows a closed clue's answer
const FLASH_S = 2.2;

// -------------------------------------------------------------------- TV

const tv = { flash: {}, reveal: {}, open: {}, fin: {}, card: {}, timer: 0, s: { buzz: {}, reveal: {}, clue: {}, over: {}, fin: {} } };

function renderTV(el, v, ctx) {
  useGameCss('game-show');
  clearTimeout(tv.timer);
  const { players } = ctx;
  const name = (pid) => esc(players[pid]?.name || '?');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const bot = (pid) => (players[pid]?.bot ? '<span class="gs-bot" title="Bot">🤖</span>' : '');
  const later = (s) => { tv.timer = setTimeout(() => { if (el.isConnected) renderTV(el, v, ctx); }, s * 1000 + 60); };

  const C = v.clue;
  const tFlash = since(tv.flash, `${v.game}:${v.buzz_seq}`);
  const tReveal = since(tv.reveal, v.last ? `${v.game}:${v.last.seq}` : '');
  const tOpen = since(tv.open, C ? `${v.game}:${C.seq}:${C.struck.length}:${v.phase}` : '');
  const showReveal = (v.phase === 'pick' || v.phase === 'final_wager') && v.last && tReveal < REVEAL_S;
  if (showReveal) later(REVEAL_S - tReveal);
  const flashing = v.phase === 'answer' && C && !C.jackpot && tFlash < FLASH_S;
  const d = (t) => `animation-delay:${(-t).toFixed(2)}s`;
  // --t: how long a card has been up; its children's entrances add to it.
  const dv = (t) => `--t:${(-t).toFixed(2)}s`;
  const tCard = since(tv.card, `${v.game}:${v.phase.startsWith('final') ? v.phase : C ? C.seq : ''}`);

  // The main screen's big moments, once each.
  if (once(tv.s.buzz, `${v.game}:${v.buzz_seq}`) && v.phase === 'answer' && C && !C.jackpot) sound('alert');
  if (once(tv.s.reveal, v.last ? `${v.game}:${v.last.seq}` : '') && v.last) sound(v.last.how === 'right' ? 'win' : 'lose');
  if (once(tv.s.clue, C ? `${v.game}:${C.seq}` : '') && C) sound(C.jackpot ? 'win' : 'card');
  if (once(tv.s.fin, v.phase.startsWith('final') ? `${v.game}:${v.phase}` : '') && v.phase === 'final_wager') sound('card');
  if (once(tv.s.over, `${v.game}:${v.phase === 'over'}`) && v.phase === 'over') sound('win');

  // ---- the board
  const board = () => {
    const heads = v.board.map((c) => `<div class="gs-cat"><span>${esc(c.name)}</span></div>`).join('');
    const cells = [];
    for (let r = 0; r < 5; r++) {
      for (let c = 0; c < v.board.length; c++) {
        const cell = v.board[c].cells[r];
        cells.push(cell.used ? '<div class="gs-tile used"></div>' : `<div class="gs-tile"><b>${cell.value}</b></div>`);
      }
    }
    return `<div class="gs-board" style="--gs-cols:${v.board.length}"><div class="gs-heads">${heads}</div><div class="gs-grid">${cells.join('')}</div></div>`;
  };

  const opts = (o, { right = null, struck = [], picks = null } = {}) => `<div class="gs-opts n${o.length}">${o.map((text, i) => {
    const st = struck.find((s) => s.pick === i);
    const cls = right === i ? 'right' : st ? 'struck' : right !== null ? 'dim' : '';
    const who = st ? `<em class="gs-who" style="--pc:${color(st.pid)}">${name(st.pid)}</em>` : '';
    const pk = picks ? picks.filter((p) => p.pick === i).map((p) => `<i class="gs-pdot" style="--pc:${color(p.pid)}" title="${name(p.pid)}"></i>`).join('') : '';
    return `<div class="gs-opt ${cls}" ${st && right !== i ? `style="${d(right === null ? tOpen : tReveal)}"` : ''}><span class="gs-l">${L[i]}</span><span class="gs-ot">${esc(text)}</span>${who}${pk ? `<span class="gs-picks">${pk}</span>` : ''}</div>`;
  }).join('')}</div>`;

  // ---- the stage
  let stage, status;
  const ctrl = v.control;
  if (v.phase === 'over' && v.result) {
    const R = v.result;
    const rows = R.rows.slice().sort((a, b) => b.after - a.after);
    const tFin = since(tv.fin, `${v.game}:over`);
    const steps = rows.map((r, k) => {
      const pick = r.pick == null ? '<span class="gs-none">No answer</span>' : `<span class="gs-l sm">${L[r.pick]}</span> ${esc(R.opts[r.pick])}`;
      const win = v.winners.includes(r.pid);
      return `<div class="gs-frow ${r.right ? 'ok' : 'no'} ${win ? 'win' : ''}" style="--pc:${color(r.pid)}; ${d(tFin - 0.6 - k * 0.45)}">
        <span class="gs-fname"><i class="gs-dot"></i>${name(r.pid)}${bot(r.pid)}</span>
        <span class="gs-fpick">${pick}</span>
        <span class="gs-fwager">${r.right ? signed(r.wager) : signed(-r.wager)}</span>
        <span class="gs-fscore">${fmt(r.after)}</span>
      </div>`;
    }).join('');
    const names = v.winners.map(name);
    stage = `<div class="gs-card final over" style="${dv(tFin)}">
      <div class="gs-kicker">Final clue · ${esc(R.cat)}</div>
      <div class="gs-q sm">${esc(R.text)}</div>
      <div class="gs-answer" style="${d(tFin)}">${esc(R.answer)}</div>
      <div class="gs-frows">${steps}</div>
      <div class="gs-winner" style="${d(tFin - 0.8 - rows.length * 0.45)}">${names.length > 1 ? `${list(names)} share the win!` : `${names[0]} wins the show!`}</div>
    </div>`;
    status = 'Game over · Rematch from a phone';
  } else if (showReveal) {
    const R = v.last;
    let head;
    if (R.how === 'right') head = `<b style="color:${color(R.by)}">${name(R.by)}</b> got it! <span class="gs-plus">${signed(R.wager ?? R.value)}</span>`;
    else if (R.how === 'wrong') head = 'Not this time — the wager is lost';
    else if (R.how === 'skipped') head = 'Skipped';
    else head = R.struck.length ? 'Nobody got it' : 'Nobody knew';
    stage = `<div class="gs-card reveal" style="${dv(tReveal)}">
      <div class="gs-kicker">${esc(R.cat)} · ${R.jackpot ? `Jackpot${R.wager != null ? ` · ${fmt(R.wager)}` : ''}` : R.value}</div>
      <div class="gs-q sm">${esc(R.text)}</div>
      ${opts(R.opts, { right: R.correct, struck: R.struck })}
      <div class="gs-verdict">${head}</div>
    </div>`;
    status = !R.round_over ? `${name(ctrl)} picks next` : v.phase === 'pick' ? 'Board cleared! Round two: double values' : 'Board cleared! The final clue is next';
  } else if (v.phase === 'final_wager' || v.phase === 'final_answer') {
    const F = v.fin;
    const done = v.phase === 'final_wager' ? F.wagered : F.answered;
    const waiting = v.order.filter((p) => !done.includes(p)).map(name);
    stage = `<div class="gs-card final" style="${dv(tCard)}">
      <div class="gs-kicker">Final clue</div>
      ${v.phase === 'final_wager'
        ? `<div class="gs-fcat">${esc(F.cat)}</div><div class="gs-sub">Everyone wagers on their phone, in secret</div>`
        : `<div class="gs-kicker cat">${esc(F.cat)}</div><div class="gs-q">${esc(F.text)}</div>${opts(F.opts)}`}
    </div>`;
    status = waiting.length ? `Waiting for ${list(waiting)}` : 'All in…';
  } else if (v.phase === 'pick') {
    stage = board();
    status = `<span class="gs-ctl" style="--pc:${color(ctrl)}">${name(ctrl)}</span> picks a clue${v.round === 2 ? ' · Round two, double values' : ''}${v.can_custom ? ` · ${v.rounds === 2 ? 'Two rounds' : 'One round'} + final` : ''}`;
    if (v.can_custom) {
      const ed = v.editing.map(name);
      const note = ed.length ? `${list(ed)} ${ed.length > 1 ? 'are' : 'is'} adding their own clues…` : 'Bring your own: <b>Your own clues</b> on any phone';
      stage = `<div class="gs-setup">${stage}<div class="gs-listbar"><span class="gs-listinfo">${listLine(v.list, (p) => `${name(p)}'s`)}${v.list.mode === 'mine' ? '' : ` ${packChips(v.packs)}`}</span><span class="gs-listnote">${note}</span></div></div>`;
    }
  } else if (v.phase === 'wager') {
    stage = `<div class="gs-card jackpot" style="${dv(tCard)}">
      <div class="gs-kicker">${esc(C.cat)} · ${C.value}</div>
      <div class="gs-jp">Jackpot!</div>
      <div class="gs-sub"><b style="color:${color(ctrl)}">${name(ctrl)}</b> wagers on their phone, then answers alone</div>
    </div>`;
    status = `${name(ctrl)} found the Jackpot`;
  } else {
    // buzz / answer
    const who = C.answerer;
    let line;
    if (v.phase === 'buzz') line = `<div class="gs-open ${C.struck.length ? 'again' : ''}">${C.struck.length ? 'Buzzers open again!' : 'Buzzers open!'}</div>`;
    else if (C.jackpot) line = `<div class="gs-line"><b style="color:${color(who)}">${name(who)}</b> answers for ${fmt(C.wager)}…</div>`;
    else line = `<div class="gs-line"><b style="color:${color(who)}">${name(who)}</b> buzzed first. Answering…</div>`;
    stage = `<div class="gs-card ${C.jackpot ? 'jp' : ''}" style="${dv(tCard)}">
      <div class="gs-kicker">${esc(C.cat)} · ${C.jackpot ? `Jackpot · ${fmt(C.wager)}` : C.value}</div>
      <div class="gs-q">${esc(C.text)}</div>
      ${opts(C.opts, { struck: C.struck })}
      ${line}
    </div>`;
    status = v.phase === 'buzz' ? 'Buzz on your phone!' : C.jackpot ? 'Jackpot' : `${name(who)} has the buzz`;
  }

  // ---- contestant podiums
  const pod = (pid) => {
    const sc = v.scores[pid];
    let tag = '';
    if (C && (v.phase === 'buzz' || v.phase === 'answer')) {
      const k = C.buzzes.indexOf(pid);
      if (C.answerer === pid) tag = `<span class="gs-tag first">${C.jackpot ? 'Answering' : '1st'}</span>`;
      else if (k > 0) tag = `<span class="gs-tag">${ORD[k]}</span>`;
      else if (C.out.includes(pid)) tag = '<span class="gs-tag bad">Locked out</span>';
      else if (C.passed.includes(pid)) tag = '<span class="gs-tag">Passed</span>';
      else if (!C.jackpot && C.answerer) tag = '<span class="gs-tag dim">late</span>';
    } else if (v.phase === 'final_wager') {
      tag = v.fin.wagered.includes(pid) ? '<span class="gs-tag ok">Wagered ✓</span>' : '<span class="gs-tag dim">Wagering…</span>';
    } else if (v.phase === 'final_answer') {
      tag = v.fin.answered.includes(pid) ? '<span class="gs-tag ok">Locked in ✓</span>' : '<span class="gs-tag dim">Thinking…</span>';
    } else if (v.phase === 'over') {
      tag = v.winners.includes(pid) ? '<span class="gs-tag first">Winner</span>' : '';
    }
    const isCtl = pid === ctrl && v.phase !== 'over' && !v.phase.startsWith('final');
    const hot = (C?.answerer === pid && v.phase === 'answer') || (v.phase === 'over' && v.winners.includes(pid));
    return `<div class="gs-pod ${hot ? 'hot' : ''} ${isCtl ? 'ctl' : ''}" style="--pc:${color(pid)}">
      <div class="gs-pname">${name(pid)}${bot(pid)}</div>
      <div class="gs-score ${sc < 0 ? 'neg' : ''}">${fmt(sc)}</div>
      <div class="gs-ptag">${isCtl ? '<span class="gs-tag ctl">In control</span>' : ''}${tag}</div>
    </div>`;
  };

  const flash = flashing ? `<div class="gs-flash" style="--pc:${color(C.answerer)}; ${d(tFlash)}"><div class="gs-flash-name" style="${d(tFlash)}">${name(C.answerer)}!</div></div>` : '';
  if (flashing) later(FLASH_S - tFlash);

  el.innerHTML = `<div class="gs-tv n${v.order.length}">
    <div class="gs-status">${status}</div>
    <div class="gs-stage">${stage}${flash}</div>
    <div class="gs-pods">${v.order.map(pod).join('')}</div>
  </div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { won: null, wrong: null, right: null, wagerKey: null, amount: 0, hostOpen: false, ansKey: null, ownOpen: false, ownText: null, ownMode: null, ownSel: null };

function renderPhone(el, v, ctx) {
  useGameCss('game-show');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = '<div class="gs-phone"><p class="muted center">Watching this game on the main screen.</p></div>';
    return;
  }
  const name = (pid) => (pid === v.me ? 'You' : esc(players[pid]?.name || '?'));
  const color = (pid) => colorById(players[pid]?.color).hex;
  const host = el; // el becomes a fresh root below; redraws must start from the original
  const rerender = () => renderPhone(host, v, ctx);
  const C = v.clue;

  // ---- your own clues: a sheet of its own, only before the first clue
  const ae = document.activeElement;
  ui.ownSel = ae?.classList?.contains('gs-own-text') ? [ae.selectionStart, ae.selectionEnd, ae.scrollTop] : null;
  if (!v.can_custom) ui.ownOpen = false;
  if (ui.ownOpen) return phoneOwn(freshRoot(host), v, ctx, rerender);

  // ---- buzz and sound: winning the buzz (the buzzer), wrong, right
  if (ui.won != null && v.won > ui.won) { vibrate([60, 40, 220], { silent: true }); sound('alert'); }
  if (ui.wrong != null && v.wrong > ui.wrong) { vibrate([260, 90, 260], { silent: true }); sound('lose'); }
  if (ui.right != null && v.right > ui.right) { vibrate(70, { silent: true }); sound('win'); }
  ui.won = v.won; ui.wrong = v.wrong; ui.right = v.right;

  // ---- wager picker state
  const wk = v.can_wager ? `${v.game}:${v.phase}:${C?.seq ?? 'f'}` : null;
  if (wk && ui.wagerKey !== wk) {
    ui.wagerKey = wk;
    ui.amount = v.phase === 'wager' ? Math.min(v.wager_max, Math.max(v.wager_min, Math.round(v.wager_max / 200) * 100)) : Math.round(v.wager_max / 2);
  }
  ui.amount = Math.max(v.wager_min, Math.min(v.wager_max, ui.amount));

  let title = '', body = '', foot = '';
  const clueCard = (cat, value, text) => `<div class="gs-ph-clue"><div class="gs-ph-kick">${esc(cat)}${value ? ` · ${value}` : ''}</div>${text ? `<div class="gs-ph-q">${esc(text)}</div>` : ''}</div>`;
  const optBtns = (o, struck = [], mine = null) => `<div class="gs-ph-opts">${o.map((t, i) => {
    const st = struck.some((s) => s.pick === i);
    return `<button class="gs-ph-opt ${mine === i ? 'sel' : ''}" data-opt="${i}" ${st || mine != null ? 'disabled' : ''}><span class="gs-l">${L[i]}</span><span>${esc(t)}</span></button>`;
  }).join('')}</div>`;
  const wagerPad = (label) => {
    const step = v.wager_max >= 1000 ? 100 : v.wager_max >= 200 ? 50 : 5;
    return `<div class="gs-ph-wager">
      <div class="gs-ph-label">${label}</div>
      <div class="gs-stepper">
        <button class="btn" data-w="${-step}" ${ui.amount > v.wager_min ? '' : 'disabled'} aria-label="Less">−</button>
        <div class="gs-wv"><b>${fmt(ui.amount)}</b><small>${fmt(v.wager_min)} to ${fmt(v.wager_max)}</small></div>
        <button class="btn" data-w="${step}" ${ui.amount < v.wager_max ? '' : 'disabled'} aria-label="More">+</button>
      </div>
      <div class="gs-chips"><button class="btn" data-wset="${v.wager_min}">Min</button><button class="btn" data-wset="${Math.round((v.wager_min + v.wager_max) / 2)}">Half</button><button class="btn" data-wset="${v.wager_max}">All in</button></div>
    </div>`;
  };
  const lastCard = () => {
    const R = v.last;
    if (!R) return '';
    const mine = R.by === v.me ? `You got it! ${signed(R.wager ?? R.value)}` : R.struck.some((s) => s.pid === v.me) ? `You missed ${signed(-(R.wager ?? R.value))}` : R.how === 'right' ? `${name(R.by)} got it` : 'Nobody got it';
    return `<div class="gs-ph-last ${R.by === v.me ? 'good' : R.struck.some((s) => s.pid === v.me) ? 'bad' : ''}"><span>${esc(R.cat)} · ${R.jackpot ? 'Jackpot' : R.value}</span><b>${esc(R.answer)}</b><small>${mine}</small></div>`;
  };
  const pickBoard = (forPid) => `<div class="gs-ph-board">${v.board.map((c, col) => `<div class="gs-ph-cat">
      <div class="gs-ph-cname">${esc(c.name)}</div>
      <div class="gs-ph-cells">${c.cells.map((cell, row) => cell.used ? '<span class="gs-ph-cell used"></span>' : `<button class="gs-ph-cell" data-pick="${col}:${row}">${cell.value}</button>`).join('')}</div>
    </div>`).join('')}</div>${forPid ? `<p class="gs-ph-hint">Picking for ${name(forPid)}</p>` : ''}`;
  const reveal = (label) => (v.can_reveal ? `<button class="btn ghost gs-wide gs-reveal" data-a="reveal">${label}</button>` : '');

  const ownRow = v.can_custom
    ? `<div class="gs-ownrow"><span>${listLine(v.list, (p) => (p === v.me ? 'Your' : `${name(p)}'s`))}</span><button class="btn" data-a="own">Your own clues</button></div>`
    : '';
  // The built-in packs: the host or the player in control switches them
  // before the first clue (nothing to show with a single pack).
  const packRow = v.can_custom && (v.in_control || v.is_host)
    ? packToggles(v.packs, { unit: 'clue', off: v.list.mode === 'mine', note: 'not used with “Mine only”' })
    : '';

  if (v.phase === 'pick') {
    if (v.can_pick) {
      title = 'Pick a clue';
      body = lastCard() + pickBoard() + ownRow + packRow;
      if (v.can_rule) {
        body += `<div class="gs-rule"><span><b>House rule:</b> second round, double values</span>
          <span class="gs-seg"><button class="${v.rounds === 2 ? '' : 'on'}" data-rule="0">Off</button><button class="${v.rounds === 2 ? 'on' : ''}" data-rule="1">On</button></span></div>`;
      }
    } else {
      title = `${name(v.control)} is picking`;
      body = lastCard() + `<p class="muted center">Get your thumb ready for the buzzer.</p>` + ownRow + packRow;
      if (v.host_pick) {
        body += ui.hostOpen ? pickBoard(v.control) : '';
        foot = `<button class="btn ghost gs-wide" data-a="hostpick">${ui.hostOpen ? 'Hide the board' : `Host: pick for ${name(v.control)}`}</button>`;
      }
    }
  } else if (v.phase === 'wager') {
    title = 'Jackpot!';
    body = clueCard(C.cat, C.value, '');
    if (v.can_wager) {
      body += wagerPad('Your wager, then you answer alone');
      foot = `<button class="btn primary gs-wide" data-a="wager">Wager ${fmt(ui.amount)}</button>`;
    } else {
      body += `<p class="muted center">${name(v.control)} is wagering…</p>`;
      foot = reveal('Host: skip this clue');
    }
  } else if (v.phase === 'buzz' || v.phase === 'answer') {
    body = clueCard(C.cat, C.jackpot ? `Jackpot · ${fmt(C.wager)}` : C.value, C.text);
    if (v.phase === 'answer' && v.can_answer) {
      title = C.jackpot ? 'Your answer' : 'You buzzed first!';
      body += optBtns(C.opts, C.struck);
    } else if (v.phase === 'buzz' && v.can_buzz) {
      title = C.struck.length ? 'Buzz again?' : 'Buzz in!';
      body += `<div class="gs-ph-buzzwrap"><button class="gs-buzz" data-a="buzz">BUZZ</button></div>`;
      foot = `<button class="btn gs-wide" data-a="pass">I don't know</button>${v.can_reveal ? `<button class="btn ghost gs-wide gs-reveal" data-a="reveal">${v.in_control ? 'Nobody knows' : 'Host: reveal the answer'}</button>` : ''}`;
    } else if (v.locked) {
      title = 'Locked out';
      const mine = C.struck.find((x) => x.pid === v.me);
      body += `<div class="gs-ph-last bad"><span>Your answer</span><b>${mine ? `${L[mine.pick]} · ${esc(C.opts[mine.pick])}` : 'Wrong'}</b><small>Wrong ${signed(-C.value)} · you sit this clue out</small></div>`;
      foot = reveal(v.in_control ? 'Nobody knows' : 'Host: reveal the answer');
    } else if (v.passed) {
      title = 'You passed';
      body += '<p class="muted center">Waiting for the others…</p>';
      foot = reveal(v.in_control ? 'Nobody knows' : 'Host: reveal the answer');
    } else {
      const who = C.answerer;
      title = `${name(who)} ${C.jackpot ? 'is answering' : 'buzzed first'}`;
      if (v.can_buzz) body += `<div class="gs-ph-buzzwrap"><button class="gs-buzz late" data-a="buzz">LATE</button></div>`;
      else if (v.buzzed) body += `<p class="muted center">You buzzed ${ORD[C.buzzes.indexOf(v.me)] || 'late'}.</p>`;
      else body += '<p class="muted center">Eyes on the main screen…</p>';
      foot = reveal('Host: reveal the answer');
    }
  } else if (v.phase === 'final_wager') {
    title = 'Final clue';
    body = clueCard(v.fin.cat, '', '');
    if (v.can_wager) {
      body += wagerPad(v.wager_max > 0 ? 'Your secret wager' : 'Nothing to wager: you can still answer');
      foot = `<button class="btn primary gs-wide" data-a="wager">Lock in ${fmt(ui.amount)}</button>`;
    } else {
      const left = v.order.filter((p) => !v.fin.wagered.includes(p)).map(name);
      body += `<div class="pill">Your wager: ${fmt(v.my_wager ?? 0)}</div><p class="muted center">${left.length ? `Waiting for ${list(left)}` : ''}</p>`;
      foot = reveal('Host: close the wagers');
    }
  } else if (v.phase === 'final_answer') {
    title = v.can_answer ? 'Your secret answer' : 'Locked in';
    body = clueCard(v.fin.cat, `wager ${fmt(v.my_wager ?? 0)}`, v.fin.text) + optBtns(v.fin.opts, [], v.my_pick);
    if (!v.can_answer) {
      const left = v.order.filter((p) => !v.fin.answered.includes(p)).map(name);
      body += `<p class="muted center">${left.length ? `Waiting for ${list(left)}` : ''}</p>`;
      foot = reveal('Host: close the answers');
    }
  } else if (v.phase === 'over') {
    const R = v.result;
    const row = R?.rows.find((r) => r.pid === v.me);
    const won = v.winners.includes(v.me);
    title = won ? (v.winners.length > 1 ? 'You share the win!' : 'You win!') : `${list(v.winners.map((p) => esc(players[p]?.name || '?')))} wins`;
    const rank = v.order.slice().sort((a, b) => v.scores[b] - v.scores[a]);
    body = (R ? `<div class="gs-ph-last ${row?.right ? 'good' : 'bad'}"><span>Final · ${esc(R.cat)}</span><b>${esc(R.answer)}</b><small>${row ? `${row.right ? 'Right' : row.pick == null ? 'No answer' : 'Wrong'} · ${signed(row.right ? row.wager : -row.wager)}` : ''}</small></div>` : '')
      + `<ol class="gs-ph-rank">${rank.map((p) => `<li style="--pc:${color(p)}"><i class="gs-dot"></i><span>${name(p)}</span><b>${fmt(v.scores[p])}</b></li>`).join('')}</ol>`;
    foot = '<button class="btn primary gs-wide" data-a="rematch">Rematch</button>';
  }

  el = freshRoot(el);
  el.innerHTML = `<div class="gs-phone" style="--accent-me:${color(v.me)}">
    <div class="gs-ph-status"><span>Score${v.is_host ? ' · you host' : ''}</span><b class="${v.score < 0 ? 'neg' : ''}">${fmt(v.score)}</b>${v.in_control && !v.phase.startsWith('final') && v.phase !== 'over' ? '<span class="gs-ph-ctl">In control</span>' : ''}</div>
    <h2 class="gs-ph-title">${title}</h2>
    ${body}
    ${foot ? `<div class="gs-foot">${foot}</div>` : ''}
  </div>`;

  onTap(el, '[data-pick]', (b) => {
    const [col, row] = b.dataset.pick.split(':').map(Number);
    ui.hostOpen = false;
    send({ type: 'pick', col, row });
  });
  onTap(el, '[data-opt]', (b) => { if (!b.disabled) { b.classList.add('sel'); send({ type: 'answer', opt: +b.dataset.opt }); } });
  onTap(el, '[data-rule]', (b) => send({ type: 'rule', second: b.dataset.rule === '1' }));
  bindPackToggles(el, v.packs, send);
  onTap(el, '[data-w]', (b) => { if (!b.disabled) { ui.amount += +b.dataset.w; rerender(); } });
  onTap(el, '[data-wset]', (b) => { ui.amount = +b.dataset.wset; rerender(); });
  // Buzz on touch-down, the quickest a finger can be.
  el.querySelector('.gs-buzz')?.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    const b = e.currentTarget;
    if (b.dataset.sent) return;
    b.dataset.sent = '1';
    b.classList.add('down');
    vibrate(25, { silent: true });
    sound('tick');
    send({ type: 'buzz' });
  });
  onTap(el, '[data-a]', (b) => {
    if (b.disabled) return;
    const a = b.dataset.a;
    if (a === 'buzz' && !b.dataset.sent) { b.dataset.sent = '1'; vibrate(25, { silent: true }); sound('tick'); send({ type: 'buzz' }); }
    if (a === 'pass') send({ type: 'pass' });
    if (a === 'reveal') send({ type: 'reveal' });
    if (a === 'wager') send({ type: 'wager', amount: ui.amount });
    if (a === 'hostpick') { ui.hostOpen = !ui.hostOpen; rerender(); }
    if (a === 'rematch') send({ type: 'rematch' });
    if (a === 'own') { ui.ownOpen = true; send({ type: 'edit', on: true }); rerender(); }
  });
}

/** "Your own clues": a textarea (remembered on this phone) and a mode. */
function phoneOwn(root, v, { send }, rerender) {
  if (ui.ownText == null) { const saved = loadOwn(); ui.ownText = saved.text || ''; ui.ownMode = saved.mode || null; }
  const sel = ui.ownSel;
  const p = parseBoard(ui.ownText);
  let mode = ui.ownMode || (v.list.mode !== 'builtin' ? v.list.mode : p.cats.length >= MIN_MINE ? 'mine' : 'mix');
  if (!enough(mode, p)) mode = enough('mix', p) ? 'mix' : 'builtin';
  const opt = (m, label, sub) => `<label class="gs-mode ${enough(m, p) ? '' : 'off'}">
      <input type="radio" name="gs-mode" value="${m}" ${mode === m ? 'checked' : ''} ${enough(m, p) ? '' : 'disabled'}>
      <span><b>${label}</b><small>${sub}</small></span></label>`;
  const cats = catsN;
  const count = (q) => {
    const ok = q.cats.length || q.finals.length
      ? `${cats(q.cats.length)} ready${q.finals.length ? ` · ${plural(q.finals.length, 'final clue')}` : ''}`
      : 'Nothing ready yet';
    const bad = q.skipped.length ? `<ul class="gs-skips">${q.skipped.slice(0, 4).map((x) => `<li>${esc(x)}</li>`).join('')}${q.skipped.length > 4 ? `<li>…and ${q.skipped.length - 4} more</li>` : ''}</ul>` : '';
    return `<b>${ok}</b>${bad}`;
  };
  const mineSub = (q) => (q.cats.length >= MIN_MINE
    ? (q.cats.length < 6 ? `A smaller board: ${cats(q.cats.length)}` : `A board of these ${q.cats.length}`)
    : `Needs ${MIN_MINE} full categories (${q.cats.length} so far)`);
  root.innerHTML = `<div class="gs-phone gs-own">
    <h2 class="gs-ph-title">Your own clues</h2>
    <p class="muted gs-own-sub">One clue per line, five per category, easiest first (100 to 500). Two or three wrong answers. A line starting with <i>Final</i> is your final clue. The main screen only shows how many.</p>
    <div class="gs-own-fmt"><b>Format</b><code>Category | Question | right | wrong | wrong | wrong</code><code>Final | Category | Question | right | wrong | wrong</code></div>
    <textarea class="gs-own-text" rows="8" maxlength="${MAX_TEXT}" spellcheck="false" autocapitalize="sentences" aria-label="Your clues"
      placeholder="Our street | Who lives at number 4? | Ann | Bob | Cas | Dee">${esc(ui.ownText)}</textarea>
    <div class="gs-own-count ${p.skipped.length ? 'bad' : ''}">${count(p)}</div>
    <div class="gs-modes">
      ${opt('builtin', 'Built-in only', 'The game\'s own clues')}
      ${opt('mine', 'Mine only', mineSub(p))}
      ${opt('mix', 'Mix', 'Mine first, built-in categories fill the board')}
    </div>
    <div class="gs-foot">
      <button class="btn primary gs-wide" data-a="use">Use these clues</button>
      <button class="btn gs-wide" data-a="back">Back</button>
    </div></div>`;
  const ta = root.querySelector('.gs-own-text');
  if (sel) { ta.focus(); ta.setSelectionRange(sel[0], sel[1]); ta.scrollTop = sel[2]; }
  const allowed = (q) => ['mine', 'mix'].map((m) => enough(m, q)).join();
  let was = allowed(p);
  ta.addEventListener('input', () => {
    ui.ownText = ta.value;
    saveOwn(ui.ownText, ui.ownMode);
    const q = parseBoard(ui.ownText);
    const line = root.querySelector('.gs-own-count');
    line.innerHTML = count(q);
    line.classList.toggle('bad', q.skipped.length > 0);
    root.querySelector('input[value="mine"]').closest('.gs-mode').querySelector('small').textContent = mineSub(q);
    // Crossing a minimum changes which modes are allowed.
    if (allowed(q) !== was) rerender();
    was = allowed(q);
  });
  root.querySelectorAll('input[name="gs-mode"]').forEach((r) => r.addEventListener('change', () => {
    ui.ownMode = r.value;
    saveOwn(ui.ownText, ui.ownMode);
    rerender();
  }));
  onTap(root, '[data-a]', (b) => {
    if (b.dataset.a === 'back') { ui.ownOpen = false; send({ type: 'edit', on: false }); rerender(); }
    if (b.dataset.a === 'use') {
      const m = root.querySelector('input[name="gs-mode"]:checked')?.value || 'builtin';
      ui.ownMode = m;
      saveOwn(ui.ownText, m);
      send({ type: 'custom', mode: m, text: m === 'builtin' ? '' : ui.ownText });
      ui.ownOpen = false;
      rerender();
    }
  });
}

export default {
  id: 'game-show',
  name: 'Game Show',
  blurb: 'Pick a clue, slam the buzzer, wager it all in the final.',
  players: [1, 8],
  // Slow enough that people reading the clue can beat the bots to the buzz.
  botDelay: 1200,
  renderTV,
  renderPhone,
};
