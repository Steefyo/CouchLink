// Lingo renderers. The rules live in rust/games/lingo (wasm).
// The main screen is the quiz-show board: the word grid with every row's feedback
// (right place: a red square; elsewhere: a yellow circle; not in the word:
// a plain tile), whose turn it is with the row countdown, the scores and
// the Lingo card of the side on turn. After a solve the main screen shows the card
// big while balls roll out of the pot, up to "Lingo!". The secret word
// never reaches a view before the round is over.
// Phones: the host sets up (language, length, format, laps), everyone picks
// a team in team play; the guesser types on an on-screen keyboard with the
// first letter locked in and known letters as hints; the solver draws balls.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const ROWS = ['QWERTYUIOP', 'ASDFGHJKL', 'ZXCVBNM'];
const plural = (n, one, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
const LANGS = { en: 'English', nl: 'Nederlands' };
const FAIL = { unknown: 'not on the list', letter: 'wrong first letter', length: 'wrong length', time: 'time is up' };

/** Inline style that keeps an animation in step across re-renders. */
const since = (t0, extra = 0) => `animation-delay:${Math.round(extra - Math.max(0, performance.now() - t0))}ms`;

function who(players) {
  return {
    name: (pid) => esc(players[pid]?.name || '?'),
    color: (pid) => colorById(players[pid]?.color).hex,
  };
}

function av(players, pid, cls = '') {
  const p = players[pid] || {};
  const initial = p.bot ? '🤖' : esc((String(p.name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="lg-av ${cls} ${p.bot ? 'bot' : ''}" style="--pc:${colorById(p.color).hex}" title="${esc(p.name || '')}">${initial}</span>`;
}

/** A side's name and colour: a team, or the one player. */
function sideOf(v, players, i) {
  const s = v.sides[i];
  if (!s) return { name: '?', color: 'var(--muted)', members: [] };
  if (v.teams) return { name: `Team ${'AB'[i]}`, color: `var(--lg-team${'AB'[i]})`, members: s.members, team: true };
  const pid = s.members[0];
  return { name: esc(players[pid]?.name || '?'), color: colorById(players[pid]?.color).hex, members: s.members };
}

/** Sides from first to last; ties keep seat order. */
const ranked = (v) => v.sides.map((_, i) => i).sort((a, b) => v.ranks[a] - v.ranks[b]);

// ------------------------------------------------------------------ tiles

/** One letter cell. `mark`: c (right place), p (elsewhere), a (not in it). */
function cell(letter, { mark = '', hint = false, fresh = null, cls = '' } = {}) {
  const m = mark ? ` m-${mark}` : '';
  const anim = fresh ? ` fresh" style="${fresh}` : '';
  const label = mark === 'c' ? 'right place' : mark === 'p' ? 'elsewhere' : mark === 'a' ? 'not in the word' : '';
  return `<span class="lg-cell${m}${hint ? ' hint' : ''} ${cls}${anim}"${label ? ` aria-label="${letter} ${label}"` : ''}><i></i><b>${esc(letter || '')}</b></span>`;
}

/** The board: every row, then the row being typed (hints) and empty rows. */
function grid(v, players, { size = 'tv', at = 0, freshRow = -1, typing = null, cursor = -1 } = {}) {
  const W = who(players);
  const len = v.len;
  const total = Math.max(v.max_rows, v.rows.length + (v.phase === 'guess' ? 1 : 0));
  const out = [];
  for (let r = 0; r < total; r++) {
    const row = v.rows[r];
    let cells = '';
    let tag = '';
    let cls = '';
    if (row) {
      const letters = row.word ? [...row.word] : [];
      if (row.fail) {
        cls = 'failed';
        cells = [...Array(len).keys()].map((i) => cell(letters[i] || '', { cls: 'x' })).join('');
        tag = `<span class="lg-why" ${r === freshRow ? `style="${since(at)}"` : ''}>✕ ${FAIL[row.fail]}</span>`;
      } else {
        cells = letters.map((l, i) => cell(l, { mark: row.marks[i], fresh: r === freshRow ? since(at, i * 260) : null })).join('');
      }
      if (row.steal) cls += ' steal';
      const pc = W.color(row.pid);
      tag = `<span class="lg-who" style="--pc:${pc}">${av(players, row.pid, 'sm')}</span>${tag}`;
    } else if (r === v.rows.length && v.phase === 'guess') {
      cls = 'now';
      cells = [...Array(len).keys()].map((i) => {
        const typed = typing ? typing[i] : null;
        if (typed) return cell(typed, { cls: `typed${i === cursor ? ' cursor' : ''}` });
        const k = v.known[i];
        return cell(k || '', { hint: !!k, cls: `${i === cursor ? 'cursor ' : ''}${v.bonus === i && k ? 'bonus' : ''}` });
      }).join('');
      if (v.steal) tag = '<span class="lg-why bonus">Bonus guess</span>';
    } else {
      cls = 'empty';
      cells = [...Array(len).keys()].map(() => cell('')).join('');
    }
    out.push(`<div class="lg-row ${cls}"><span class="lg-n">${r + 1 > v.max_rows ? '+' : r + 1}</span><span class="lg-cells">${cells}</span><span class="lg-tag">${tag}</span></div>`);
  }
  return `<div class="lg-grid ${size}" style="--len:${len};--rows:${total}">${out.join('')}</div>`;
}

/** The whole word, once it's out. */
function reveal(word, { solved, at }) {
  return `<div class="lg-reveal ${solved ? 'solved' : 'missed'}">${[...word].map((l, i) => cell(l, { mark: solved ? 'c' : '', fresh: since(at, i * 120), cls: solved ? '' : 'shown' })).join('')}</div>`;
}

// ------------------------------------------------------------------ cards

function card(v, i, { size = 'sm', fresh = null, at = 0 } = {}) {
  const s = v.sides[i];
  if (!s) return '';
  const line = v.draw && v.draw.side === i ? v.draw.lingo : null;
  const nums = s.card.nums.map((n, c) => {
    const isFresh = fresh != null && n === fresh;
    const on = s.card.marked[c];
    const inLine = line?.includes(c);
    const style = isFresh ? ` style="${since(at, 700)}"` : inLine ? ` style="${since(at, 900 + line.indexOf(c) * 120)}"` : '';
    return `<span class="lg-num ${on ? 'on' : ''} ${isFresh ? 'fresh' : ''} ${inLine ? 'line' : ''}"${style}>${n}</span>`;
  }).join('');
  return `<div class="lg-card ${size}"><div class="lg-card-head">${'LINGO'.split('').map((l) => `<b>${l}</b>`).join('')}</div><div class="lg-card-grid">${nums}</div></div>`;
}

function ball(b, { big = false, style = '' } = {}) {
  if (!b) return '';
  if (b.kind === 'red') return `<span class="lg-ball red ${big ? 'big' : ''}" style="${style}" aria-label="Red ball"><b>✕</b></span>`;
  if (b.kind === 'gold') return `<span class="lg-ball gold ${big ? 'big' : ''}" style="${style}" aria-label="Golden ball"><b>★</b></span>`;
  return `<span class="lg-ball green ${big ? 'big' : ''}" style="${style}"><b>${b.n}</b></span>`;
}

/** The pot's contents, as small balls. */
function pot(d) {
  if (!d) return '';
  const g = Math.min(d.greens, 17);
  return `<div class="lg-pot" aria-label="${d.greens} green, ${d.reds} red${d.gold ? ', 1 golden' : ''}">
    ${'<i class="g"></i>'.repeat(g)}${'<i class="r"></i>'.repeat(d.reds)}${d.gold ? '<i class="y"></i>' : ''}</div>`;
}

// -------------------------------------------------------------------- TV

const tv = { seq: -1, at: 0, phase: null, key: null, phaseAt: 0, rowKey: null, rowAt: 0, timer: 0 };

function track(v) {
  const now = performance.now();
  const e = v.last;
  if (e && e.seq !== tv.seq) {
    const first = tv.seq === -1;
    tv.seq = e.seq;
    tv.at = now;
    if (!first) {
      if (e.kind === 'solve' || e.kind === 'lingo') sound('win');
      else if (e.kind === 'ball') sound(e.ball?.kind === 'red' ? 'lose' : e.ball?.kind === 'gold' ? 'win' : 'dice');
      else if (e.kind === 'fail' || e.kind === 'miss' || e.kind === 'pass') sound('lose');
      else sound('card');
    }
  }
  const key = `${v.game}:${v.round}:${v.phase}`;
  if (key !== tv.key) { tv.key = key; tv.phaseAt = now; }
  const rowKey = v.phase === 'guess' ? `${v.game}:${v.round}:${v.rows.length}:${v.guesser}` : null;
  if (rowKey !== tv.rowKey) { tv.rowKey = rowKey; tv.rowAt = now; }
  tv.phase = v.phase;
}

function clockHtml(secs) {
  return `<span class="lg-clock" data-clock style="--f:1"><svg viewBox="0 0 40 40"><circle class="bg" cx="20" cy="20" r="17"/><circle class="fg" cx="20" cy="20" r="17" pathLength="100"/></svg><b>${secs}</b></span>`;
}

function tickClock(root, secs, t0, flashFirst = false) {
  const el = root.querySelector('.lg-clock');
  if (!el) return;
  const left = Math.max(0, secs - (performance.now() - t0) / 1000);
  el.style.setProperty('--f', (left / secs).toFixed(3));
  el.querySelector('b').textContent = Math.ceil(left);
  el.classList.toggle('low', left <= 10);
  if (flashFirst) el.classList.add('on');
}

function scores(v, players, { cards = false } = {}) {
  const W = who(players);
  const rows = ranked(v).map((i) => {
    const s = sideOf(v, players, i);
    const sv = v.sides[i];
    const on = v.phase === 'guess' && v.active === i;
    const gain = sv.gain && v.phase !== 'over' ? `<span class="lg-gain" style="${since(tv.at)}">+${sv.gain}</span>` : '';
    const faces = s.team ? `<span class="lg-faces">${s.members.map((p) => av(players, p, 'sm')).join('')}</span>` : av(players, s.members[0]);
    return `<li class="${on ? 'on' : ''}" style="--sc:${s.color}"><span class="lg-rk">${v.ranks[i]}</span>${faces}<b>${s.team ? s.name : W.name(s.members[0])}</b>${sv.lingos ? `<span class="lg-lingos" title="Lingos">${'●'.repeat(Math.min(sv.lingos, 3))}</span>` : ''}${gain}<span class="lg-pts">${sv.points}</span></li>`;
  }).join('');
  return `<ol class="lg-lb">${rows}</ol>${cards ? '' : ''}`;
}

function legend() {
  return `<div class="lg-legend"><span>${cell('A', { mark: 'c' })}right place</span><span>${cell('B', { mark: 'p' })}elsewhere</span><span>${cell('C', { mark: 'a' })}not in it</span></div>`;
}

function renderTV(el, v, ctx) {
  useGameCss('lingo');
  track(v);
  clearInterval(tv.timer);
  const { players } = ctx;
  const W = who(players);
  let html;

  if (v.phase === 'setup') {
    const per = v.per_lap * v.laps;
    const teamList = (t) => v.order.filter((p) => v.team_of[p] === t);
    const seats = v.teams
      ? `<div class="lg-teams">${[0, 1].map((t) => `<div class="lg-team" style="--sc:var(--lg-team${'AB'[t]})"><h3>Team ${'AB'[t]}</h3>${teamList(t).map((p) => `<span>${av(players, p)}<b>${W.name(p)}</b></span>`).join('') || '<em>nobody yet</em>'}</div>`).join('')}</div>`
      : `<div class="lg-seats">${v.order.map((p) => `<span class="lg-seat">${av(players, p)}<b>${W.name(p)}</b></span>`).join('')}</div>`;
    html = `<div class="lg-tv wide"><div class="lg-title">
      <div class="lg-logo">${[...'LINGO'].map((l, i) => cell(l, { mark: i === 1 || i === 3 ? 'p' : 'c' })).join('')}</div>
      <p class="lg-lead"><b>${W.name(v.host)}</b> sets up on their phone</p>
      <div class="lg-opts">
        <div class="lg-opt"><small>Words</small><b>${LANGS[v.lang]}</b><em>${v.len} letters</em></div>
        <div class="lg-opt"><small>Format</small><b>${v.teams ? 'Two teams' : v.order.length > 1 ? 'Each for themselves' : 'Solo'}</b><em>${plural(per, 'word')}</em></div>
        <div class="lg-opt"><small>Rows</small><b>${v.max_rows}</b><em>${v.turn_secs} s a row</em></div>
      </div>
      ${seats}
      <ul class="lg-how">
        <li>The first letter is given. Guess the word in five rows; ${v.teams ? 'team mates take turns typing' : 'type it on your phone'}.</li>
        <li>A word not on the list, or a time-out, passes the turn: the ${v.teams ? 'other team' : 'next player'} gets one guess with a bonus letter.</li>
        <li>Solve it and draw balls for your Lingo card. A full line is <b>Lingo!</b> A red ball ends the drawing.</li>
      </ul>
      ${legend()}
    </div></div>`;
  } else if (v.phase === 'over') {
    const win = v.winners;
    const names = win.map((i) => sideOf(v, players, i).name);
    const title = win.length > 1 ? `${names.join(' & ')} share the win!` : `${names[0]} ${v.teams ? 'win' : 'wins'}!`;
    const rows = ranked(v).map((i) => {
      const s = sideOf(v, players, i);
      const sv = v.sides[i];
      const faces = s.members.map((p) => av(players, p, s.team ? 'sm' : 'big')).join('');
      return `<li class="${win.includes(i) ? 'win' : ''}" style="--sc:${s.color}"><span class="lg-rk">${v.ranks[i] === 1 ? '🏆' : v.ranks[i]}</span><span class="lg-faces">${faces}</span><b>${s.name}</b>
        <span class="lg-stat">${plural(sv.solved, 'word')} · ${plural(sv.lingos, 'Lingo')}</span><span class="lg-pts">${sv.points}</span></li>`;
    }).join('');
    html = `<div class="lg-tv wide"><div class="lg-over">
      <div class="lg-logo small">${[...'LINGO'].map((l) => cell(l, { mark: 'c' })).join('')}</div>
      <div class="lg-win">${title}</div>
      <p class="lg-lead">${plural(v.rounds, 'word')} played · Rematch on any phone</p>
      <ol class="lg-final">${rows}</ol></div></div>`;
  } else {
    const e = v.last;
    const fresh = e && e.seq === tv.seq;
    const act = sideOf(v, players, v.phase === 'draw' || v.phase === 'result' ? (v.draw?.side ?? v.active) : v.active);
    const top = `<div class="lg-top">
      <span class="lg-round">Word <b>${v.round}</b> of ${v.rounds}</span>
      <span class="lg-chip">${LANGS[v.lang]} · ${v.len} letters</span>
      ${v.phase === 'guess' && v.steal ? `<span class="lg-chip bonus" style="${since(tv.phaseAt)}">Bonus letter!</span>` : ''}
    </div>`;
    let main;
    let side;
    if (v.phase === 'draw' || (v.phase === 'result' && v.draw)) {
      const d = v.draw;
      const lastBall = d.balls[d.balls.length - 1];
      const freshBall = fresh && (e.kind === 'ball' || e.kind === 'lingo') ? lastBall : null;
      const drawn = d.balls.map((b, i) => ball(b, { big: true, style: i === d.balls.length - 1 && freshBall ? since(tv.at) : '' })).join('');
      const s = sideOf(v, players, d.side);
      let msg;
      if (d.lingo) msg = `<div class="lg-lingo" style="${since(tv.at, 900)}">LINGO!<small>+${v.points.lingo}</small></div>`;
      else if (lastBall?.kind === 'red') msg = `<div class="lg-dmsg red" style="${since(tv.at, 500)}">Red ball, the drawing ends</div>`;
      else if (lastBall?.kind === 'gold' && !d.done) msg = `<div class="lg-dmsg gold" style="${since(tv.at, 500)}">Golden ball! +${v.points.gold} and a free draw</div>`;
      else if (d.done) msg = `<div class="lg-dmsg">No Lingo this time</div>`;
      else msg = `<div class="lg-dmsg wait">${av(players, d.pid)} <span><b>${W.name(d.pid)}</b> draws · ${plural(d.left, 'ball')} to go</span></div>`;
      const o = v.outcome;
      main = `<div class="lg-drawing">
        <div class="lg-dhead" style="--sc:${s.color}"><span class="lg-sname">${s.name}</span> solved <b>${esc(v.word || '')}</b> <em>+${o?.points ?? 0}</em></div>
        <div class="lg-dbody">${card(v, d.side, { size: 'big', fresh: freshBall?.kind === 'num' ? freshBall.n : null, at: tv.at })}
          <div class="lg-dside"><div class="lg-tray">${drawn || '<span class="lg-empty-tray">Balls appear here</span>'}</div>${pot(d)}
          <p class="lg-dhelp">Green: a number · <span class="gold">★</span> golden: +${v.points.gold}, draw again · <span class="red">✕</span> red: stop</p></div></div>
        ${msg}
        ${v.phase === 'result' ? `<p class="lg-next">${nextHint(v, players)}</p>` : ''}
      </div>`;
      side = `<aside class="lg-side"><h3>Scores</h3>${scores(v, players)}</aside>`;
    } else {
      const freshRow = fresh && ['row', 'fail', 'pass', 'solve', 'miss'].includes(e.kind) ? v.rows.length - 1 : -1;
      let status;
      if (v.phase === 'guess') {
        const g = v.guesser;
        status = `<div class="lg-turn" style="--sc:${act.color}">${av(players, g, 'big')}<span class="lg-says"><span><b>${W.name(g)}</b>${act.team ? ` <em>for ${act.name}</em>` : ''}</span><small>${v.steal ? 'One bonus guess' : `Row ${v.rows.length + 1} of ${v.max_rows}`}</small></span>${clockHtml(v.turn_secs)}</div>`;
      } else {
        const o = v.outcome;
        if (o?.type === 'solved') {
          const s = sideOf(v, players, o.side);
          status = `<div class="lg-result good" style="--sc:${s.color};${since(tv.phaseAt)}">${av(players, o.pid, 'big')}<span class="lg-says"><span><b>${W.name(o.pid)}</b> got it${o.steal ? ' with the bonus letter' : ` in ${plural(o.row, 'row')}`}!</span><small>+${o.points} · ${nextHint(v, players)}</small></span></div>`;
        } else {
          status = `<div class="lg-result missed" style="${since(tv.phaseAt)}"><span class="lg-says"><span>Nobody got it</span><small>${nextHint(v, players)}</small></span></div>`;
        }
      }
      const banner = v.phase === 'guess' && fresh && (e.kind === 'fail' || e.kind === 'pass')
        ? `<div class="lg-banner" style="${since(tv.at, 600)}">${e.kind === 'pass' ? 'Five rows used' : 'That row doesn\'t count'} · over to <b>${act.name}</b> with a bonus letter</div>` : '';
      main = `<div class="lg-board">${grid(v, players, { at: tv.at, freshRow })}
        ${v.phase === 'result' && v.word ? reveal(v.word, { solved: false, at: tv.phaseAt }) : ''}</div>
        ${banner}${status}`;
      side = `<aside class="lg-side"><h3>Scores</h3>${scores(v, players)}
        <div class="lg-side-card" style="--sc:${act.color}"><h4>${act.name}'s card</h4>${card(v, v.active)}</div>
        ${legend()}</aside>`;
    }
    html = `<div class="lg-tv"><div class="lg-main">${top}${main}</div>${side}</div>`;
  }
  el.innerHTML = html;
  if (v.phase === 'guess') {
    const t0 = tv.rowAt;
    tickClock(el, v.turn_secs, t0);
    tv.timer = setInterval(() => { if (!el.isConnected) { clearInterval(tv.timer); return; } tickClock(el, v.turn_secs, t0); }, 250);
  }
}

function nextHint(v, players) {
  const last = v.round >= v.rounds;
  if (players[v.host]?.bot && v.order.every((p) => players[p]?.bot)) return last ? 'Final scores next' : 'Next word coming up';
  return last ? 'Final scores on any phone' : 'Next word on any phone';
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ph = { seq: -1, key: null, draft: [], t0: 0, timer: 0, sent: null, turn: null, buzzKey: null };

function keyboard(v, active) {
  const st = v.letters || {};
  const rows = ROWS.map((row, r) => `<div class="lg-krow">${r === 2 ? `<button class="lg-k wide" data-a="enter" ${active ? '' : 'disabled'}>Enter</button>` : ''}${[...row].map((l) => {
    const m = st[l];
    return `<button class="lg-k ${m ? `m-${m}` : ''}" data-k="${l}" ${active ? '' : 'disabled'}>${l}</button>`;
  }).join('')}${r === 2 ? `<button class="lg-k wide" data-a="back" aria-label="Delete" ${active ? '' : 'disabled'}>⌫</button>` : ''}</div>`).join('');
  return `<div class="lg-kbd">${rows}</div>`;
}

function seg(name, options, current) {
  return `<div class="lg-seg">${options.map(([val, label]) => `<button class="${String(val) === String(current) ? 'on' : ''}" data-${name}="${val}">${label}</button>`).join('')}</div>`;
}

function renderPhone(el, v, ctx) {
  useGameCss('lingo');
  const { send, players } = ctx;
  clearInterval(ph.timer);
  if (v.spectator) {
    el.innerHTML = `<div class="lg-phone"><div class="lg-pcard"><h2>Watching</h2><p class="muted">This game is under way. You can join the next one from the lobby.</p></div></div>`;
    return;
  }
  const W = who(players);
  const rerender = () => renderPhone(el, v, ctx);

  // Buzz once per event.
  const e = v.last;
  if (e && e.seq !== ph.seq) {
    const first = ph.seq === -1;
    ph.seq = e.seq;
    if (!first) {
      const mine = v.side != null && e.side === v.side;
      if (e.kind === 'lingo' && mine) vibrate([80, 50, 80, 50, 80, 50, 300]);
      else if (e.kind === 'solve' && e.pid === v.me) vibrate([80, 50, 80, 50, 220]);
      else if (e.kind === 'solve' && mine) vibrate([60, 40, 120]);
      else if (e.kind === 'ball' && e.pid === v.me) vibrate(e.ball?.kind === 'red' ? 400 : e.ball?.kind === 'gold' ? [60, 40, 60, 40, 160] : 60);
      else if ((e.kind === 'fail' || e.kind === 'pass') && e.pid === v.me) vibrate(300);
    }
  }
  const turnKey = v.can_guess ? `${v.game}:${v.round}:${v.row}` : null;
  if (turnKey && turnKey !== ph.key) {
    ph.key = turnKey;
    ph.draft = [];
    ph.t0 = performance.now();
    ph.sent = null;
    vibrate(v.steal ? [60, 40, 60] : 50);
  }
  if (!turnKey) ph.key = null;

  const mySide = v.side != null ? sideOf(v, players, v.side) : null;
  const status = v.phase === 'setup' || !mySide ? '' : `<div class="lg-me" style="--sc:${mySide.color}"><span>${mySide.team ? `${mySide.name} · ` : ''}${v.sides[v.side].points} points</span><span>Word ${v.round} of ${v.rounds}</span></div>`;
  let body = '';

  if (v.phase === 'setup') {
    const teamPick = v.teams ? `<div class="lg-pcard"><h3>Your team</h3>${seg('team', [[0, 'Team A'], [1, 'Team B']], v.team)}
      <p class="muted lg-small">${[0, 1].map((t) => `Team ${'AB'[t]}: ${v.order.filter((p) => v.team_of[p] === t).map(W.name).join(', ') || 'nobody'}`).join('<br>')}</p></div>` : '';
    if (v.can_config) {
      const fmt = v.order.length > 1 ? `<div class="lg-field"><small>Format</small>${seg('teams', [[true, 'Two teams'], [false, 'Each for themselves']], v.teams)}</div>` : '';
      body = `<div class="lg-pcard"><h2>Set up Lingo</h2>
        <div class="lg-field"><small>Word list</small>${seg('lang', [['en', 'English'], ['nl', 'Nederlands']], v.lang)}</div>
        <div class="lg-field"><small>Letters</small>${seg('len', [[5, '5 letters'], [6, '6 letters']], v.len)}</div>
        ${fmt}
        <div class="lg-field"><small>Length</small>${seg('laps', v.lap_options.map((n) => [n, `${n * v.per_lap}`]), v.laps)}
          <p class="muted lg-small">${plural(v.laps * v.per_lap, 'word')}${v.teams ? ', the teams start in turn' : v.order.length > 1 ? ', every player starts in turn' : ''}.</p></div></div>
        ${teamPick}
        <button class="btn primary big lg-go" data-a="start">Start</button>`;
    } else {
      body = `<div class="lg-pcard"><h2>Get ready</h2><p class="muted"><b>${W.name(v.host)}</b> is setting up: ${LANGS[v.lang]}, ${v.len} letters.</p>
        <p class="muted lg-small">When it's your row, type a word starting with the given letter on this phone.</p></div>${teamPick}`;
    }
  } else if (v.phase === 'guess') {
    if (v.can_guess) {
      const typing = [v.known[0], ...ph.draft];
      const cursor = typing.length < v.len ? typing.length : -1;
      const full = typing.length === v.len;
      const sending = ph.sent === turnKey;
      body = `<h2 class="lg-h turn">${v.steal ? 'Bonus guess!' : 'Your row!'}</h2>
        <div class="lg-pclock"><i style="--f:1"></i><span>${v.turn_secs}</span></div>
        <div class="lg-pgrid">${grid(v, players, { size: 'ph', typing, cursor })}</div>
        <p class="lg-small muted lg-note">${v.steal ? 'One try, with a bonus letter. ' : ''}A word not on the list passes the turn.</p>
        ${keyboard(v, !sending)}
        <div class="lg-foot"><button class="btn primary big" data-a="enter" ${full && !sending ? '' : 'disabled'}>${sending ? 'Checking…' : full ? `Guess ${esc(typing.join(''))}` : `Type ${v.len - typing.length} more`}</button></div>`;
    } else {
      const g = v.guesser;
      const act = sideOf(v, players, v.active);
      body = `<h2 class="lg-h">${W.name(g)} is guessing${act.team ? ` for ${act.name}` : ''}</h2>
        <div class="lg-pgrid">${grid(v, players, { size: 'ph' })}</div>
        <p class="lg-pwait">${v.side === v.active && act.team ? 'Help your team mate out loud!' : 'Watch the main screen'}</p>`;
    }
  } else if (v.phase === 'draw') {
    const d = v.draw;
    const last = d.balls[d.balls.length - 1];
    if (v.can_draw) {
      body = `<h2 class="lg-h turn">Draw for your card!</h2>
        <div class="lg-pdraw">${card(v, d.side, { size: 'ph' })}
          <div class="lg-ptray">${d.balls.map((b) => ball(b)).join('') || '<span class="muted">No balls yet</span>'}</div></div>
        ${last?.kind === 'gold' ? `<p class="lg-gold-note">Golden ball: +${v.points.gold} and a free draw</p>` : ''}
        <button class="btn primary big lg-draw" data-a="ball">🎱 Draw a ball <small>${plural(d.left, 'draw')} left</small></button>
        <p class="muted lg-small lg-note">${d.greens} green, ${d.reds} red${d.gold ? ', 1 golden' : ''} in the pot. A red ball ends it.</p>`;
    } else {
      const s = sideOf(v, players, d.side);
      body = `<h2 class="lg-h">${W.name(d.pid)} draws${s.team ? ` for ${s.name}` : ''}</h2>
        <div class="lg-pdraw">${card(v, d.side, { size: 'ph' })}<div class="lg-ptray">${d.balls.map((b) => ball(b)).join('')}</div></div>`;
    }
  } else if (v.phase === 'result') {
    const o = v.outcome;
    const solved = o?.type === 'solved';
    const mine = solved && o.side === v.side;
    const gain = v.side != null ? v.sides[v.side].gain : 0;
    const lingo = v.draw?.lingo && v.draw.side === v.side;
    body = `<div class="lg-reveal-ph">${reveal(v.word || '', { solved, at: -1e9 })}</div>
      <div class="lg-res ${mine ? 'good' : solved ? 'none' : 'bad'}">
        <div class="lg-big">${lingo ? 'LINGO!' : mine ? (o.pid === v.me ? 'You got it!' : 'Your side got it!') : solved ? `${W.name(o.pid)} got it` : 'Nobody got it'}</div>
        <p>${gain ? `+${gain} this word` : 'No points this word'}</p></div>
      <button class="btn primary big lg-go" data-a="next">${v.round >= v.rounds ? 'Final scores' : 'Next word'}</button>`;
  } else {
    const won = v.side != null && v.winners.includes(v.side);
    const sv = v.side != null ? v.sides[v.side] : null;
    body = `<div class="lg-res ${won ? 'good' : 'none'}"><div class="lg-big">${won ? (v.winners.length > 1 ? 'Shared win!' : mySide.team ? 'Your team wins! 🏆' : 'You win! 🏆') : `Place ${v.ranks[v.side]}`}</div>
      <p>${sv ? `${sv.points} points · ${plural(sv.solved, 'word')} · ${plural(sv.lingos, 'Lingo')}` : ''}</p></div>
      <button class="btn primary big lg-go" data-a="rematch">Rematch</button>`;
  }

  const root = freshRoot(el);
  root.innerHTML = `<div class="lg-phone">${status}${body}</div>`;

  // The row countdown; at zero this phone tells the main screen the turn passes.
  if (v.can_guess) {
    const tick = () => {
      const left = Math.max(0, v.turn_secs - (performance.now() - ph.t0) / 1000);
      const bar = root.querySelector('.lg-pclock');
      if (bar) {
        bar.querySelector('i').style.setProperty('--f', (left / v.turn_secs).toFixed(3));
        bar.querySelector('span').textContent = Math.ceil(left);
        bar.classList.toggle('low', left <= 10);
      }
      if (left <= 0 && ph.sent !== turnKey) {
        ph.sent = turnKey;
        clearInterval(ph.timer);
        send({ type: 'timeout', row: v.row });
      }
    };
    tick();
    ph.timer = setInterval(() => { if (!root.isConnected) { clearInterval(ph.timer); return; } tick(); }, 250);
  }

  const submit = () => {
    const word = [v.known[0], ...ph.draft].join('');
    if (word.length !== v.len || ph.sent === turnKey) return;
    ph.sent = turnKey;
    vibrate(20, { silent: true });
    send({ type: 'guess', word });
    rerender();
    // If the main screen ignores it, free the keyboard again.
    const key = turnKey;
    setTimeout(() => { if (ph.sent === key && ph.key === key) { ph.sent = null; rerender(); } }, 4000);
  };
  onTap(root, '[data-k]', (b) => {
    if (!v.can_guess || ph.sent === turnKey) return;
    if (ph.draft.length + 1 >= v.len) return;
    ph.draft.push(b.dataset.k);
    vibrate(8, { silent: true });
    rerender();
  });
  onTap(root, '[data-lang]', (b) => send({ type: 'config', lang: b.dataset.lang }));
  onTap(root, '[data-len]', (b) => send({ type: 'config', len: +b.dataset.len }));
  onTap(root, '[data-teams]', (b) => send({ type: 'config', teams: b.dataset.teams === 'true' }));
  onTap(root, '[data-laps]', (b) => send({ type: 'config', laps: +b.dataset.laps }));
  onTap(root, '[data-team]', (b) => send({ type: 'team', team: +b.dataset.team }));
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'start') send({ type: 'start' });
    if (a === 'back' && ph.draft.length) { ph.draft.pop(); rerender(); }
    if (a === 'enter') submit();
    if (a === 'ball') { b.disabled = true; send({ type: 'ball' }); }
    if (a === 'next') send({ type: 'next', round: v.round - 1 });
    if (a === 'rematch') send({ type: 'rematch' });
  });
}

export default {
  id: 'lingo',
  name: 'Lingo',
  blurb: 'Guess the word from its first letter in five rows, then draw balls for a full line on your Lingo card.',
  players: [1, 8],
  renderTV,
  renderPhone,
  // Let rows flip in and balls roll before bots move on.
  get botDelay() {
    if (tv.phase === 'guess') return 2600 + Math.random() * 1200;
    if (tv.phase === 'draw') return 2600;
    if (tv.phase === 'result') return 5000;
    return 1500;
  },
};
