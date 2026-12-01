// Family Feud renderers. The rules live in rust/games/family-feud (wasm).
// Main screen: the two families and their scores, the survey question and
// the answer board (slots flip over with their points), the round's bank,
// strikes, and a big red X for every miss.
// Phone: your family, a giant buzzer in the face-off, a text box when it is
// your turn to answer, the host's accept / reject, play or pass.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';
import { packToggles, bindPackToggles, packChips } from '../packs.js';

const MULT_NAME = { 1: 'Single points', 2: 'Double points', 3: 'Triple points' };
const list = (xs) => xs.length <= 1 ? xs.join('') : `${xs.slice(0, -1).join(', ')} and ${xs[xs.length - 1]}`;
const fam = (t) => `ff-f${t}`;
const plural = (n, one, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

// ------------------------------------------------------- your own survey
//
// The rules (rust/games/family-feud/src/survey.rs) parse and check the
// pasted text; this mirror only gives the phone a live count.

const STORE = 'couchlink.family-feud.custom';
const MIN_MINE = 4;
const MAX_TEXT = 50000;
const loadList = () => {
  try { return JSON.parse(localStorage.getItem(STORE) || 'null') || {}; } catch { return {}; }
};
const saveList = (text, mode) => {
  try { localStorage.setItem(STORE, JSON.stringify({ text, mode })); } catch { /* private mode */ }
};
const key = (x) => x.toLowerCase().replace(/[^a-z0-9]/g, '').replace(/s$/, '');

/** { ok: number of questions, bad: [[line, reason]] }, like the rules. */
function parseSurvey(text) {
  let ok = 0;
  const bad = [];
  const seenQ = new Set();
  String(text).slice(0, MAX_TEXT).split(/\r?\n/).forEach((raw, n) => {
    const line = raw.trim();
    if (!line || line.startsWith('#')) return;
    const parts = line.split('|').map((x) => x.trim().replace(/\s+/g, ' '));
    const answers = parts.slice(1).filter(Boolean);
    let why = '';
    if (!parts[0]) why = 'no question before the first |';
    else if (parts[0].length > 150) why = 'question too long';
    else if (answers.length < 3) why = 'needs at least 3 answers';
    else if (answers.length > 8) why = 'more than 8 answers';
    else {
      const seen = new Set();
      for (const a of answers) {
        const m = a.match(/^(.*)=\s*([^=]*)$/);
        if (m && !(/^\d+$/.test(m[2].trim()) && +m[2] >= 1 && +m[2] <= 100)) { why = 'points must be 1 to 100'; break; }
        const alts = (m ? m[1] : a).split('/').map((x) => x.trim()).filter(Boolean);
        if (!alts.length) { why = 'an empty answer'; break; }
        if (alts.some((x) => x.length > 40)) { why = 'answer too long'; break; }
        const ks = [...new Set(alts.map(key))];
        if (ks.some((k) => !k || seen.has(k))) { why = 'an answer twice'; break; }
        ks.forEach((k) => seen.add(k));
      }
    }
    if (!why && seenQ.has(key(parts[0]))) why = 'the same question twice';
    if (why) bad.push([n + 1, why]);
    else { ok++; seenQ.add(key(parts[0])); }
  });
  return { ok, bad };
}

/** "Built-in · 144 questions", "Ann's questions · 12" or "Mix · 12 of Ann's + built-in". */
function listLine(list, nameOf) {
  const whose = list.by ? `${nameOf(list.by)}'s` : 'Your';
  if (list.mode === 'mine') return `<b>${whose} questions</b> · ${list.count}`;
  if (list.mode === 'mix') return `<b>Mix</b> · ${list.count} of ${list.by ? whose : 'your'} questions + built-in`;
  return `<b>Built-in survey</b> · ${plural(list.size, 'question')}`;
}

// ------------------------------------------------------------- timing
//
// The main screen redraws on every update (bots tick about once a second), so each
// animation is keyed to the moment its event was first seen and resumes
// with a negative delay instead of restarting.

function since(store, key) {
  if (store.key !== key) {
    store.at = store.key === undefined ? performance.now() - 1e6 : performance.now();
    store.key = key;
  }
  return (performance.now() - store.at) / 1000;
}

function once(store, key) {
  if (store.key === key) return false;
  const first = store.key === undefined;
  store.key = key;
  return !first;
}

const X_S = 1.5; // the big red X
const FLASH_S = 1.6; // the buzz winner's name
const d = (t) => `animation-delay:${(-t).toFixed(2)}s`;

// -------------------------------------------------------------------- TV

const tv = { x: {}, flash: {}, slots: {}, s: { x: {}, buzz: {}, flip: {}, end: {}, over: {}, said: {} }, timer: 0, seen: {} };

function renderTV(el, v, ctx) {
  useGameCss('family-feud');
  clearTimeout(tv.timer);
  const { players } = ctx;
  const name = (pid) => esc(players[pid]?.name || '?');
  const bot = (pid) => (players[pid]?.bot ? '<span class="ff-bot" title="Bot">🤖</span>' : '');
  const teamOf = (pid) => (v.teams[0].members.includes(pid) ? 0 : 1);
  const later = (s) => { tv.timer = setTimeout(() => { if (el.isConnected) renderTV(el, v, ctx); }, s * 1000 + 60); };

  // Newly flipped slots animate; on a fresh screen everything is old news.
  const fresh = tv.seen.game === undefined;
  if (tv.seen.game !== `${v.game}:${v.round}:${v.question}`) { tv.seen = { game: `${v.game}:${v.round}:${v.question}`, at: {} }; }
  const flipAge = (s) => {
    if (!s.at) return 1e6;
    if (tv.seen.at[s.at] === undefined) tv.seen.at[s.at] = fresh ? performance.now() - 1e6 : performance.now();
    return (performance.now() - tv.seen.at[s.at]) / 1000;
  };

  const tX = since(tv.x, `${v.game}:${v.strike_seq}`);
  const tFlash = since(tv.flash, `${v.game}:${v.buzz_seq}`);
  const showX = v.strike_seq > 0 && tX < X_S;
  const showFlash = v.buzz_seq > 0 && tFlash < FLASH_S && v.buzzer && (v.phase === 'answer' || v.phase === 'judge');
  if (showX) later(X_S - tX);
  else if (showFlash) later(FLASH_S - tFlash);

  // Sounds, once each.
  if (once(tv.s.x, `${v.game}:${v.strike_seq}`) && v.strike_seq) sound('lose');
  if (once(tv.s.buzz, `${v.game}:${v.buzz_seq}`) && v.buzz_seq) sound('alert');
  const lastHit = v.last && (v.last.outcome === 'hit' || v.last.outcome === 'accepted');
  if (once(tv.s.said, v.last ? `${v.game}:${v.last.seq}` : '') && lastHit) sound('card');
  if (once(tv.s.end, v.result ? `${v.game}:${v.round}:end` : '') && v.result) sound('win');
  if (once(tv.s.over, `${v.game}:${v.phase === 'over'}`) && v.phase === 'over') sound('win');

  // ---- the families
  const famCard = (t) => {
    const T = v.teams[t];
    const ctl = ['answer', 'judge', 'choose'].includes(v.phase) && v.stage !== 'fast' && v.stage.startsWith('face') === false && v.control === t;
    const win = v.phase === 'over' && v.winner === t;
    const members = T.members.map((p) => {
      const cls = [v.answerer === p ? 'on' : '', v.face.includes(p) && (v.phase === 'buzz' || v.stage.startsWith('face')) ? 'face' : ''].join(' ');
      return `<span class="ff-mem ${cls}"><i style="--pc:${colorById(players[p]?.color).hex}"></i>${name(p)}${bot(p)}</span>`;
    }).join('');
    return `<div class="ff-fam ${fam(t)} ${ctl ? 'ctl' : ''} ${win ? 'win' : ''}">
      <div class="ff-fam-top"><span class="ff-fam-name">The ${esc(T.name)}s</span><b class="ff-fam-score">${T.score}</b></div>
      <div class="ff-mems">${members}</div>
      ${ctl ? '<span class="ff-ctl-tag">In control</span>' : ''}
    </div>`;
  };

  // ---- the board
  const board = () => {
    const n = v.slots.length;
    const rows = Math.ceil(n / 2);
    const cells = [];
    for (let r = 0; r < rows; r++) {
      for (let c = 0; c < 2; c++) {
        const i = c * rows + r;
        if (i >= n) { cells.push('<div class="ff-slot none"></div>'); continue; }
        const s = v.slots[i];
        if (!s.text) {
          cells.push(`<div class="ff-slot hidden"><span class="ff-num">${i + 1}</span></div>`);
        } else {
          const age = flipAge(s);
          const who = s.by == null ? 'left' : fam(s.by);
          cells.push(`<div class="ff-slot shown ${who} ${age < 1.2 ? 'flip' : ''}" style="${d(age)}">
            <span class="ff-ans">${esc(s.text)}</span><b class="ff-pts">${s.points}</b></div>`);
        }
      }
    }
    return `<div class="ff-board" style="--rows:${rows}">${cells.join('')}</div>`;
  };

  const strikes = (n) => `<div class="ff-strikes">${[0, 1, 2].map((i) => `<span class="ff-x ${i < n ? 'on' : ''}">✕</span>`).join('')}</div>`;

  const said = () => {
    const L = v.last;
    if (!L) return '';
    const verdict = {
      hit: `<b class="ff-ok">On the board! +${L.points}</b>`,
      accepted: `<b class="ff-ok">Accepted by the host · +${L.points}</b>`,
      repeat: '<b class="ff-bad">Already on the board</b>',
      miss: '<b class="ff-bad">Not on the board</b>',
      rejected: '<b class="ff-bad">Not on the board</b>',
    }[L.outcome];
    return `<div class="ff-said ${fam(teamOf(L.pid))}"><span class="ff-said-who">${name(L.pid)}</span><span class="ff-said-text">“${esc(L.text)}”</span>${verdict}</div>`;
  };

  let stage = '';
  let status = '';
  const P = v.phase;
  if (P === 'teams') {
    const col = (t) => `<div class="ff-team-col ${fam(t)}"><div class="ff-team-h">The ${esc(v.teams[t].name)}s</div>
      ${v.teams[t].members.map((p) => `<div class="ff-team-m"><i style="--pc:${colorById(players[p]?.color).hex}"></i>${name(p)}${bot(p)}</div>`).join('') || '<div class="ff-team-m empty">Nobody yet</div>'}</div>`;
    stage = `<div class="ff-teams"><div class="ff-logo">Family Feud</div>
      <div class="ff-team-cols">${col(0)}<div class="ff-vs">vs</div>${col(1)}</div>
      <p class="ff-sub">Switch families on your phone. ${v.fast_rule ? 'Four rounds, then Fast Money for the winners.' : 'Four rounds: single, single, double and triple points.'}</p>
      <div class="ff-listline">${listLine(v.list, name)}${v.list.mode === 'mine' ? '' : ` ${packChips(v.packs)}`}</div></div>`;
    status = v.can_start ? 'Start the game from any phone' : 'Both families need at least one player';
  } else if (v.stage === 'fast' || (P === 'over' && v.fast)) {
    const F = v.fast;
    const rows = Array.from({ length: F.of }, (_, k) => {
      const a = F.answers[k];
      if (!a) return `<div class="ff-frow ${k === F.k && P !== 'over' ? 'now' : ''}"><span class="ff-fq">${k + 1}</span><span class="ff-ftext muted">${k === F.k && P !== 'over' ? 'Answering…' : ''}</span><b class="ff-fpts"></b></div>`;
      return `<div class="ff-frow done"><span class="ff-fq">${k + 1}</span><span class="ff-ftext"><b>“${esc(a.text)}”</b><small>${esc(a.question)} · ${name(a.pid)}</small></span><b class="ff-fpts ${a.points ? '' : 'zero'}">${a.points}</b></div>`;
    }).join('');
    const pct = Math.min(100, (F.total / F.target) * 100);
    const head = P === 'over'
      ? `<div class="ff-fast-result ${F.won ? 'won' : ''}">${F.won ? `Fast Money! The ${esc(v.teams[F.team].name)}s reach ${F.total}` : `${F.total} points: just short of ${F.target}`}</div>`
      : `<div class="ff-q">${esc(F.question || '')}</div>`;
    stage = `<div class="ff-fast ${fam(F.team)}">
      <div class="ff-kicker">Fast Money · the ${esc(v.teams[F.team].name)}s · reach ${F.target}</div>
      ${head}
      <div class="ff-frows">${rows}</div>
      <div class="ff-meter"><i style="width:${pct.toFixed(1)}%"></i><span>${F.total} / ${F.target}</span></div>
    </div>`;
    if (P === 'over') status = overLine();
    else if (P === 'judge') status = `${name(v.pending.pid)} said “${esc(v.pending.text)}” · ${v.pending.asked ? 'the host decides' : 'not on the board'}`;
    else status = `${name(v.answerer)} answers on their phone`;
  } else {
    const q = `<div class="ff-q">${esc(v.question || '')}</div>`;
    let banner = '';
    if (P === 'round_end' && v.result) {
      const R = v.result;
      const how = R.how === 'stole' ? 'steal the bank!' : R.how === 'held' ? 'keep the bank' : 'clear the board!';
      banner = `<div class="ff-banner ${fam(R.team)}"><span>The ${esc(v.teams[R.team].name)}s ${how}</span><b>+${R.points}</b>${R.mult > 1 ? `<small>${R.bank} × ${R.mult}</small>` : ''}</div>`;
    }
    if (P === 'over') banner = `<div class="ff-banner ${v.winner == null ? '' : fam(v.winner)} big"><span>${overLine()}</span><b>${v.teams[0].score} – ${v.teams[1].score}</b></div>`;
    stage = `${q}<div class="ff-board-wrap">${board()}${banner}</div>
      <div class="ff-under">${v.stage === 'play' || v.stage === 'steal' ? strikes(v.strikes) : '<div class="ff-strikes"></div>'}${said()}</div>`;
    const ans = v.answerer;
    if (P === 'buzz') status = `Face-off: <b class="${fam(0)}">${name(v.face[0])}</b> vs <b class="${fam(1)}">${name(v.face[1])}</b> · buzz on your phone!`;
    else if (P === 'answer' && v.stage === 'face_first') status = `<b class="${fam(teamOf(ans))}">${name(ans)}</b> buzzed first and answers`;
    else if (P === 'answer' && v.stage === 'face_second') status = `<b class="${fam(teamOf(ans))}">${name(ans)}</b> tries to beat that`;
    else if (P === 'answer' && v.stage === 'play') status = `<b class="${fam(v.control)}">${name(ans)}</b> answers for the ${esc(v.teams[v.control].name)}s`;
    else if (P === 'answer' && v.stage === 'steal') status = `Three strikes! <b class="${fam(1 - v.control)}">${name(ans)}</b> can steal the bank with one answer`;
    else if (P === 'judge') status = `${name(v.pending.pid)} said “${esc(v.pending.text)}” · ${v.pending.asked ? 'the host decides' : 'not on the board'}`;
    else if (P === 'choose') status = `<b class="${fam(v.control)}">${name(ans)}</b> wins the face-off: play or pass?`;
    else if (P === 'round_end') status = v.round < v.rounds ? 'Next round from any phone' : 'Final scores next';
    else if (P === 'over') status = 'Rematch from any phone';
  }

  const flash = showFlash ? `<div class="ff-flash ${fam(teamOf(v.buzzer))}" style="${d(tFlash)}"><span style="${d(tFlash)}">${name(v.buzzer)}!</span></div>` : '';
  const bigX = showX ? `<div class="ff-bigx" style="${d(tX)}">${'<span>✕</span>'.repeat(Math.max(1, v.strike_x))}</div>` : '';
  const inGame = P !== 'teams';
  const mid = inGame && v.stage !== 'fast' && P !== 'over'
    ? `<div class="ff-mid"><div class="ff-round">Round ${v.round} of ${v.rounds}${v.mult > 1 ? ` · <b>${MULT_NAME[v.mult]}</b>` : ''}</div><div class="ff-bank"><small>Bank</small><b>${v.bank}</b></div></div>`
    : `<div class="ff-mid"><div class="ff-round">${v.stage === 'fast' ? 'Fast Money' : 'Final scores'}</div></div>`;

  el.innerHTML = `<div class="ff-tv">
    ${inGame ? `<div class="ff-top">${famCard(0)}${mid}${famCard(1)}</div>` : ''}
    <div class="ff-stage">${stage}${flash}${bigX}</div>
    <div class="ff-status">${status}</div>
  </div>`;

  function overLine() {
    if (v.winner == null) return "It's a tie!";
    return `The ${esc(v.teams[v.winner].name)}s win!`;
  }
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { buzzed: null, hits: null, struck: null, wins: null, draft: '', turnKey: null, sent: null, judgeKey: null, listOpen: false, listText: null, listMode: null, listSel: null };

/** The "Your own questions" sheet. */
function phoneList(root, v, send, rerender) {
  if (ui.listText == null) { const saved = loadList(); ui.listText = saved.text || ''; ui.listMode = saved.mode || null; }
  const { ok, bad } = parseSurvey(ui.listText);
  const allowed = (m) => m === 'builtin' || (m === 'mine' ? ok >= MIN_MINE : ok >= 1);
  let mode = ui.listMode || (v.list.mode !== 'builtin' ? v.list.mode : ok >= MIN_MINE ? 'mine' : 'mix');
  if (!allowed(mode)) mode = allowed('mix') ? 'mix' : 'builtin';
  const opt = (m, label, sub) => `<label class="ff-mode ${allowed(m) ? '' : 'off'}">
      <input type="radio" name="ff-mode" value="${m}" ${mode === m ? 'checked' : ''} ${allowed(m) ? '' : 'disabled'}>
      <span><b>${label}</b><small>${sub}</small></span></label>`;
  const count = () => {
    const r = parseSurvey(ui.listText);
    const skipped = r.bad.slice(0, 3).map(([n, why]) => `line ${n}: ${esc(why)}`).join('<br>');
    return `${plural(r.ok, 'question')}${r.bad.length ? ` · ${r.bad.length} skipped<br><small>${skipped}${r.bad.length > 3 ? '<br>…' : ''}</small>` : ''}`;
  };
  root.innerHTML = `<div class="ff-phone ${fam(v.team)}">
    <h2 class="ff-ph-title">Your own questions</h2>
    <p class="ff-ph-hint">One question per line, then its answers, most popular first. Points are optional; <b>/</b> adds another wording. The main screen only shows how many there are.</p>
    <p class="ff-format">Name a pizza topping | Cheese = 40 | Pepperoni / salami = 30 | Mushrooms = 15</p>
    <textarea class="ff-list" rows="7" maxlength="${MAX_TEXT}" spellcheck="false" placeholder="Question | answer = 40 | answer = 25 | answer" aria-label="Your questions">${esc(ui.listText)}</textarea>
    <p class="ff-count ${bad.length ? 'bad' : ''}">${count()}</p>
    <div class="ff-modes">
      ${opt('builtin', 'Built-in only', 'The game\'s own survey')}
      ${opt('mine', 'Mine only', ok >= MIN_MINE ? `Play only these ${ok}` : `Needs ${MIN_MINE}, one per round (${ok} so far)`)}
      ${opt('mix', 'Mix', 'Yours and built-in, taking turns')}
    </div>
    <div class="ff-foot">
      <button class="btn primary ff-wide" data-l="use">Use these questions</button>
      <button class="btn ff-wide" data-l="back">Back to the families</button>
    </div></div>`;
  const ta = root.querySelector('.ff-list');
  const sel = ui.listSel;
  if (sel) { ta.focus(); ta.setSelectionRange(sel[0], sel[1]); ta.scrollTop = sel[2]; }
  let wasMine = ok >= MIN_MINE, hadAny = ok >= 1;
  ta.addEventListener('input', () => {
    ui.listText = ta.value;
    saveList(ui.listText, ui.listMode);
    const r = parseSurvey(ui.listText);
    const line = root.querySelector('.ff-count');
    line.innerHTML = count();
    line.classList.toggle('bad', r.bad.length > 0);
    if ((r.ok >= MIN_MINE) !== wasMine || (r.ok >= 1) !== hadAny) { ui.listSel = [ta.selectionStart, ta.selectionEnd, ta.scrollTop]; rerender(); }
    wasMine = r.ok >= MIN_MINE; hadAny = r.ok >= 1;
  });
  root.querySelectorAll('input[name="ff-mode"]').forEach((r) => r.addEventListener('change', () => {
    ui.listMode = r.value;
    saveList(ui.listText, ui.listMode);
    ui.listSel = null;
    rerender();
  }));
  onTap(root, '[data-l]', (b) => {
    ui.listSel = null;
    if (b.dataset.l === 'use') {
      const m = root.querySelector('input[name="ff-mode"]:checked')?.value || 'builtin';
      ui.listMode = m;
      saveList(ui.listText, m);
      send({ type: 'custom', mode: m, text: m === 'builtin' ? '' : ui.listText });
    }
    ui.listOpen = false;
    rerender();
  });
}

function renderPhone(el, v, ctx) {
  useGameCss('family-feud');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = '<div class="ff-phone"><p class="muted center">Watching this game on the main screen.</p></div>';
    return;
  }
  const name = (pid) => (pid === v.me ? 'You' : esc(players[pid]?.name || '?'));
  const teamOf = (pid) => (v.teams[0].members.includes(pid) ? 0 : 1);
  const t = v.team;
  const T = v.teams[t];
  const P = v.phase;

  // ---- buzz and sound
  if (ui.buzzed != null && v.buzzed > ui.buzzed) { vibrate([60, 40, 200], { silent: true }); sound('alert'); }
  if (ui.hits != null && v.hits > ui.hits) { vibrate(60, { silent: true }); sound('card'); }
  if (ui.struck != null && v.struck > ui.struck) { vibrate([300, 100, 300], { silent: true }); sound('lose'); }
  if (ui.wins != null && v.wins > ui.wins) { vibrate([80, 60, 80, 60, 240], { silent: true }); sound('win'); }
  ui.buzzed = v.buzzed; ui.hits = v.hits; ui.struck = v.struck; ui.wins = v.wins;

  const turnKey = v.can_answer ? `${v.game}:${v.round}:${v.stage}:${v.seq}` : null;
  if (turnKey && turnKey !== ui.turnKey) { ui.draft = ''; ui.sent = null; vibrate(50); }
  ui.turnKey = turnKey;
  const judgeKey = v.can_judge && v.pending?.asked ? `${v.seq}:${v.pending.text}` : null;
  if (judgeKey && judgeKey !== ui.judgeKey) vibrate([60, 60, 60]);
  ui.judgeKey = judgeKey;
  const focused = document.activeElement?.classList?.contains('ff-input');
  if (P !== 'teams') ui.listOpen = false;
  if (ui.listOpen) {
    const ae = document.activeElement;
    if (ae?.classList?.contains('ff-list')) ui.listSel = [ae.selectionStart, ae.selectionEnd, ae.scrollTop];
    return phoneList(freshRoot(el), v, send, () => renderPhone(el, v, ctx));
  }

  const question = v.stage === 'fast' ? v.fast?.question : v.question;
  const qCard = (extra = '') => question ? `<div class="ff-ph-q"><span class="ff-ph-kick">${v.stage === 'fast' ? `Fast Money · ${v.fast.k + 1} of ${v.fast.of}` : `Round ${v.round} · ${MULT_NAME[v.mult]}`}</span>${esc(question)}${extra}</div>` : '';
  const boardLine = () => {
    if (v.stage === 'fast') return `<div class="ff-ph-line">Total <b>${v.fast.total}</b> of ${v.fast.target}</div>`;
    const found = v.slots.filter((s) => s.text).length;
    const xs = v.stage === 'play' || v.stage === 'steal' ? `<span class="ff-ph-xs">${[0, 1, 2].map((i) => `<i class="${i < v.strikes ? 'on' : ''}">✕</i>`).join('')}</span>` : '';
    return `<div class="ff-ph-line">${found} of ${v.slots.length} on the board · bank <b>${v.bank}</b>${xs}</div>`;
  };
  const lastCard = () => {
    const L = v.last;
    if (!L) return '';
    const ok = L.outcome === 'hit' || L.outcome === 'accepted';
    const what = { hit: `On the board · +${L.points}`, accepted: `Accepted · +${L.points}`, repeat: 'Already on the board', miss: 'Not on the board', rejected: 'Not on the board' }[L.outcome];
    return `<div class="ff-ph-last ${ok ? 'good' : 'bad'}"><span>${name(L.pid)} said</span><b>“${esc(L.text)}”</b><small>${what}</small></div>`;
  };

  let title = '', body = '', foot = '';

  if (P === 'teams') {
    title = 'Pick your family';
    const col = (k) => `<div class="ff-ph-team ${fam(k)} ${k === t ? 'mine' : ''}">
      <div class="ff-ph-team-h">The ${esc(v.teams[k].name)}s</div>
      ${v.teams[k].members.map((p) => `<div class="ff-ph-mem"><span>${name(p)}${players[p]?.bot ? ' 🤖' : ''}</span>${v.can_move && p !== v.me ? `<button class="ff-mv" data-move="${esc(p)}" data-to="${1 - k}" aria-label="Move ${esc(players[p]?.name || '')}">⇄</button>` : ''}</div>`).join('') || '<div class="ff-ph-mem muted">Nobody yet</div>'}
    </div>`;
    body = `<div class="ff-ph-teams">${col(0)}${col(1)}</div>
      <button class="btn ff-wide" data-team="${1 - t}">Join the ${esc(v.teams[1 - t].name)}s</button>
      <div class="ff-plist"><span>${listLine(v.list, name)}</span><button class="btn" data-a="list">Your own questions</button></div>`;
    if (v.is_host) {
      body += `<div class="ff-rule"><span><b>Fast Money</b> after the last round</span>
        <span class="ff-seg"><button class="${v.fast_rule ? '' : 'on'}" data-rule="0">Off</button><button class="${v.fast_rule ? 'on' : ''}" data-rule="1">On</button></span></div>
        ${packToggles(v.packs, { unit: 'survey', off: v.list.mode === 'mine', note: 'not used with “Mine only”' })}
        <p class="ff-ph-hint">You host: you can move players with ⇄, and you judge answers the board doesn't recognise.</p>`;
    } else if (v.list.mode !== 'mine') {
      body += packChips(v.packs);
    }
    foot = `<button class="btn primary ff-wide" data-a="start" ${v.can_start ? '' : 'disabled'}>${v.can_start ? 'Start the game' : 'Each family needs a player'}</button>`;
  } else if (P === 'buzz') {
    if (v.can_buzz) {
      title = 'Face-off!';
      body = qCard() + '<div class="ff-buzzwrap"><button class="ff-buzz" data-a="buzz">BUZZ</button></div><p class="ff-ph-hint">First to buzz answers. The top answer wins it outright.</p>';
    } else {
      title = `${name(v.face[0])} vs ${name(v.face[1])}`;
      body = qCard() + lastCard() + '<p class="muted center">Face-off at the buzzers. Think of the top answer!</p>';
    }
  } else if (P === 'answer') {
    const ans = v.answerer;
    if (v.can_answer) {
      title = { face_first: 'You buzzed first!', face_second: 'Beat that answer', play: 'Your answer', steal: 'Steal the bank!', fast: 'Fast Money' }[v.stage];
      body = qCard() + boardLine() + (v.stage === 'face_first' ? '' : lastCard()) + `
        <form class="ff-form" autocomplete="off">
          <input class="ff-input" type="text" inputmode="text" enterkeyhint="send" autocomplete="off" autocapitalize="sentences" spellcheck="false"
            maxlength="40" placeholder="Type your answer" value="${esc(ui.draft)}" aria-label="Your answer" ${ui.sent ? 'disabled' : ''}>
          <button class="btn primary" type="submit" data-a="answer" ${ui.draft.trim() && !ui.sent ? '' : 'disabled'}>${ui.sent ? '…' : 'Answer'}</button>
        </form>
        <p class="ff-ph-hint">${v.stage === 'steal' ? 'One answer for your whole family: talk it over first!' : 'Spelling and plurals don’t need to be perfect.'}</p>`;
    } else {
      const mine = teamOf(ans) === t;
      title = `${name(ans)} ${v.stage === 'steal' ? 'tries to steal' : 'is answering'}`;
      body = qCard() + boardLine() + lastCard() + `<p class="muted center">${mine ? 'Your family: shout your ideas!' : 'Watch the main screen…'}</p>`;
    }
  } else if (P === 'judge') {
    const p = v.pending;
    title = 'Not on the board';
    body = qCard() + `<div class="ff-ph-last bad"><span>${name(p.pid)} said</span><b>“${esc(p.text)}”</b><small>${p.asked ? 'The host decides' : 'The board does not recognise it'}</small></div>`;
    const btns = [];
    if (v.can_judge) {
      body += `<p class="ff-ph-hint">${p.asked ? 'You host. Does it mean the same as an answer still hidden?' : 'You host. You may rule on it now.'} Accepting counts it as the closest hidden answer.</p>`;
      btns.push('<button class="btn primary ff-wide" data-a="accept">Accept it</button>', '<button class="btn ff-wide" data-a="reject">Reject: strike</button>');
    }
    if (v.can_appeal && !v.can_judge) btns.push('<button class="btn primary ff-wide" data-a="appeal">Ask the host to accept</button>');
    if (v.can_concede && !v.can_judge) btns.push('<button class="btn ff-wide" data-a="concede">Take the strike</button>');
    if (!btns.length) body += `<p class="muted center">${p.asked ? 'Waiting for the host…' : `Waiting for ${name(p.pid)}…`}</p>`;
    foot = btns.join('');
  } else if (P === 'choose') {
    if (v.can_choose) {
      title = 'You won the face-off!';
      body = qCard() + boardLine() + '<p class="ff-ph-hint">Play: your family keeps answering until the board is clear or three strikes. Pass: the other family has to.</p>';
      foot = '<button class="btn primary ff-wide" data-a="play">Play</button><button class="btn ff-wide" data-a="pass">Pass</button>';
    } else {
      title = `${name(v.answerer)} won the face-off`;
      body = qCard() + lastCard() + '<p class="muted center">Play or pass?</p>';
    }
  } else if (P === 'round_end') {
    const R = v.result;
    const won = R.team === t;
    title = won ? `Your family ${R.how === 'stole' ? 'stole' : 'wins'} ${R.points}!` : `The ${esc(v.teams[R.team].name)}s win ${R.points}`;
    body = lastCard() + scores();
    foot = `<button class="btn primary ff-wide" data-a="next">${v.round < v.rounds ? 'Next round' : 'On to the results'}</button>`;
  } else if (P === 'over') {
    title = v.winner == null ? "It's a tie!" : v.winner === t ? 'Your family wins!' : `The ${esc(v.teams[v.winner].name)}s win`;
    body = scores();
    if (v.fast) body += `<div class="ff-ph-last ${v.fast.won ? 'good' : 'bad'}"><span>Fast Money · the ${esc(v.teams[v.fast.team].name)}s</span><b>${v.fast.total} of ${v.fast.target}</b><small>${v.fast.won ? 'They did it!' : 'So close'}</small></div>`;
    foot = '<button class="btn primary ff-wide" data-a="rematch">Rematch</button>';
  }

  function scores() {
    return `<div class="ff-ph-scores">${[0, 1].map((k) => `<div class="${fam(k)} ${k === t ? 'mine' : ''}"><span>The ${esc(v.teams[k].name)}s</span><b>${v.teams[k].score}</b></div>`).join('')}</div>`;
  }

  const root = freshRoot(el);
  root.innerHTML = `<div class="ff-phone ${fam(t)}">
    <div class="ff-ph-status"><span class="ff-ph-fam">The ${esc(T.name)}s${v.is_host ? ' · you host' : ''}</span><b>${T.score}</b></div>
    <h2 class="ff-ph-title">${title}</h2>
    ${body}
    ${foot ? `<div class="ff-foot">${foot}</div>` : ''}
  </div>`;

  const input = root.querySelector('.ff-input');
  const submit = () => {
    const text = ui.draft.trim();
    if (!text || ui.sent) return;
    ui.sent = text;
    send({ type: 'answer', text });
    input?.blur();
  };
  if (input) {
    if (focused && !ui.sent) { input.focus(); input.setSelectionRange(input.value.length, input.value.length); }
    input.addEventListener('input', () => {
      ui.draft = input.value;
      root.querySelector('[data-a="answer"]').disabled = !ui.draft.trim();
    });
    root.querySelector('.ff-form').addEventListener('submit', (e) => { e.preventDefault(); submit(); });
  }
  root.querySelector('.ff-buzz')?.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    const b = e.currentTarget;
    if (b.dataset.sent) return;
    b.dataset.sent = '1';
    b.classList.add('down');
    vibrate(25, { silent: true });
    sound('tick');
    send({ type: 'buzz' });
  });
  onTap(root, '[data-team]', (b) => send({ type: 'team', team: +b.dataset.team }));
  onTap(root, '[data-move]', (b) => send({ type: 'move', pid: b.dataset.move, team: +b.dataset.to }));
  onTap(root, '[data-rule]', (b) => send({ type: 'rule', fast: b.dataset.rule === '1' }));
  bindPackToggles(root, v.packs, send);
  onTap(root, '[data-a]', (b) => {
    if (b.disabled) return;
    const a = b.dataset.a;
    if (a === 'buzz' && !b.dataset.sent) { b.dataset.sent = '1'; vibrate(25, { silent: true }); send({ type: 'buzz' }); }
    if (a === 'start') send({ type: 'start' });
    if (a === 'appeal') send({ type: 'appeal' });
    if (a === 'concede') send({ type: 'concede' });
    if (a === 'accept') send({ type: 'accept' });
    if (a === 'reject') send({ type: 'reject' });
    if (a === 'play') send({ type: 'play' });
    if (a === 'pass') send({ type: 'pass' });
    if (a === 'next') send({ type: 'next' });
    if (a === 'rematch') send({ type: 'rematch' });
    if (a === 'list') { ui.listOpen = true; ui.listSel = null; renderPhone(el, v, ctx); }
  });
}

export default {
  id: 'family-feud',
  name: 'Family Feud',
  blurb: 'Two families, one survey: guess what most people said.',
  players: [2, 8],
  // Time to read the question and beat the bots to the buzzer.
  botDelay: 1200,
  renderTV,
  renderPhone,
};
