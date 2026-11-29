// Werewolf renderers. The rules live in rust/games/werewolf (wasm).
// TV: the narrator. The village circle, night and day, the narration, the
// live vote tally and the big moments (dawn, the elimination, the winner).
// Phone: your secret role behind a hold-to-peek card, the night tap (every
// role taps a name, so all phones look alike) and the day vote.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

const ROLES = {
  wolf: {
    name: 'Werewolf', the: 'a Werewolf', icon: '🐺',
    blurb: 'Each night your pack agrees on someone to kill. By day, blend in.',
    night: 'Choose tonight’s victim. Your pack must all pick the same name.',
  },
  seer: {
    name: 'Seer', the: 'the Seer', icon: '🔮',
    blurb: 'Each night, look at one player and learn whether they are a werewolf.',
    night: 'Who do you look at tonight?',
  },
  doctor: {
    name: 'Doctor', the: 'the Doctor', icon: '🩺',
    blurb: 'Each night, protect one player from the wolves. Never the same one twice in a row.',
    night: 'Who do you protect tonight?',
  },
  villager: {
    name: 'Villager', the: 'a Villager', icon: '🧑‍🌾',
    blurb: 'No powers, just your vote. Find the werewolves before they find you.',
    night: 'Tap any name. It changes nothing, but it keeps the powers hidden.',
  },
};

const DAWN_MS = 6500;
const VERDICT_MS = 7000;

const plural = (n, one, many = one + 's') => `${n} ${n === 1 ? one : many}`;
const nameOf = (players, pid) => esc(players[pid]?.name || '?');
const hexOf = (players, pid) => colorById(players[pid]?.color).hex;
const initial = (players, pid) => esc((String(players[pid]?.name || '?').trim()[0] || '?').toUpperCase());

function mixText(v) {
  const n = v.order.length;
  const villagers = n - v.wolves - 2;
  return `${plural(v.wolves, 'werewolf', 'werewolves')} · Seer · Doctor · ${plural(villagers, 'villager')}`;
}

function dawnText(d, players) {
  if (d.saved) return 'Nobody died. The Doctor saved someone.';
  if (d.victim) return `${nameOf(players, d.victim)} was found at dawn. They were ${ROLES[d.role].the}.`;
  return 'A quiet night.';
}

function verdictText(x, players) {
  if (x.out) return `The village voted out ${nameOf(players, x.out)}, ${ROLES[x.role].the}.`;
  if (x.tie) return 'The vote was a tie. Nobody was eliminated.';
  return 'The village skipped the vote. Nobody was eliminated.';
}

function ballotsHtml(x, players) {
  const rows = Object.entries(x.ballots).map(([voter, target]) => `<li>
    <span class="ww-mini" style="--pc:${hexOf(players, voter)}">${initial(players, voter)}</span>${nameOf(players, voter)}
    <span class="ww-arrow">→</span>${target ? `<b>${nameOf(players, target)}</b>` : '<i>skip</i>'}</li>`).join('');
  return `<ul class="ww-ballots">${rows}</ul>`;
}

// -------------------------------------------------------------------- TV

// When each big moment (by seq) was first shown, so re-renders keep its
// animation running instead of restarting it.
const shown = new Map();
let tvBaseSeq = null;

function momentAge(seq, chime) {
  if (!shown.has(seq)) { shown.set(seq, Date.now()); sound(chime); }
  return Date.now() - shown.get(seq);
}
// The vote count on each seat, so a badge pops only when its count changes.
const tvVotes = new Map();
let tvOver = null;

function seatHtml(v, pid, i, players) {
  const n = v.order.length;
  const a = (i / n) * Math.PI * 2;
  const x = 50 + 41 * Math.sin(a);
  const y = 50 - 41 * Math.cos(a);
  const s = v.seats[pid];
  const p = players[pid] || {};
  const votes = v.phase === 'day' ? v.tally[pid] || 0 : 0;
  const popKey = `${v.round}:${votes}`;
  const pop = votes && tvVotes.get(pid) !== popKey;
  tvVotes.set(pid, popKey);
  let badge = '';
  if (v.phase === 'roles' && s.ready) badge = '<span class="ww-tick" title="Ready">✓</span>';
  if (v.phase === 'day' && s.voted) badge = '<span class="ww-tick" title="Voted">✓</span>';
  const role = s.role ? `<span class="ww-seat-role r-${s.role}" data-role="${s.role}">${ROLES[s.role].icon} ${ROLES[s.role].name}</span>` : '';
  const winner = v.phase === 'over' && s.role && ((v.winner === 'wolves') === (s.role === 'wolf'));
  return `<div class="ww-seat ${s.alive ? 'alive' : 'dead'} ${winner ? 'won' : ''}" data-pid="${pid}" data-alive="${s.alive ? 1 : 0}" style="left:${x}%;top:${y}%;--pc:${hexOf(players, pid)}">
    <div class="ww-av">${s.alive ? initial(players, pid) : '✕'}${p.bot ? '<span class="ww-bot" title="Bot">🤖</span>' : ''}${badge}
      ${votes ? `<span class="ww-votes ${pop ? 'pop' : ''}">${votes}</span>` : ''}</div>
    <div class="ww-seat-name">${nameOf(players, pid)}</div>${role}
  </div>`;
}

function centerHtml(v, players) {
  const living = v.living;
  if (v.phase === 'roles') {
    const ready = v.order.filter((p) => v.seats[p].ready).length;
    return `<div class="ww-orb moon"></div><div class="ww-phase">Night falls</div>
      <div class="ww-sub">Hold the card on your phone to see your role</div>
      <div class="ww-progress">${ready} of ${v.order.length} ready</div>`;
  }
  if (v.phase === 'night') {
    return `<div class="ww-orb moon"></div><div class="ww-phase">Night ${v.round}</div>
      <div class="ww-sub">Everyone, tap your phone</div>
      <div class="ww-progress">${v.acted_in} of ${living} done</div>`;
  }
  if (v.phase === 'day') {
    return `<div class="ww-orb sun"></div><div class="ww-phase">Day ${v.round}</div>
      <div class="ww-sub">Talk it over, then vote on your phones</div>
      <div class="ww-progress">${v.votes_in} of ${living} voted</div>`;
  }
  const wolves = v.winner === 'wolves';
  return `<div class="ww-orb ${wolves ? 'moon blood' : 'sun'}"></div>
    <div class="ww-phase win">${wolves ? 'The werewolves win' : 'The village wins'}</div>
    <div class="ww-sub">${wolves ? 'The wolves now rule the village.' : 'Every werewolf has been found.'}</div>
    <div class="ww-progress">Play again on any phone</div>`;
}

function tallyHtml(v, players) {
  const rows = Object.entries(v.tally).sort((a, b) => b[1] - a[1]);
  if (v.skips) rows.push([null, v.skips]);
  const max = Math.max(1, ...rows.map((r) => r[1]));
  const list = rows.map(([pid, n]) => `<li>
      <span class="ww-tname">${pid ? `<span class="ww-mini" style="--pc:${hexOf(players, pid)}">${initial(players, pid)}</span>${nameOf(players, pid)}` : '<i>Skip</i>'}</span>
      <span class="ww-bar"><i style="width:${(n / max) * 100}%"></i></span><b>${n}</b></li>`).join('');
  return `<section class="ww-block">
    <div class="ww-kicker">The vote</div>
    ${list ? `<ul class="ww-tally">${list}</ul>` : '<p class="ww-quiet">No votes yet</p>'}
    <p class="ww-note">Who voted for whom shows when the vote closes.</p>
  </section>`;
}

function sideHtml(v, players) {
  const dead = v.order.length - v.living;
  const wolvesDead = v.order.filter((p) => !v.seats[p].alive && v.seats[p].role === 'wolf').length;
  const dawn = v.dawns[v.dawns.length - 1];
  const verdict = v.verdicts[v.verdicts.length - 1];
  const blocks = [];
  blocks.push(`<section class="ww-block">
    <div class="ww-kicker">Village</div>
    <div class="ww-big">${v.living} alive · ${dead} eliminated</div>
    <div class="ww-line">${v.phase === 'over' ? mixText(v) : `${plural(v.wolves - wolvesDead, 'werewolf', 'werewolves')} still among you`}</div>
  </section>`);
  if (v.phase === 'day') blocks.push(tallyHtml(v, players));
  // Narration: newest first.
  const lastDawnFirst = dawn && (!verdict || dawn.seq > verdict.seq);
  const dawnBlock = dawn ? `<section class="ww-block"><div class="ww-kicker">${dawn.night === v.round && v.phase !== 'night' ? 'This morning' : 'Last morning'}</div>
    <p class="ww-story">${dawnText(dawn, players)}</p></section>` : '';
  const verdictBlock = verdict ? `<section class="ww-block"><div class="ww-kicker">Day ${verdict.day} vote</div>
    <p class="ww-story">${verdictText(verdict, players)}</p>${v.phase === 'day' ? '' : ballotsHtml(verdict, players)}</section>` : '';
  if (lastDawnFirst) blocks.push(dawnBlock, verdictBlock);
  else blocks.push(verdictBlock, dawnBlock);
  if (!dawn && !verdict) {
    blocks.push(`<section class="ww-block"><div class="ww-kicker">Tonight</div>
      <p class="ww-story">${mixText(v)}. Roles are secret: only your phone knows yours.</p></section>`);
  }
  blocks.push('<div class="ww-tagline">The main screen narrates, so nobody has to be the moderator.</div>');
  return blocks.join('');
}

function momentHtml(v, players) {
  const dawn = v.dawns[v.dawns.length - 1];
  const verdict = v.verdicts[v.verdicts.length - 1];
  const latest = [dawn, verdict].filter(Boolean).sort((a, b) => b.seq - a.seq)[0];
  if (!latest || latest.seq <= tvBaseSeq) return '';
  const isDawn = latest === dawn;
  // Dawn: a death tolls, a save rings. Verdict: a wolf caught is a win.
  const chime = isDawn ? (latest.victim ? 'lose' : 'win') : latest.out ? (latest.role === 'wolf' ? 'win' : 'lose') : 'tick';
  const age = momentAge(latest.seq, chime);
  const dur = isDawn ? DAWN_MS : VERDICT_MS;
  if (age >= dur) return '';
  const style = `style="--age:-${age}ms;--dur:${dur}ms"`;
  const who = isDawn ? latest.victim : latest.out;
  const card = who ? `<div class="ww-reveal r-${latest.role}">
      <div class="ww-reveal-av" style="--pc:${hexOf(players, who)}">${initial(players, who)}</div>
      <div class="ww-reveal-role"><span>${ROLES[latest.role].icon}</span>${ROLES[latest.role].name}</div></div>` : '';
  let kicker, title, line;
  if (isDawn) {
    kicker = `Dawn · day ${latest.night}`;
    title = latest.saved ? 'Nobody died tonight' : `${nameOf(players, who)} was found at dawn`;
    line = latest.saved ? 'The Doctor saved someone.' : `${nameOf(players, who)} was ${ROLES[latest.role].the}.`;
  } else {
    kicker = 'The village has spoken';
    title = who ? `${nameOf(players, who)} is eliminated` : latest.tie ? 'A tie' : 'The village skips';
    line = who ? `${nameOf(players, who)} was ${ROLES[latest.role].the}${latest.role === 'wolf' ? '!' : '.'}` : 'Nobody is eliminated.';
  }
  return `<div class="ww-moment ${isDawn ? 'dawn' : 'verdict'} ${who ? '' : 'none'}" ${style}>
    <div class="ww-moment-in">
      <div class="ww-kicker">${kicker}</div>
      <div class="ww-moment-title">${title}</div>
      ${card}
      <div class="ww-moment-line">${line}</div>
      ${isDawn ? '' : ballotsHtml(latest, players)}
    </div></div>`;
}

let tvTimer = null;

function renderTV(el, v, { players }) {
  useGameCss('werewolf');
  // Drop a finished moment even if nothing else changes (background tabs and
  // some TVs pause CSS animations).
  clearTimeout(tvTimer);
  tvTimer = setTimeout(() => { if (el.isConnected && el.querySelector('.ww-moment')) renderTV(el, v, { players }); }, 1000);
  if (tvBaseSeq === null) { tvBaseSeq = v.seq; tvOver = v.phase === 'over' ? v.game : null; } // a reloaded TV doesn't replay old moments
  if (v.phase === 'over' && tvOver !== v.game) { tvOver = v.game; sound(v.winner === 'wolves' ? 'lose' : 'win'); }
  const sky = v.phase === 'day' || (v.phase === 'over' && v.winner === 'village') ? 'day' : 'night';
  el.innerHTML = `<div class="ww-tv sky-${sky} ph-${v.phase}">
    <div class="ww-stars"></div>
    <div class="ww-stage">
      <div class="ww-ring">
        <div class="ww-fire"></div>
        ${v.order.map((p, i) => seatHtml(v, p, i, players)).join('')}
        <div class="ww-center">${centerHtml(v, players)}</div>
      </div>
    </div>
    <aside class="ww-side">${sideHtml(v, players)}</aside>
    ${momentHtml(v, players)}
  </div>`;
}

// ------------------------------------------------------------------ phone

function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { peek: false, buzz: null, game: null, phaseKey: null, confirmClose: false, over: null };
let peekBound = false;

function bindPeek() {
  if (peekBound) return;
  peekBound = true;
  const stop = () => {
    ui.peek = false;
    document.querySelectorAll('.ww-card.peek').forEach((c) => c.classList.remove('peek'));
  };
  document.addEventListener('pointerup', stop);
  document.addEventListener('pointercancel', stop);
  document.addEventListener('pointerdown', (e) => {
    const c = e.target.closest?.('.ww-card');
    if (!c) return;
    ui.peek = true;
    c.classList.add('peek');
  });
  document.addEventListener('contextmenu', (e) => { if (e.target.closest?.('.ww-card')) e.preventDefault(); });
}

function cardHtml(v, players, extra = '') {
  const R = ROLES[v.role];
  return `<div class="ww-card r-${v.role} ${ui.peek ? 'peek' : ''}" role="button" aria-label="Hold to see your role">
    <div class="ww-card-face">
      <div class="ww-card-kicker">Your role</div>
      <div class="ww-card-role"><span class="ww-card-icon">${R.icon}</span><span class="ww-role-name">${R.name}</span></div>
      <div class="ww-card-blurb">${R.blurb}</div>
      ${extra ? `<div class="ww-card-extra">${extra}</div>` : ''}
    </div>
    <div class="ww-card-cover"><span class="ww-eye">👁</span><b>Hold to see your role</b><small>Keep it close to your chest</small></div>
  </div>`;
}

/** The secret details under the card: pack, seer results, doctor's last. */
function secretsHtml(v, players) {
  const out = [];
  if (v.role === 'wolf') {
    if (v.pack.length) out.push(`<p>Your pack: <b>${v.pack.map((p) => nameOf(players, p)).join(', ')}</b></p>`);
    else out.push('<p>You hunt alone.</p>');
    if (v.phase === 'night') {
      out.push(`<p class="ww-ask">${ROLES.wolf.night}</p>`);
      for (const w of v.pack) {
        const t = v.pack_picks[w];
        out.push(`<p>${nameOf(players, w)} ${t ? `picked <b>${nameOf(players, t)}</b>` : 'has not picked yet'}</p>`);
      }
      if (v.pack.length && v.pick && !v.agreed) out.push('<p class="ww-warn">Your pack must agree on one name.</p>');
    }
  } else if (v.phase === 'night') {
    out.push(`<p class="ww-ask">${ROLES[v.role].night}</p>`);
  }
  if (v.role === 'seer' && v.peeks.length) {
    out.push(`<ul class="ww-peeks">${v.peeks.map((k) => `<li>Night ${k.night}: <b>${nameOf(players, k.target)}</b> ${k.wolf ? '<em class="ww-wolf">is a werewolf</em>' : 'is not a werewolf'}</li>`).join('')}</ul>`);
  }
  if (v.role === 'doctor' && v.doctor_last && v.phase === 'night') {
    out.push(`<p>Last night you protected <b>${nameOf(players, v.doctor_last)}</b>.</p>`);
  }
  return out.join('');
}

function nameButton(pid, players, { attr, chosen, enabled, count }) {
  return `<button class="ww-name ${chosen ? 'chosen' : ''}" ${attr}="${pid}" ${enabled ? '' : 'disabled'} style="--pc:${hexOf(players, pid)}">
    <span class="ww-mini">${initial(players, pid)}</span><span class="ww-name-text">${nameOf(players, pid)}</span>${count ? `<span class="ww-count">${count}</span>` : ''}</button>`;
}

function renderPhone(el, v, ctx) {
  useGameCss('werewolf');
  bindPeek();
  const { send, players } = ctx;
  const root = freshRoot(el);
  if (v.spectator) {
    root.innerHTML = `<div class="ww-phone"><div class="ww-ghost-head"><span>🏡</span><h2>Watching the village</h2><p>This game started without you. Follow it on the main screen.</p></div></div>`;
    return;
  }

  // Vibrate: you died; and a soft nudge when night or day begins.
  if (ui.game !== v.game) { ui.game = v.game; ui.buzz = v.buzz; ui.over = v.phase === 'over' ? v.game : null; }
  if (ui.buzz != null && v.buzz > ui.buzz) { vibrate([220, 90, 420], { silent: true }); sound('lose'); }
  ui.buzz = v.buzz;
  if (v.phase === 'over' && ui.over !== v.game) {
    ui.over = v.game;
    sound((v.role === 'wolf') === (v.winner === 'wolves') ? 'win' : 'lose');
  }
  const phaseKey = `${v.game}:${v.round}:${v.phase}`;
  if (phaseKey !== ui.phaseKey) {
    if (ui.phaseKey && v.alive && (v.phase === 'night' || v.phase === 'day')) vibrate(40);
    ui.phaseKey = phaseKey;
    ui.confirmClose = false;
  }

  let html;
  if (v.phase === 'over') html = phoneOver(v, players);
  else if (!v.alive) html = phoneGhost(v, players);
  else if (v.phase === 'roles') html = phoneRoles(v, players);
  else if (v.phase === 'night') html = phoneNight(v, players);
  else html = phoneDay(v, players);
  root.innerHTML = `<div class="ww-phone ph-${v.phase} ${v.alive ? '' : 'is-ghost'}">${html}</div>`;

  onTap(root, '[data-pick]:not([disabled])', (b) => send({ type: 'pick', target: b.dataset.pick }));
  onTap(root, '[data-vote]:not([disabled])', (b) => send({ type: 'vote', target: b.dataset.vote }));
  onTap(root, '[data-a]', (b) => {
    const a = b.dataset.a;
    if (a === 'ready') send({ type: 'ready' });
    if (a === 'skip') send({ type: 'skip' });
    if (a === 'close') {
      if (!ui.confirmClose) { ui.confirmClose = true; renderPhone(el, v, ctx); return; }
      ui.confirmClose = false;
      send({ type: 'close' });
    }
    if (a === 'keep') { ui.confirmClose = false; renderPhone(el, v, ctx); }
    if (a === 'rematch') send({ type: 'rematch' });
  });
}

function head(kicker, title) {
  return `<div class="ww-head"><span class="ww-chip">${kicker}</span><h2>${title}</h2></div>`;
}

function phoneRoles(v, players) {
  const ready = v.order.filter((p) => v.seats[p].ready).length;
  return `${head('Before night falls', 'Your secret role')}
    ${cardHtml(v, players, secretsHtml(v, players))}
    <p class="ww-hint">Nobody else may see it. Let go to hide it again.</p>
    <div class="ww-foot">${v.ready
      ? `<div class="ww-status">Waiting for the others · ${ready} of ${v.order.length} ready</div>`
      : '<button class="btn primary big" data-a="ready">Got it</button>'}</div>`;
}

function phoneNight(v, players) {
  // Every role sees the same screen: a card, "Tap a name" and a grid.
  // Wolves may change their pick until the pack agrees; the others pick once.
  const canChange = v.role === 'wolf';
  // Every living name, yourself included, so each grid has the same size.
  const names = v.order.filter((p) => v.seats[p].alive);
  const grid = names.map((p) => nameButton(p, players, {
    attr: 'data-pick',
    chosen: v.pick === p,
    enabled: v.targets.includes(p) && (!v.acted || canChange),
  })).join('');
  return `${head(`Night ${v.round}`, 'The village sleeps')}
    ${verdictNews(v, players)}
    ${cardHtml(v, players, secretsHtml(v, players))}
    <p class="ww-prompt">${v.pick ? 'Your choice is in. Phone down, eyes up.' : 'Tap a name'}</p>
    <div class="ww-names ${v.pick ? 'done' : ''}">${grid}</div>
    <p class="ww-hint">Everyone taps a name at night, whatever their role.</p>`;
}

/** How yesterday's vote ended, and how you voted (ballots are public). */
function verdictNews(v, players) {
  const x = v.verdicts[v.verdicts.length - 1];
  if (!x || x.day !== v.round - 1) return '';
  const mine = v.me in x.ballots ? x.ballots[v.me] : undefined;
  const you = mine === undefined ? '' : mine ? ` You voted for ${mine === v.me ? 'yourself' : nameOf(players, mine)}.` : ' You skipped.';
  return `<p class="ww-news">${verdictText(x, players)}${you}</p>`;
}

function phoneDay(v, players) {
  const dawn = v.dawns[v.dawns.length - 1];
  const news = dawn && dawn.night === v.round ? dawnText(dawn, players) : '';
  const grid = v.vote_targets.map((p) => nameButton(p, players, {
    attr: 'data-vote', chosen: v.voted && v.vote === p, enabled: true, count: v.tally[p] || 0,
  })).join('');
  const skipped = v.voted && !v.vote;
  const close = closeHtml(v);
  return `${head(`Day ${v.round}`, 'Who is a werewolf?')}
    ${news ? `<p class="ww-news">${news}</p>` : ''}
    ${cardHtml(v, players, secretsHtml(v, players))}
    <p class="ww-prompt">${v.voted ? (skipped ? 'You skip this vote. Tap a name to change.' : `You vote for <b>${nameOf(players, v.vote)}</b>. Tap to change.`) : 'Vote to eliminate'}</p>
    <div class="ww-names vote">${grid}</div>
    <button class="btn ww-skip ${skipped ? 'chosen' : ''}" data-a="skip">${skipped ? 'Skipping' : 'Skip the vote'}</button>
    <div class="ww-status">${v.votes_in} of ${v.living} voted · the most votes is out, a tie saves everyone</div>
    ${close}`;
}

/** The host seat (alive or a ghost) may end a stalled vote. */
function closeHtml(v) {
  if (!v.can_close) return '';
  return ui.confirmClose
    ? `<div class="ww-confirm"><span>End the vote with ${plural(v.votes_in, 'vote')} in?</span>
        <button class="btn primary" data-a="close">End it</button><button class="btn" data-a="keep">Wait</button></div>`
    : '<button class="link ww-close" data-a="close">End the vote now</button>';
}

function rolesList(v, players) {
  return `<ul class="ww-roster">${v.order.map((p) => {
    const r = v.ghost[p];
    return `<li class="${v.seats[p].alive ? '' : 'dead'} r-${r}"><span class="ww-mini" style="--pc:${hexOf(players, p)}">${initial(players, p)}</span>
      <span class="ww-name-text">${nameOf(players, p)}${p === v.me ? ' <small>(you)</small>' : ''}</span>
      <span class="ww-roster-role">${ROLES[r].icon} ${ROLES[r].name}</span></li>`;
  }).join('')}</ul>`;
}

function phoneGhost(v, players) {
  const deathBy = v.verdicts.find((x) => x.out === v.me);
  const how = deathBy ? `The village voted you out on day ${deathBy.day}.` : `The wolves got you on night ${(v.dawns.find((d) => d.victim === v.me) || {}).night || v.round}.`;
  const now = v.phase === 'night' ? `Night ${v.round}: the living are picking.` : v.phase === 'day' ? `Day ${v.round}: ${v.votes_in} of ${v.living} voted.` : '';
  return `<div class="ww-ghost-head"><span>👻</span><h2>You are a ghost</h2><p>${how} You were ${ROLES[v.role].the}.</p></div>
    <p class="ww-hint">Ghosts don't vote or talk about the game. Watch the main screen.</p>
    <div class="ww-kicker">Ghost view · every role</div>
    ${rolesList(v, players)}
    ${now ? `<div class="ww-status">${now}</div>` : ''}
    ${closeHtml(v)}`;
}

function phoneOver(v, players) {
  const wolves = v.winner === 'wolves';
  const mine = (v.role === 'wolf') === wolves;
  return `<div class="ww-ghost-head over ${wolves ? 'wolves' : 'village'}"><span>${wolves ? '🐺' : '🏡'}</span>
      <h2>${wolves ? 'The werewolves win' : 'The village wins'}</h2><p>${mine ? 'Your side won.' : 'Your side lost.'} You were ${ROLES[v.role].the}.</p></div>
    ${rolesList(v, players)}
    <div class="ww-foot"><button class="btn primary big" data-a="rematch">Play again</button></div>`;
}

export default {
  id: 'werewolf',
  name: 'Werewolf',
  blurb: 'Secret roles on your phones. The main screen narrates the night.',
  players: [5, 8],
  botDelay: 1500,
  renderTV,
  renderPhone,
};
