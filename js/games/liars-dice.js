// Liar's Dice renderers. The rules live in rust/games/liars-dice (wasm).
// TV: every cup with how many dice it hides (never the faces), the bid, big,
// and the bidding history. On a challenge the cups lift one by one, the
// matching dice light up and count towards the bid, then the verdict.
// Phone: your dice under a hold-to-peek cup, tap or shake to roll, steppers
// for quantity and face, Liar! and Spot on.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

// Sounds play once per event: each cue has a key, and a key only ever
// sounds once (redraws, bots and other players' taps never repeat it).
const cued = new Set();
function cue(key, name, delay = 0) {
  if (cued.has(key)) return;
  if (cued.size > 400) cued.clear();
  cued.add(key);
  if (delay <= 0.02) sound(name);
  else setTimeout(() => sound(name), delay * 1000);
}
// The first view a screen gets is old news: it marks what is already there
// as heard, without playing it.
let tvPrimed = false;

// ------------------------------------------------------------ dice art

const PIPS = { 1: [4], 2: [2, 6], 3: [2, 4, 6], 4: [0, 2, 6, 8], 5: [0, 2, 4, 6, 8], 6: [0, 2, 3, 5, 6, 8] };
const WORDS = ['', 'one', 'two', 'three', 'four', 'five', 'six'];
const PLURAL = ['', 'ones', 'twos', 'threes', 'fours', 'fives', 'sixes'];

/** A die face as a 3×3 pip grid. */
function die(face, cls = '', style = '') {
  const on = new Set(PIPS[face] || []);
  let cells = '';
  for (let i = 0; i < 9; i++) cells += on.has(i) ? '<i class="p"></i>' : '<i></i>';
  return `<span class="ldc-die ${cls}" style="${style}" aria-label="${WORDS[face] || ''}">${cells}</span>`;
}

const bidText = (b) => `${b.q} ${b.q === 1 ? WORDS[b.face] : PLURAL[b.face]}`;
const list = (xs) => xs.length <= 1 ? xs.join('') : `${xs.slice(0, -1).join(', ')} and ${xs[xs.length - 1]}`;

// ------------------------------------------------------------- timing
//
// The main screen redraws on every update, so the reveal is keyed to the moment it
// was first seen: each render sets --t0 (seconds since then) and every
// animated element waits calc(--d - --t0). A redraw halfway through picks
// up where the animation was. The phone uses the same timeline to hold
// back its verdict (and the loser's buzz) until the main screen gets there.

const CALL_AT = 0.15;
function timeline(n) {
  const step = n <= 3 ? 1.1 : n <= 5 ? 0.9 : 0.7;
  const lift = (k) => 1.5 + k * step;
  const verdict = lift(n - 1) + 1.3;
  return { lift, verdict, done: verdict + 1.4 };
}

function clock(store, key) {
  if (store.key !== key) {
    // The first thing a freshly loaded screen sees is old news.
    store.at = store.key === undefined ? performance.now() - 1e6 : performance.now();
    store.key = key;
  }
  return (performance.now() - store.at) / 1000;
}

const sec = (x) => x.toFixed(2);

/** What the verdict says, from the table's point of view. */
function verdictText(r, name) {
  const found = `${r.count} ${r.count === 1 ? WORDS[r.bid.face] : PLURAL[r.bid.face]}`;
  let head, line;
  if (r.call === 'spot') {
    head = r.holds ? 'Spot on!' : 'Not quite';
    line = r.holds
      ? (r.gainer ? `Exactly ${found}. ${name(r.caller)} wins a die back.` : `Exactly ${found}. ${name(r.caller)} already has five.`)
      : `${found[0].toUpperCase() + found.slice(1)}, not ${r.bid.q}. ${name(r.caller)} loses a die.`;
  } else {
    head = r.holds ? 'The bid stands' : `${name(r.bidder)} was bluffing!`;
    line = `${found[0].toUpperCase() + found.slice(1)} on the table. ${name(r.loser)} loses a die.`;
  }
  if (r.out) line += ` ${name(r.loser)} is out.`;
  return { head, line };
}

// -------------------------------------------------------------------- TV

const tvClock = {};
let tvTimer = 0;
let tvBidSeen = null;

function renderTV(el, v, ctx) {
  useGameCss('liars-dice');
  clearTimeout(tvTimer);
  const { players } = ctx;
  const name = (pid) => esc(players[pid]?.name || '?');
  const color = (pid) => colorById(players[pid]?.color).hex;
  const R = v.reveal;
  const t0 = clock(tvClock, R ? `${v.game}:${R.seq}` : '');
  const tl = R ? timeline(R.hands.length) : null;
  // The reveal stays up for the next round's rolls, and plays out in full
  // even if every cup is rolled again before it ends.
  const revealing = !!R && (v.phase !== 'bid' || t0 < tl.done);
  if (revealing && v.phase === 'bid') {
    tvTimer = setTimeout(() => { if (el.isConnected) renderTV(el, v, ctx); }, (tl.done - t0) * 1000 + 50);
  }

  // ---- sounds: each cup rolled, each bid, the cups lifting and the verdict
  const quiet = !tvPrimed;
  tvPrimed = true;
  const tvCue = (k, nm, d) => (quiet ? cued.add(k) : cue(k, nm, d));
  for (const p of v.order) if (v.phase === 'roll' && v.seats[p].rolled) tvCue(`tv:${v.game}:${v.round}:roll:${p}`, 'dice');
  if (v.bid) tvCue(`tv:${v.game}:${v.round}:bid${v.bids.length}`, 'tick');
  if (R) {
    const k = `tv:${v.game}:rev${R.seq}`;
    tvCue(`${k}:call`, 'alert', CALL_AT - t0);
    R.hands.forEach((_, i) => tvCue(`${k}:lift${i}`, 'tick', tl.lift(i) - t0));
    tvCue(`${k}:verdict`, v.phase === 'over' ? 'win' : 'lose', tl.verdict - t0);
  }

  const n = v.order.length;
  const hands = revealing ? new Map(R.hands.map((h, k) => [h.pid, { ...h, k }])) : null;
  const myBid = new Map((revealing ? R.bids : v.bids).map((b) => [b.pid, b]));

  // ---- running count during the reveal
  let running = 0;
  const counts = revealing ? R.hands.map((h) => {
    const m = h.faces.filter((f) => f === R.bid.face || (R.bid.face !== 1 && f === 1)).length;
    running += m;
    return { m, total: running };
  }) : [];

  const seat = (pid) => {
    const s = v.seats[pid];
    const bot = players[pid]?.bot ? '<span class="ldc-bot" title="Bot">🤖</span>' : '';
    const turn = !revealing && v.phase === 'bid' && v.turn === pid;
    let cls = `ldc-seat ${turn ? 'turn' : ''}`;
    let under = '', status = '', count = `${s.dice} ${s.dice === 1 ? 'die' : 'dice'}`;
    const h = hands?.get(pid);
    if (h) {
      const at = tl.lift(h.k);
      const isLoser = R.loser === pid, isGainer = R.gainer === pid;
      cls += ` lifted ${isLoser ? 'loser' : ''} ${isGainer ? 'gainer' : ''}`;
      under = `<div class="ldc-hand">${h.faces.map((f, i) => {
        const hit = f === R.bid.face || (R.bid.face !== 1 && f === 1);
        const lost = isLoser && i === h.faces.length - 1;
        return die(f, `face ${hit ? 'hit' : 'miss'} ${lost ? 'lost' : ''}`, `--d:${sec(at + 0.25 + i * 0.07)}; --dv:${sec(tl.verdict)}`);
      }).join('')}${isGainer ? die(1, 'face won', `--d:${sec(at)}; --dv:${sec(tl.verdict)}`) : ''}</div>`;
      const c = counts[h.k];
      status = `<span class="ldc-plus ${c.m ? '' : 'zero'}" style="--d:${sec(at + 0.55)}">${c.m ? `+${c.m}` : '0'}</span>`;
      const before = s.dice + (isLoser ? 1 : 0) - (isGainer ? 1 : 0);
      if (before !== s.dice) {
        count = `<span class="ldc-tick"><span class="ldc-was" style="--d:${sec(tl.verdict)}">${before} ${before === 1 ? 'die' : 'dice'}</span><span class="ldc-now" style="--d:${sec(tl.verdict)}">${s.out ? 'Out' : `${s.dice} ${s.dice === 1 ? 'die' : 'dice'}`}</span></span>`;
      }
      cls += ` k${h.k}`;
      return `<div class="${cls}" style="--pc:${color(pid)}; --d:${sec(at)}; --dv:${sec(tl.verdict)}">
        <div class="ldc-seat-name"><i class="ldc-dot"></i><b>${name(pid)}</b>${bot}</div>
        <div class="ldc-cupwrap">${under}<div class="ldc-cup"><span class="ldc-rim"></span></div></div>
        <div class="ldc-seat-foot"><span class="ldc-count">${count}</span>${status}</div>
      </div>`;
    }
    if (s.out) {
      cls += ' out';
      status = '<span class="ldc-st">Out</span>';
      count = 'No dice';
    } else if (v.phase === 'roll') {
      status = s.rolled ? '<span class="ldc-st ok">Rolled ✓</span>' : '<span class="ldc-st wait">Rolling…</span>';
    } else if (turn) {
      status = '<span class="ldc-st up">Thinking…</span>';
    } else if (myBid.get(pid)) {
      const b = myBid.get(pid);
      status = `<span class="ldc-st">${b.q} × ${die(b.face, 'tiny')}</span>`;
    }
    const slots = Array.from({ length: v.start_dice }, (_, i) => `<i class="${i < s.dice ? 'on' : ''}"></i>`).join('');
    return `<div class="${cls} ${v.phase === 'roll' && !s.rolled && !s.out ? 'shaking' : ''}" style="--pc:${color(pid)}">
      <div class="ldc-seat-name"><i class="ldc-dot"></i><b>${name(pid)}</b>${bot}</div>
      <div class="ldc-cupwrap">${s.out ? '' : `<div class="ldc-cup"><span class="ldc-rim"></span><span class="ldc-n">${s.dice}</span></div>`}</div>
      <div class="ldc-seat-foot"><span class="ldc-slots">${slots}</span>${status}</div>
    </div>`;
  };

  // Seats around the table: the top row left to right, the bottom row back.
  const top = n <= 4 ? v.order : v.order.slice(0, Math.ceil(n / 2));
  const bottom = n <= 4 ? [] : v.order.slice(Math.ceil(n / 2)).reverse();

  // ---- the middle of the table
  let center;
  if (revealing) {
    const V = verdictText(R, name);
    const callWord = R.call === 'spot' ? 'Spot on!' : 'Liar!';
    const ticks = counts.map((c, k) => {
      const next = k + 1 < counts.length ? `--e:${sec(tl.lift(k + 1) + 0.55)}` : '';
      return `<span class="ldc-c ${next ? 'mid' : ''}" style="--d:${sec(tl.lift(k) + 0.55)}; ${next}">${c.total}</span>`;
    }).join('');
    const over = v.phase === 'over';
    const waiting = v.waiting.map(name);
    const after = over
      ? `<div class="ldc-winner pop" style="--d:${sec(tl.verdict + 1.2)}; --pc:${color(v.winner)}"><b>${name(v.winner)}</b> wins the game!</div>`
      : `<div class="ldc-next pop" style="--d:${sec(tl.verdict + 1.2)}">${v.phase === 'roll'
        ? `Round ${v.round}: roll your cups${!waiting.length ? '' : waiting.length > 3 ? ` · ${waiting.length} still to roll` : ` · waiting for ${list(waiting)}`}`
        : `Round ${v.round} is on`}</div>`;
    center = `<div class="ldc-center reveal ${R.holds ? 'holds' : 'busted'}">
      <div class="ldc-call pop" style="--d:${CALL_AT}"><b>${name(R.caller)}</b> calls <em>${callWord}</em></div>
      <div class="ldc-bigbid"><span class="ldc-by">${name(R.bidder)} bid</span><span class="ldc-q">${R.bid.q} ×</span>${die(R.bid.face, 'big')}</div>
      <div class="ldc-counter"><span class="ldc-cl">Counted</span><span class="ldc-cs"><span class="ldc-c mid" style="--d:0; --e:${sec(tl.lift(0) + 0.55)}">0</span>${ticks}</span><span class="ldc-cl">of ${R.bid.q}</span></div>
      <div class="ldc-verdict pop" style="--d:${sec(tl.verdict)}"><b>${V.head}</b><span>${V.line}</span></div>
      ${after}
    </div>`;
  } else if (v.phase === 'roll') {
    const waiting = v.waiting.map(name);
    center = `<div class="ldc-center">
      <div class="ldc-big-title">Shake your phones!</div>
      <div class="ldc-sub">Everyone rolls under their cup${!waiting.length ? '' : waiting.length > 3 ? ` · ${waiting.length} still to roll` : ` · waiting for ${list(waiting)}`}</div>
      <div class="ldc-sub">${name(v.turn)} opens round ${v.round}</div>
    </div>`;
  } else if (v.bid) {
    const bk = `${v.game}:${v.round}:${v.bids.length}`;
    const fresh = tvBidSeen !== bk;
    tvBidSeen = bk;
    center = `<div class="ldc-center">
      <div class="ldc-bigbid ${fresh ? 'fresh' : ''}"><span class="ldc-by">${name(v.bid.pid)} bids</span><span class="ldc-q">${v.bid.q} ×</span>${die(v.bid.face, 'big')}</div>
      <div class="ldc-sub">${v.total} dice in play · ones are ${v.bid.face === 1 ? 'counted as ones' : 'wild'} · <b style="color:${color(v.turn)}">${name(v.turn)}</b> is up</div>
    </div>`;
  } else {
    center = `<div class="ldc-center">
      <div class="ldc-big-title"><span style="color:${color(v.turn)}">${name(v.turn)}</span> opens the bidding</div>
      <div class="ldc-sub">${v.total} dice in play · ones are wild</div>
    </div>`;
  }

  // ---- side: history and house rules
  const hist = revealing ? R.bids : v.bids;
  const histRound = revealing ? R.round : v.round;
  const rows = hist.slice().reverse().map((b, i) => `<li class="${i === 0 ? 'last' : ''}" style="--pc:${color(b.pid)}">
    <i class="ldc-dot"></i><span class="ldc-hn">${name(b.pid)}</span><span class="ldc-hb">${b.q} × ${die(b.face, 'small')}</span></li>`).join('');
  const side = `<aside class="ldc-side">
    <h3>Bids · round ${histRound}</h3>
    <ol class="ldc-hist">${rows || '<li class="ldc-empty">No bids yet</li>'}</ol>
    <div class="ldc-rules">
      <div><b>${v.total}</b> dice in play</div>
      <div>${die(1, 'tiny')} Ones are wild, except in a bid on ones</div>
      <div>Spot on ${v.spot_on ? '<b>allowed</b>' : 'off'}</div>
    </div>
  </aside>`;

  el.innerHTML = `<div class="ldc-tv ${revealing ? 'revealing' : ''} ${n > 4 ? 'many' : ''} n${n}" style="--t0:${sec(t0)}">
    <div class="ldc-felt">
      <div class="ldc-row">${top.map(seat).join('')}</div>
      ${center}
      ${bottom.length ? `<div class="ldc-row">${bottom.map(seat).join('')}</div>` : ''}
    </div>
    ${side}
  </div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { key: null, q: 1, f: 2, buzz: null, clock: {}, timer: 0, peek: false, lift: false, turnSeen: null, roll: null, rolling: false };

// Shake to roll: one listener for the page, calling whatever the current
// render offers.
let lastShake = 0;
if (typeof window !== 'undefined') {
  window.addEventListener('devicemotion', (e) => {
    const a = e.accelerationIncludingGravity || e.acceleration;
    if (!a || !ui.roll) return;
    const g = Math.hypot(a.x || 0, a.y || 0, a.z || 0);
    if (g > 24 && performance.now() - lastShake > 1500) { lastShake = performance.now(); ui.roll(); }
  });
  // Hold to peek: releasing anywhere covers the dice again.
  const cover = () => {
    if (!ui.peek) return;
    ui.peek = false;
    document.querySelectorAll('.ldc-ph-cup').forEach((c) => c.classList.remove('peek'));
  };
  window.addEventListener('pointerup', cover);
  window.addEventListener('pointercancel', cover);
}

function renderPhone(el, v, ctx) {
  useGameCss('liars-dice');
  const { send, players } = ctx;
  clearTimeout(ui.timer);
  ui.roll = null;
  if (v.spectator) {
    el.innerHTML = '<div class="ldc-phone"><p class="muted center">Watching this game on the main screen.</p></div>';
    return;
  }
  const name = (pid) => (pid === v.me ? 'You' : esc(players[pid]?.name || '?'));
  const color = (pid) => colorById(players[pid]?.color).hex;
  const host = el; // el becomes a fresh root below; redraws must start from the original
  const rerender = () => renderPhone(host, v, ctx);

  // Hold the verdict back until the cups have lifted on the main screen.
  const R = v.reveal;
  const t = clock(ui.clock, R ? `${v.game}:${R.seq}` : '');
  const tl = R ? timeline(R.hands.length) : null;
  const pending = !!R && t < tl.verdict;
  if (pending) ui.timer = setTimeout(rerender, (tl.verdict - t) * 1000 + 30);

  if (ui.buzz == null) ui.buzz = v.buzz;
  if (!pending && v.buzz > ui.buzz) { vibrate([120, 60, 120, 60, 400], { silent: true }); sound('lose'); }
  if (!pending) ui.buzz = v.buzz;
  if (!pending && R && R.gainer === v.me && t < tl.done + 4) cue(`ph:${v.game}:${R.seq}:gain`, 'win');
  if (v.my_turn && ui.turnSeen !== `${v.round}:${v.bids.length}`) vibrate(40);
  ui.turnSeen = v.my_turn ? `${v.round}:${v.bids.length}` : null;

  // ---- bid picker state, reset whenever the bid on the table changes
  const key = `${v.game}:${v.round}:${v.bids.length}`;
  if (v.my_turn && ui.key !== key) {
    ui.key = key;
    const tally = [0, 0, 0, 0, 0, 0, 0];
    for (const d of v.dice) tally[d]++;
    const best = [2, 3, 4, 5, 6].filter((f) => v.legal[f - 1] != null).sort((a, b) => tally[b] - tally[a])[0];
    ui.f = v.bid && v.legal[v.bid.face - 1] != null ? v.bid.face : best || [1, 2, 3, 4, 5, 6].find((f) => v.legal[f - 1] != null) || 2;
    ui.q = v.legal[ui.f - 1] ?? 1;
  }
  const minQ = v.legal[ui.f - 1];
  if (minQ != null && ui.q < minQ) ui.q = minQ;
  if (ui.q > v.max_q) ui.q = v.max_q;

  // ---- the cup
  const cup = (mode) => {
    const lifted = ui.lift && mode === 'peek';
    const dice = v.dice.length
      ? v.dice.map((d) => die(d, `face ${v.bid && (d === v.bid.face || (v.bid.face !== 1 && d === 1)) ? 'hit' : ''}`)).join('')
      : Array.from({ length: v.seats[v.me].dice }, () => '<span class="ldc-die blank"></span>').join('');
    const cap = mode === 'roll' ? 'Tap the cup or shake your phone' : 'Under your cup · hold to peek';
    return `<div class="ldc-ph-cup ${mode === 'roll' ? 'roll' : 'hold'} ${lifted ? 'lifted' : ''} ${ui.peek ? 'peek' : ''} ${ui.rolling ? 'rolling' : ''}" ${mode === 'roll' ? 'data-a="roll"' : 'data-peek'}>
      <div class="ldc-ph-cap">${cap}</div>
      <div class="ldc-ph-stage"><div class="ldc-ph-dice">${dice}</div><div class="ldc-ph-lid"><span class="ldc-rim"></span>${mode === 'roll' ? '<b>Roll</b>' : '<b>Hold to peek</b>'}</div></div>
      ${mode === 'peek' ? `<button class="ldc-link" data-a="lift">${ui.lift ? 'Cover my dice' : 'Keep the cup lifted'}</button>` : ''}
    </div>`;
  };

  const bidLine = v.bid
    ? `<div class="ldc-ph-bid"><span>${name(v.bid.pid)} bid</span><b>${v.bid.q} ×</b>${die(v.bid.face, 'mid')}</div>`
    : '';

  let status = '', title = '', body = '', foot = '';
  const meName = esc(players[v.me]?.name || 'You');
  if (pending) {
    status = `${meName} · the cups are lifting`;
    title = R.call === 'spot' ? `${name(R.caller)} called Spot on!` : `${name(R.caller)} called Liar!`;
    body = `<div class="ldc-ph-wait"><div class="ldc-ph-bid"><span>${name(R.bidder)} bid</span><b>${R.bid.q} ×</b>${die(R.bid.face, 'mid')}</div><p>Eyes on the main screen…</p></div>`;
  } else {
    // Last challenge's verdict, from my seat.
    let verdict = '';
    if (R && (v.phase !== 'bid' || t < tl.done + 4)) {
      const lostMe = R.loser === v.me, wonMe = R.gainer === v.me;
      const V = verdictText(R, (p) => esc(players[p]?.name || '?'));
      const mine = lostMe ? (R.out ? 'You lost your last die' : 'You lost a die') : wonMe ? 'You won a die back' : V.head;
      verdict = `<div class="ldc-ph-verdict ${lostMe ? 'bad' : wonMe ? 'good' : ''}"><b>${mine}</b><span>${V.line}</span></div>`;
    }
    if (v.phase === 'over') {
      const won = v.winner === v.me;
      status = meName;
      title = won ? 'You win!' : `${esc(players[v.winner]?.name || '?')} wins`;
      body = verdict + `<p class="muted center">${won ? 'Last cup standing.' : 'Good game.'}</p>`;
      foot = '<button class="btn primary ldc-wide" data-a="rematch">Rematch</button>';
    } else if (!v.alive) {
      status = `${meName} · out`;
      title = 'You are out';
      body = verdict + `<p class="muted center">Watch the rest on the main screen.</p>${bidLine}`;
    } else if (v.phase === 'roll') {
      status = `${meName} · round ${v.round}`;
      if (v.can_roll) {
        title = 'Roll your dice';
        body = verdict + cup('roll');
        ui.roll = () => doRoll();
      } else {
        title = 'Rolled';
        const others = v.waiting.filter((p) => p !== v.me).map((p) => esc(players[p]?.name || '?'));
        body = verdict + cup('peek') + `<div class="pill">${others.length ? `Waiting for ${list(others)}` : 'Starting…'}</div>`;
      }
      if (v.can_rule) {
        body += `<div class="ldc-rule"><span><b>House rule:</b> Spot on</span>
          <span class="ldc-seg"><button class="${v.spot_on ? 'on' : ''}" data-rule="1">On</button><button class="${v.spot_on ? '' : 'on'}" data-rule="0">Off</button></span></div>`;
      }
    } else if (v.my_turn) {
      status = `${meName} · your turn`;
      title = v.bid ? 'Raise or call?' : 'Open the bidding';
      const faces = [1, 2, 3, 4, 5, 6].map((f) => {
        const ok = v.legal[f - 1] != null;
        return `<button class="ldc-face ${f === ui.f ? 'sel' : ''}" data-face="${f}" ${ok ? '' : 'disabled'}>${die(f, 'pick')}</button>`;
      }).join('');
      const canBid = minQ != null && ui.q >= minQ && ui.q <= v.max_q;
      body = verdict + cup('peek') + bidLine + `<div class="ldc-ph-pick">
        <div class="ldc-ph-label">Your bid</div>
        <div class="ldc-stepper">
          <button class="btn" data-q="-1" ${minQ != null && ui.q > minQ ? '' : 'disabled'} aria-label="Fewer">−</button>
          <div class="ldc-qv"><b>${ui.q}</b><small>of ${v.max_q}</small></div>
          <button class="btn" data-q="1" ${minQ != null && ui.q < v.max_q ? '' : 'disabled'} aria-label="More">+</button>
        </div>
        <div class="ldc-faces">${faces}</div>
        <div class="ldc-ph-hint">${v.bid ? (ui.f === 1 ? 'Ones count only as ones' : 'Ones are wild') : 'No opening on ones'}</div>
      </div>`;
      foot = `<div class="ldc-actions">
        <button class="btn primary" data-a="bid" ${canBid ? '' : 'disabled'}>Bid ${ui.q} × ${die(ui.f, 'inbtn')}</button>
        ${v.can_liar ? '<button class="btn ldc-liar" data-a="liar">Liar!</button>' : ''}
      </div>${v.can_spot ? '<button class="btn ldc-spot ldc-wide" data-a="spot">Spot on!</button>' : ''}`;
    } else {
      status = `${meName} · round ${v.round}`;
      title = `${esc(players[v.turn]?.name || '?')} is thinking…`;
      body = verdict + cup('peek') + (bidLine || '<p class="muted center">No bids yet this round.</p>');
      foot = '<div class="pill">Wait for your turn</div>';
    }
  }

  function doRoll() {
    if (!v.can_roll || ui.rolling) return;
    ui.rolling = true;
    ui.roll = null;
    vibrate([30, 40, 30, 40, 30], { silent: true });
    sound('dice');
    el.querySelector('.ldc-ph-cup')?.classList.add('rolling');
    setTimeout(() => { ui.rolling = false; send({ type: 'roll' }); }, 550);
  }

  el = freshRoot(el);
  el.innerHTML = `<div class="ldc-phone" style="--accent-me:${color(v.me)}">
    <div class="ldc-ph-status">${status}</div>
    <h2 class="ldc-ph-title">${title}</h2>
    ${body}
    ${foot ? `<div class="ldc-foot">${foot}</div>` : ''}
  </div>`;

  const peekEl = el.querySelector('[data-peek]');
  peekEl?.addEventListener('pointerdown', (e) => {
    if (e.target.closest('[data-a]')) return;
    ui.peek = true;
    peekEl.classList.add('peek');
  });
  peekEl?.addEventListener('contextmenu', (e) => e.preventDefault());

  onTap(el, '[data-face]', (b) => {
    if (b.disabled) return;
    ui.f = +b.dataset.face;
    ui.q = v.legal[ui.f - 1] ?? ui.q;
    rerender();
  });
  onTap(el, '[data-q]', (b) => {
    if (b.disabled) return;
    ui.q = Math.max(1, Math.min(v.max_q, ui.q + +b.dataset.q));
    rerender();
  });
  onTap(el, '[data-rule]', (b) => send({ type: 'rule', spot_on: b.dataset.rule === '1' }));
  onTap(el, '[data-a]', (b) => {
    if (b.disabled) return;
    const a = b.dataset.a;
    if (a === 'roll') doRoll();
    if (a === 'lift') { ui.lift = !ui.lift; rerender(); }
    if (a === 'bid') send({ type: 'bid', q: ui.q, face: ui.f });
    if (a === 'liar') { vibrate(60, { silent: true }); sound('alert'); send({ type: 'liar' }); }
    if (a === 'spot') { vibrate(60, { silent: true }); sound('alert'); send({ type: 'spot' }); }
    if (a === 'bid') sound('tick');
    if (a === 'rematch') send({ type: 'rematch' });
  });
}

export default {
  id: 'liars-dice',
  name: "Liar's Dice",
  blurb: 'Five secret dice under your cup. Bid high, or call the liar.',
  players: [2, 8],
  renderTV,
  renderPhone,
};
