// Who Wants to Be a Millionaire renderers. The rules live in rust/games/millionaire (wasm).
// The main screen is the studio: a dark stage under a spotlight, the
// question and four answer plates, the hot-seat player with their three
// lifelines, the money ladder down the right, and everyone else playing
// along underneath. Final answer turns the plate amber, the reveal lights
// the right answer green; safe havens and the million get their own moment.
// The climber's phone holds the answers, the lifelines and Walk away; every
// other phone plays along (that answer is also their audience vote), and a
// called friend gets the question with a countdown.
//
// Before the show any phone can paste the room's own questions ("Your own
// questions"); the text and mode are remembered on that phone.
//
// Countdowns are only a pacing aid: the rules never read a clock. The
// climber's phone reveals by itself a few seconds after Final answer.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';
import { packToggles, bindPackToggles, packChips } from '../packs.js';

const L = ['A', 'B', 'C', 'D'];
const CALL_SECS = 30;
const REVEAL_AFTER = 3200; // ms between Final answer and the reveal

const MAX_CUSTOM = 500;
const MAX_TEXT = 50000;
const MIN_MINE = 15;
const STORE = 'couchlink.millionaire.custom';

/** Mirrors parse_questions in the Rust rules (which have the last word):
 *  { ok: [{ lv, q, a }], bad: [{ line, why }] }. */
export function parseQuestions(text) {
  let t = String(text || '');
  while (new TextEncoder().encode(t).length > MAX_TEXT) t = t.slice(0, Math.floor(t.length * 0.95));
  const kept = [], bad = [], seen = new Set();
  const tidy = (x) => x.trim().split(/\s+/).filter(Boolean).join(' ');
  t.split(/\r?\n/).forEach((raw, i) => {
    const line = raw.trim();
    if (!line || line.startsWith('#')) return;
    const skip = (why) => bad.push({ line: i + 1, why });
    const f = line.split('|').map(tidy);
    while (f.length && !f[f.length - 1]) f.pop();
    let lv = null;
    if (f.length && /^\d+$/.test(f[0])) {
      const n = +f[0];
      if (n < 1 || n > 15) return skip('the level must be 1 to 15');
      lv = n;
      f.shift();
    }
    if (f.length === 6) f.shift();
    if (f.length < 4 || f.length > 5) return skip('needs a question, the right answer and 2 or 3 wrong ones');
    const q = f.shift();
    if ([...q].length < 3) return skip('the question is missing');
    if ([...q].length > 160) return skip('the question is longer than 160 characters');
    if (f.some((a) => !a)) return skip('an answer is empty');
    if (f.some((a) => [...a].length > 40)) return skip('an answer is longer than 40 characters');
    if (new Set(f.map((a) => a.toLowerCase())).size !== f.length) return skip('two answers are the same');
    if (seen.has(q.toLowerCase())) return skip('the same question twice');
    if (kept.length >= MAX_CUSTOM) return skip('more than 500 questions');
    seen.add(q.toLowerCase());
    kept.push({ lv, q, a: f });
  });
  const n = kept.filter((k) => k.lv == null).length;
  let k = 0;
  for (const e of kept) if (e.lv == null) e.lv = 1 + Math.floor((k++ * 15) / n);
  return { ok: kept, bad };
}

const loadOwn = () => {
  try { return JSON.parse(localStorage.getItem(STORE) || 'null') || {}; } catch { return {}; }
};
const saveOwn = (text, mode) => {
  try { localStorage.setItem(STORE, JSON.stringify({ text, mode })); } catch { /* private mode */ }
};
const plural = (n, w) => `${n} ${w}${n === 1 ? '' : 's'}`;

/** "Built-in · 332 questions", "Ann's questions · 40" or "Mix · 12 of Ann's + built-in". */
function listLine(list, players) {
  const whose = list.by ? `${esc(players[list.by]?.name || '?')}'s` : 'Own';
  if (list.mode === 'mine') return `<b>${whose} questions</b> · ${list.custom}`;
  if (list.mode === 'mix') return `<b>Mix</b> · ${plural(list.custom, 'question')} of ${list.by ? whose : 'yours'} + built-in`;
  return `<b>Built-in</b> · ${plural(list.size, 'question')}`;
}

const fmt = (n) => Number(n || 0).toLocaleString('en-US');
const cash = (n) => `${fmt(n)}`;
const ord = (n) => `${n}${[, 'st', 'nd', 'rd'][n % 100 > 10 && n % 100 < 14 ? 0 : n % 10] || 'th'}`;
/** Inline style that keeps a CSS animation in step across re-renders. */
const since = (t0) => `animation-delay:${-Math.max(0, Math.round(performance.now() - t0))}ms`;

function who(players) {
  return {
    name: (pid) => esc(players[pid]?.name || '?'),
    color: (pid) => colorById(players[pid]?.color).hex,
    bot: (pid) => !!players[pid]?.bot,
  };
}

function av(players, pid, cls = '', style = '') {
  const p = players[pid] || {};
  const initial = p.bot ? '🤖' : esc((String(p.name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="mil-av ${cls} ${p.bot ? 'bot' : ''}" style="--pc:${colorById(p.color).hex};${style}" title="${esc(p.name || '')}">${initial}</span>`;
}

const isHaven = (v, level) => v.havens.includes(level);
const standings = (v) => [...v.order].sort((a, b) => v.ranks[a] - v.ranks[b] || v.order.indexOf(a) - v.order.indexOf(b));

/** Little SVG icons for the lifelines (no logos). */
const ICON = {
  fifty: '<svg viewBox="0 0 40 24" aria-hidden="true"><text x="20" y="17" text-anchor="middle" font-size="13" font-weight="800" fill="currentColor">50:50</text></svg>',
  audience: '<svg viewBox="0 0 40 24" aria-hidden="true"><g fill="currentColor"><rect x="8" y="12" width="5" height="8" rx="1"/><rect x="15" y="5" width="5" height="15" rx="1"/><rect x="22" y="9" width="5" height="11" rx="1"/><rect x="29" y="14" width="5" height="6" rx="1"/></g></svg>',
  phone: '<svg viewBox="0 0 40 24" aria-hidden="true"><path fill="currentColor" d="M14.6 4.5c.6-.6 1.6-.6 2.2.1l2 2.4c.5.6.5 1.4 0 2l-1.3 1.4c.9 1.9 2.4 3.4 4.3 4.3l1.4-1.3c.6-.5 1.4-.5 2 0l2.4 2c.7.6.7 1.6.1 2.2l-1.4 1.4c-.9.9-2.3 1.2-3.5.7-4.2-1.6-7.5-4.9-9.1-9.1-.5-1.2-.2-2.6.7-3.5z"/></svg>',
};

function lifelineRow(v, cls = '') {
  const l = v.lifelines;
  const one = (k, used, label, off = false) =>
    `<span class="mil-ll ${used ? 'used' : ''} ${off ? 'off' : ''}" title="${label}">${ICON[k]}${used ? '<i></i>' : ''}</span>`;
  return `<div class="mil-lls ${cls}">${one('fifty', l.fifty, '50:50')}${one('audience', l.audience, 'Ask the Audience')}${one('phone', l.phone, 'Phone a Friend', !l.can_call)}</div>`;
}

// -------------------------------------------------------------------- TV

const tv = { ask: null, qAt: 0, lockAt: 0, revealAt: 0, callAt: 0, voteAt: 0, seatAt: 0, phase: null, init: false, key: null };

function track(t, v) {
  const now = performance.now();
  if (t.ask !== v.ask) { t.ask = v.ask; t.qAt = now; t.lockAt = -1e9; t.revealAt = -1e9; t.callAt = -1e9; t.voteAt = -1e9; }
  const key = `${v.game}:${v.phase}:${v.ask}:${v.climber}`;
  if (key !== t.key) {
    if (v.phase === 'locked') { t.lockAt = now; if (t.init) sound('card'); }
    if (v.phase === 'reveal') {
      t.revealAt = now;
      if (t.init) sound(v.reveal?.outcome === 'wrong' ? 'lose' : v.reveal?.outcome === 'walked' ? 'card' : 'win');
    }
    if (v.phase === 'phone') { t.callAt = now; if (t.init) sound('alert'); }
    if (v.phase === 'audience') { t.voteAt = now; if (t.init) sound('turn'); }
    if (v.phase === 'seat') { t.seatAt = now; if (t.init) sound('turn'); }
    if (v.phase === 'over' && t.init) sound('win');
    t.key = key;
  }
  t.phase = v.phase;
  t.init = true;
}

function ladder(v, players) {
  const climbing = !!v.climber && v.phase !== 'seat';
  const rows = v.ladder.map((amt, i) => {
    const n = i + 1;
    let cls = isHaven(v, n) ? 'haven' : '';
    if (climbing) {
      if (n <= v.level) cls += ' done';
      if (n === v.q && v.phase !== 'reveal') cls += ' now';
      if (v.phase === 'reveal' && v.reveal) {
        const o = v.reveal.outcome;
        if ((o === 'right' || o === 'million') && n === v.level) cls += ' now won';
        if (o === 'wrong' && n === v.q) cls += ' now lost';
        if (o === 'walked' && n === v.level) cls += ' now kept';
      }
    }
    return `<li class="${cls}"><span class="mil-n">${n}</span><span class="mil-gem">${isHaven(v, n) ? '◆' : '·'}</span><b>${cash(amt)}</b></li>`;
  }).reverse().join('');
  const head = v.climber
    ? `<div class="mil-lhead">${av(players, v.climber, 'sm')}<span>${who(players).name(v.climber)}</span></div>`
    : '<div class="mil-lhead"><span>The ladder</span></div>';
  return `<aside class="mil-ladder">${head}<ol>${rows}</ol>${climbing ? lifelineRow(v, 'side') : ''}</aside>`;
}

function plate(v, i, opts) {
  const text = v.question.answers[i];
  const gone = v.removed.includes(i);
  let cls = '';
  if (gone) cls += ' gone';
  if (v.locked === i) cls += ' locked';
  if (opts.reveal) {
    if (opts.reveal.correct === i) cls += ' right';
    else if (v.locked === i) cls += ' wrong';
    else cls += ' dim';
  }
  const picks = opts.reveal ? v.audience.filter((p) => opts.reveal.picks[p] === i) : [];
  return `<div class="mil-plate mil-ans${cls}" style="--k:${i};${opts.fresh ? '' : 'animation:none;'}">
    <span class="mil-let">${L[i]}</span><span class="mil-atext">${gone ? '' : esc(text)}</span>
    ${picks.length ? `<span class="mil-picks">${picks.map((p) => av(opts.players, p, 'xs')).join('')}</span>` : ''}</div>`;
}

function chart(v, cls = '') {
  const votes = (v.votes || [0, 0, 0, 0]).slice(0, v.question.answers.length);
  const total = votes.reduce((a, b) => a + b, 0) || 1;
  const bars = votes.map((n, i) => {
    const pct = Math.round((n / total) * 100);
    return `<div class="mil-bar ${v.removed.includes(i) ? 'gone' : ''}" style="--h:${pct}%;--k:${i}"><span class="mil-pct">${pct}%</span><i></i><b>${L[i]}</b></div>`;
  }).join('');
  const label = v.studio ? 'Studio audience' : `The room · ${votes.reduce((a, b) => a + b, 0)} vote${votes.reduce((a, b) => a + b, 0) === 1 ? '' : 's'}`;
  return `<div class="mil-panel mil-chart ${cls}"><h4>Ask the Audience</h4><div class="mil-bars">${bars}</div><small>${label}</small></div>`;
}

function callPanel(v, players) {
  const W = who(players);
  const c = v.call;
  if (!c) return '';
  let body;
  if (!c.done) {
    body = `<div class="mil-ring" style="--t:${CALL_SECS}s"><svg viewBox="0 0 44 44"><circle class="bg" cx="22" cy="22" r="19"/><circle class="fg" cx="22" cy="22" r="19" pathLength="100" style="${since(tv.callAt)}"/></svg>${av(players, c.friend, 'big')}</div>
      <p><b>${W.name(c.friend)}</b> is on the line…</p>`;
  } else if (c.said != null) {
    body = `${av(players, c.friend, 'big')}<p><b>${W.name(c.friend)}</b> says</p><div class="mil-says">${L[c.said]}<small>${esc(v.question.answers[c.said])}</small></div>`;
  } else {
    body = `${av(players, c.friend, 'big')}<p><b>${W.name(c.friend)}</b></p><div class="mil-says none">No idea</div>`;
  }
  return `<div class="mil-panel mil-call ${c.done ? 'done' : 'live'}"><h4>Phone a Friend</h4>${body}</div>`;
}

function playStrip(v, players) {
  const W = who(players);
  if (!v.audience.length) return '<div class="mil-strip solo"><span class="mil-lbl">Playing solo · the studio audience is in</span></div>';
  const r = v.phase === 'reveal' ? v.reveal : null;
  const items = v.audience.map((p) => {
    const inn = v.answered.includes(p);
    let tag = inn ? '<span class="mil-tag">🔒</span>' : '';
    if (r) {
      const pick = r.picks[p];
      tag = pick == null ? '<span class="mil-tag none">–</span>'
        : `<span class="mil-tag ${r.gains[p] ? 'good' : 'bad'}">${L[pick]}</span>`;
    }
    const gain = r && r.gains[p] ? `<em class="mil-plus" style="${since(tv.revealAt + 500)}">+${r.gains[p]}</em>` : '';
    return `<li class="${inn || r ? 'in' : 'out'}" style="--pc:${W.color(p)}">${av(players, p, 'sm')}<b>${W.name(p)}</b>${tag}<span class="mil-pts">${v.points[p]}</span>${gain}</li>`;
  }).join('');
  const label = v.phase === 'audience' ? 'Audience vote' : 'Playing along';
  return `<div class="mil-strip"><span class="mil-lbl">${label}<small>${r ? 'points' : `${v.answered.length} of ${v.audience.length} in`}</small></span><ol>${items}</ol></div>`;
}

function banner(v, players) {
  const W = who(players);
  const r = v.reveal;
  const c = W.name(v.climber);
  if (!r) return '';
  const st = since(tv.revealAt);
  if (r.outcome === 'million') {
    return `<div class="mil-banner million" style="${st}"><small>Question 15 · correct</small><b>${c} is a millionaire!</b><span>${cash(1000000)}</span></div>`;
  }
  if (r.outcome === 'right') {
    const haven = isHaven(v, v.level);
    return `<div class="mil-banner right ${haven ? 'haven' : ''}" style="${st}"><small>${haven ? 'Safe haven reached' : 'Correct'}</small><b>${cash(v.holding)}</b><span>${haven ? `${c} can't leave with less than ${cash(v.holding)} now` : v.level < 15 ? `Next: ${cash(v.ladder[v.level])}` : ''}</span></div>`;
  }
  if (r.outcome === 'walked') {
    return `<div class="mil-banner walked" style="${st}"><small>${c} walks away</small><b>${cash(r.won)}</b><span>The answer was ${L[r.correct]}</span></div>`;
  }
  return `<div class="mil-banner wrong" style="${st}"><small>Wrong answer · it was ${L[r.correct]}</small><b>${cash(r.won)}</b><span>${c} leaves with ${r.won ? 'the safe haven' : 'nothing this time'}</span></div>`;
}

function hotSeat(v, players) {
  const W = who(players);
  const p = v.climber;
  let status;
  if (v.phase === 'locked') status = `<span class="mil-final" style="${since(tv.lockAt)}">Final answer: ${L[v.locked]}</span>`;
  else if (v.phase === 'audience') status = '<span>is asking the audience</span>';
  else if (v.phase === 'phone') status = `<span>is phoning ${W.name(v.call?.friend)}</span>`;
  else if (v.phase === 'reveal') status = '';
  else if (W.bot(p) && v.ponder > 0) status = `<span class="mil-think">thinking<i>.</i><i>.</i><i>.</i></span>`;
  else status = '<span>is in the hot seat</span>';
  const r = v.phase === 'reveal' ? v.reveal : null;
  const stake = !r ? `<small>Question ${v.q} for</small><b>${cash(v.ladder[Math.min(v.q, 15) - 1])}</b>`
    : r.outcome === 'right' ? `<small>Holding</small><b>${cash(v.holding)}</b>`
      : `<small>Leaves with</small><b>${cash(r.won)}</b>`;
  return `<div class="mil-seat" style="--pc:${W.color(p)}">${av(players, p)}<b>${W.name(p)}</b>${status}
    <span class="mil-for">${stake}</span></div>`;
}

function renderTV(el, v, ctx) {
  useGameCss('millionaire');
  track(tv, v);
  const { players } = ctx;
  const W = who(players);
  let stage = '';
  const night = `<div class="mil-lights"><i></i><i></i><i></i></div>`;

  if (v.phase === 'setup') {
    const seats = v.order.map((p) => `<span class="mil-chip" style="--pc:${W.color(p)}">${av(players, p, 'sm')}<b>${W.name(p)}</b></span>`).join('');
    stage = `<div class="mil-stage title">${night}
      <div class="mil-logo"><small>Who Wants to Be a</small><b>Millionaire</b><i></i></div>
      <p class="mil-lead"><b>${W.name(v.host)}</b> sets up the show on their phone</p>
      <div class="mil-facts">
        <div><small>Climbs each</small><b>${v.rounds}</b></div>
        <div><small>Questions</small><b>15</b></div>
        <div><small>Safe havens</small><b>${cash(v.ladder[4])} · ${cash(v.ladder[9])}</b></div>
        <div><small>Questions from</small><b class="mil-src">${listLine(v.list, players)}</b></div>
        <div><small>Lifelines</small><b class="mil-mini">${lifelineRow({ lifelines: { fifty: false, audience: false, phone: false, can_call: v.order.length > 1 } })}</b></div>
      </div>
      ${v.list.mode === 'mine' || !packChips(v.packs) ? '' : `<div class="mil-packs">${packChips(v.packs)}</div>`}
      <div class="mil-chips">${seats}</div>
      <p class="mil-note">Take turns in the hot seat. Everyone else plays along on their phone for points.</p>
    </div>`;
  } else if (v.phase === 'seat') {
    const p = v.climber;
    const last = v.climbs[v.climbs.length - 1];
    const lastLine = last ? `<p class="mil-prev">${W.name(last.pid)} ${last.outcome === 'million' ? 'won the million!' : last.outcome === 'walked' ? `walked away with ${cash(last.won)}` : `left with ${cash(last.won)}`}</p>` : '';
    stage = `<div class="mil-stage seat">${night}
      <div class="mil-spot" style="${since(tv.seatAt)}"></div>
      <small class="mil-round">${v.rounds > 1 ? `Round ${v.round} of ${v.rounds} · ` : ''}Climb ${v.climbs.length + 1} of ${v.order.length * v.rounds}</small>
      <div class="mil-hot" style="--pc:${W.color(p)};${since(tv.seatAt)}">${av(players, p, 'huge')}</div>
      <h2><b>${W.name(p)}</b> takes the hot seat</h2>
      <p class="mil-lead">${W.bot(p) ? 'Here we go…' : `${W.name(p)}'s phone starts the climb`}</p>
      ${lastLine}
      ${standingsRow(v, players)}
    </div>`;
  } else if (v.phase === 'over') {
    const list = standings(v);
    const win = v.winners;
    const title = win.length > 1 ? `${win.map(W.name).join(' & ')} share the top spot!` : `${W.name(win[0])} wins the show!`;
    const rows = list.map((p, i) => {
      const climbs = v.climbs.filter((c) => c.pid === p).map((c) => `<span class="mil-cl ${c.outcome}">${c.outcome === 'million' ? '💰' : c.outcome === 'walked' ? '🚶' : c.won ? '◆' : '✗'} ${cash(c.won)}</span>`).join('');
      return `<li class="${v.ranks[p] === 1 ? 'top' : ''}" style="--pc:${W.color(p)};--k:${i}"><span class="mil-rk">${v.ranks[p]}</span>${av(players, p)}<b>${W.name(p)}</b>
        <span class="mil-cls">${climbs}</span><span class="mil-pp">${v.points[p]} pts</span><span class="mil-money">${cash(v.banked[p])}</span></li>`;
    }).join('');
    const million = v.climbs.some((c) => c.outcome === 'million');
    stage = `<div class="mil-stage over">${night}
      ${million ? `<div class="mil-confetti">${[...Array(22).keys()].map((k) => `<i style="--k:${k}"></i>`).join('')}</div>` : ''}
      <div class="mil-win">${title}</div>
      <p class="mil-lead">Most money wins · play-along points break ties · Rematch on any phone</p>
      <ol class="mil-final-list">${rows}</ol>
    </div>`;
  } else {
    const reveal = v.phase === 'reveal' ? v.reveal : null;
    const fresh = performance.now() - tv.qAt < 1500;
    const panel = v.phase === 'phone' || (v.call && v.call.done && !v.votes) ? callPanel(v, players)
      : v.phase === 'audience' ? `<div class="mil-panel mil-chart voting"><h4>Ask the Audience</h4><div class="mil-voting">${v.answered.length}<small>of ${v.audience.length} voted</small></div><small>Vote on your phones</small></div>`
        : v.votes ? chart(v) : '';
    const extra = v.call && v.call.done && v.votes ? callPanel(v, players) : '';
    stage = `<div class="mil-stage play ${reveal ? `revealed ${reveal.outcome}` : ''} ${v.phase}">${night}
      ${hotSeat(v, players)}
      <div class="mil-mid ${panel || extra ? 'with-panel' : ''}">
        <div class="mil-qwrap">
          <div class="mil-plate mil-q ${v.question.text.length > 80 ? 'long' : ''}" style="${fresh ? '' : 'animation:none;'}">${esc(v.question.text)}</div>
          <div class="mil-grid n${v.question.answers.length}">${v.question.answers.map((_, i) => plate(v, i, { reveal, fresh, players })).join('')}</div>
        </div>
        ${panel || extra ? `<div class="mil-panels">${panel}${extra}</div>` : ''}
      </div>
      ${playStrip(v, players)}
      ${banner(v, players)}
      ${reveal?.outcome === 'million' ? `<div class="mil-confetti">${[...Array(22).keys()].map((k) => `<i style="--k:${k};${since(tv.revealAt)}"></i>`).join('')}</div>` : ''}
    </div>`;
  }

  el.innerHTML = `<div class="mil-tv">${stage}${v.phase === 'over' || v.phase === 'setup' ? '' : ladder(v, players)}</div>`;
}

function standingsRow(v, players) {
  const W = who(players);
  if (!v.climbs.length) return '';
  const items = standings(v).map((p) => `<li style="--pc:${W.color(p)}">${av(players, p, 'sm')}<b>${W.name(p)}</b><span>${cash(v.banked[p])}</span><small>${v.points[p]} pts</small></li>`).join('');
  return `<ol class="mil-standings">${items}</ol>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ph = { own: false, ownText: null, ownMode: null, ownSel: null, sel: null, selAsk: null, menu: null, buzz: new Set(), revealFor: null, revealTimer: 0, pending: null, callAt: 0, callFor: null };

function buzzOnce(key, pattern, snd) {
  if (ph.buzz.has(key)) return;
  ph.buzz.add(key);
  if (ph.buzz.size > 60) ph.buzz.delete(ph.buzz.values().next().value);
  vibrate(pattern, { silent: true });
  if (snd) sound(snd);
}

function qCard(v) {
  return `<div class="mil-pq"><small>Question ${v.q} · for ${cash(v.ladder[Math.min(v.q, 15) - 1])}</small><p>${esc(v.question.text)}</p></div>`;
}

function answerButtons(v, { mine = null, sel = null, disabled = false, attr = 'data-ans' } = {}) {
  return `<div class="mil-pbtns">${v.question.answers.map((_, i) => {
    const gone = v.removed.includes(i);
    const cls = gone ? 'gone' : mine === i ? 'chosen' : sel === i ? 'sel' : mine != null ? 'off' : '';
    return `<button class="mil-pbtn ${cls}" ${attr}="${i}" ${gone || disabled || mine != null ? 'disabled' : ''}>
      <span class="mil-let">${L[i]}</span><span class="mil-atext">${gone ? '' : esc(v.question.answers[i])}</span></button>`;
  }).join('')}</div>`;
}

/** "Your own questions": a textarea (remembered on this phone) and a mode. */
function phoneOwn(el, v, ctx) {
  const { send, players } = ctx;
  if (ph.ownText == null) { const saved = loadOwn(); ph.ownText = saved.text || ''; ph.ownMode = saved.mode || null; }
  const { ok, bad } = parseQuestions(ph.ownText);
  const allowed = (m) => m === 'builtin' || (m === 'mine' ? ok.length >= MIN_MINE : ok.length >= 1);
  let mode = ph.ownMode || (v.list.mode !== 'builtin' ? v.list.mode : ok.length >= MIN_MINE ? 'mine' : 'mix');
  if (!allowed(mode)) mode = allowed('mix') ? 'mix' : 'builtin';
  const opt = (m, label, sub) => `<label class="mil-mode ${allowed(m) ? '' : 'off'}">
      <input type="radio" name="mil-mode" value="${m}" ${mode === m ? 'checked' : ''} ${allowed(m) ? '' : 'disabled'}>
      <span><b>${label}</b><small>${sub}</small></span></label>`;
  const count = () => {
    const r = parseQuestions(ph.ownText);
    const skipped = r.bad.slice(0, 3).map((b) => `<li>Line ${b.line}: ${esc(b.why)}</li>`).join('');
    return `<b>${plural(r.ok.length, 'question')}</b>${r.bad.length ? ` · ${r.bad.length} skipped<ul>${skipped}${r.bad.length > 3 ? '<li>…</li>' : ''}</ul>` : ''}`;
  };
  const root = freshRoot(el);
  root.innerHTML = `<div class="mil-phone mil-own">
    <h2>Your own questions</h2>
    <p class="muted small">One per line: <code>Question | right answer | wrong | wrong | wrong</code>. Two wrong answers are fine too. Start a line with a level <code>1</code>–<code>15</code> to pick its rung, or a <code>Category |</code>; without a level, questions climb the ladder in the order you write them. <code>#</code> starts a comment. The main screen only shows how many there are.</p>
    <textarea class="mil-owntext" rows="8" maxlength="${MAX_TEXT}" spellcheck="false" placeholder="What is our dog called? | Rex | Max | Bo | Fido&#10;12 | Grandma's middle name? | Rose | Ann | May" aria-label="Your questions">${esc(ph.ownText)}</textarea>
    <div class="mil-owncount ${bad.length ? 'bad' : ''}">${count()}</div>
    <div class="mil-modes">
      ${opt('builtin', 'Built-in only', 'The game\'s own 332 questions')}
      ${opt('mine', 'Mine only', ok.length >= MIN_MINE ? `Ask only these ${ok.length}` : `Needs ${MIN_MINE}, one full climb (${ok.length} so far)`)}
      ${opt('mix', 'Mix', 'About half of each climb from these, the rest built-in')}
    </div>
    <button class="btn primary big mil-go" data-o="use">Use these</button>
    <button class="btn mil-soft" data-o="back">Back</button></div>`;
  const ta = root.querySelector('.mil-owntext');
  if (ph.ownSel) { ta.focus(); ta.setSelectionRange(ph.ownSel[0], ph.ownSel[1]); ta.scrollTop = ph.ownSel[2]; }
  const rerender = () => { ph.ownSel = document.activeElement === ta ? [ta.selectionStart, ta.selectionEnd, ta.scrollTop] : null; phoneOwn(el, v, ctx); };
  let wasMine = ok.length >= MIN_MINE, hadAny = ok.length >= 1;
  ta.addEventListener('input', () => {
    ph.ownText = ta.value;
    saveOwn(ph.ownText, ph.ownMode);
    const r = parseQuestions(ph.ownText);
    const line = root.querySelector('.mil-owncount');
    line.innerHTML = count();
    line.classList.toggle('bad', r.bad.length > 0);
    // Crossing 15 or 1 question changes which modes are allowed.
    if ((r.ok.length >= MIN_MINE) !== wasMine || (r.ok.length >= 1) !== hadAny) rerender();
    wasMine = r.ok.length >= MIN_MINE; hadAny = r.ok.length >= 1;
  });
  root.querySelectorAll('input[name="mil-mode"]').forEach((r) => r.addEventListener('change', () => {
    ph.ownMode = r.value;
    saveOwn(ph.ownText, ph.ownMode);
    rerender();
  }));
  onTap(root, '[data-o]', (b) => {
    if (b.dataset.o === 'use') {
      const m = root.querySelector('input[name="mil-mode"]:checked')?.value || 'builtin';
      ph.ownMode = m;
      saveOwn(ph.ownText, m);
      send({ type: 'custom', mode: m, text: m === 'builtin' ? '' : ph.ownText });
    }
    ph.own = false;
    ph.ownSel = null;
    renderPhone(el, v, ctx);
  });
  void players;
}

function renderPhone(el, v, ctx) {
  useGameCss('millionaire');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = `<div class="mil-phone"><div class="mil-card"><h2>Watching</h2><p class="muted">This show is under way. You can join the next one from the lobby.</p></div></div>`;
    return;
  }
  if (v.phase !== 'setup' || !v.can_custom) ph.own = false;
  if (ph.own) {
    const ta = el.querySelector('.mil-owntext');
    // Other players' updates don't rebuild the sheet while someone types.
    if (ta) return;
    return phoneOwn(el, v, ctx);
  }
  const W = who(players);
  if (ph.selAsk !== v.ask || v.phase !== 'question') { ph.sel = null; ph.menu = null; ph.selAsk = v.ask; }
  if (ph.pending && (ph.pending.ask !== v.ask || v.my_play != null || !v.can_play)) ph.pending = null;
  const myPlay = v.my_play ?? ph.pending?.choice ?? null;
  const me = v.me;
  const head = v.phase === 'setup' ? '' : `<div class="mil-me"><span>${cash(v.banked)} banked</span><span>${v.points} pts${v.order.length > 1 ? ` · ${ord(v.rank)}` : ''}</span></div>`;
  let body = '';

  // Big moments buzz once.
  if (v.phase === 'seat' && v.is_climber) buzzOnce(`seat:${v.game}:${v.climbs.length}`, [80, 60, 80], 'turn');
  if (v.is_friend) buzzOnce(`call:${v.ask}`, [300, 150, 300, 150, 300], 'alert');
  if (v.phase === 'reveal' && v.reveal) {
    const o = v.reveal.outcome;
    if (v.is_climber) {
      if (o === 'million') buzzOnce(`rv:${v.ask}`, [100, 60, 100, 60, 100, 60, 500], 'win');
      else if (o === 'right') buzzOnce(`rv:${v.ask}`, isHaven(v, v.level) ? [80, 50, 80, 50, 250] : [70, 40, 70], 'win');
      else if (o === 'wrong') buzzOnce(`rv:${v.ask}`, 600, 'lose');
      else buzzOnce(`rv:${v.ask}`, 120, 'card');
    } else if (v.reveal.picks[me] != null) {
      buzzOnce(`rv:${v.ask}`, v.reveal.gains[me] ? [50, 40, 50] : 250, v.reveal.gains[me] ? 'win' : 'lose');
    }
  }

  // The climber's phone reveals a moment after Final answer.
  if (v.phase === 'locked' && v.is_climber && ph.revealFor !== v.ask) {
    ph.revealFor = v.ask;
    clearTimeout(ph.revealTimer);
    const ask = v.ask;
    ph.revealTimer = setTimeout(() => send({ type: 'reveal', q: ask }), REVEAL_AFTER);
  }

  if (v.phase === 'setup') {
    if (v.can_config) {
      body = `<div class="mil-card"><h2>Set up the show</h2>
        <div class="mil-field"><small>Climbs per player</small><div class="mil-seg">${v.rounds_options.map((n) =>
          `<button class="${n === v.rounds ? 'on' : ''}" data-rounds="${n}">${n}</button>`).join('')}</div></div>
        <p class="muted small">Each climb is up to 15 questions, from ${cash(v.ladder[0])} to ${cash(v.ladder[14])}. Safe havens at ${cash(v.ladder[4])} and ${cash(v.ladder[9])}.</p>
        ${packToggles(v.packs, { unit: 'question', off: v.list.mode === 'mine', note: 'not used with “Mine only”' })}</div>
        <div class="mil-plist"><span>${listLine(v.list, players)}</span><button class="btn" data-a="own">Your own questions</button></div>
        <button class="btn primary big mil-go" data-a="start">Start the show</button>`;
    } else {
      body = `<div class="mil-card"><h2>Get ready</h2><p class="muted"><b>${W.name(v.host)}</b> is setting up: ${v.rounds} climb${v.rounds > 1 ? 's' : ''} each.</p>
        <p class="muted small">When it's your turn in the hot seat, your phone holds the answers and the lifelines. The rest of the time, play along for points.</p>
        ${v.list.mode === 'mine' ? '' : packChips(v.packs)}</div>
        <div class="mil-plist"><span>${listLine(v.list, players)}</span><button class="btn" data-a="own">Your own questions</button></div>`;
    }
  } else if (v.phase === 'seat') {
    if (v.is_climber) {
      body = `<div class="mil-card hot"><div class="mil-bigicon">🎙️</div><h2>You're in the hot seat!</h2>
        <p class="muted">15 questions to ${cash(v.ladder[14])}. Three lifelines. Walk away whenever you like.</p></div>
        <button class="btn primary big mil-go" data-a="begin">Let's play</button>`;
    } else {
      body = `<div class="mil-card"><h2>${W.name(v.climber)} takes the hot seat</h2><p class="muted">Play along on every question: the further up the ladder, the more points.</p></div>
        ${v.can_begin ? `<button class="btn mil-soft" data-a="begin">Start ${W.name(v.climber)}'s climb</button>` : ''}`;
    }
  } else if (['question', 'audience', 'phone'].includes(v.phase) && v.is_climber) {
    const extras = [];
    if (v.votes) extras.push(chart(v, 'phone'));
    if (v.call?.done) extras.push(`<div class="mil-said">📞 ${W.name(v.call.friend)}: <b>${v.call.said != null ? `${L[v.call.said]} · ${esc(v.question.answers[v.call.said])}` : 'no idea'}</b></div>`);
    if (v.phase === 'audience') {
      body = `${qCard(v)}<div class="mil-card wait"><h3>The audience is voting</h3><p class="mil-count">${v.answered.length} <small>of ${v.audience.length}</small></p></div>
        <button class="btn primary big mil-go" data-a="close">Show the votes</button>`;
    } else if (v.phase === 'phone') {
      body = `${qCard(v)}<div class="mil-card wait"><h3>📞 Calling ${W.name(v.call.friend)}…</h3><p class="muted">Their phone shows the question and a ${CALL_SECS}-second clock.</p></div>
        <button class="btn mil-soft" data-a="hangup">Hang up</button>`;
    } else if (ph.menu === 'phone') {
      body = `${qCard(v)}<h3 class="mil-h">Who do you call?</h3><div class="mil-friends">${v.friends.map((p) =>
        `<button class="mil-friend" data-friend="${esc(p)}" style="--pc:${W.color(p)}">${av(players, p)}<b>${W.name(p)}</b><small>${v.points[p]} pts</small></button>`).join('')}</div>
        <button class="btn mil-soft" data-a="cancel">Back</button>`;
    } else if (ph.menu === 'walk') {
      body = `${qCard(v)}<div class="mil-card confirm"><h2>Walk away?</h2><p>You leave with <b>${cash(v.holding)}</b>${v.holding ? '' : ' (nothing yet)'}.</p></div>
        <div class="mil-row"><button class="btn mil-soft" data-a="cancel">Keep playing</button><button class="btn primary mil-walk" data-a="walk">Walk away</button></div>`;
    } else {
      const sel = ph.sel;
      const lls = `<div class="mil-plls">
        <button class="mil-pll" data-a="fifty" ${v.can_fifty ? '' : 'disabled'}>${ICON.fifty}<small>Remove two</small></button>
        <button class="mil-pll" data-a="audience" ${v.can_audience ? '' : 'disabled'}>${ICON.audience}<small>Audience</small></button>
        <button class="mil-pll" data-a="phone-menu" ${v.can_phone ? '' : 'disabled'}>${ICON.phone}<small>Friend</small></button></div>`;
      body = `${qCard(v)}${extras.join('')}${answerButtons(v, { sel })}
        ${sel != null ? `<button class="btn primary big mil-go mil-finalbtn" data-a="final">Final answer: ${L[sel]}</button>` : '<p class="mil-wait">Tap an answer, then lock it in.</p>'}
        ${lls}
        <button class="btn mil-soft mil-walkbtn" data-a="walk-menu">Walk away with ${cash(v.holding)}</button>`;
    }
  } else if (['question', 'audience', 'phone'].includes(v.phase)) {
    if (v.is_friend) {
      if (ph.callFor !== v.ask) { ph.callFor = v.ask; ph.callAt = performance.now(); }
      body = `<div class="mil-card call"><div class="mil-ring small" style="--t:${CALL_SECS}s"><svg viewBox="0 0 44 44"><circle class="bg" cx="22" cy="22" r="19"/><circle class="fg" cx="22" cy="22" r="19" pathLength="100" style="${since(ph.callAt)}"/></svg>${av(players, v.climber)}</div>
        <h2>📞 ${W.name(v.climber)} is calling you!</h2><p class="muted">What's the answer? You have ${CALL_SECS} seconds.</p></div>
        ${qCard(v)}${answerButtons(v, { attr: 'data-advise' })}
        <button class="btn mil-soft" data-advise="none">No idea, sorry</button>`;
    } else {
      const sub = v.phase === 'audience' ? '<h3 class="mil-h vote">Ask the Audience: your answer is your vote</h3>'
        : `<h3 class="mil-h">${myPlay != null ? 'Locked in (secret)' : 'Play along'}</h3>`;
      body = `${qCard(v)}${sub}${answerButtons(v, { mine: myPlay, disabled: !v.can_play })}
        <p class="mil-wait">${myPlay != null ? `Worth ${v.q * 10} points if it's right. Eyes on the main screen.` : `${W.name(v.climber)} is in the hot seat. Your answer stays secret until the reveal.`}</p>`;
    }
  } else if (v.phase === 'locked') {
    if (v.is_climber) {
      body = `${qCard(v)}<div class="mil-card locked"><small>Final answer</small><div class="mil-bigl">${L[v.locked]}</div><p>${esc(v.question.answers[v.locked])}</p></div>
        <p class="mil-wait">Eyes on the main screen…</p>`;
    } else {
      body = `${qCard(v)}<div class="mil-card locked other"><small>${W.name(v.climber)} says</small><div class="mil-bigl">${L[v.locked]}</div><p>${esc(v.question.answers[v.locked])}</p></div>
        <p class="mil-wait">${myPlay != null ? `You said ${L[myPlay]}.` : "You didn't play along on this one."}</p>`;
    }
    if (v.can_reveal && !v.is_climber) body += `<button class="btn mil-soft" data-a="reveal">Reveal now</button>`;
  } else if (v.phase === 'reveal') {
    const r = v.reveal;
    const right = `<b>${L[r.correct]}</b> · ${esc(v.question.answers[r.correct])}`;
    let card;
    if (v.is_climber) {
      if (r.outcome === 'million') card = `<div class="mil-result million"><div class="mil-big">Millionaire!</div><div class="mil-plus">${cash(1000000)}</div><p>All fifteen. Incredible.</p></div>`;
      else if (r.outcome === 'right') card = `<div class="mil-result good"><div class="mil-big">${isHaven(v, v.level) ? 'Safe haven!' : 'Correct!'}</div><div class="mil-plus">${cash(v.holding)}</div><p>${isHaven(v, v.level) ? `You can't leave with less than ${cash(v.holding)}.` : `Next: ${cash(v.ladder[v.level])}`}</p></div>`;
      else if (r.outcome === 'walked') card = `<div class="mil-result none"><div class="mil-big">You walked away</div><div class="mil-plus">${cash(r.won)}</div><p>It was ${right}</p></div>`;
      else card = `<div class="mil-result bad"><div class="mil-big">Wrong answer</div><div class="mil-plus">${cash(r.won)}</div><p>It was ${right}</p></div>`;
    } else {
      const pick = r.picks[me];
      const gain = r.gains[me] || 0;
      if (gain) card = `<div class="mil-result good"><div class="mil-big">You had it!</div><div class="mil-plus">+${gain} pts</div><p>It was ${right}</p></div>`;
      else if (pick != null) card = `<div class="mil-result bad"><div class="mil-big">Not this time</div><p>You said <b>${L[pick]}</b> · it was ${right}</p></div>`;
      else card = `<div class="mil-result none"><div class="mil-big">It was ${L[r.correct]}</div><p>${esc(v.question.answers[r.correct])}</p></div>`;
    }
    const nextLabel = r.outcome === 'right' ? `Next question · ${cash(v.ladder[v.level])}` : 'Done';
    body = `${card}${v.can_next ? `<button class="btn ${v.is_climber ? 'primary big mil-go' : 'mil-soft'}" data-a="next">${v.is_climber ? nextLabel : 'Move the show on'}</button>` : `<p class="mil-wait">${W.name(v.climber)} moves on</p>`}`;
  } else {
    const won = v.winners.includes(me);
    body = `<div class="mil-result ${won ? 'good' : 'none'}"><div class="mil-big">${won ? (v.winners.length > 1 ? 'Shared top spot!' : 'You win! 🏆') : `${ord(v.rank)} place`}</div>
      <div class="mil-plus">${cash(v.banked)}</div><p>${v.points} play-along points</p></div>
      <button class="btn primary big mil-go" data-a="rematch">Rematch</button>`;
  }

  // Result cards pop in once per reveal, not on every re-render.
  const shown = `${v.ask}:${v.phase}`;
  if (ph.shown === shown) body = body.replace('class="mil-result ', 'class="mil-result seen ');
  ph.shown = shown;

  const root = freshRoot(el);
  root.innerHTML = `<div class="mil-phone ${v.is_climber && v.phase !== 'over' && v.phase !== 'setup' ? 'hotseat' : ''}">${head}${body}</div>`;
  const rerender = () => renderPhone(el, v, ctx);
  const q = v.ask;

  onTap(root, '[data-ans]', (b) => {
    const i = +b.dataset.ans;
    if (v.is_climber) {
      if (!v.can_final) return;
      ph.sel = ph.sel === i ? null : i;
      vibrate(15, { silent: true });
      rerender();
    } else {
      if (!v.can_play || myPlay != null) return;
      ph.pending = { ask: q, choice: i };
      vibrate(20, { silent: true });
      sound('tick');
      send({ type: 'play', choice: i, q });
      rerender();
    }
  });
  onTap(root, '[data-advise]', (b) => {
    const c = b.dataset.advise;
    vibrate(20, { silent: true });
    send({ type: 'advise', choice: c === 'none' ? null : +c, q });
  });
  onTap(root, '[data-rounds]', (b) => send({ type: 'config', rounds: +b.dataset.rounds }));
  bindPackToggles(root, v.packs, send);
  onTap(root, '[data-friend]', (b) => { ph.menu = null; send({ type: 'phone', friend: b.dataset.friend, q }); });
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'start') send({ type: 'start' });
    if (a === 'begin') send({ type: 'begin' });
    if (a === 'final' && ph.sel != null) { vibrate([40, 40, 120], { silent: true }); send({ type: 'final', choice: ph.sel, q }); ph.sel = null; }
    if (a === 'fifty') send({ type: 'fifty', q });
    if (a === 'audience') send({ type: 'audience', q });
    if (a === 'close') send({ type: 'close', q });
    if (a === 'hangup') send({ type: 'hangup', q });
    if (a === 'reveal') send({ type: 'reveal', q });
    if (a === 'next') send({ type: 'next', q });
    if (a === 'walk') { ph.menu = null; send({ type: 'walk', q }); }
    if (a === 'rematch') send({ type: 'rematch' });
    if (a === 'own') { ph.own = true; renderPhone(el, v, ctx); }
    if (a === 'phone-menu') { ph.menu = 'phone'; ph.sel = null; rerender(); }
    if (a === 'walk-menu') { ph.menu = 'walk'; ph.sel = null; rerender(); }
    if (a === 'cancel') { ph.menu = null; rerender(); }
  });
}

export default {
  id: 'millionaire',
  name: 'Who Wants to Be a Millionaire',
  blurb: 'Take the hot seat: fifteen questions to a million, three lifelines, and everyone else plays along on their phones.',
  players: [1, 8],
  renderTV,
  renderPhone,
  // Let the big moments breathe when bots run the show.
  get botDelay() {
    if (tv.phase === 'locked') return 2800;
    if (tv.phase === 'reveal') return 3800;
    if (tv.phase === 'seat') return 2600;
    if (tv.phase === 'phone') return 1800;
    if (tv.phase === 'question') return 1300 + Math.random() * 900;
    return 1300;
  },
};
