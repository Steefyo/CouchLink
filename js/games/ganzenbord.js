// Ganzenbord (the Game of the Goose) renderers. The rules live in
// rust/games/ganzenbord (wasm). The main screen is the board: a spiral of 63 squares
// drawn in SVG, every goose token, the two dice and the story of each throw.
// The phone is the dice: the current player taps to roll, the dice tumble on
// both screens, then the token hops square by square, flies on from geese,
// crosses the bridge, gets lost in the maze, falls in the well... Big moments
// get a banner on the main screen and a buzz on the affected phone.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const FINISH = 63;
const GEESE = new Set([5, 9, 14, 18, 23, 27, 32, 36, 41, 45, 50, 54, 59]);
// The special squares, with their Dutch names.
const SPECIAL = {
  6: { icon: 'bridge', nl: 'Brug', en: 'The bridge' },
  19: { icon: 'inn', nl: 'Herberg', en: 'The inn' },
  31: { icon: 'well', nl: 'Put', en: 'The well' },
  42: { icon: 'maze', nl: 'Doolhof', en: 'The maze' },
  52: { icon: 'prison', nl: 'Gevangenis', en: 'The prison' },
  58: { icon: 'death', nl: 'Dood', en: 'Death' },
  63: { icon: 'goose', nl: 'Einde', en: 'The finish' },
};
const squareIcon = (s) => (GEESE.has(s) ? 'goose' : SPECIAL[s]?.icon || null);
const squareName = (s) => {
  if (!s) return 'Start';
  if (GEESE.has(s)) return `${s} · Gans`;
  return SPECIAL[s] ? `${s} · ${SPECIAL[s].nl}` : `${s}`;
};

// ------------------------------------------------------------------ geometry
// An Archimedean spiral running clockwise inwards from the bottom left. Its
// centre line is cut into 62 equal lengths; square 63 is the open middle.

const CX = 500, CY = 500, R0 = 446, W = 92, PHI0 = 0.75 * Math.PI;
const TE = ((R0 - 190) / W) * 2 * Math.PI;
const rc = (t) => R0 - (W * t) / (2 * Math.PI);
const P = (r, t) => [CX + r * Math.cos(PHI0 + t), CY + r * Math.sin(PHI0 + t)];
const START = { x: 92, y: 908, r: 80 };

const GEO = (() => {
  const N = 6000, ts = [0], ss = [0];
  for (let i = 1; i <= N; i++) {
    const t = (TE * i) / N, dt = TE / N;
    ts.push(t);
    ss.push(ss[i - 1] + rc(t - dt / 2) * dt);
  }
  const L = ss[N] / 62;
  const thetaAt = (s) => {
    let lo = 0, hi = N;
    while (hi - lo > 1) { const m = (lo + hi) >> 1; if (ss[m] < s) lo = m; else hi = m; }
    const f = (s - ss[lo]) / (ss[hi] - ss[lo] || 1);
    return ts[lo] + f * (ts[hi] - ts[lo]);
  };
  const cells = [];
  const f = (n) => n.toFixed(1);
  for (let i = 1; i <= 62; i++) {
    const a = thetaAt((i - 1) * L), b = i === 62 ? TE : thetaAt(i * L), m = (a + b) / 2;
    const outer = [], inner = [];
    for (let k = 0; k <= 10; k++) {
      const t = a + ((b - a) * k) / 10;
      outer.push(P(rc(t) + W / 2, t));
      inner.unshift(P(rc(t) - W / 2, t));
    }
    const d = `M${outer.map((p) => p.map(f).join(' ')).join('L')}L${inner.map((p) => p.map(f).join(' ')).join('L')}Z`;
    const [x, y] = P(rc(m), m);
    const [nx, ny] = P(rc(m) + 27, m);
    const [ix, iy] = P(rc(m) - 9, m);
    cells[i] = { d, x, y, nx, ny, ix, iy };
  }
  // The open middle, square 63.
  const hole = [];
  for (let k = 0; k <= 80; k++) {
    const t = TE - 2 * Math.PI + (2 * Math.PI * k) / 80;
    hole.push(P(rc(t) - W / 2, t));
  }
  let A = 0, hx = 0, hy = 0;
  for (let i = 0; i < hole.length; i++) {
    const [x0, y0] = hole[i], [x1, y1] = hole[(i + 1) % hole.length];
    const c = x0 * y1 - x1 * y0;
    A += c; hx += (x0 + x1) * c; hy += (y0 + y1) * c;
  }
  A /= 2;
  cells[63] = { d: `M${hole.map((p) => p.map(f).join(' ')).join('L')}Z`, x: hx / (6 * A), y: hy / (6 * A) };
  return cells;
})();

const center = (s) => (s ? { x: GEO[s].x, y: GEO[s].y } : { x: START.x, y: START.y + 6 });

// --------------------------------------------------------------------- art
// Original illustrations, each drawn in a -50..50 box.

const ART = {
  goose: `<path class="gz-ink-feet" d="M-8 26 l-6 10 h12 Z M6 26 l-4 10 h12 Z"/>
    <path class="gz-ink-white" d="M-40 6 L-30 -6 Q-14 -2 6 0 Q14 -2 16 -10 Q14 -30 22 -38 Q34 -44 36 -32 Q30 -26 28 -14 Q30 0 26 10 Q18 30 -10 30 Q-34 28 -40 6 Z"/>
    <path class="gz-ink-line" d="M-22 8 Q-8 18 10 8"/>
    <path class="gz-ink-beak" d="M35 -36 L48 -31 L35 -28 Z"/>
    <circle class="gz-ink-dark" cx="27" cy="-34" r="2.8"/>`,
  bridge: `<path class="gz-ink-water" d="M-46 34 q8 -5 16 0 t16 0 t16 0 t16 0 t16 0 t16 0"/>
    <path class="gz-ink-stone" d="M-46 28 V-6 H46 V28 H30 A30 24 0 0 0 -30 28 Z"/>
    <path class="gz-ink-line" d="M-46 -6 H46 M-40 -6 V-20 M-20 -6 V-20 M0 -6 V-20 M20 -6 V-20 M40 -6 V-20 M-44 -20 H44"/>`,
  inn: `<rect class="gz-ink-wall" x="-30" y="-6" width="50" height="40" rx="2"/>
    <path class="gz-ink-roof" d="M-38 -4 L-5 -36 L28 -4 Z"/>
    <rect class="gz-ink-dark" x="-12" y="12" width="14" height="22" rx="7"/>
    <rect class="gz-ink-glow" x="6" y="4" width="10" height="10"/>
    <path class="gz-ink-line" d="M20 -10 H44 M38 -10 V-4"/>
    <rect class="gz-ink-sign" x="31" y="-4" width="15" height="13" rx="2"/>
    <path class="gz-ink-glow" d="M35 -1 h6 v8 h-6 Z"/>`,
  well: `<path class="gz-ink-roof" d="M-34 -28 L0 -46 L34 -28 Z"/>
    <path class="gz-ink-line" d="M-24 -28 V4 M24 -28 V4 M-24 -16 H24 M0 -16 V-2"/>
    <path class="gz-ink-wood" d="M-6 -4 h12 l-2 10 h-8 Z"/>
    <rect class="gz-ink-stone" x="-30" y="4" width="60" height="30" rx="5"/>
    <path class="gz-ink-line" d="M-30 19 H30 M-14 4 V19 M10 4 V19 M-2 19 V34 M20 19 V34 M-20 19 V34"/>`,
  maze: `<rect class="gz-ink-hedge" x="-40" y="-40" width="80" height="80" rx="10"/>
    <path class="gz-ink-path" d="M-30 -30 H30 V30 H-18 M-30 -30 V30 M-18 30 V-18 H18 V18 H-6 V-6 H6"/>`,
  prison: `<path class="gz-ink-stone" d="M-34 40 V-30 H-24 V-40 H-12 V-30 H-4 V-40 H8 V-30 H16 V-40 H28 V-30 H34 V40 Z"/>
    <rect class="gz-ink-dark" x="-18" y="-16" width="36" height="34" rx="4"/>
    <path class="gz-ink-bars" d="M-10 -16 V18 M0 -16 V18 M10 -16 V18 M-18 1 H18"/>`,
  death: `<path class="gz-ink-grass" d="M-42 40 Q-30 28 -20 34 Q-6 26 0 34 Q12 26 22 34 Q32 28 42 40 Z"/>
    <path class="gz-ink-stone" d="M-24 36 V-12 A24 24 0 0 1 24 -12 V36 Z"/>
    <path class="gz-ink-line" d="M0 -22 V6 M-10 -12 H10"/>
    <circle class="gz-ink-flower" cx="-30" cy="30" r="4.5"/><circle class="gz-ink-glow" cx="-30" cy="30" r="1.8"/>`,
  start: `<path class="gz-ink-line" d="M-30 0 H26 M12 -14 L28 0 L12 14"/>`,
};

// Art is inlined (no <symbol>/<use>), so screens never depend on ids elsewhere.
const use = (k, x, y, sz) => `<svg x="${(x - sz / 2).toFixed(1)}" y="${(y - sz / 2).toFixed(1)}" width="${sz}" height="${sz}" viewBox="-50 -50 100 100" overflow="visible">${ART[k]}</svg>`;
/** A small stand-alone icon for HTML (log rows, phone chips). */
const icon = (k, cls = '') => `<svg class="gz-ico ${cls}" viewBox="-50 -50 100 100" aria-hidden="true">${ART[k] || ''}</svg>`;

function boardSVG(tokens, reach, reachColor) {
  let cells = '';
  for (let s = 1; s <= 62; s++) {
    const c = GEO[s], ic = squareIcon(s);
    const kind = GEESE.has(s) ? 'goose' : SPECIAL[s] ? `sp ${SPECIAL[s].icon}` : `c${s % 4}`;
    cells += `<path class="gz-cell ${kind} ${reach?.has(s) ? 'reach' : ''}" d="${c.d}"/>`;
    if (ic) {
      cells += `<g class="gz-art">${use(ic, c.ix, c.iy, ic === 'goose' ? 58 : 60)}</g>`;
      cells += `<text class="gz-num small" x="${c.nx.toFixed(1)}" y="${(c.ny + 7).toFixed(1)}" text-anchor="middle">${s}</text>`;
    } else {
      cells += `<text class="gz-num" x="${c.x.toFixed(1)}" y="${(c.y + 11).toFixed(1)}" text-anchor="middle">${s}</text>`;
    }
  }
  const h = GEO[63];
  return `<svg class="gz-svg" viewBox="0 0 1000 1000" style="--reach:${reachColor || 'transparent'}">
    <rect class="gz-field" x="0" y="0" width="1000" height="1000" rx="36"/>
    <g class="gz-deco">${use('goose', 905, 92, 90)}<text class="gz-title" x="40" y="70">Ganzenbord</text>
      <path class="gz-reeds" d="M872 962 q4 -40 -6 -70 M888 966 q2 -50 12 -80 M904 964 q-2 -30 -14 -50 M856 966 q-2 -24 -18 -40"/></g>
    <g>${cells}</g>
    <path class="gz-cell finish ${reach?.has(63) ? 'reach' : ''}" d="${h.d}"/>
    <g class="gz-art">${use('goose', h.x, h.y - 18, 150)}</g>
    <text class="gz-finish" x="${h.x.toFixed(1)}" y="${(h.y + 76).toFixed(1)}" text-anchor="middle">63</text>
    <circle class="gz-start" cx="${START.x}" cy="${START.y}" r="${START.r}"/>
    <text class="gz-start-label" x="${START.x}" y="${START.y - 44}" text-anchor="middle">START</text>
    <g class="gz-toks">${tokens}</g>
  </svg>`;
}

function tokenSVG(pid, color, name, cur) {
  return `<g class="gz-tok ${cur ? 'cur' : ''}" id="gz-tok-${esc(pid)}" transform="translate(${START.x} ${START.y})">
    <ellipse class="shadow" cx="0" cy="22" rx="22" ry="7"/>
    <circle class="ring" r="31" style="stroke:${color}"/>
    <circle class="disc" r="23" style="fill:${color}"/>
    <text y="8.5" text-anchor="middle">${esc((name || '?').trim().charAt(0).toUpperCase())}</text>
  </g>`;
}

// ----------------------------------------------------------------- timeline
// Ms from when the main screen receives a throw. The phone uses the same numbers.
const T = { tumble: 800, hop0: 950, hop: 175, pre: 380, glide: 850, settle: 450, stop: 1100, freed: 700, win: 900, skip: 1300, release: 1600 };

function legTimes(e) {
  let at = T.hop0;
  return e.legs.map((l, i) => {
    const pre = i === 0 ? 0 : T.pre;
    const start = at + pre;
    const end = start + (l.kind === 'move' || l.kind === 'goose' ? l.path.length * T.hop : T.glide);
    at = end;
    return { ...l, cue: at - (end - start) - pre, start, end };
  });
}
function rollTimes(e) {
  const legs = legTimes(e);
  const legsEnd = legs.length ? legs[legs.length - 1].end : T.hop0;
  let end = legsEnd + (e.stop ? T.stop : T.settle);
  if (e.freed) end += T.freed;
  if (e.win) end += T.win;
  return { legs, legsEnd, end };
}
const duration = (e) => (e.type === 'roll' ? rollTimes(e).end : e.type === 'skip' ? T.skip : T.release);

const PIPS = { 1: [4], 2: [0, 8], 3: [0, 4, 8], 4: [0, 2, 6, 8], 5: [0, 2, 4, 6, 8], 6: [0, 2, 3, 5, 6, 8] };
function dieFace(n) {
  const on = new Set(PIPS[n] || []);
  let h = '';
  for (let i = 0; i < 9; i++) h += `<i class="${on.has(i) ? 'on' : ''}"></i>`;
  return h;
}
const dieHTML = (n, cls = '') => `<div class="gz-die ${cls}">${n ? dieFace(n) : '<b>?</b>'}</div>`;
const diceHTML = (d, cls = '') => `<div class="gz-dice">${dieHTML(d?.[0], cls)}${dieHTML(d?.[1], cls)}</div>`;

const STOP_TEXT = { inn: 'stops at the inn (Herberg), misses a turn', well: 'falls into the well (Put)', prison: 'is locked in the prison (Gevangenis)' };

function effectWord(e, name) {
  if (e.win) return 'reaches 63 and wins!';
  const kinds = e.legs.map((l) => l.kind);
  const bits = [];
  if (kinds.includes('lucky')) bits.push(`lucky first throw, straight to ${e.to}`);
  const g = kinds.filter((k) => k === 'goose').length;
  if (g) bits.push(g > 1 ? `${g} geese in a row` : 'a goose');
  if (e.bounce) bits.push('bounces off 63');
  if (kinds.includes('bridge')) bits.push('crosses the bridge (Brug)');
  if (kinds.includes('maze')) bits.push('lost in the maze (Doolhof)');
  if (kinds.includes('death')) bits.push('death (Dood): back to the start');
  if (e.stop) bits.push(STOP_TEXT[e.stop]);
  if (e.freed) bits.push(`and rescues ${name(e.freed)}`);
  const head = kinds.includes('death') ? '' : `${e.from || 'start'} → ${e.to}`;
  return [head, ...bits].filter(Boolean).join(', ');
}

// ---------------------------------------------------------------------- TV

const tv = { seen: null, game: null, queue: [], el: null, args: null, looping: false, faceAt: 0 };

function queueEvents(v) {
  if (tv.game !== v.game || tv.seen === null || v.seq < tv.seen) {
    tv.game = v.game; tv.seen = v.seq; tv.queue = [];
    return;
  }
  const now = performance.now();
  let at = tv.queue.length ? tv.queue[tv.queue.length - 1].end : now;
  for (const e of v.log) {
    if (e.seq <= tv.seen) continue;
    const start = Math.max(now, at);
    tv.queue.push({ e, start, end: start + duration(e) });
    at = start + duration(e);
  }
  tv.seen = v.seq;
}

const activeEvent = (now) => tv.queue.find((q) => now >= q.start && now < q.end) || null;

/** Where pid's token is at `now`: {sq} resting or {x, y, moving}. */
function tokenSpot(pid, v, now) {
  const q = tv.queue.find((x) => x.e.type === 'roll' && x.e.by === pid && now < x.end);
  if (!q) return { sq: v.seats[pid].pos };
  const e = q.e, t = now - q.start;
  let prev = e.from;
  if (now < q.start) return { sq: prev };
  for (const l of rollTimes(e).legs) {
    if (t < l.start) return { sq: prev };
    if (t < l.end) {
      const ease = (f) => (f < 0.5 ? 2 * f * f : 1 - (-2 * f + 2) ** 2 / 2);
      if (l.kind === 'move' || l.kind === 'goose') {
        const k = Math.min(l.path.length - 1, Math.floor((t - l.start) / T.hop));
        const f = (t - l.start - k * T.hop) / T.hop;
        const a = center(k === 0 ? prev : l.path[k - 1]), b = center(l.path[k]);
        const g = ease(f);
        return { x: a.x + (b.x - a.x) * g, y: a.y + (b.y - a.y) * g - Math.sin(Math.PI * f) * (l.kind === 'goose' ? 52 : 34), moving: true };
      }
      const f = (t - l.start) / T.glide, g = ease(f);
      const a = center(prev), b = center(l.path[0]);
      return { x: a.x + (b.x - a.x) * g, y: a.y + (b.y - a.y) * g - Math.sin(Math.PI * f) * 120, moving: true, fly: l.kind };
    }
    prev = l.path[l.path.length - 1];
  }
  return { sq: e.to };
}

const OFF = [[[0, 0]], [[-15, -9], [15, 9]], [[-16, -12], [16, -12], [0, 14]], [[-15, -14], [15, -14], [-15, 14], [15, 14]],
  [[-18, -16], [18, -16], [0, 0], [-18, 16], [18, 16]], [[-20, -14], [0, -14], [20, -14], [-20, 14], [0, 14], [20, 14]]];

function placeTokens(v, now) {
  const spots = Object.fromEntries(v.order.map((p) => [p, tokenSpot(p, v, now)]));
  const here = {};
  for (const p of v.order) if ('sq' in spots[p]) (here[spots[p].sq] ||= []).push(p);
  for (const p of v.order) {
    const s = spots[p];
    let xy = s, scale = s.moving ? 1.15 : 1;
    if ('sq' in s) {
      const g = here[s.sq], k = g.indexOf(p);
      if (s.sq === 0) {
        xy = { x: START.x + ((k % 3) - 1) * 46, y: START.y + 4 + Math.floor(k / 3) * 42 - (g.length > 3 ? 14 : 0) };
        scale = 0.85;
      } else {
        const c = center(s.sq), spread = s.sq === FINISH ? 2.2 : 1, o = OFF[Math.min(g.length, 6) - 1][Math.min(k, 5)];
        xy = { x: c.x + o[0] * spread, y: c.y + o[1] * spread + (s.sq === FINISH ? 40 : 0) };
        scale = g.length > 1 && s.sq !== FINISH ? 0.72 : 1;
      }
    }
    const el = tv.el.querySelector(`#gz-tok-${CSS.escape(p)}`);
    if (el) {
      el.setAttribute('transform', `translate(${xy.x.toFixed(1)} ${xy.y.toFixed(1)}) scale(${scale})`);
      el.classList.toggle('moving', !!s.moving);
      el.classList.toggle('ghost', s.fly === 'death');
    }
  }
  const toks = tv.el.querySelector('.gz-toks');
  const mover = v.order.find((p) => spots[p].moving);
  if (toks && mover) {
    const g = tv.el.querySelector(`#gz-tok-${CSS.escape(mover)}`);
    if (g && toks.lastElementChild !== g) toks.append(g);
  }
}

function story(v, now, name) {
  const q = activeEvent(now);
  if (q) {
    const e = q.e, t = now - q.start;
    if (e.type === 'skip') return { title: `${name(e.by)} misses a turn`, sub: 'Still resting at the inn (Herberg)', by: e.by };
    if (e.type === 'release') return { title: `${name(e.by)} is let out`, sub: `Everyone was stuck, so the longest waiter leaves the ${e.from === 'well' ? 'well (Put)' : 'prison (Gevangenis)'}`, by: e.by };
    if (t < T.tumble) return { title: `${name(e.by)} is rolling…`, sub: 'The dice are tumbling', dice: 'tumble', by: e.by };
    const tm = rollTimes(e);
    const total = e.dice[0] + e.dice[1];
    const sub = t < tm.legsEnd ? `${e.from || 'Start'} → … ${e.legs.length > 1 ? `(${e.legs.length - 1} more!)` : ''}` : effectWord(e, name).replace(/^./, (c) => c.toUpperCase());
    return { title: `${name(e.by)} threw ${e.dice[0]} + ${e.dice[1]} = ${total}`, sub: t < tm.legsEnd ? `Hopping ${total} squares` : sub, dice: e.dice, by: e.by };
  }
  const last = [...v.log].reverse().find((e) => e.type === 'roll');
  if (v.phase === 'setup') return { title: 'Welcome to Ganzenbord', sub: `${name(v.host)} starts the game on their phone`, dice: null };
  if (v.phase === 'over') return { title: `${name(v.winner)} wins!`, sub: `Reached 63 in round ${v.round}`, dice: last?.dice, by: v.winner };
  return { title: `${name(v.turn)}'s turn`, sub: 'Tap the dice on your phone to roll', dice: last?.dice, by: v.turn, idle: true };
}

const BANNER = {
  goose: (l, e) => ({ kind: 'goose', ic: 'goose', big: 'Gans! Fly on', small: `Another ${e.dice[0] + e.dice[1]} squares` }),
  bridge: () => ({ kind: 'good', ic: 'bridge', big: 'Brug · The bridge', small: 'Across to 12' }),
  maze: () => ({ kind: 'bad', ic: 'maze', big: 'Doolhof · The maze', small: 'Lost! Back to 39' }),
  death: () => ({ kind: 'dark', ic: 'death', big: 'Dood · Death', small: 'Back to the start' }),
  lucky: (l, e) => ({ kind: 'gold', ic: 'goose', big: 'Lucky first throw!', small: `${e.dice[0]} + ${e.dice[1]}: straight to ${l.path[0]}` }),
};

function moment(v, now, name) {
  const q = activeEvent(now);
  if (!q) return null;
  const e = q.e, t = now - q.start;
  if (e.type === 'skip') return { kind: 'bad', ic: 'inn', big: 'Herberg · The inn', small: `${name(e.by)} misses this turn`, key: e.seq };
  if (e.type === 'release') return { kind: 'good', ic: e.from, big: 'Free at last!', small: `${name(e.by)} gets out`, key: e.seq };
  const tm = rollTimes(e);
  if (t >= tm.legsEnd) {
    const k = `${e.seq}end`;
    if (e.win) return { kind: 'gold', ic: 'goose', big: '63! The finish', small: `${name(e.by)} wins the race`, key: k };
    if (e.freed && t >= tm.legsEnd + T.stop) return { kind: 'good', ic: e.stop, big: 'Rescued!', small: `${name(e.freed)} climbs out, ${name(e.by)} takes their place`, key: k + 'f' };
    if (e.stop === 'inn') return { kind: 'bad', ic: 'inn', big: 'Herberg · The inn', small: 'Miss a turn', key: k };
    if (e.stop === 'well') return { kind: 'bad', ic: 'well', big: 'Put · The well', small: 'Wait until someone else falls in', key: k };
    if (e.stop === 'prison') return { kind: 'bad', ic: 'prison', big: 'Gevangenis · The prison', small: 'Wait to be rescued', key: k };
    return null;
  }
  const legs = tm.legs;
  for (let i = legs.length - 1; i >= 1; i--) {
    if (t >= legs[i].cue) return { ...BANNER[legs[i].kind](legs[i], e), key: `${e.seq}l${i}`, at: legs[i].kind };
  }
  if (legs[0]?.kind === 'lucky' && t >= legs[0].start) return { ...BANNER.lucky(legs[0], e), key: `${e.seq}l0` };
  return null;
}

function renderTV(el, v, ctx) {
  useGameCss('ganzenbord');
  tv.el = el;
  tv.args = [el, v, ctx];
  queueEvents(v);
  draw();
  if (tv.queue.length && !tv.looping) { tv.looping = true; nextFrame(); }
}

function nextFrame() {
  let done = false;
  const go = () => { if (!done) { done = true; clearTimeout(t); loop(); } };
  const t = setTimeout(go, 50);
  requestAnimationFrame(go);
}

function loop() {
  const now = performance.now();
  if (!tv.el?.isConnected) { tv.looping = false; tv.queue = []; return; }
  const before = tv.queue.length;
  tv.queue = tv.queue.filter((q) => now < q.end);
  if (tv.queue.length !== before) draw(); else tick(now);
  if (tv.queue.length) nextFrame(); else { tv.looping = false; draw(); }
}

const LEGEND = [
  ['goose', 'Gans', 'Goose: fly on by your throw'],
  ['bridge', '6 Brug', 'Bridge: on to 12'],
  ['inn', '19 Herberg', 'Inn: miss a turn'],
  ['well', '31 Put', 'Well: wait for rescue'],
  ['maze', '42 Doolhof', 'Maze: back to 39'],
  ['prison', '52 Gevangenis', 'Prison: wait for rescue'],
  ['death', '58 Dood', 'Death: back to start'],
];

function statusOf(s) {
  if (s.trap === 'well') return `<span class="gz-badge bad">${icon('well')}Put</span>`;
  if (s.trap === 'prison') return `<span class="gz-badge bad">${icon('prison')}Gevangenis</span>`;
  if (s.skip) return `<span class="gz-badge">${icon('inn')}Herberg</span>`;
  return '';
}

function draw() {
  const [el, v, { players }] = tv.args;
  const now = performance.now();
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const busy = tv.queue.some((q) => now < q.end);
  const playing = activeEvent(now)?.e.by;
  const spot = busy ? playing : v.phase === 'play' ? v.turn : null;
  const cur = v.seats[v.turn];
  let reach = null;
  if (v.phase === 'play' && !busy && cur) {
    reach = new Set();
    for (let d = 2; d <= 12; d++) reach.add(cur.pos + d <= FINISH ? cur.pos + d : 2 * FINISH - cur.pos - d);
  }
  const tokens = v.order.map((p) => tokenSVG(p, color(p), players[p]?.name, p === spot)).join('');
  const pending = (p) => tv.queue.some((q) => q.e.by === p || q.e.freed === p);
  const rows = v.order.map((p) => {
    const s = v.seats[p], sp = tokenSpot(p, v, now);
    const pos = 'sq' in sp ? sp.sq : null;
    return `<div class="gz-row ${p === spot ? 'cur' : ''} ${v.winner === p && !busy ? 'won' : ''}" style="--pc:${color(p)}">
      <i class="dot"></i><b>${name(p)}</b>${pending(p) ? '' : statusOf(s)}
      <span class="gz-pos">${pos == null ? '…' : pos === 0 ? 'start' : pos}</span>
      <span class="gz-bar"><span style="width:${((pos ?? 0) / FINISH) * 100}%"></span></span>
    </div>`;
  }).join('');
  const seen = v.log.filter((e) => !tv.queue.some((q) => q.e.seq === e.seq));
  const logRows = seen.slice(-3).reverse().map((e) => {
    if (e.type === 'skip') return `<li>${icon('inn')}<b style="color:${color(e.by)}">${name(e.by)}</b> missed a turn at the inn</li>`;
    if (e.type === 'release') return `<li>${icon(e.from)}<b style="color:${color(e.by)}">${name(e.by)}</b> was let out</li>`;
    const ic = e.win ? 'goose' : e.legs.some((l) => l.kind === 'death') ? 'death' : e.stop || (e.legs.length > 1 ? e.legs[1].kind === 'goose' ? 'goose' : e.legs[1].kind === 'lucky' ? 'goose' : e.legs[1].kind : e.legs[0].kind === 'lucky' ? 'goose' : null);
    return `<li>${ic ? icon(ic) : '<span class="gz-ico pip">⚀</span>'}<b style="color:${color(e.by)}">${name(e.by)}</b> ${e.dice[0] + e.dice[1]}: ${effectWord(e, name)}</li>`;
  }).join('');
  const st = story(v, now, name);
  const over = v.phase === 'over' && !busy;
  const winKey = over ? `${v.game}:${v.winner}` : null;
  const winStill = winKey && tv.winKey === winKey;
  tv.winKey = winKey;

  el.innerHTML = `<div class="gz-tv">
    <div class="gz-boardwrap">
      ${boardSVG(tokens, reach, cur ? color(v.turn) : null)}
      <div class="gz-moment" hidden><div class="gz-mic"></div><div><div class="big"></div><div class="small"></div></div></div>
      ${over ? `<div class="gz-winner ${winStill ? 'still' : ''}" style="--pc:${color(v.winner)}">${icon('goose', 'big')}<div class="big">${name(v.winner)} wins!</div>
        <div class="small">Tap Rematch on any phone</div></div>` : ''}
    </div>
    <aside class="gz-panel">
      <div class="gz-turn" style="--pc:${st.by ? color(st.by) : 'var(--line)'}">
        <div class="gz-dieslot">${diceHTML(st.dice === 'tumble' ? [1, 1] : st.dice, st.dice === 'tumble' ? 'tumble' : st.idle ? 'idle' : '')}</div>
        <div class="gz-story"><div class="title">${st.title}</div><div class="sub">${st.sub}</div></div>
      </div>
      <div class="gz-rows">${rows}</div>
      <div class="gz-legend">${LEGEND.map(([k, nl, en]) => `<div>${icon(k)}<span><b>${nl}</b>${en.replace(/^[^:]*: /, '')}</span></div>`).join('')}</div>
      ${logRows ? `<ul class="gz-log">${logRows}</ul>` : '<div class="gz-log empty">Race your goose round the spiral to square 63, exactly.</div>'}
    </aside>
  </div>`;
  tick(now);
}

function tvSounds(now) {
  const late = (at) => now - at > 700;
  for (const q of tv.queue) {
    if (now < q.start) break;
    const e = q.e, t = now - q.start;
    if (!q.s0) { q.s0 = true; if (!late(q.start)) sound(e.type === 'roll' ? 'dice' : 'alert'); }
    if (e.type !== 'roll') continue;
    const tm = rollTimes(e);
    tm.legs.forEach((l, i) => {
      if (i === 0 && l.kind !== 'lucky') return;
      const key = 'l' + i;
      if (!q[key] && t >= l.cue) { q[key] = true; if (!late(q.start + l.cue)) sound(l.kind === 'maze' || l.kind === 'death' ? 'lose' : 'tick'); }
    });
    if (!q.sEnd && t >= tm.legsEnd) {
      q.sEnd = true;
      if (!late(q.start + tm.legsEnd)) { if (e.win) sound('win'); else if (e.stop) sound(e.stop === 'inn' ? 'alert' : 'lose'); }
    }
  }
}

function tick(now) {
  const [, v, { players }] = tv.args;
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');
  placeTokens(v, now);
  tvSounds(now);
  const dice = tv.el.querySelectorAll('.gz-die.tumble');
  if (dice.length && now - tv.faceAt > 90) {
    tv.faceAt = now;
    dice.forEach((d) => { d.innerHTML = dieFace(1 + Math.floor(Math.random() * 6)); });
  }
  const st = story(v, now, name);
  const title = tv.el.querySelector('.gz-story .title');
  if (title && title.innerHTML !== st.title) {
    title.innerHTML = st.title;
    tv.el.querySelector('.gz-story .sub').innerHTML = st.sub;
    tv.el.querySelector('.gz-dieslot').innerHTML = diceHTML(st.dice === 'tumble' ? [1, 1] : st.dice, st.dice === 'tumble' ? 'tumble' : 'gz-landed');
  } else {
    const sub = tv.el.querySelector('.gz-story .sub');
    if (sub && sub.innerHTML !== st.sub) sub.innerHTML = st.sub;
  }
  const m = moment(v, now, name);
  const box = tv.el.querySelector('.gz-moment');
  if (box) {
    const k = m ? String(m.key) : '';
    if (box.dataset.k !== k) {
      box.dataset.k = k;
      box.hidden = !m;
      if (m) {
        box.className = `gz-moment ${m.kind}${k === tv.momentK ? ' still' : ''}`;
        box.querySelector('.gz-mic').innerHTML = icon(m.ic);
        box.querySelector('.big').textContent = m.big;
        box.querySelector('.small').innerHTML = m.small;
      }
      tv.momentK = k;
    }
  }
}

// ------------------------------------------------------------------- phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ph = { seen: null, game: null, busyUntil: 0, tapAt: 0, replyAt: 0, landAt: 0, turnSeen: null, timer: 0, args: null };

function trackPhone(v) {
  const now = performance.now();
  if (ph.game !== v.game || ph.seen === null || v.seq < ph.seen) {
    ph.game = v.game; ph.seen = v.seq; ph.busyUntil = 0;
    return;
  }
  let at = Math.max(now, ph.busyUntil);
  const later = (ms, fn) => setTimeout(fn, at - now + ms);
  for (const e of v.log) {
    if (e.seq <= ph.seen) continue;
    if (e.type === 'roll') {
      const tm = rollTimes(e);
      if (e.by === v.me) {
        tm.legs.forEach((l, i) => {
          if (i === 0 && l.kind !== 'lucky') return;
          const buzz = { goose: [50, 40, 50], lucky: [60, 40, 60, 40, 160], bridge: [60, 40, 60], maze: 400, death: 1000 }[l.kind];
          later(l.cue, () => { vibrate(buzz, { silent: true }); sound(l.kind === 'maze' || l.kind === 'death' ? 'lose' : 'tick'); });
        });
        if (e.stop) later(tm.legsEnd, () => { vibrate(e.stop === 'inn' ? 300 : 800, { silent: true }); sound(e.stop === 'inn' ? 'alert' : 'lose'); });
        if (e.win) later(tm.legsEnd, () => { vibrate([120, 80, 120, 80, 400], { silent: true }); sound('win'); });
        ph.landAt = at + T.tumble;
        ph.replyAt = now;
      } else if (e.freed === v.me) {
        later(tm.legsEnd + T.stop, () => { vibrate([80, 60, 80, 60, 240], { silent: true }); sound('win'); });
      } else if (e.win) {
        later(tm.legsEnd, () => sound('lose'));
      }
    } else if (e.type === 'release' && e.by === v.me) {
      later(0, () => { vibrate([80, 60, 80, 60, 240], { silent: true }); sound('win'); });
    }
    at += duration(e);
  }
  ph.seen = v.seq;
  ph.busyUntil = at;
}

function rerenderPhone() {
  if (ph.args && ph.args[0].isConnected) renderPhone(...ph.args);
}
function scheduleRerender(at) {
  clearTimeout(ph.timer);
  const ms = at - performance.now();
  if (ms > 0) ph.timer = setTimeout(rerenderPhone, ms + 30);
}

const CHIP = {
  move: (c) => `${c.to}`, goose: (c) => `${icon('goose')}${c.to}`, bridge: (c) => `${icon('bridge')}${c.to}`,
  inn: () => `${icon('inn')}19`, well: () => `${icon('well')}31`, prison: () => `${icon('prison')}52`,
  maze: (c) => `${icon('maze')}${c.to}`, death: () => `${icon('death')}0`, bounce: (c) => `↩ ${c.to}`,
  lucky: (c) => `${icon('goose')}${c.to}/${c.alt}`, win: () => `${icon('goose')}63!`,
};

function myState(v) {
  if (v.trap === 'well') return { cls: 'bad', ic: 'well', text: 'In the well (Put). You get out when someone else falls in.' };
  if (v.trap === 'prison') return { cls: 'bad', ic: 'prison', text: 'In prison (Gevangenis). You get out when someone else lands here.' };
  if (v.skip) return { cls: 'warn', ic: 'inn', text: 'Resting at the inn (Herberg): you miss your next turn.' };
  return null;
}

function renderPhone(el, v, ctx) {
  useGameCss('ganzenbord');
  ph.args = [el, v, ctx];
  const { send, players } = ctx;
  if (v.spectator) { el.innerHTML = '<p class="muted center">Watching this game on the main screen.</p>'; return; }
  trackPhone(v);
  const now = performance.now();
  const name = (pid) => esc(players[pid]?.name || '?') + (players[pid]?.bot ? ' 🤖' : '');
  const color = (pid) => colorById(players[pid]?.color).hex;

  if (v.phase === 'setup') return renderSetup(el, v, ctx);

  const busy = now < ph.busyUntil;
  const waitingReply = ph.tapAt > ph.replyAt && now - ph.tapAt < 2000;
  const tumbling = now < ph.landAt || waitingReply;
  const lastMine = [...v.log].reverse().find((e) => e.type === 'roll' && e.by === v.me);
  const lastAny = [...v.log].reverse().find((e) => e.type === 'roll');
  const canRoll = v.can_roll && !busy && !tumbling;
  if (canRoll && ph.turnSeen !== v.seq) vibrate(40);
  ph.turnSeen = canRoll ? v.seq : null;
  const nextAt = tumbling ? Math.max(ph.landAt, waitingReply ? ph.tapAt + 2000 : 0) : busy ? ph.busyUntil : 0;
  if (nextAt) scheduleRerender(nextAt);

  let head, caption, foot = '';
  const dice = tumbling ? [1, 1] : canRoll ? null : lastAny?.dice;
  const shownPos = busy && lastMine ? null : v.pos;
  if (v.phase === 'over' && !busy) {
    const won = v.winner === v.me;
    head = won ? '<h2>You win!</h2>' : `<h2>${name(v.winner)} wins</h2>`;
    caption = won ? `Square 63 in round ${v.round}.` : `You finished on ${squareName(v.pos)}.`;
    foot = '<button class="btn primary" data-a="rematch">Rematch</button>';
  } else if (tumbling) {
    head = '<h2>Rolling…</h2>'; caption = 'Watch the main screen';
  } else if (busy) {
    const e = lastAny;
    head = e ? `<h2>${e.by === v.me ? 'You' : name(e.by)} threw ${e.dice[0] + e.dice[1]}</h2>` : '<h2>Look at the main screen</h2>';
    caption = 'Watch the main screen';
  } else if (canRoll) {
    head = '<h2>Your turn</h2>'; caption = 'Tap the dice to roll';
  } else {
    head = `<h2>${name(v.turn)}'s turn</h2>`;
    caption = lastMine ? `Your last throw: ${lastMine.dice[0] + lastMine.dice[1]}, ${effectWord(lastMine, name)}` : 'Waiting for your turn';
  }
  const ms = !busy && v.phase === 'play' ? myState(v) : null;
  const strip = v.phase === 'play' && !ms ? `<div class="gz-odds ${v.my_turn ? '' : 'dim'}">
      <div class="cap">${v.my_turn ? 'Where each total takes you' : 'Your next throw'}</div>
      <div class="gz-chips">${v.outcomes.map((c) => `<div class="gz-chip ${c.effect}"><span class="tot">${c.total}</span><span class="to">${CHIP[c.effect](c)}</span></div>`).join('')}</div>
    </div>` : '';
  if (v.phase === 'play') {
    foot = `<button class="btn primary" data-a="roll" ${canRoll ? '' : 'disabled'}>${canRoll ? 'Roll the dice' : busy || tumbling ? 'Watch the main screen…' : `${name(v.turn)}'s turn`}</button>`;
  }

  el = freshRoot(el);
  el.innerHTML = `<div class="gz-phone ${canRoll ? 'go' : ''}" style="--pc:${color(v.me)}">
    ${head}
    <button class="gz-bigdice ${canRoll ? 'live' : ''}" data-a="${canRoll ? 'roll' : ''}" aria-label="Roll the dice">
      ${diceHTML(dice, tumbling ? 'tumble' : canRoll ? 'ready' : '')}
    </button>
    <p class="gz-cap">${caption}</p>
    ${ms ? `<div class="gz-state ${ms.cls}">${icon(ms.ic)}<span>${ms.text}</span></div>` : ''}
    <div class="gz-me">
      <div><b>${shownPos == null ? '…' : shownPos || 'Start'}</b><span>${shownPos && (GEESE.has(shownPos) || SPECIAL[shownPos]) ? esc(squareName(shownPos).split(' · ')[1]) : 'square'}</span></div>
      <div><b>${v.geese}</b><span>geese</span></div>
      <div><b>${v.deaths}</b><span>times Dood</span></div>
    </div>
    ${strip}
    <div class="foot">${foot}</div>
  </div>`;

  if (tumbling) {
    const ds = el.querySelectorAll('.gz-die.tumble');
    const spin = setInterval(() => {
      if (!ds[0]?.isConnected) { clearInterval(spin); return; }
      ds.forEach((d) => { d.innerHTML = dieFace(1 + Math.floor(Math.random() * 6)); });
    }, 90);
  }
  onTap(el, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'roll' && canRoll) {
      ph.tapAt = performance.now();
      vibrate(25, { silent: true });
      sound('dice');
      send({ type: 'roll' });
      rerenderPhone();
    }
    if (a === 'rematch') send({ type: 'rematch' });
  });
}

function renderSetup(el, v, { send, players }) {
  const host = v.is_host;
  const hostName = esc(players[v.host]?.name || 'The host');
  el = freshRoot(el);
  el.innerHTML = `<div class="gz-phone setup">
    <h2>Ganzenbord</h2>
    <p class="gz-cap">Race your goose to square 63. Two dice, no choices: just roll and hope.</p>
    <ul class="gz-rules">
      ${LEGEND.map(([k, nl, en]) => `<li>${icon(k)}<span><b>${nl}</b> ${en.split(': ')[1] || en}</span></li>`).join('')}
      <li>${icon('goose')}<span><b>First throw</b> 6+3 goes to 26, 5+4 to 53</span></li>
      <li>${icon('start')}<span><b>63</b> exactly: extra pips bounce you back</span></li>
    </ul>
    <div class="foot">${host ? '<button class="btn primary" data-a="start">Start</button>' : `<div class="pill">${hostName} starts the game</div>`}</div>
  </div>`;
  if (host) onTap(el, '[data-a]', (b) => send({ type: b.dataset.a }));
}

export default {
  id: 'ganzenbord',
  name: 'Ganzenbord',
  blurb: 'The Game of the Goose: race round the spiral to 63. Your phone is the dice.',
  players: [2, 6],
  // A throw (with its geese) animates for a few seconds; bots wait for it.
  botDelay: 3200,
  renderTV,
  renderPhone,
};
