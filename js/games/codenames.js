// Codenames renderers. The rules live in rust/games/codenames (wasm).
// TV: the 25 words, the clue, the votes and how many words each team has left.
// Phone: spymasters get the key and a clue entry; guessers vote on the grid.
// Before a round any phone can paste its own word list (kept in localStorage).

import { esc, onTap, vibrate, colorById, useGameCss } from '../ui.js';
import { packToggles, bindPackToggles, packChips } from '../packs.js';

const TEAM = ['Blue', 'Orange'];
const TEAM_ID = ['blue', 'orange'];
const PASS = 25;

const cap = (w) => esc(String(w).charAt(0).toUpperCase() + String(w).slice(1));
const lenCls = (w) => (w.length >= 14 ? 'l14' : w.length >= 11 ? 'l11' : w.length >= 9 ? 'l9' : '');
const plural = (n, one, many = one + 's') => `${n} ${n === 1 ? one : many}`;
const KIND_LABEL = { blue: 'Blue agent', orange: 'Orange agent', bystander: 'Bystander', assassin: 'The assassin' };

const parts = (w) => w.split(/[ -]/).filter(Boolean);

/** Mirrors clue_problem in the Rust rules, for instant feedback. */
export function clueProblem(word, board) {
  const c = String(word || '').trim().toLowerCase();
  if (!c) return 'Type a clue';
  if (!/^\p{L}+$/u.test(c)) return 'One word, letters only';
  if ([...c].length < 2 || [...c].length > 20) return '2 to 20 letters';
  const pl = (a, b) => a === b + 's' || a === b + 'es' || (b.endsWith('y') && a === b.slice(0, -1) + 'ies');
  const close = (w) => w.includes(c) || c.includes(w) || pl(c, w) || pl(w, c);
  for (const w0 of board) {
    const w = w0.toLowerCase();
    if (c === w) return 'That word is on the board';
    const ps = parts(w);
    if (close(w) || close(ps.join(''))) return 'Too close to a word on the board';
    if (ps.length > 1 && ps.some((p) => c === p || ([...p].length >= 3 && close(p)))) return 'Too close to a word on the board';
  }
  return null;
}

// ------------------------------------------------------------- word lists

export const MIN_MINE = 25;
const MAX_CUSTOM = 400;
const MAX_TEXT = 12000;
const STORE = 'couchlink.codenames.words';

const wordOk = (w) => {
  const n = [...w].length;
  return n >= 2 && n <= 20 && /^\p{L}+(?:[ -]\p{L}+)*$/u.test(w);
};

/** Mirrors parse_word_list in the Rust rules: { ok: [words], bad: [entries] }.
 *  Commas, semicolons or new lines separate entries (so short phrases work);
 *  text with none of those is split on spaces. */
export function parseWordList(text) {
  const t = [...String(text || '')].slice(0, MAX_TEXT).join('');
  const pieces = /[,;\n\r]/.test(t) ? t.split(/[,;\n\r]/) : t.split(/\s+/);
  const ok = [], bad = [], seen = new Set();
  for (const p of pieces) {
    const w = p.trim().split(/\s+/).filter(Boolean).join(' ').toLowerCase();
    if (!w) continue;
    if (!wordOk(w)) bad.push(w);
    else if (!seen.has(w) && ok.length < MAX_CUSTOM) { seen.add(w); ok.push(w); }
  }
  return { ok, bad };
}

const loadList = () => {
  try { return JSON.parse(localStorage.getItem(STORE) || 'null') || {}; } catch { return {}; }
};
const saveList = (text, mode) => {
  try { localStorage.setItem(STORE, JSON.stringify({ text, mode })); } catch { /* private mode */ }
};

/** "Built-in · 553 words", "Ann's list · 30 words" or "Mix · 30 words from Ann's list + built-in". */
function listLine(list, players) {
  const whose = list.by ? `${nameOf(players, list.by)}'s list` : 'your list';
  if (list.mode === 'mine') return `<b>${list.by ? whose : 'Own list'}</b> · ${plural(list.custom, 'word')}`;
  if (list.mode === 'mix') return `<b>Mix</b> · ${plural(list.custom, 'word')} from ${whose} + built-in`;
  return `<b>Built-in</b> · ${plural(list.size, 'word')}`;
}

function nameOf(players, pid) {
  return esc(players[pid]?.name || '?');
}
function botMark(players, pid) {
  return players[pid]?.bot ? '<span class="ws-bot" title="Bot">🤖</span>' : '';
}
function dots(v, i, players) {
  const who = Object.entries(v.votes).filter(([, c]) => c === i).map(([pid]) => pid);
  if (!who.length) return '';
  return `<span class="ws-dots">${who.map((pid) => `<i style="--pc:${colorById(players[pid]?.color).hex}" title="${nameOf(players, pid)}"></i>`).join('')}</span>`;
}

// -------------------------------------------------------------------- TV

let tvSeenSeq = 0;

function renderTV(el, v, { players }) {
  useGameCss('codenames');
  const fresh = v.last && v.last.seq !== tvSeenSeq ? v.last : null;
  if (v.last) tvSeenSeq = v.last.seq;

  if (v.phase === 'teams') {
    el.innerHTML = `<div class="ws-tv ws-setup">
      <div class="ws-setup-head"><h2>Codenames</h2><p>Pick your team on your phone. Each team needs a spymaster and at least one guesser.</p></div>
      <div class="ws-setup-teams">${[0, 1].map((t) => teamPanel(v, t, players, true)).join('')}</div>
      <div class="ws-setup-foot"><div class="ws-list">Word list: ${listLine(v.list, players)}${v.list.mode === 'mine' ? '' : ` ${packChips(v.packs)}`}</div>${v.can_start ? 'Ready: start on any phone' : 'Each team needs at least two players'}</div>
    </div>`;
    return;
  }

  const over = v.phase === 'over';
  const cards = v.cards.map((c, i) => {
    const k = c.kind || 'hidden';
    const cls = ['ws-card', `k-${k}`, c.revealed ? 'up' : 'down', lenCls(c.word)];
    if (over && !c.revealed) cls.push('key');
    if (fresh && fresh.card === i) cls.push('flip');
    return `<div class="${cls.join(' ')}"><span class="ws-word">${cap(c.word)}</span>${c.revealed ? '' : dots(v, i, players)}</div>`;
  }).join('');

  const t = v.turn;
  const spy = v.teams[t].spy;
  let bar;
  if (over) {
    const w = v.winner;
    const why = v.end === 'assassin' ? `${TEAM[1 - w]} found the assassin.` : `${TEAM[w]} found every agent.`;
    bar = `<div class="ws-bar win" style="--tc:var(--ws-${TEAM_ID[w]})"><div class="ws-bar-main"><b>${TEAM[w]} wins!</b></div><div class="ws-bar-side">${why} Rematch on any phone.</div></div>`;
  } else if (v.phase === 'clue') {
    const lastLine = v.last ? lastText(v) : '';
    bar = `<div class="ws-bar" style="--tc:var(--ws-${TEAM_ID[t]})">
      <div class="ws-bar-main"><span class="ws-kicker">${TEAM[t]}'s turn</span><span class="ws-think">${nameOf(players, spy)} is thinking of a clue…</span></div>
      <div class="ws-bar-side">${lastLine}</div></div>`;
  } else {
    const c = v.clue;
    const left = c.number + 1 - v.guesses;
    const pass = Object.values(v.votes).filter((x) => x === PASS).length;
    bar = `<div class="ws-bar" style="--tc:var(--ws-${TEAM_ID[t]})">
      <div class="ws-bar-main"><span class="ws-kicker">${TEAM[t]} clue</span><span class="ws-clue">${esc(c.word.toUpperCase())}<em>·</em>${c.number}</span></div>
      <div class="ws-bar-side"><b>${plural(left, 'guess', 'guesses')} left</b><span>${pass ? `${plural(pass, 'vote')} to end the turn` : 'Vote on your phones'}</span></div></div>`;
  }

  let boom = '';
  if (fresh && fresh.kind === 'assassin') boom = '<div class="ws-boom"><span>The assassin!</span></div>';

  el.innerHTML = `<div class="ws-tv ${fresh && fresh.kind === 'assassin' ? 'shake' : ''}">
    ${teamPanel(v, 0, players)}
    <div class="ws-main">${bar}<div class="ws-grid">${cards}</div></div>
    ${teamPanel(v, 1, players)}
    ${boom}
  </div>`;
}

function lastText(v) {
  const L = v.last;
  const word = cap(v.cards[L.card].word);
  if (L.kind === TEAM_ID[L.team]) return `<b>${word}</b> was ${TEAM[L.team]}'s`;
  if (L.kind === 'bystander') return `<b>${word}</b> was a bystander`;
  return `<b>${word}</b> was ${TEAM[1 - L.team]}'s`;
}

function teamPanel(v, t, players, setup = false) {
  const team = v.teams[t];
  const active = !setup && v.phase !== 'over' && v.turn === t;
  const won = v.phase === 'over' && v.winner === t;
  const members = [team.spy, ...team.members.filter((m) => m !== team.spy)].filter(Boolean);
  const list = members.map((pid) => `<li class="${pid === team.spy ? 'spy' : ''}">
      <span class="ws-pdot" style="--pc:${colorById(players[pid]?.color).hex}"></span>
      <span class="ws-pname">${nameOf(players, pid)}${botMark(players, pid)}</span>
      <small>${pid === team.spy ? 'Spymaster' : 'Guesser'}</small></li>`).join('');
  const hist = setup ? '' : v.history.filter((h) => h.team === t).slice(-4).map((h) =>
    `<li><b>${esc(h.word.toUpperCase())}</b> ${h.number}<span>${'●'.repeat(h.found)}</span></li>`).join('');
  const count = setup ? '' : `<div class="ws-count"><b>${v.left[t]}</b><span>to find</span></div>`;
  return `<aside class="ws-team t-${TEAM_ID[t]} ${active ? 'active' : ''} ${won ? 'won' : ''}">
    <div class="ws-team-head"><span class="ws-team-name">${TEAM[t]}</span>${setup && v.starter === t ? '<small>starts</small>' : ''}${active ? `<small>${v.phase === 'clue' ? 'Clue' : 'Guessing'}</small>` : ''}</div>
    ${count}
    <ul class="ws-members">${list || '<li class="muted">Nobody yet</li>'}</ul>
    ${hist ? `<ul class="ws-hist">${hist}</ul>` : ''}
  </aside>`;
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { draft: '', num: 1, buzz: null, round: 0, turnKey: null, confirmPass: false, listOpen: false, listText: null, listMode: null };

function renderPhone(el, v, ctx) {
  useGameCss('codenames');
  const { send, players } = ctx;
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this round on the main screen.</p>'; return; }
  const t = v.team;
  const spy = v.role === 'spymaster';

  // Vibrate: our team guessed wrong; or it is our move.
  const buzz = v.buzz[t];
  if (ui.buzz != null && buzz > ui.buzz && ui.round === v.round) vibrate([120, 60, 220]);
  ui.buzz = buzz;
  ui.round = v.round;
  const myMove = v.turn === t && ((spy && v.phase === 'clue') || (!spy && v.phase === 'guess'));
  const turnKey = myMove ? `${v.round}:${v.history.length}:${v.phase}` : null;
  if (turnKey && turnKey !== ui.turnKey) { vibrate(50); ui.draft = ''; ui.num = 1; ui.confirmPass = false; }
  ui.turnKey = turnKey;

  const focused = document.activeElement?.classList?.contains('ws-input');
  const ae = document.activeElement;
  ui.listSel = ae?.classList?.contains('ws-words') ? [ae.selectionStart, ae.selectionEnd, ae.scrollTop] : null;
  if (v.phase !== 'teams') ui.listOpen = false;
  const root = freshRoot(el);
  const rerender = () => renderPhone(el, v, ctx);
  const me = `<div class="ws-me"><span class="ws-chip">${TEAM[t]}</span>${nameOf(players, v.me)} · ${spy ? 'spymaster' : 'guesser'}</div>`;

  if (v.phase === 'teams') return ui.listOpen ? phoneList(root, v, ctx, me, rerender) : phoneTeams(root, v, ctx, me, rerender);

  let head = '', body = '', foot = '';
  const board = v.cards.filter((c) => !c.revealed).map((c) => c.word);
  const clueLine = v.clue ? `<span class="ws-pclue">${esc(v.clue.word.toUpperCase())} · ${v.clue.number}</span>` : '';

  if (v.phase === 'over') {
    const won = v.winner === t;
    head = `<h2 class="ws-ph-title">${won ? 'Your team wins!' : `${TEAM[v.winner]} wins`}</h2>
      <p class="muted ws-ph-sub">${v.end === 'assassin' ? `${TEAM[1 - v.winner]} found the assassin.` : `${TEAM[v.winner]} found every agent.`}</p>`;
    body = keyGrid(v, v.cards.map((c) => c.kind), players, { label: 'The key' });
    foot = `<button class="btn primary" data-a="rematch">Rematch</button><button class="btn" data-a="regroup">Change teams</button>`;
  } else if (spy) {
    const myClue = v.phase === 'clue' && v.turn === t;
    head = myClue
      ? `<h2 class="ws-ph-title">Your clue</h2><p class="muted ws-ph-sub">One word and how many of your ${plural(v.left[t], 'word')} it links.</p>`
      : v.phase === 'guess'
        ? `<h2 class="ws-ph-title">${v.turn === t ? 'Your team is guessing' : `${TEAM[v.turn]} is guessing`}</h2><p class="ws-ph-sub">${clueLine}</p>`
        : `<h2 class="ws-ph-title">${TEAM[v.turn]}'s spymaster is thinking</h2><p class="muted ws-ph-sub">Your key, for when it's your turn.</p>`;
    body = keyGrid(v, v.key, players, { label: 'Your key', sub: 'Faded cards are already revealed.' });
    if (myClue) {
      const problem = clueProblem(ui.draft, board);
      foot = `<div class="ws-clueform">
        <input class="ws-input" type="text" inputmode="text" autocomplete="off" autocapitalize="characters" spellcheck="false"
          maxlength="20" placeholder="Clue" value="${esc(ui.draft)}" aria-label="Clue word">
        <div class="ws-stepper"><button class="ws-step" data-a="minus" ${ui.num <= 1 ? 'disabled' : ''} aria-label="Fewer">−</button>
          <b class="ws-num">${ui.num}</b><button class="ws-step" data-a="plus" ${ui.num >= 9 ? 'disabled' : ''} aria-label="More">+</button></div>
      </div>
      <p class="ws-why ${problem && ui.draft ? 'bad' : ''}">${ui.draft ? esc(problem || `${TEAM[t]} may guess up to ${ui.num + 1} words`) : 'Not a word on the board, nor part of one'}</p>
      <button class="btn primary" data-a="clue" ${problem ? 'disabled' : ''}>Give clue</button>`;
    }
  } else {
    const myGuess = v.phase === 'guess' && v.turn === t;
    if (myGuess) {
      const left = v.clue.number + 1 - v.guesses;
      head = `<h2 class="ws-ph-title">${clueLine}</h2><p class="muted ws-ph-sub">Tap a word to vote. It flips when your team agrees. ${plural(left, 'guess', 'guesses')} left.</p>`;
    } else if (v.phase === 'guess') {
      head = `<h2 class="ws-ph-title">${TEAM[v.turn]} is guessing</h2><p class="ws-ph-sub">${clueLine}</p>`;
    } else {
      head = `<h2 class="ws-ph-title">${v.turn === t ? 'Your spymaster' : `${TEAM[v.turn]}'s spymaster`} is thinking…</h2><p class="muted ws-ph-sub">Look at the main screen.</p>`;
    }
    body = wordGrid(v, players, myGuess);
    if (myGuess) {
      const mates = v.teams[t].members.filter((m) => m !== v.teams[t].spy);
      const agree = v.vote != null ? mates.filter((m) => v.votes[m] === v.vote).length : 0;
      const status = v.vote == null ? '' : v.vote === PASS
        ? `<p class="ws-why">You want to end the turn · ${agree} of ${mates.length} agree</p>`
        : `<p class="ws-why">You voted <b>${cap(v.cards[v.vote].word)}</b> · ${agree} of ${mates.length} agree</p>`;
      const canPass = v.guesses >= 1;
      foot = `${status}<button class="btn ${v.vote === PASS ? 'primary' : ''}" data-a="pass" ${canPass ? '' : 'disabled'}>${canPass ? (v.vote === PASS ? 'Voted to end turn' : 'End turn') : 'Guess at least once'}</button>`;
    }
  }

  root.innerHTML = `<div class="ws-phone t-${TEAM_ID[t]}">${me}${head}${body}<div class="ws-foot">${foot}</div></div>`;

  const input = root.querySelector('.ws-input');
  if (input) {
    if (focused) { input.focus(); input.setSelectionRange(input.value.length, input.value.length); }
    input.addEventListener('input', () => {
      ui.draft = input.value.replace(/\s+/g, '');
      if (input.value !== ui.draft) input.value = ui.draft;
      const problem = clueProblem(ui.draft, board);
      const why = root.querySelector('.ws-why');
      why.textContent = ui.draft ? (problem || `${TEAM[t]} may guess up to ${ui.num + 1} words`) : 'Not a word on the board, nor part of one';
      why.classList.toggle('bad', !!(problem && ui.draft));
      root.querySelector('[data-a="clue"]').disabled = !!problem;
    });
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !clueProblem(ui.draft, board)) { send({ type: 'clue', word: ui.draft, number: ui.num }); input.blur(); }
    });
  }
  onTap(root, '.ws-card[data-i]', (c) => {
    const i = +c.dataset.i;
    send(v.vote === i ? { type: 'unvote' } : { type: 'vote', card: i });
  });
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'minus') { ui.num = Math.max(1, ui.num - 1); rerender(); }
    if (a === 'plus') { ui.num = Math.min(9, ui.num + 1); rerender(); }
    if (a === 'clue' && !clueProblem(ui.draft, board)) send({ type: 'clue', word: ui.draft, number: ui.num });
    if (a === 'pass') send(v.vote === PASS ? { type: 'unvote' } : { type: 'vote', card: PASS });
    if (a === 'rematch') send({ type: 'rematch' });
    if (a === 'regroup') send({ type: 'regroup' });
  });
}

function keyGrid(v, kinds, players, { label, sub = '' }) {
  const cells = v.cards.map((c, i) => {
    const k = kinds?.[i] || 'hidden';
    return `<div class="ws-card k-${k} ${c.revealed ? 'done' : ''} ${lenCls(c.word)}"><span class="ws-word">${cap(c.word)}</span>${c.revealed ? '' : dots(v, i, players)}</div>`;
  }).join('');
  return `<div class="ws-cap"><b>${label}</b>${sub ? `<span>${sub}</span>` : ''}</div>
    <div class="ws-grid ws-pgrid key">${cells}</div>
    <div class="ws-legend"><span class="k-blue"></span>Blue<span class="k-orange"></span>Orange<span class="k-bystander"></span>Bystander<span class="k-assassin"></span>Assassin</div>`;
}

function wordGrid(v, players, live) {
  const cells = v.cards.map((c, i) => {
    const k = c.kind || 'hidden';
    const tap = live && !c.revealed;
    const mine = v.vote === i;
    return `<${tap ? 'button' : 'div'} class="ws-card k-${k} ${c.revealed ? 'up' : 'down'} ${mine ? 'mine' : ''} ${lenCls(c.word)}" ${tap ? `data-i="${i}"` : ''}>
      <span class="ws-word">${cap(c.word)}</span>${c.revealed ? '' : dots(v, i, players)}</${tap ? 'button' : 'div'}>`;
  }).join('');
  return `<div class="ws-grid ws-pgrid ${live ? 'live' : ''}">${cells}</div>`;
}

/** The word list editor: a textarea (remembered on this phone) and a mode. */
function phoneList(root, v, { send }, me, rerender) {
  const t = v.team;
  if (ui.listText == null) { const saved = loadList(); ui.listText = saved.text || ''; ui.listMode = saved.mode || null; }
  const sel = ui.listSel;
  const { ok, bad } = parseWordList(ui.listText);
  const allowed = (m) => m === 'builtin' || (m === 'mine' ? ok.length >= MIN_MINE : ok.length >= 1);
  let mode = ui.listMode || (v.list.mode !== 'builtin' ? v.list.mode : ok.length >= MIN_MINE ? 'mine' : 'mix');
  if (!allowed(mode)) mode = allowed('mix') ? 'mix' : 'builtin';
  const opt = (m, label, sub) => `<label class="ws-mode ${allowed(m) ? '' : 'off'}">
      <input type="radio" name="ws-mode" value="${m}" ${mode === m ? 'checked' : ''} ${allowed(m) ? '' : 'disabled'}>
      <span><b>${label}</b><small>${sub}</small></span></label>`;
  const count = () => {
    const { ok: o, bad: b } = parseWordList(ui.listText);
    return `${plural(o.length, 'word')}${b.length ? ` · ${b.length} skipped: ${esc(b.slice(0, 3).join(', '))}${b.length > 3 ? '…' : ''}` : ''}`;
  };
  root.innerHTML = `<div class="ws-phone t-${TEAM_ID[t]}">${me}
    <h2 class="ws-ph-title">Word list</h2>
    <p class="muted ws-ph-sub">Paste your own words, separated by commas, spaces or new lines. With commas or new lines, short phrases like <i>ice cream</i> work too. 2 to 20 letters each; hyphens are fine. The main screen only shows how many there are.</p>
    <textarea class="ws-words" rows="7" maxlength="${MAX_TEXT}" spellcheck="false" autocapitalize="none" placeholder="pizza, robot, castle, …" aria-label="Your words">${esc(ui.listText)}</textarea>
    <p class="ws-why ws-count-line ${bad.length ? 'bad' : ''}">${count()}</p>
    <div class="ws-modes">
      ${opt('builtin', 'Built-in only', 'The game\'s own words')}
      ${opt('mine', 'Mine only', ok.length >= MIN_MINE ? `Deal only from these ${ok.length}` : `Needs ${MIN_MINE} words (${ok.length} so far)`)}
      ${opt('mix', 'Mix', `Up to 13 of these, the rest built-in`)}
    </div>
    <div class="ws-foot">
      <button class="btn primary" data-a="use">Use this list</button>
      <button class="btn" data-a="back">Back to teams</button>
    </div></div>`;
  const ta = root.querySelector('.ws-words');
  if (sel) { ta.focus(); ta.setSelectionRange(sel[0], sel[1]); ta.scrollTop = sel[2]; }
  let wasMine = ok.length >= MIN_MINE, hadAny = ok.length >= 1;
  ta.addEventListener('input', () => {
    ui.listText = ta.value;
    saveList(ui.listText, ui.listMode);
    const { ok: o, bad: b } = parseWordList(ui.listText);
    const line = root.querySelector('.ws-count-line');
    line.innerHTML = count();
    line.classList.toggle('bad', b.length > 0);
    // Crossing 25 or 1 word changes which modes are allowed.
    if ((o.length >= MIN_MINE) !== wasMine || (o.length >= 1) !== hadAny) rerender();
    wasMine = o.length >= MIN_MINE; hadAny = o.length >= 1;
  });
  root.querySelectorAll('input[name="ws-mode"]').forEach((r) => r.addEventListener('change', () => {
    ui.listMode = r.value;
    saveList(ui.listText, ui.listMode);
    rerender();
  }));
  onTap(root, '[data-a]', (b) => {
    if (b.dataset.a === 'back') { ui.listOpen = false; rerender(); }
    if (b.dataset.a === 'use') {
      const m = root.querySelector('input[name="ws-mode"]:checked')?.value || 'builtin';
      ui.listMode = m;
      saveList(ui.listText, m);
      send({ type: 'words', mode: m, text: m === 'builtin' ? '' : ui.listText });
      ui.listOpen = false;
      rerender();
    }
  });
}

function phoneTeams(root, v, { send, players }, me, rerender) {
  const t = v.team;
  const team = (i) => {
    const T = v.teams[i];
    const rows = [T.spy, ...T.members.filter((m) => m !== T.spy)].filter(Boolean).map((pid) =>
      `<li><span class="ws-pdot" style="--pc:${colorById(players[pid]?.color).hex}"></span><span class="ws-pname">${nameOf(players, pid)}${botMark(players, pid)}${pid === v.me ? ' <small>(you)</small>' : ''}</span><small>${pid === T.spy ? 'Spymaster' : 'Guesser'}</small></li>`).join('');
    return `<div class="ws-pteam t-${TEAM_ID[i]} ${i === t ? 'mine' : ''}">
      <div class="ws-pteam-head"><b>${TEAM[i]}</b>${v.starter === i ? '<small>starts · 9 words</small>' : '<small>8 words</small>'}</div>
      <ul class="ws-members">${rows || '<li class="muted">Nobody yet</li>'}</ul>
      ${i === t ? '' : `<button class="btn" data-team="${i}">Join ${TEAM[i]}</button>`}
    </div>`;
  };
  root.innerHTML = `<div class="ws-phone t-${TEAM_ID[t]}">${me}
    <h2 class="ws-ph-title">Pick teams</h2>
    <p class="muted ws-ph-sub">Spymasters see the secret key and give the clues. Everyone else guesses.</p>
    ${team(0)}${team(1)}
    ${packToggles(v.packs, { unit: 'word', off: v.list.mode === 'mine', note: 'not used with “Mine only”' })}
    <div class="ws-plist"><span>${listLine(v.list, players)}</span><button class="btn" data-a="list">Word list</button></div>
    <div class="ws-foot">
      ${v.role === 'spymaster' ? '<div class="pill">You are the spymaster</div>' : '<button class="btn" data-a="spy">Be our spymaster</button>'}
      <button class="btn primary" data-a="start" ${v.can_start ? '' : 'disabled'}>${v.can_start ? 'Start' : 'Each team needs two players'}</button>
    </div></div>`;
  onTap(root, '[data-team]', (b) => send({ type: 'team', team: +b.dataset.team }));
  bindPackToggles(root, v.packs, send);
  onTap(root, '[data-a]', (b) => {
    if (b.dataset.a === 'spy') send({ type: 'spymaster' });
    if (b.dataset.a === 'start') send({ type: 'start' });
    if (b.dataset.a === 'list') { ui.listOpen = true; rerender(); }
  });
}

export default {
  id: 'codenames',
  name: 'Codenames',
  blurb: 'Two teams, one-word clues. Only the spymasters see the key.',
  players: [4, 8],
  renderTV,
  renderPhone,
};
