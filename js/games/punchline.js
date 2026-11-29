// Punchline renderers. The rules live in rust/games/punchline (wasm).
// Main screen: the prompt card, who has answered (not what), the anonymous
// answers fanned out, and the winner's big moment.
// Phone: your hand of answer cards, the judge's pick, and the setup (packs,
// target score, house rule, your own cards).

import { esc, onTap, vibrate, sound, avatar, useGameCss } from '../ui.js';

const BLANK = '___';
const STORE = 'couchlink.punchline.custom';
const MAX_TEXT = 50000;
const MAX_CUSTOM = 500;
const MAX_PROMPT = 160;
const MAX_ANSWER = 80;

/** The Punchline mark: a speech bubble with a blank in it. */
const MARK = '<svg class="pn-mark" viewBox="0 0 64 58" aria-hidden="true"><path d="M12 3h40a9 9 0 0 1 9 9v25a9 9 0 0 1-9 9H32L17 56l3-10h-8a9 9 0 0 1-9-9V12a9 9 0 0 1 9-9z" fill="currentColor"/><rect x="17" y="27" width="30" height="5" rx="2.5" fill="var(--pn-mark-ink, #fff)"/></svg>';

const plural = (n, one, many = one + 's') => `${n} ${n === 1 ? one : many}`;
const cap = (t) => String(t).charAt(0).toUpperCase() + String(t).slice(1);
const nameOf = (players, pid) => esc(players[pid]?.name || '?');
const bot = (players, pid) => (players[pid]?.bot ? '<span class="pn-bot" title="Bot">🤖</span>' : '');
const face = (players, pid, cls = '') => avatar(players[pid]?.name, players[pid]?.color, cls);
const lenCls = (t) => { const n = String(t).length; return n > 110 ? 'xl' : n > 70 ? 'l' : n > 40 ? 'm' : ''; };

/** The prompt with its blanks filled by `cards` (HTML). Unfilled blanks are lines. */
function fill(text, cards = [], { mark = true } = {}) {
  const parts = String(text).split(BLANK);
  let out = esc(parts[0]);
  for (let i = 1; i < parts.length; i++) {
    let c = cards[i - 1];
    let rest = parts[i];
    if (c == null) out += '<span class="pn-blank"></span>';
    else {
      c = String(c).trim();
      const before = parts.slice(0, i).join('').trimEnd();
      if (!before || /[.!?:“"]$/.test(before)) c = cap(c);
      if (/[.!?]$/.test(c) && /^[.!?]/.test(rest)) c = c.slice(0, -1);
      out += mark ? `<span class="pn-fill">${esc(c)}</span>` : esc(c);
    }
    out += esc(rest);
  }
  return out;
}

// ---------------------------------------------------------- own cards

/** Mirrors parse_custom in the Rust rules: { prompts, answers, skipped: [[line, reason]] }. */
export function parseCustom(text) {
  const t = [...String(text || '')].slice(0, MAX_TEXT).join('');
  const prompts = [], answers = [], skipped = [], seen = new Set();
  t.split(/\r\n|\n|\r/).forEach((raw, i) => {
    const line = raw.trim().split(/\s+/).filter(Boolean).join(' ').replace(/_{3,}/g, BLANK);
    if (!line || line.startsWith('#')) return;
    const n = i + 1;
    if (prompts.length + answers.length >= MAX_CUSTOM) { skipped.push([n, 'too many cards']); return; }
    if (line.startsWith('?')) {
      let p = line.slice(1).trim();
      const b = p.split(BLANK).length - 1;
      if (!p || p === BLANK) skipped.push([n, 'empty prompt']);
      else if (b > 2) skipped.push([n, 'more than two blanks']);
      else if ([...p].length > MAX_PROMPT) skipped.push([n, 'too long']);
      else if (seen.has('?' + p.toLowerCase())) skipped.push([n, 'duplicate']);
      else { seen.add('?' + p.toLowerCase()); if (!b) p += ' ' + BLANK; prompts.push({ text: p, pick: Math.max(1, b) }); }
    } else if (line.includes(BLANK)) skipped.push([n, 'blank in an answer (start prompts with ?)']);
    else if ([...line].length > MAX_ANSWER) skipped.push([n, 'too long']);
    else if (seen.has(line.toLowerCase())) skipped.push([n, 'duplicate']);
    else { seen.add(line.toLowerCase()); answers.push(line); }
  });
  return { prompts, answers, skipped };
}

const loadCustom = () => { try { return JSON.parse(localStorage.getItem(STORE) || 'null') || {}; } catch { return {}; } };
const saveCustom = (text, mode) => { try { localStorage.setItem(STORE, JSON.stringify({ text, mode })); } catch { /* private mode */ } };

/** "Ann's cards · 5 prompts · 40 answers" */
function customLine(v, players) {
  const c = v.custom;
  if (c.mode === 'builtin') return '';
  const who = c.by ? `${nameOf(players, c.by)}'s cards` : 'Own cards';
  return `<b>${who}</b> · ${plural(c.prompts, 'prompt')} · ${plural(c.answers, 'answer')}${c.mode === 'mine' ? ' · only these' : ''}`;
}

// ---------------------------------------------------------------- TV

const tv = { seq: -1, game: 0, seen: new Set(), redraw: 0, toast: null };

function strip(v, players, { fresh = false } = {}) {
  return `<div class="pn-strip">${v.order.map((pid) => {
    const s = v.scores[pid] || 0;
    const judge = v.judge === pid && v.phase !== 'over';
    const won = v.winner === pid && fresh;
    const lead = v.phase === 'over' && v.leaders.includes(pid);
    return `<div class="pn-seat ${judge ? 'judge' : ''} ${won ? 'won' : ''} ${lead ? 'lead' : ''}">
      ${face(players, pid)}
      <span class="pn-seat-name">${nameOf(players, pid)}${bot(players, pid)}</span>
      <span class="pn-seat-score"><b>${s}</b>${judge ? '<em>Judge</em>' : ''}</span>
      <i class="pn-bar" style="--p:${Math.min(1, s / v.target)}"></i>
    </div>`;
  }).join('')}</div>`;
}

function promptCard(p, { size = '', cards = [], cls = '' } = {}) {
  return `<div class="pn-prompt ${size} ${lenCls(p.text)} ${cls}">
    <div class="pn-prompt-text">${fill(p.text, cards)}</div>
    <div class="pn-prompt-foot"><span class="pn-logo">${MARK}Punchline</span>${p.pick === 2 ? '<span class="pn-pick2">Pick 2</span>' : ''}</div>
  </div>`;
}

function answerCard(cards, { i = 0, cls = '', style = '' } = {}) {
  const body = cards.length === 1
    ? `<span class="pn-ans-text">${esc(cap(cards[0]))}</span>`
    : cards.map((c, k) => `<span class="pn-ans-text"><em>${k + 1}</em>${esc(cap(c))}</span>`).join('');
  return `<div class="pn-answer ${lenCls(cards.join(' '))} ${cls}" style="--i:${i};${style}">${body}</div>`;
}

function renderTV(el, v, { players }) {
  useGameCss('punchline');
  const fresh = v.seq !== tv.seq;
  if (v.game !== tv.game) { tv.seen = new Set(); tv.game = v.game; }
  tv.seq = v.seq;

  if (v.phase === 'setup') { el.innerHTML = tvSetup(v, players); return; }

  const p = v.prompt;
  const judge = v.judge;
  let main = '';
  // "Ann swapped her hand" stays up for a few seconds, animating in once.
  let isNew = false;
  if (v.redraw && v.redraw.n !== tv.redraw) {
    tv.redraw = v.redraw.n;
    tv.toast = { text: `${nameOf(players, v.redraw.pid)} spent a point on a new hand`, until: Date.now() + 3500 };
    isNew = true;
  }
  const toast = tv.toast && Date.now() < tv.toast.until ? `<div class="pn-toast ${isNew ? 'new' : ''}">${tv.toast.text}</div>` : '';

  if (v.phase === 'submit') {
    if (fresh) tv.seen = new Set();
    const others = v.order.filter((x) => x !== judge);
    const seats = others.map((pid) => {
      const done = v.submitted.includes(pid);
      const pop = done && !tv.seen.has(pid);
      if (done) tv.seen.add(pid);
      return `<div class="pn-who ${done ? 'done' : ''} ${pop ? 'pop' : ''}">
        <div class="pn-back">${p.pick === 2 ? `<i>${MARK}</i>` : ''}<i>${MARK}</i></div>
        ${face(players, pid)}<span>${nameOf(players, pid)}${bot(players, pid)}</span></div>`;
    }).join('');
    main = `<div class="pn-stage pn-submit">
      <div class="pn-left">${promptCard(p, { size: 'big', cls: fresh ? 'deal' : '' })}</div>
      <div class="pn-right">
        <div class="pn-kicker">Round ${v.round} · ${face(players, judge, 'sm')} <b>${nameOf(players, judge)}</b> judges</div>
        <h2 class="pn-count"><b>${v.submitted.length}</b> of ${others.length} answers in</h2>
        <p class="pn-sub">${p.pick === 2 ? 'Pick 2: two answer cards, in order.' : 'Pick your funniest answer on your phone.'}</p>
        <div class="pn-whos">${seats}</div>
      </div>
    </div>`;
  } else if (v.phase === 'judge') {
    const n = v.answers.length;
    const cols = n <= 3 ? n : n <= 4 ? 2 : n <= 6 ? 3 : n <= 8 ? 4 : 5;
    const fan = v.answers.map((c, i) => answerCard(c, { i, cls: fresh ? 'in' : '', style: `--r:${((i * 7) % 5) - 2}deg` })).join('');
    main = `<div class="pn-stage pn-judging">
      <div class="pn-top">${promptCard(p, { size: 'mid' })}
        <div class="pn-top-side"><div class="pn-kicker">Round ${v.round}</div>
          <h2 class="pn-count">${face(players, judge)} <span><b>${nameOf(players, judge)}</b> is picking the funniest</span></h2></div></div>
      <div class="pn-fan ${n > 5 ? 'many' : ''}" style="--cols:${cols}">${fan}</div>
    </div>`;
  } else if ((v.phase === 'result' || v.phase === 'over') && v.pick != null) {
    const w = v.winner;
    const big = v.phase === 'result' || v.end === 'score';
    const rest = v.answers.map((c, i) => (i === v.pick ? '' : answerCard(c, { i, cls: 'dim' }))).join('');
    main = `<div class="pn-stage pn-result ${fresh ? 'fresh' : ''}">
      <div class="pn-burst" aria-hidden="true">${Array.from({ length: 14 }, (_, i) => `<i style="--k:${i}"></i>`).join('')}</div>
      <div class="pn-win-head">${face(players, w, 'big')}<div><div class="pn-kicker">${v.phase === 'over' ? 'And the game goes to' : `Round ${v.round} goes to`}</div>
        <h2><b>${nameOf(players, w)}</b>${bot(players, w)} ${v.phase === 'over' ? 'wins Punchline!' : 'wins the round!'}</h2></div></div>
      ${promptCard(p, { size: 'win', cards: v.answers[v.pick] })}
      ${big && rest ? `<div class="pn-rest">${rest}</div>` : ''}
      ${v.phase === 'over' ? overBox(v, players) : '<p class="pn-sub center">Next round on any phone.</p>'}
    </div>`;
  } else {
    main = `<div class="pn-stage pn-over-only"><div class="pn-win-head">${v.leaders.map((x) => face(players, x, 'big')).join('')}<div>
      <div class="pn-kicker">The prompts ran out</div>
      <h2>${v.leaders.map((x) => `<b>${nameOf(players, x)}</b>`).join(' and ')} ${v.leaders.length > 1 ? 'share the win!' : 'wins Punchline!'}</h2></div></div>
      ${overBox(v, players)}</div>`;
  }
  el.innerHTML = `<div class="pn-tv">${main}${strip(v, players, { fresh })}${toast}</div>`;
}

function overBox(v, players) {
  const rows = [...v.order].sort((a, b) => (v.scores[b] || 0) - (v.scores[a] || 0)).map((pid) => `<li class="${v.leaders.includes(pid) ? 'lead' : ''}">
    ${face(players, pid, 'sm')}<span>${nameOf(players, pid)}${bot(players, pid)}</span><b>${v.scores[pid] || 0}</b></li>`).join('');
  return `<div class="pn-final"><ol>${rows}</ol><p class="pn-sub">Rematch on any phone.</p></div>`;
}

function tvSetup(v, players) {
  const mine = v.custom.mode === 'mine';
  const packs = v.packs.map((p) => `<div class="pn-pack ${p.on && !mine ? 'on' : ''} ${mine ? 'unused' : ''}">
      <div class="pn-pack-head"><b>${esc(p.name)}</b><span class="pn-check">${p.on && !mine ? '✓' : ''}</span></div>
      <small>${esc(p.description)}</small>
      <span class="pn-pack-n">${plural(p.prompts, 'prompt')} · ${plural(p.answers, 'answer')}</span></div>`).join('');
  const own = v.custom.mode !== 'builtin'
    ? `<div class="pn-pack on own"><div class="pn-pack-head"><b>Your own cards</b><span class="pn-check">✓</span></div>
        <small>${customLine(v, players)}</small><span class="pn-pack-n">${mine ? 'Dealt on their own' : 'Mixed in with the packs'}</span></div>` : '';
  const d = v.deck;
  const warn = d.ok ? '' : `<p class="pn-warn">Not enough cards: ${v.order.length} players need ${d.need_answers} answers and ${d.need_prompts} prompts.</p>`;
  return `<div class="pn-tv pn-setup">
    <div class="pn-setup-main">
      <div class="pn-title"><span class="pn-bubble">${MARK}</span><div><h1>Punchline</h1><p>The judge reads a prompt. Everyone answers from their hand. The funniest card wins.</p></div></div>
      <div class="pn-packs">${packs}${own}</div>
      <ol class="pn-how">
        <li><b>1</b><span>The judge reveals a prompt card here.</span></li>
        <li><b>2</b><span>Everyone else plays their funniest answer from their phone.</span></li>
        <li><b>3</b><span>The judge picks a winner. First to ${v.target} prompt cards wins.</span></li>
      </ol>
    </div>
    <aside class="pn-setup-side">
      <div class="pn-deck"><div><b>${d.prompts}</b><span>prompts</span></div><div><b>${d.answers}</b><span>answers</span></div></div>
      ${warn}
      <ul class="pn-opts"><li><span>Play to</span><b>${v.target} points</b></li><li><span>Swap hand</span><b>${v.swap ? 'On · costs a point' : 'Off'}</b></li></ul>
      <ul class="pn-players">${v.order.map((pid) => `<li>${face(players, pid, 'sm')}<span>${nameOf(players, pid)}${bot(players, pid)}</span>${pid === v.chooser ? '<small>Host</small>' : ''}</li>`).join('')}</ul>
      <p class="pn-sub">${nameOf(players, v.chooser)} picks the packs on their phone. Anyone can add their own cards.</p>
    </aside>
  </div>`;
}

// ------------------------------------------------------------- phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { seq: null, game: null, sel: [], judgeSel: null, sheet: false, text: null, mode: null, confirmSwap: false, key: '' };

function renderPhone(el, v, ctx) {
  useGameCss('punchline');
  const { send, players } = ctx;
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this game on the main screen.</p>'; return; }
  const host = el;
  const rerender = () => renderPhone(host, v, ctx);

  // Big moments, once each: a new round, the answers arriving for the judge, the pick.
  if (ui.game !== v.game) { ui.sel = []; ui.judgeSel = null; }
  if (ui.seq !== null && ui.game === v.game && v.seq !== ui.seq) {
    if (v.phase === 'submit') { if (!v.is_judge) vibrate(50); ui.sel = []; ui.confirmSwap = false; }
    if (v.phase === 'judge' && v.is_judge) { vibrate([60, 40, 60]); ui.judgeSel = null; }
    if ((v.phase === 'result' || v.phase === 'over') && v.winner === v.me) { vibrate([90, 50, 90, 50, 260], { silent: true }); sound('win'); }
  }
  ui.seq = v.seq; ui.game = v.game;
  if (v.phase !== 'setup') ui.sheet = false;

  // Keep the textarea's caret across redraws from other players.
  const ae = document.activeElement;
  ui.caret = ae?.classList?.contains('pn-text') ? [ae.selectionStart, ae.selectionEnd, ae.scrollTop] : null;
  const root = freshRoot(el);
  const me = `<div class="pn-me">${face(players, v.me, 'sm')}<span>${nameOf(players, v.me)}</span>${v.phase !== 'setup' ? `<b class="pn-me-score">${plural(v.scores[v.me] || 0, 'point')}</b>` : ''}</div>`;

  if (v.phase === 'setup') return ui.sheet ? phoneCustom(root, v, ctx, me, rerender) : phoneSetup(root, v, ctx, me, rerender);
  if (v.phase === 'submit') return v.is_judge ? phoneJudgeWait(root, v, ctx, me) : phoneHand(root, v, ctx, me, rerender);
  if (v.phase === 'judge') return phoneJudge(root, v, ctx, me, rerender);
  return phoneResult(root, v, ctx, me);
}

function phoneSetup(root, v, { send, players }, me, rerender) {
  const d = v.deck;
  const mine = v.custom.mode === 'mine';
  const own = customLine(v, players);
  let body;
  if (v.host) {
    const onCount = v.packs.filter((p) => p.on).length;
    const toggles = v.packs.map((p) => {
      const last = p.on && onCount === 1;
      return `<button class="pn-toggle ${p.on ? 'on' : ''}" data-pack="${esc(p.id)}" aria-pressed="${p.on}" ${last || mine ? 'disabled' : ''}>
        <span class="pn-switch"></span><span><b>${esc(p.name)}</b><small>${esc(p.description)}</small><small class="pn-n">${p.prompts} prompts · ${p.answers} answers</small></span></button>`;
    }).join('');
    body = `<div class="pn-cap">Card packs${mine ? ' · not used with “Mine only”' : ''}</div>
      <div class="pn-toggles">${toggles}</div>
      <div class="pn-cap">Play to</div>
      <div class="pn-seg">${v.targets.map((t) => `<button class="${t === v.target ? 'on' : ''}" data-target="${t}">${t} points</button>`).join('')}</div>
      <div class="pn-cap">House rule</div>
      <button class="pn-toggle ${v.swap ? 'on' : ''}" data-a="swaprule" aria-pressed="${v.swap}"><span class="pn-switch"></span>
        <span><b>Swap hand</b><small>Spend one point to swap your whole hand for ten new cards, once a round.</small></span></button>`;
  } else {
    body = `<div class="pill">${nameOf(players, v.chooser)} is setting up the game</div>
      <ul class="pn-mini">${v.packs.filter((p) => p.on && !mine).map((p) => `<li><b>${esc(p.name)}</b><span>${p.prompts} · ${p.answers}</span></li>`).join('')}
      <li><b>Play to</b><span>${v.target} points</span></li><li><b>Swap hand</b><span>${v.swap ? 'On' : 'Off'}</span></li></ul>`;
  }
  root.innerHTML = `<div class="pn-phone">${me}
    <h2 class="pn-ph-title">Punchline</h2>
    ${body}
    <div class="pn-own"><span>${own || 'Add prompts and answers of your own.'}</span><button class="btn" data-a="sheet">Your own cards</button></div>
    <p class="pn-deckline ${d.ok ? '' : 'bad'}">${d.prompts} prompts · ${d.answers} answers${d.ok ? '' : ` · ${v.order.length} players need ${d.need_answers} answers`}</p>
    ${v.host ? `<div class="pn-foot"><button class="btn primary big" data-a="start" ${v.can_start ? '' : 'disabled'}>Start</button></div>` : ''}
  </div>`;
  onTap(root, '[data-pack]', (b) => {
    if (b.disabled) return;
    const id = b.dataset.pack;
    const on = v.packs.filter((p) => p.on).map((p) => p.id);
    send({ type: 'packs', ids: on.includes(id) ? on.filter((x) => x !== id) : [...on, id] });
  });
  onTap(root, '[data-target]', (b) => send({ type: 'target', n: +b.dataset.target }));
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'swaprule') send({ type: 'rules', swap: !v.swap });
    if (a === 'start') send({ type: 'start' });
    if (a === 'sheet') { ui.sheet = true; rerender(); }
  });
}

function phoneCustom(root, v, { send }, me, rerender) {
  if (ui.text == null) { const saved = loadCustom(); ui.text = saved.text || ''; ui.mode = saved.mode || null; }
  const need = v.need_custom;
  const minP = v.deck.need_prompts;
  const parsed = parseCustom(ui.text);
  const mineOk = (x) => x.prompts.length >= minP && x.answers.length >= need;
  const allowed = (m, x = parsed) => m === 'builtin' || (m === 'mine' ? mineOk(x) : x.prompts.length + x.answers.length > 0);
  let mode = ui.mode || (v.custom.mode !== 'builtin' ? v.custom.mode : 'mix');
  if (!allowed(mode)) mode = allowed('mix') ? 'mix' : 'builtin';
  const count = (x) => `${plural(x.prompts.length, 'prompt')} · ${plural(x.answers.length, 'answer')}${x.skipped.length
    ? ` · ${x.skipped.length} skipped: ${x.skipped.slice(0, 3).map(([n, why]) => `line ${n} ${why}`).join(', ')}${x.skipped.length > 3 ? '…' : ''}` : ''}`;
  const opt = (m, label, sub) => `<label class="pn-mode ${allowed(m) ? '' : 'off'}">
    <input type="radio" name="pn-mode" value="${m}" ${mode === m ? 'checked' : ''} ${allowed(m) ? '' : 'disabled'}>
    <span><b>${label}</b><small>${sub}</small></span></label>`;
  const mineSub = (x) => (mineOk(x) ? `Deal only from these cards` : `Needs ${minP} prompts and ${need} answers (${x.prompts.length} and ${x.answers.length} so far)`);
  root.innerHTML = `<div class="pn-phone">${me}
    <h2 class="pn-ph-title">Your own cards</h2>
    <p class="muted pn-ph-sub">One card per line. Start a prompt with <code>?</code> and write each blank as <code>___</code> (two at most). Every other line is an answer. <code>#</code> starts a comment. Nobody sees your cards until they are played.</p>
    <p class="pn-format"><code>? My secret talent is ___.</code><code>a goose in a tuxedo</code></p>
    <textarea class="pn-text" rows="8" maxlength="${MAX_TEXT}" spellcheck="false" autocapitalize="sentences" placeholder="? The best thing about Mondays is ___.&#10;a very confused penguin" aria-label="Your cards">${esc(ui.text)}</textarea>
    <p class="pn-countline ${parsed.skipped.length ? 'bad' : ''}">${esc(count(parsed))}</p>
    <div class="pn-modes">
      ${opt('builtin', 'Built-in only', 'Just the card packs')}
      ${opt('mine', 'Mine only', mineSub(parsed))}
      ${opt('mix', 'Mix', 'Your cards as one more pack')}
    </div>
    <div class="pn-foot"><button class="btn primary" data-a="use">Use these cards</button><button class="btn" data-a="back">Back</button></div>
  </div>`;
  const ta = root.querySelector('.pn-text');
  if (ui.caret) { ta.focus(); ta.setSelectionRange(ui.caret[0], ui.caret[1]); ta.scrollTop = ui.caret[2]; }
  let was = [allowed('mine'), allowed('mix')].join();
  ta.addEventListener('input', () => {
    ui.text = ta.value;
    saveCustom(ui.text, ui.mode);
    const x = parseCustom(ui.text);
    const line = root.querySelector('.pn-countline');
    line.textContent = count(x);
    line.classList.toggle('bad', x.skipped.length > 0);
    root.querySelector('.pn-mode input[value="mine"]').closest('.pn-mode').querySelector('small').textContent = mineSub(x);
    const now = [allowed('mine', x), allowed('mix', x)].join();
    if (now !== was) { ui.caret = [ta.selectionStart, ta.selectionEnd, ta.scrollTop]; rerender(); }
    was = now;
  });
  root.querySelectorAll('input[name="pn-mode"]').forEach((r) => r.addEventListener('change', () => { ui.mode = r.value; saveCustom(ui.text, ui.mode); rerender(); }));
  onTap(root, '[data-a]', (b) => {
    if (b.dataset.a === 'back') { ui.sheet = false; rerender(); }
    if (b.dataset.a === 'use') {
      const m = root.querySelector('input[name="pn-mode"]:checked')?.value || 'builtin';
      ui.mode = m;
      saveCustom(ui.text, m);
      send({ type: 'custom', mode: m, text: m === 'builtin' ? '' : ui.text });
      ui.sheet = false;
      rerender();
    }
  });
}

function phonePrompt(v, cards, cls = '') {
  return `<div class="pn-pprompt ${cls}"><div>${fill(v.prompt.text, cards)}</div>${v.prompt.pick === 2 ? '<span class="pn-pick2">Pick 2</span>' : ''}</div>`;
}

function phoneHand(root, v, { send, players }, me, rerender) {
  const pick = v.prompt.pick;
  if (v.mine) {
    const left = v.waiting.length;
    root.innerHTML = `<div class="pn-phone">${me}
      <h2 class="pn-ph-title">Your answer is in</h2>
      ${phonePrompt(v, v.mine, 'done')}
      <p class="pn-ph-sub muted">${left ? `Waiting for ${plural(left, 'more answer')}…` : 'All in!'} ${nameOf(players, v.judge)} judges this round.</p>
      <div class="pn-cap">Your hand</div>
      <div class="pn-hand quiet">${v.hand.map((c) => `<div class="pn-card">${esc(cap(c))}</div>`).join('')}</div>
    </div>`;
    return;
  }
  ui.sel = ui.sel.filter((i) => i < v.hand.length).slice(0, pick);
  const chosen = ui.sel.map((i) => v.hand[i]);
  const ready = ui.sel.length === pick;
  const swap = v.can_redraw
    ? (ui.confirmSwap
      ? `<div class="pn-confirm"><span>Swap all ten cards for one point?</span><button class="btn primary" data-a="redraw">Swap</button><button class="btn ghost" data-a="noswap">Keep</button></div>`
      : '<button class="btn ghost pn-swap" data-a="askswap">Swap hand · costs 1 point</button>')
    : '';
  root.innerHTML = `<div class="pn-phone">${me}
    ${phonePrompt(v, chosen)}
    <p class="pn-ph-sub muted">${pick === 2 ? (ui.sel.length === 0 ? 'Tap your first answer, then your second.' : ui.sel.length === 1 ? 'Now tap your second answer.' : 'Tap a card again to change it.') : 'Tap your funniest answer.'}</p>
    <div class="pn-hand">${v.hand.map((c, i) => {
      const k = ui.sel.indexOf(i);
      return `<button class="pn-card ${k >= 0 ? 'sel' : ''} ${lenCls(c)}" data-i="${i}">${k >= 0 && pick === 2 ? `<em>${k + 1}</em>` : ''}${esc(cap(c))}</button>`;
    }).join('')}</div>
    <div class="pn-foot sticky">${swap}<button class="btn primary big" data-a="submit" ${ready ? '' : 'disabled'}>${pick === 2 ? 'Play these two' : 'Play this card'}</button></div>
  </div>`;
  onTap(root, '[data-i]', (b) => {
    const i = +b.dataset.i;
    const k = ui.sel.indexOf(i);
    if (k >= 0) ui.sel.splice(k, 1);
    else if (pick === 1) ui.sel = [i];
    else if (ui.sel.length < 2) ui.sel.push(i);
    else ui.sel = [ui.sel[0], i];
    sound('card');
    rerender();
  });
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'submit' && ui.sel.length === pick) { send({ type: 'submit', cards: ui.sel }); ui.sel = []; }
    if (a === 'askswap') { ui.confirmSwap = true; rerender(); }
    if (a === 'noswap') { ui.confirmSwap = false; rerender(); }
    if (a === 'redraw') { ui.confirmSwap = false; ui.sel = []; send({ type: 'redraw' }); }
  });
}

function phoneJudgeWait(root, v, { players }, me) {
  const n = v.order.length - 1;
  root.innerHTML = `<div class="pn-phone">${me}
    <div class="pn-role">You're the judge</div>
    ${phonePrompt(v, [])}
    <p class="pn-ph-sub">Read the prompt out loud. When every answer is in, you pick the funniest.</p>
    <div class="pn-progress"><b>${v.submitted.length}</b> of ${n} answers in
      <div class="pn-dots">${v.order.filter((x) => x !== v.me).map((x) => `<span class="${v.submitted.includes(x) ? 'done' : ''}">${face(players, x, 'sm')}</span>`).join('')}</div></div>
    <div class="pn-cap">Your hand rests this round</div>
    <div class="pn-hand quiet">${v.hand.map((c) => `<div class="pn-card">${esc(cap(c))}</div>`).join('')}</div>
  </div>`;
}

function phoneJudge(root, v, { send, players }, me, rerender) {
  if (!v.is_judge) {
    const mine = v.my_entry;
    root.innerHTML = `<div class="pn-phone">${me}
      <h2 class="pn-ph-title">${nameOf(players, v.judge)} is choosing…</h2>
      <p class="pn-ph-sub muted">All the answers are on the main screen.</p>
      ${mine != null ? `<div class="pn-cap">Yours</div>${phonePrompt(v, v.answers[mine], 'done')}` : ''}
    </div>`;
    return;
  }
  const sel = ui.judgeSel;
  root.innerHTML = `<div class="pn-phone">${me}
    <div class="pn-role">You're the judge</div>
    <p class="pn-ph-sub">Read each answer out loud, then tap the funniest.</p>
    <div class="pn-entries">${v.answers.map((c, i) => `<button class="pn-entry ${sel === i ? 'sel' : ''}" data-e="${i}">${fill(v.prompt.text, c)}</button>`).join('')}</div>
    <div class="pn-foot sticky"><button class="btn primary big" data-a="choose" ${sel == null ? 'disabled' : ''}>${sel == null ? 'Tap an answer' : 'This one wins'}</button></div>
  </div>`;
  onTap(root, '[data-e]', (b) => { ui.judgeSel = +b.dataset.e; sound('card'); rerender(); });
  onTap(root, '[data-a="choose"]', () => { if (ui.judgeSel != null) send({ type: 'choose', entry: ui.judgeSel }); });
}

function phoneResult(root, v, { send, players }, me) {
  const w = v.winner;
  const over = v.phase === 'over';
  let head;
  if (w === v.me) head = `<div class="pn-verdict win">${over ? 'You win Punchline!' : 'You win the round!'}<em>+1 point</em></div>`;
  else if (w) head = `<div class="pn-verdict">${face(players, w, 'sm')} ${nameOf(players, w)} ${over ? 'wins the game' : 'wins the round'}</div>`;
  else head = `<div class="pn-verdict ${v.leaders.includes(v.me) ? 'win' : ''}">${v.leaders.includes(v.me) ? (v.leaders.length > 1 ? 'You share the win!' : 'You win Punchline!') : `${v.leaders.map((x) => nameOf(players, x)).join(' and ')} ${v.leaders.length > 1 ? 'share the win' : 'wins'}`}<em>The prompts ran out</em></div>`;
  const sentence = w ? phonePrompt(v, v.answers[v.pick], 'done') : '';
  const scores = [...v.order].sort((a, b) => (v.scores[b] || 0) - (v.scores[a] || 0)).map((pid) =>
    `<li class="${pid === v.me ? 'me' : ''}">${face(players, pid, 'sm')}<span>${nameOf(players, pid)}${bot(players, pid)}</span><b>${v.scores[pid] || 0}</b></li>`).join('');
  root.innerHTML = `<div class="pn-phone">${me}${head}${sentence}
    <div class="pn-cap">Scores · first to ${v.target}</div><ol class="pn-scores">${scores}</ol>
    <div class="pn-foot">${over
    ? '<button class="btn primary big" data-a="rematch">Rematch</button><button class="btn" data-a="regroup">Change packs</button>'
    : `<button class="btn primary big" data-a="next">Next round</button><p class="muted center pn-small">${v.order[(v.order.indexOf(v.judge) + 1) % v.order.length] === v.me ? 'You judge the next round.' : ''}</p>`}</div>
  </div>`;
  onTap(root, '[data-a]', (b) => send({ type: b.dataset.a }));
}

export default {
  id: 'punchline',
  name: 'Punchline',
  blurb: 'Fill in the blank with the funniest card in your hand. A rotating judge picks the winner.',
  players: [3, 10],
  botDelay: 1300,
  renderTV,
  renderPhone,
};
