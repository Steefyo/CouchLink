// Rummikub renderers. The rules and the bots live in rust/games/rummikub (wasm).
// Main screen: the public table of sets and runs, rack counts, the pool and
// the big moments (a big first meld, a joker taken, going out).
// Phone: your rack and a private draft of the table. Tap tiles to pick them
// up, tap a group's + (or New group) to drop them, watch every group's
// check mark, then Done sends the whole new table. Undo all goes back to
// the start of the turn.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

// ------------------------------------------------------------------ tiles

const isJ = (t) => t >= 104;
const col = (t) => Math.floor((t % 52) / 13);
const num = (t) => (t % 13) + 1;
const COLOUR_NAMES = ['red', 'blue', 'orange', 'black'];
const tileName = (t) => (isJ(t) ? 'Joker' : `${COLOUR_NAMES[col(t)]} ${num(t)}`);
const penalty = (t) => (isJ(t) ? 30 : num(t));
const plural = (n, w) => `${n} ${w}${n === 1 ? '' : 's'}`;

const JOKER_FACE = `<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="10"/><circle cx="8.6" cy="9.6" r="1.4" class="f"/><circle cx="15.4" cy="9.6" r="1.4" class="f"/><path d="M7 14.2c1.3 2.2 3 3.2 5 3.2s3.7-1 5-3.2"/></svg>`;

/** A tile's face. `tag` is span (main screen) or button (phone). */
function tile(t, { shown, cls = '', tag = 'span', attrs = '' } = {}) {
  const label = `aria-label="${tileName(t)}${isJ(t) && shown ? ` as ${shown}` : ''}"`;
  if (isJ(t)) {
    return `<${tag} class="rk-t joker ${cls}" ${label} ${attrs}>${JOKER_FACE}${shown ? `<small>${shown}</small>` : ''}</${tag}>`;
  }
  return `<${tag} class="rk-t c${col(t)} ${cls}" ${label} ${attrs}><b>${num(t)}</b><i></i></${tag}>`;
}

// The same group reading as the Rust crate, so the phone can mark its draft.
function asSet(ids) {
  if (ids.length < 3 || ids.length > 4) return null;
  const reals = ids.filter((t) => !isJ(t)).sort((a, b) => col(a) - col(b));
  if (!reals.length) return null;
  const n = num(reals[0]);
  if (reals.some((t) => num(t) !== n)) return null;
  for (let i = 1; i < reals.length; i++) if (col(reals[i]) === col(reals[i - 1])) return null;
  const tiles = [...reals, ...ids.filter(isJ)];
  return { kind: 'set', tiles, shown: tiles.map(() => n), value: n * tiles.length };
}

function asRun(ids) {
  if (ids.length < 3 || ids.length > 13) return null;
  const reals = ids.filter((t) => !isJ(t)).sort((a, b) => num(a) - num(b));
  const jokers = ids.filter(isJ);
  if (!reals.length) return null;
  const c = col(reals[0]);
  if (reals.some((t) => col(t) !== c)) return null;
  for (let i = 1; i < reals.length; i++) if (num(reals[i]) === num(reals[i - 1])) return null;
  const lo = num(reals[0]), hi = num(reals[reals.length - 1]);
  const gaps = hi - lo + 1 - reals.length;
  if (gaps > jokers.length) return null;
  const extra = jokers.length - gaps;
  const top = Math.min(13, hi + extra);
  const bottom = lo - (extra - (top - hi));
  if (bottom < 1) return null;
  const tiles = [], shown = [];
  let ri = 0, ji = 0;
  for (let k = bottom; k <= top; k++) {
    if (ri < reals.length && num(reals[ri]) === k) tiles.push(reals[ri++]);
    else tiles.push(jokers[ji++]);
    shown.push(k);
  }
  return { kind: 'run', tiles, shown, value: shown.reduce((a, b) => a + b, 0) };
}

function readGroup(ids) {
  const s = asSet(ids), r = asRun(ids);
  if (s && r) return r.value >= s.value ? r : s;
  return s || r;
}

/** Rack order: by colour then number (789) or by number then colour (777). */
function sortTiles(ids, mode) {
  const key = (t) => (isJ(t) ? 1000 : mode === 'set' ? num(t) * 10 + col(t) : col(t) * 100 + num(t));
  return [...ids].sort((a, b) => key(a) - key(b) || a - b);
}

function groupHtml(m, { fresh = new Set(), since = 0, cls = '' } = {}) {
  let k = 0;
  const tiles = m.tiles.map((t, i) => {
    const isNew = fresh.has(t);
    const style = isNew ? ` style="--d:${(k++ * 0.09 - since).toFixed(2)}s"` : '';
    return tile(t, { shown: isJ(t) ? m.shown[i] : null, cls: isNew ? 'new' : '', attrs: `data-t="${t}"${style}` });
  }).join('');
  return `<div class="rk-g ${m.kind} ${cls}">${tiles}</div>`;
}

// -------------------------------------------------------------------- TV

const tv = { seq: -1, at: 0, news: [] };

function eventText(e, name) {
  const who = `<b>${name(e.by)}</b>`;
  switch (e.kind) {
    case 'meld': return `${who} opened with ${plural(e.added, 'tile')} <span class="rk-pts">${e.value}</span>`;
    case 'play': return `${who} laid ${plural(e.added, 'tile')}${e.joker ? ' <span class="rk-tag">joker taken</span>' : ''}`;
    case 'draw': return `${who} drew a tile`;
    case 'pass': return `${who} passed`;
    case 'out': return `${who} went out <span class="rk-pts">+${e.value}</span>`;
    case 'stuck': return `Pool empty · ${who} holds the least`;
    default: return '';
  }
}

function moment(events, name, since) {
  const d = `style="--d:${(-since).toFixed(2)}s"`;
  const out = events.find((e) => e.kind === 'out');
  if (out) return `<div class="rk-moment out" ${d}><small>${name(out.by)} went out</small><b>Rummikub!</b></div>`;
  const joker = events.find((e) => e.joker);
  if (joker) return `<div class="rk-moment joker" ${d}><small>${name(joker.by)}</small><b>Joker taken!</b><span>${plural(joker.added, 'tile')} laid</span></div>`;
  const meld = events.find((e) => e.kind === 'meld' && e.value >= 40);
  if (meld) return `<div class="rk-moment meld" ${d}><small>${name(meld.by)} opens big</small><b>First meld</b><span>${meld.value} points</span></div>`;
  return '';
}

/** The largest tile that lets every group fit the felt, by packing the rows. */
function fitTiles(felt, table) {
  const cs = getComputedStyle(felt);
  const W = (felt.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight)) * 0.97;
  const H = (felt.clientHeight - parseFloat(cs.paddingTop) - parseFloat(cs.paddingBottom)) * 0.95;
  if (W <= 0 || H <= 0 || !table.length) return;
  for (let w = 60; w >= 18; w -= 2) {
    const gap = Math.max(2, w * 0.06), pad = w * 0.16, ggap = w * 0.34, h = w * 1.42;
    let x = 0, rows = 1;
    for (const g of table) {
      const gw = g.tiles.length * (w + gap) - gap + 2 * pad;
      if (x && x + ggap + gw > W) { rows++; x = gw; } else x += (x ? ggap : 0) + gw;
    }
    if (rows * (h + 2 * pad) + (rows - 1) * ggap <= H) { felt.style.setProperty('--tw', `${w}px`); return; }
  }
  felt.style.setProperty('--tw', '18px');
}

function resultPanel(v, name, color) {
  const R = v.result;
  if (!R) return '';
  const rows = [...v.players].sort((a, b) => (R.gained[b.pid] - R.gained[a.pid]) || (b.total - a.total)).map((p) => {
    const left = R.racks[p.pid] || [];
    const g = R.gained[p.pid];
    return `<tr class="${R.winners.includes(p.pid) ? 'win' : ''}">
      <td><i style="background:${color(p.pid)}"></i>${name(p.pid)}</td>
      <td class="rk-left">${left.length ? left.map((t) => tile(t)).join('') : '<em>empty</em>'}</td>
      <td>${g > 0 ? '+' : g < 0 ? '−' : '±'}${Math.abs(g)}</td><td><b>${p.total}</b></td></tr>`;
  }).join('');
  const title = `${R.winners.map((w) => `<span style="color:${color(w)}">${name(w)}</span>`).join(' & ')} win${R.winners.length > 1 ? '' : 's'} round ${v.round}!`;
  const why = R.kind === 'out'
    ? 'Emptied their rack. Everyone else loses what is left in theirs (a joker costs 30).'
    : 'The pool ran out and nobody could play: the smallest rack wins the difference.';
  return `<div class="rk-result"><h2>${title}</h2><p class="muted">${why}</p>
    <table><thead><tr><th></th><th>Left in rack</th><th>Round</th><th>Total</th></tr></thead><tbody>${rows}</tbody></table>
    <p class="muted">Tap <b>Play again</b> on a phone for the next round</p></div>`;
}

function renderTV(el, v, { players }) {
  useGameCss('rummikub');
  const name = (pid) => esc(players[pid]?.name || '?');
  const color = (pid) => colorById(players[pid]?.color).hex;

  if (tv.seq !== -1 && v.seq !== tv.seq) {
    tv.news = v.log.filter((e) => e.seq > tv.seq);
    tv.at = Date.now();
    if (tv.news.some((e) => e.kind === 'out' || e.kind === 'stuck')) sound('win');
    else if (tv.news.some((e) => e.joker || (e.kind === 'meld' && e.value >= 40))) sound('win');
    else if (tv.news.length) sound('card');
  }
  if (tv.seq === -1) tv.at = 0;
  tv.seq = v.seq;
  const since = (Date.now() - tv.at) / 1000;
  const live = tv.at && since < 4;
  const fresh = new Set(live && v.last && tv.news.some((e) => e.seq === v.last.seq) ? v.last.added : []);
  const marked = new Set(v.last?.added || []);

  const groups = v.table.map((m) => groupHtml(m, {
    fresh, since, cls: m.tiles.some((t) => marked.has(t)) ? 'touched' : '',
  })).join('');
  const felt = v.table.length
    ? `<div class="rk-groups">${groups}</div>`
    : `<div class="rk-empty"><b>The table is empty</b><span>A first meld needs ${v.first_meld} points from your own rack.</span></div>`;

  const seats = v.players.map((p) => {
    const turn = v.phase === 'play' && p.pid === v.turn;
    const win = v.result?.winners.includes(p.pid);
    return `<div class="rk-seat ${turn ? 'turn' : ''} ${win ? 'win' : ''}" style="--pc:${color(p.pid)}">
      <i></i><span class="nm">${name(p.pid)}${players[p.pid]?.bot ? ' <span title="Bot">🤖</span>' : ''}</span>
      <span class="rk-count" title="Tiles in rack"><span class="rk-stack"></span><b>${p.tiles}</b></span>
      <span class="rk-open ${p.opened ? 'on' : ''}">${p.opened ? 'Opened' : `Needs ${v.first_meld}`}</span>
      <b class="rk-total">${p.total}</b>
    </div>`;
  }).join('');

  const log = [...v.log].reverse().slice(0, 5);
  let now;
  if (v.phase === 'play') {
    const p = v.players.find((x) => x.pid === v.turn);
    now = `<div class="rk-now" style="--pc:${color(v.turn)}"><b>${name(v.turn)}</b> ${p?.opened ? 'is at the table…' : 'looks for a first meld…'}</div>`;
  } else {
    now = '<div class="rk-now">Round over</div>';
  }

  el.innerHTML = `<div class="rk-tv" data-seq="${v.seq}">
    <div class="rk-felt ${v.result ? 'ended' : ''}">${felt}${live && !v.result ? moment(tv.news, name, since) : ''}${resultPanel(v, name, color)}</div>
    <aside class="rk-side">
      <div class="rk-cap">Round ${v.round} · ${v.table.length} group${v.table.length === 1 ? '' : 's'} on the table</div>
      ${now}
      <div class="rk-seats">${seats}</div>
      <div class="rk-cap">Last moves</div>
      <ol class="rk-log">${log.length ? log.map((e, i) => `<li class="${i === 0 ? 'first' : ''}">${eventText(e, name)}</li>`).join('') : '<li>No moves yet</li>'}</ol>
      <div class="rk-pool"><span class="rk-stack big"></span><span><b>${v.pool}</b> in the pool${!v.pool && v.passes ? ` · ${v.passes} of ${v.players.length} passed` : ''}</span></div>
    </aside>
  </div>`;
  const f = el.querySelector('.rk-felt');
  if (v.table.length) fitTiles(f, v.table);
  fitLog(el.querySelector('.rk-log'));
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

const ui = { key: null, groups: [], rack: [], sel: new Set(), dirty: false, sort: 'run', seen: null, wasTurn: false, over: null, nextK: 0 };

function resetDraft(v) {
  ui.groups = v.table.map((m) => ({ k: ui.nextK++, ids: [...m.tiles], orig: true }));
  ui.rack = [...v.rack];
  ui.sel = new Set();
  ui.dirty = false;
}

/** Shows a draft group in order: as the set or run it reads as, else sorted. */
function tidy(ids) {
  return readGroup(ids)?.tiles || sortTiles(ids, 'run');
}

function renderPhone(el, v, ctx) {
  useGameCss('rummikub');
  const { send, players } = ctx;
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this game on the main screen.</p>'; return; }
  const name = (pid) => esc(players[pid]?.name || '?');

  // Buzzes: my turn, my big moments, the end of a round.
  const mineNew = ui.seen == null ? [] : v.log.filter((e) => e.seq > ui.seen && e.by === v.me);
  if (mineNew.some((e) => e.kind === 'out')) { vibrate([120, 60, 120, 60, 260], { silent: true }); sound('win'); }
  else if (mineNew.some((e) => e.joker || e.kind === 'meld')) { vibrate([90, 50, 160], { silent: true }); sound('card'); }
  else if (mineNew.length) sound('card');
  if (v.phase === 'over' && ui.over === false && !mineNew.some((e) => e.kind === 'out')) {
    vibrate([60, 40, 60], { silent: true });
    sound(v.result?.winners.includes(v.me) ? 'win' : 'lose');
  }
  if (v.my_turn && !ui.wasTurn) vibrate(40);
  ui.seen = v.seq;
  ui.wasTurn = v.my_turn;
  ui.over = v.phase === 'over';

  el = freshRoot(el);
  if (v.phase === 'over') return renderOverPhone(el, v, ctx, name);

  const key = `${v.round}|${v.seq}|${v.rack.join(',')}`;
  if (key !== ui.key) { ui.key = key; resetDraft(v); }
  const rerender = () => renderPhone(el.parentNode, v, ctx);

  const mineSet = new Set(v.rack);
  const opened = v.opened;
  const placed = ui.groups.flatMap((g) => g.ids).filter((t) => mineSet.has(t));
  const melds = ui.groups.map((g) => readGroup(g.ids));
  const bad = melds.filter((m) => !m).length;
  const newValue = ui.groups.reduce((a, g, i) => a + (g.ids.every((t) => mineSet.has(t)) && melds[i] ? melds[i].value : 0), 0);
  const selPlaced = [...ui.sel].some((t) => mineSet.has(t) && !ui.rack.includes(t));

  // ---- head
  let head;
  if (v.my_turn) {
    head = `<h2>Your turn</h2><p class="muted">${opened
      ? 'Rearrange the table any way you like. Every group must be a set or a run when you finish.'
      : `First meld: new groups from your rack worth ${v.first_meld} or more.`}</p>`;
  } else {
    head = `<h2>${name(v.turn)} is playing</h2><p class="muted">Plan ahead in your draft. It resets when the table changes.</p>`;
  }
  const others = v.players.filter((p) => p.pid !== v.me).map((p) => `<span class="${p.pid === v.turn ? 'turn' : ''}" style="--pc:${colorById(players[p.pid]?.color).hex}"><i></i>${name(p.pid)} <b>${p.tiles}</b></span>`).join('');

  // ---- the draft table
  const canDrop = ui.sel.size > 0;
  const groupsHtml = ui.groups.map((g, gi) => {
    const m = melds[gi];
    const locked = !opened && g.orig;
    const tiles = g.ids.map((t, i) => tile(t, {
      tag: 'button',
      shown: m && isJ(t) ? m.shown[i] : null,
      cls: [ui.sel.has(t) ? 'sel' : '', mineSet.has(t) ? 'mine' : '', locked ? 'locked' : ''].join(' '),
      attrs: `data-id="${t}" ${locked ? 'disabled' : ''}`,
    })).join('');
    const drop = canDrop && !locked ? `<button class="rk-drop" data-drop="${gi}" aria-label="Drop here">+</button>` : '';
    const badge = m
      ? `<span class="rk-badge ok">✓ ${m.kind} ${m.value}</span>`
      : `<span class="rk-badge bad">✗ ${g.ids.length < 3 ? 'needs 3+' : 'not a set or run'}</span>`;
    return `<div class="rk-dg ${m ? 'ok' : 'bad'} ${locked ? 'locked' : ''} ${canDrop && !locked ? 'target' : ''}">${badge}<div class="rk-dt">${tiles}${drop}</div></div>`;
  }).join('');
  const newSlot = canDrop ? '<button class="rk-dg rk-new" data-drop="new"><span>＋ New group</span></button>' : '';
  const tableHtml = ui.groups.length || canDrop
    ? `${groupsHtml}${newSlot}`
    : `<p class="rk-hint">The table is empty. Tap tiles in your rack, then <b>＋ New group</b>.</p>`;

  // ---- status line
  let status = '';
  let ok = false;
  if (ui.sel.size) {
    status = `<span>${plural(ui.sel.size, 'tile')} picked up · tap <b>+</b> on a group or <b>New group</b></span>`;
  } else if (!placed.length) {
    status = ui.dirty ? '<span class="bad">Lay at least one tile from your rack</span>' : `<span>${opened ? 'Tap tiles to pick them up, on the table or in your rack.' : 'Tap tiles in your rack to pick them up.'}</span>`;
  } else if (bad) {
    status = `<span class="bad">${bad === 1 ? 'One group is' : `${bad} groups are`} not a set or run yet</span>`;
  } else if (!opened && newValue < v.first_meld) {
    status = `<span class="bad">First meld: ${newValue} of ${v.first_meld}</span>`;
  } else {
    ok = true;
    status = `<span class="good">${opened ? 'The table is valid' : `First meld worth ${newValue}`} · ${plural(placed.length, 'tile')} from your rack</span>`;
  }

  // ---- rack
  const rackIds = sortTiles(ui.rack, ui.sort);
  const rack = rackIds.map((t) => tile(t, {
    tag: 'button',
    cls: [ui.sel.has(t) ? 'sel' : '', t === v.drawn ? 'drawn' : ''].join(' '),
    attrs: `data-id="${t}"`,
  })).join('');
  const rackPts = v.rack.reduce((a, t) => a + penalty(t), 0);

  // ---- buttons
  let foot;
  if (ui.dirty) {
    foot = `<button class="btn" data-a="undo">Undo all</button>
      <button class="btn primary" data-a="done" ${ok && v.my_turn ? '' : 'disabled'}>${v.my_turn ? (ok ? `Done · ${plural(placed.length, 'tile')}` : 'Done') : 'Not your turn'}</button>`;
  } else if (v.my_turn) {
    foot = `<button class="btn primary" data-a="draw">${v.can_draw ? 'Draw a tile' : 'Pass (pool empty)'}</button>`;
  } else {
    foot = `<div class="pill">${v.pool} in the pool · your rack counts ${rackPts}</div>`;
  }

  el.innerHTML = `<div class="rk-phone">
    <div class="rk-head">${head}<div class="rk-others">${others}<span class="pool">${v.pool} in pool</span></div></div>
    <div class="rk-cap"><span>Table${ui.dirty ? ' · your draft' : ''}</span>${selPlaced ? '<button class="link" data-a="back">Back to rack</button>' : ''}</div>
    <div class="rk-draft">${tableHtml}</div>
    <p class="rk-status">${status}</p>
    <div class="rk-dock">
      <div class="rk-rackhead"><span>Your rack · ${plural(ui.rack.length, 'tile')}</span>
        <span class="rk-sorts"><button class="${ui.sort === 'set' ? 'on' : ''}" data-sort="set">Sort 777</button><button class="${ui.sort === 'run' ? 'on' : ''}" data-sort="run">Sort 789</button></span></div>
      <div class="rk-rack">${rack || '<p class="rk-hint">Every tile is on the table.</p>'}</div>
      <div class="rk-foot">${foot}</div>
    </div>
  </div>`;

  onTap(el, '[data-id]', (b) => {
    const t = +b.dataset.id;
    if (ui.sel.has(t)) ui.sel.delete(t); else ui.sel.add(t);
    rerender();
  });
  onTap(el, '[data-drop]', (b) => {
    const at = b.dataset.drop;
    const moving = [...ui.sel];
    if (!moving.length) return;
    for (const g of ui.groups) g.ids = g.ids.filter((t) => !ui.sel.has(t));
    ui.rack = ui.rack.filter((t) => !ui.sel.has(t));
    if (at === 'new') ui.groups.push({ k: ui.nextK++, ids: tidy(moving), orig: false });
    else {
      const g = ui.groups[+at];
      g.ids = tidy([...g.ids, ...moving]);
    }
    // Tidy the groups the tiles left, and drop the empty ones.
    for (const g of ui.groups) g.ids = tidy(g.ids);
    ui.groups = ui.groups.filter((g) => g.ids.length);
    ui.sel = new Set();
    ui.dirty = true;
    rerender();
  });
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'undo') { resetDraft(v); rerender(); }
    if (a === 'back') {
      const back = [...ui.sel].filter((t) => mineSet.has(t) && !ui.rack.includes(t));
      for (const g of ui.groups) g.ids = tidy(g.ids.filter((t) => !back.includes(t)));
      ui.groups = ui.groups.filter((g) => g.ids.length);
      ui.rack.push(...back);
      back.forEach((t) => ui.sel.delete(t));
      ui.dirty = ui.rack.length !== v.rack.length || ui.groups.some((g) => !g.orig) || ui.groups.length !== v.table.length;
      rerender();
    }
    if (a === 'draw') send({ type: 'draw' });
    if (a === 'done' && ok && v.my_turn) send({ type: 'play', groups: ui.groups.map((g) => g.ids) });
  });
  onTap(el, '[data-sort]', (b) => { ui.sort = b.dataset.sort; rerender(); });
}

function renderOverPhone(el, v, { send }, name) {
  const R = v.result;
  const won = R.winners.includes(v.me);
  const mine = R.racks[v.me] || [];
  const title = won ? (R.winners.length > 1 ? 'A shared win!' : R.kind === 'out' ? 'Rummikub! You win' : 'You win the round') : `${R.winners.map(name).join(' & ')} win${R.winners.length > 1 ? '' : 's'}`;
  const rows = [...v.players].sort((a, b) => b.total - a.total).map((p) => {
    const g = R.gained[p.pid];
    return `<li class="${p.pid === v.me ? 'me' : ''}"><span>${p.pid === v.me ? 'You' : name(p.pid)}</span>
      <span class="muted">${g > 0 ? '+' : g < 0 ? '−' : '±'}${Math.abs(g)}</span><b>${p.total}</b></li>`;
  }).join('');
  el.innerHTML = `<div class="rk-phone rk-end">
    <h2>${title}</h2>
    <p class="muted">${R.kind === 'out' ? 'The round ends when a rack is empty.' : 'The pool ran out and nobody could play.'}</p>
    ${mine.length ? `<div class="rk-cap"><span>Left in your rack · −${R.left[v.me]}</span></div><div class="rk-rack small">${mine.map((t) => tile(t)).join('')}</div>` : ''}
    <ol class="rk-scores">${rows}</ol>
    <div class="rk-foot"><button class="btn primary" data-a="rematch">Play again</button></div>
  </div>`;
  onTap(el, '[data-a]', () => send({ type: 'rematch' }));
}

export default {
  id: 'rummikub',
  name: 'Rummikub',
  blurb: 'Sets and runs of numbered tiles. Rearrange the whole table in a private draft on your phone, then lay it on the main screen.',
  players: [2, 4],
  botDelay: 1500,
  renderTV,
  renderPhone,
};
