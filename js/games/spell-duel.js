// Spell Duel renderers. The rules live in rust/games/spell-duel (wasm).
// Main screen: both battlefields, life, energy crystals, hand and deck
// counts, charms, the last card played (the "stack"), combat as it
// resolves, and big moments: a huge creature landing, a lethal attack.
// Phone: your hand and your choices: what to play and at what, which
// creatures attack and, on the other player's turn, which ones block.

import { esc, onTap, vibrate, sound, colorById, useGameCss } from '../ui.js';

// ------------------------------------------------------------- card art
//
// Each card is a frame in its school's colours with one symbolic icon.
// Icons are drawn on a 24×24 grid; .o is a lighter layer, .d a shadow
// layer and .s a stroke.

const ICON = {
  imp: '<path d="M5 3l3 5a7 7 0 0 1 8 0l3-5v8a7 7 0 1 1-14 0z"/><circle class="d" cx="9.5" cy="13" r="1.5"/><circle class="d" cx="14.5" cy="13" r="1.5"/><path class="d" d="M9.5 17h5l-2.5 2z"/>',
  bolt: '<path d="M13.5 1.5 4 14h7l-1.5 8.5L20 10h-7z"/>',
  fang: '<path d="M3 4h18v3c0 2-1.5 3.2-3 3.4L15.6 20 12 10.6 8.4 20 6 10.4C4.5 10.2 3 9 3 7z"/>',
  shield: '<path d="M12 2 4 5v6c0 5 3.5 9 8 11 4.5-2 8-6 8-11V5z"/><path class="d" d="M12 2v20c4.5-2 8-6 8-11V5z"/>',
  arrow: '<path d="M2.8 19.8 14.6 8l1.4 1.4L4.2 21.2z"/><path d="M11 3.5h9.5V13z"/><path class="o" d="M2 16.5h3.6v3.6L3.5 22 2 20.5z"/>',
  sword: '<path d="M18.5 2H22v3.5L10.2 17.3l-3.5-3.5z"/><path class="o" d="M4.6 12.4l7 7-1.6 1.6-2.2-2.2L4.2 22.4 1.6 19.8l3.6-3.6L3 14z"/>',
  fist: '<path d="M5 9a2.5 2.5 0 0 1 2.5-2.5H17a3 3 0 0 1 3 3V14a7.5 7.5 0 0 1-7.5 7.5H12A7 7 0 0 1 5 14.5z"/><path class="d" d="M9.4 6.5h1.4v5H9.4zM13.4 6.5h1.4v5h-1.4zM17.4 7h1.4v4.5h-1.4z"/>',
  wing: '<path d="M2 19C5.5 9 13 4 22 3.5c-1.6 3-4 4.6-7 5.4 2.2.2 4 0 5.3-.7-1.8 3.3-5 5.3-8.6 5.6 1.2.7 2.8.9 4.2.7C13 18 8.5 19.5 2 19z"/>',
  crown: '<path d="M3 17.5 2 6.5l5 4.2 5-7 5 7 5-4.2-1 11z"/><rect x="3" y="18.8" width="18" height="2.7" rx="1"/><circle class="d" cx="12" cy="13" r="1.6"/>',
  phoenix: '<path d="M12 22c-3-2-4.2-5-3.2-8-3 1-6 0-7.3-3 3 1 5.2 0 7-2-2-1-3.2-3.2-3-6.2 3 2 5.2 4.2 6.5 6.2 1.3-2 3.5-4.2 6.5-6.2.2 3-1 5.2-3 6.2 1.8 2 4 3 7 2-1.3 3-4.3 4-7.3 3 1 3-.2 6-3.2 8z"/>',
  volcano: '<path d="M1.5 21.5 8.5 9h7l7 12.5z"/><path class="o" d="M10 7c-1.2-2.2-.2-4.4 2-5.5-.2 2 2 2.6 2 5.5z"/><path class="d" d="M10.5 9h3l-1 4.5 1.5 3-3.5-3.5z"/>',
  dragon: '<path d="M2.5 20.5c2-6.4 6.3-9.5 11.5-9.6L11 6.8l6.2 2 4.3-5.3-.9 7.3 2 3-4.1 1-1.1 3.2c-3-1-6.3.1-8.4 3z"/><circle class="d" cx="17.6" cy="9.8" r="1"/>',
  flame: '<path d="M12 1.5c1 4.2 6.5 6.2 6.5 12.5a6.5 6.5 0 0 1-13 0c0-3.2 2-5.3 3.2-6.4.1 2.2 1 3.4 2.3 3.6-.2-4.3-.8-6.6 1-9.7z"/><path class="o" d="M12 13c.8 1.6 2.8 2.4 2.8 4.6a2.8 2.8 0 0 1-5.6 0c0-1.7 1.6-2.6 2.8-4.6z"/>',
  meteor: '<circle cx="15.5" cy="15.5" r="6"/><path class="o" d="M1.5 2.5 11.5 10l-1.8 1.8zM6.5 1.5l7.2 5.7-1.4 1.6zM1.5 7l7.2 5.5-1.6 1.4z"/><circle class="d" cx="17.5" cy="14" r="1.6"/>',
  burst: '<path d="M12 1l2.6 6.4L21 4.6l-2.9 6.2 4.9 3-6.6 1.4 1.4 6.8L12 18l-5.8 4 1.4-6.8L1 13.8l4.9-3L3 4.6l6.4 2.8z"/><circle class="o" cx="12" cy="12.4" r="3.6"/>',
  brazier: '<path d="M3 11.5h18a9 6.2 0 0 1-18 0z"/><path class="d" d="M9 17.6h6l1.2 4.4H7.8z"/><path class="o" d="M12 1.8c1.2 2.2 4.2 3.2 4.2 6.2a4.2 3 0 0 1-8.4 0c0-2.2 2.3-3.4 4.2-6.2z"/>',
  drum: '<path class="o" d="M4 7.5v9c0 2 3.6 3.5 8 3.5s8-1.5 8-3.5v-9c0 2-3.6 3.5-8 3.5S4 9.5 4 7.5z"/><ellipse cx="12" cy="7.5" rx="8" ry="3.3"/><path class="s" d="M6 11.5l6 8 6-8"/>',
  swirl: '<path class="s" d="M12 12.2a1.6 1.6 0 1 1 1.6-1.6 3.6 3.6 0 0 1-3.6 3.6A5.4 5.4 0 0 1 4.6 8.8 6.6 6.6 0 0 1 11.2 2.2a8.6 8.6 0 0 1 8.6 8.6 9 9 0 0 1-9 9"/>',
  shell: '<path d="M12 3C6.2 3 2 8 2 13c0 4.2 4.2 7.2 10 7.2S22 17.2 22 13C22 8 17.8 3 12 3z"/><path class="d" d="M11.2 4h1.6v15.6h-1.6zM6 6.3l1.4-.9 3.8 14-1.5.5zM18 6.3l-1.4-.9-3.8 14 1.5.5z"/>',
  feather: '<path d="M20.5 2C10.5 3 5.2 9 5 17l-2.2 5H5l1-3.2C14.2 18.6 19.4 12.6 20.5 2z"/><path class="d" d="M6 18.8 16.4 6.4l.6.5L7.2 19.2z"/>',
  wave: '<path d="M1.5 15c3 0 4.2-5.3 8.5-5.3 4.2 0 4.2 4.3 7.2 4.3 2 0 3.2-2 3.2-4.3 2.2 2.2 2.3 6.5-1 8.6-3 2-6.4 2.2-9.4 2.2H1.5z"/><path class="o" d="M1.5 20.5c4 0 6-1.6 9-1.6s4.5 1.6 9 1.6V22h-18z"/>',
  moon: '<path d="M15 2a10 10 0 1 0 7 15.2A8 8 0 0 1 15 2z"/><circle class="d" cx="9" cy="10" r="1.4"/><circle class="d" cx="11.6" cy="16" r="1"/>',
  wind: '<path class="s" d="M3 8h11a3 3 0 1 0-3-3M3 13h16.5a3 3 0 1 1-3 3M3 18h7.5"/>',
  serpent: '<path class="s" d="M5 21c0-4.4 10-3.4 10-7.5S5 10 5 6.4C5 3.6 8 2.4 12 3.2"/><path d="M12 1.2c3 0 6.8 1 7.6 3.2-1.8 1.6-5.6 1.6-7.6.8z"/>',
  cloud: '<path d="M6.8 18.5a5 5 0 0 1-.6-10A6.2 6.2 0 0 1 18 7.5a5.2 5.2 0 0 1-.6 11z"/><path class="o" d="M12.2 17.5l-2.5 4.5 3.2-1.4.2 2.4 2.6-5.5z"/>',
  eye: '<path class="o" d="M1 12C4 6 8 4 12 4s8 2 11 8c-3 6-7 8-11 8S4 18 1 12z"/><circle cx="12" cy="12" r="4.8"/><circle class="d" cx="12" cy="12" r="1.8"/>',
  crystal: '<path d="M12 1 19.5 8.5 12 23 4.5 8.5z"/><path class="d" d="M12 1v22L4.5 8.5z"/><path class="o" d="M4.5 8.5h15L12 11z"/>',
  vortex: '<path class="s" d="M12 12m-1.6 0a1.6 1.6 0 1 1 3.2 0a3.8 3.8 0 1 1-7.6 0a6 6 0 1 1 12 0a8.2 8.2 0 1 1-16.4 0"/>',
  anchor: '<path class="s" d="M12 6.5V21M7.5 10h9M3.8 14.2c.4 4 4 6.8 8.2 6.8s7.8-2.8 8.2-6.8"/><circle class="s" cx="12" cy="4.2" r="2.2"/>',
  sprout: '<path d="M11 22V12.5h2V22z"/><path d="M12 13.5C7 13.5 3.5 10.5 3.5 4.5c5.5 0 8.5 3.5 8.5 9z"/><path class="o" d="M12 11.5c0-5.5 3-8.5 8.5-8.5 0 5.5-3.5 8.5-8.5 8.5z"/>',
  tusk: '<path d="M4 3.5c0 9 5 15.5 14.5 16.5C12.2 17 9.2 11.8 8.2 3.5z"/><path class="o" d="M20.5 3.5c0 6.3-2 10.5-5.2 13.4 1.2-4.3 1.8-8.3 1-13.4z"/>',
  sun: '<circle cx="12" cy="12" r="5.2"/><path class="s" d="M12 1.5v3M12 19.5v3M1.5 12h3M19.5 12h3M4.6 4.6l2.1 2.1M17.3 17.3l2.1 2.1M4.6 19.4l2.1-2.1M17.3 6.7l2.1-2.1"/>',
  tree: '<path d="M12 1.5 4 12h4L3.5 18.5h17L16 12h4z"/><path class="d" d="M10.8 18.5h2.4V23h-2.4z"/>',
  claw: '<path d="M4.5 3c6.2 4 8.2 10 7.2 18.5-2-6.2-4.2-11.2-7.2-18.5zM10.8 2c5.2 4 7.2 9.2 7.2 15.4-2-5.2-4.2-9.2-7.2-15.4zM17 3c3 2 4.2 5.2 4.2 9.4-1-3.2-2.2-6.3-4.2-9.4z"/>',
  flower: '<circle cx="12" cy="6" r="4"/><circle cx="18" cy="10.6" r="4"/><circle cx="15.6" cy="17.6" r="4"/><circle cx="8.4" cy="17.6" r="4"/><circle cx="6" cy="10.6" r="4"/><circle class="o" cx="12" cy="12.6" r="3.2"/>',
  mountain: '<path d="M1 21.5 9 6l4 7 3-4.2 7 12.7z"/><path class="o" d="M9 6l-2.6 5.2 2.6-1.2 2 2.2z"/><path class="d" d="M16 8.8l-1.8 3 1.8-.6 1.6 1.4z"/>',
  leaf: '<path d="M3 21C3 9 10 3 21 3c0 11-6 18-18 18z"/><path class="d" d="M3 21 15.2 8.8l.9.9L4 21.8z"/>',
  heart: '<path d="M12 21.2C5 16.2 2 12.2 2 8.2a5 5 0 0 1 10-1.2 5 5 0 0 1 10 1.2c0 4-3 8-10 13z"/><path class="o" d="M6.5 6a2.6 2.6 0 0 0-2.4 2.6c0 .8.2 1.6.6 2.4.6-2 1.5-3.6 3.2-4.6A2.6 2.6 0 0 0 6.5 6z"/>',
  net: '<path class="s" d="M3 3l18 18M21 3 3 21M3 12h18M12 3v18"/><circle class="o" cx="12" cy="12" r="9.5"/>',
};

const svg = (k, cls = '') => `<svg class="sd-ico ${cls}" viewBox="0 0 24 24" aria-hidden="true">${ICON[k] || ICON.burst}</svg>`;
const KW_ICON = { Swift: 'bolt', Guard: 'shield', Flying: 'wing', Lifelink: 'heart', Trample: 'tusk' };
const KW_HELP = {
  Swift: 'can attack the turn it arrives',
  Guard: 'enemy spells must aim at a Guard first; it can block flyers',
  Flying: 'only flyers and Guards can block it',
  Lifelink: 'the damage it deals heals you',
  Trample: 'damage beyond what kills its blocker hits the player',
};
const KIND = { creature: 'Creature', spell: 'Spell', charm: 'Charm' };
const SCHOOL = { ember: 'Ember', tide: 'Tide', grove: 'Grove', wild: 'Token' };

function rulesText(c) {
  if (!c.text) return '';
  const flavor = c.text.startsWith('~');
  return `<div class="sd-text ${flavor ? 'flavor' : ''}">${esc(c.text.replace(/^~/, ''))}</div>`;
}

/** A card. With `unit`, a creature on the battlefield with its current stats. */
function card(c, { unit = null, cls = '', attrs = '', style = '', full = true } = {}) {
  const kws = unit ? unit.kw : c.kw;
  const atk = unit ? unit.atk : c.atk;
  const hp = unit ? unit.hp - unit.dmg : c.hp;
  const tone = (now, base) => (now > base ? 'up' : now < base ? 'down' : '');
  const stats = c.kind === 'creature'
    ? `<div class="sd-stats"><span class="sd-atk ${unit ? tone(unit.atk, c.atk) : ''}">${svg('sword')}${atk}</span><span class="sd-hp ${unit ? (unit.dmg ? 'down' : tone(unit.hp, c.hp)) : ''}">${svg('heart')}${hp}</span></div>`
    : '';
  const body = full
    ? `<div class="sd-type">${KIND[c.kind]}${kws.length ? ` · <b>${kws.join(', ')}</b>` : ''}</div>${rulesText(c)}`
    : `<div class="sd-kws">${kws.map((k) => `<i>${svg(KW_ICON[k])}${k}</i>`).join('')}</div>`;
  return `<div class="sd-card sd-${c.school} sd-k-${c.kind} ${full ? 'full' : 'lean'} ${cls}" ${attrs} style="${style}" aria-label="${esc(c.name)}">
    <div class="sd-top">${c.school === 'wild' ? '' : `<span class="sd-cost">${c.cost}</span>`}<b class="sd-name">${esc(c.name)}</b></div>
    <div class="sd-art">${svg(c.icon)}</div>${body}${stats}</div>`;
}

const back = (cls = '') => `<div class="sd-back ${cls}"><i>${svg('swirl')}</i></div>`;

// --------------------------------------------------------------- shared

const nameOf = (players, pid) => esc(players[pid]?.name || '?');
const pcol = (players, pid) => colorById(players[pid]?.color).hex;

function avatar(players, pid, cls = '') {
  const p = players[pid];
  const inner = p?.bot ? '🤖' : esc((String(p?.name || '?').trim()[0] || '?').toUpperCase());
  return `<span class="av sd-av ${cls}" style="--pc:${pcol(players, pid)}">${inner}</span>`;
}

function gems(side, cls = '') {
  const n = Math.max(side.crystals, 1);
  let h = '';
  for (let i = 0; i < Math.min(n, 10); i++) h += `<i class="${i < side.energy ? 'on' : ''}"></i>`;
  return `<span class="sd-gems ${cls}" title="Energy">${side.crystals ? h : '<i class="none"></i>'}</span>`;
}

/** Where a target key points: a creature (with its owner) or a player. */
function lookup(v, key) {
  if (key.startsWith('p:')) return { pid: key.slice(2) };
  const uid = +key.slice(2);
  for (const pid of v.order) {
    const u = v.sides[pid].field.find((x) => x.uid === uid);
    if (u) return { pid, unit: u };
  }
  return {};
}

function targetName(e, players) {
  if (e.tcard) return `${e.tpid ? `${nameOf(players, e.tpid)}'s ` : ''}<b>${esc(e.tcard.name)}</b>`;
  if (e.tpid) return `<b>${nameOf(players, e.tpid)}</b>`;
  return '';
}

/** One line about an event, for the log and the banner. */
function say(e, players) {
  const by = `<b>${nameOf(players, e.by)}</b>`;
  const c = e.card ? `<b>${esc(e.card.name)}</b>` : '';
  const at = targetName(e, players);
  const fell = e.fallen?.length ? ` · ${e.fallen.map((f) => esc(f.name)).join(', ')} ${e.fallen.length === 1 ? 'falls' : 'fall'}` : '';
  switch (e.kind) {
    case 'duel': return `The duel begins · ${by} goes first`;
    case 'mull': return `${by} takes a mulligan`;
    case 'turn': return `Turn ${e.n} · ${by}`;
    case 'summon': return `${by} summons ${c}${at ? ` · aimed at ${at}` : ''}${fell}`;
    case 'cast': return `${by} casts ${c}${at ? ` at ${at}` : ''}${fell}`;
    case 'upkeep': return `${by}'s ${c} stirs${fell}`;
    case 'attack': return `${by} attacks with ${e.n} creature${e.n === 1 ? '' : 's'}`;
    case 'combat': return e.n ? `${e.n} damage to ${at}${e.lethal ? ' · lethal!' : ''}${fell}` : `Every attack is blocked${fell}`;
    case 'burn': return `${by}'s hand is full: ${c} burns`;
    case 'win': return `${by} wins the duel!`;
    default: return '';
  }
}

// ------------------------------------------------------------- timing
//
// The main screen redraws on every update, so every animation is keyed to
// the moment its event was first seen and delayed by minus its age: a redraw
// in the middle of one carries on where it was.

const tv = { seen: new Map(), units: new Map(), life: {}, hurt: {}, primed: false, sounded: 0, round: 0 };
const now = () => performance.now();

function ageOf(seq) {
  if (!tv.seen.has(seq)) tv.seen.set(seq, tv.primed ? now() : -1e9);
  return (now() - tv.seen.get(seq)) / 1000;
}
const anim = (age, d = 0) => `animation-delay:${(d - age).toFixed(2)}s`;

// -------------------------------------------------------------------- TV

function renderTV(el, v, { players }) {
  useGameCss('spell-duel');
  if (tv.round !== v.round) { tv.round = v.round; tv.units.clear(); tv.life = {}; }
  const log = v.log || [];
  for (const e of log) ageOf(e.seq);

  if (v.phase === 'pick') {
    el.innerHTML = `<div class="sd-tv">${pickTV(v, players)}</div>`;
    tv.primed = true;
    return;
  }

  // Sounds, once per event.
  if (tv.sounded && v.seq > tv.sounded) {
    for (const e of log.filter((x) => x.seq > tv.sounded)) {
      if (e.kind === 'summon' || e.kind === 'cast') sound('card');
      if (e.kind === 'combat') sound(e.lethal ? 'alert' : 'dice');
      if (e.kind === 'win') setTimeout(() => sound('win'), 900);
    }
  }
  tv.sounded = v.seq;

  // Units seen for the first time slide onto the battlefield.
  const t = now();
  for (const pid of v.order) {
    for (const u of v.sides[pid].field) if (!tv.units.has(u.uid)) tv.units.set(u.uid, tv.primed ? t : -1e9);
  }
  // Life lost: a red number and a shake, once.
  for (const pid of v.order) {
    const life = v.sides[pid].life;
    if (tv.life[pid] != null && life < tv.life[pid]) tv.hurt[pid] = { at: t, n: tv.life[pid] - life };
    tv.life[pid] = life;
  }

  const [low, high] = v.order;
  const combat = [...log].reverse().find((e) => e.kind === 'combat');
  const combatAge = combat ? ageOf(combat.seq) : 99;
  const clash = combat && combatAge < 5.5 && v.phase !== 'over' ? combat : null;

  el.innerHTML = `<div class="sd-tv">
    ${sideTV(v, high, players, 'top', clash)}
    ${middleTV(v, players, clash, combatAge)}
    ${sideTV(v, low, players, 'bottom', clash)}
    ${splashTV(v, players)}
  </div>`;
  tv.primed = true;
}

function sideTV(v, pid, players, where, clash) {
  const s = v.sides[pid];
  const turn = v.turn === pid && (v.phase === 'main' || v.phase === 'block');
  const hurt = tv.hurt[pid];
  const hurtAge = hurt ? (now() - hurt.at) / 1000 : 99;
  const attacking = new Set(v.phase === 'block' ? v.attackers : []);
  const lunged = new Set(clash && clash.by === pid ? clash.hits.map((h) => h.auid) : []);
  const blockers = new Set(clash && clash.by !== pid ? clash.hits.map((h) => h.buid).filter(Boolean) : []);
  const cAge = clash ? ageOf(clash.seq) : 99;
  const units = s.field.map((u) => {
    const age = (now() - (tv.units.get(u.uid) ?? -1e9)) / 1000;
    const cls = [
      'sd-unit',
      u.spent ? 'spent' : '',
      u.fresh && !u.spent && !u.ready ? 'fresh' : '',
      attacking.has(u.uid) ? 'attacking' : '',
      lunged.has(u.uid) && cAge < 1.2 ? 'lunge' : '',
      blockers.has(u.uid) && cAge < 1.2 ? 'brace' : '',
      age < 0.9 ? 'enter' : '',
    ].join(' ');
    const st = [age < 0.9 ? anim(age) : '', lunged.has(u.uid) || blockers.has(u.uid) ? anim(cAge) : ''].filter(Boolean)[0] || '';
    return card(u.card, { unit: u, cls, full: false, style: st, attrs: `data-uid="${u.uid}"` });
  }).join('');
  const empty = v.phase === 'mulligan'
    ? `<div class="sd-empty">${s.kept ? (s.mulled ? 'Took a mulligan · ready' : 'Kept the opening hand ✓') : 'Looking at the opening hand…'}</div>`
    : '<div class="sd-empty">No creatures</div>';
  const charms = s.charms.length
    ? `<div class="sd-charms">${s.charms.map((c) => `<span class="sd-charm sd-${c.school}" title="${esc(c.text)}">${svg(c.icon)}<b>${esc(c.name)}</b></span>`).join('')}</div>`
    : '';
  const hand = Math.min(s.hand, 10);
  return `<section class="sd-side ${where} ${turn ? 'turn' : ''} ${v.winner === pid ? 'won' : ''}" style="--pc:${pcol(players, pid)}">
    <div class="sd-info">
      <div class="sd-who">${avatar(players, pid)}<b>${nameOf(players, pid)}</b>${s.deck_name ? `<span class="sd-deck sd-${s.school}">${esc(s.deck_name)}</span>` : ''}</div>
      <div class="sd-life ${hurtAge < 1.6 ? 'hit' : ''}" style="${hurtAge < 1.6 ? anim(hurtAge) : ''}">${svg('heart')}<b>${s.life}</b>
        ${hurtAge < 1.6 ? `<em style="${anim(hurtAge)}">−${hurt.n}</em>` : ''}</div>
      <div class="sd-energy">${gems(s)}<span>${s.energy}/${s.crystals}</span></div>
      <div class="sd-counts">
        <span class="sd-handcount" title="Cards in hand"><span class="sd-fan">${Array.from({ length: Math.max(1, Math.min(hand, 5)) }, (_, i) => back(hand ? '' : 'ghost')).join('')}</span><b>${s.hand}</b> in hand</span>
        <span title="Cards left in the deck">${svg('crystal')}<b>${s.deck}</b> in deck</span>
      </div>
      ${charms}
    </div>
    <div class="sd-field">${units || empty}</div>
  </section>`;
}

function middleTV(v, players, clash, combatAge) {
  const log = v.log || [];
  const last = [...log].reverse().find((e) => e.kind === 'cast' || e.kind === 'summon');
  let stack = '<div class="sd-stack-slot"><span>Last card played</span></div>';
  if (last) {
    const age = ageOf(last.seq);
    const at = targetName(last, players);
    const from = last.by === v.order[0] ? 'from-low' : 'from-high';
    stack = `<div class="sd-stack">
      ${card(last.card, { cls: `stackcard ${age < 1 ? `land ${from}` : ''}`, style: age < 1 ? anim(age) : '' })}
      <div class="sd-stack-cap"><b>${nameOf(players, last.by)}</b> ${last.kind === 'summon' ? 'summons' : 'casts'}${at ? `<br>at ${at}` : ''}</div>
    </div>`;
  }

  let center;
  const up = nameOf(players, v.turn);
  if (clash) {
    const rows = clash.hits.map((h, i) => `<div class="sd-hit" style="${anim(combatAge, 0.15 + i * 0.12)}">
        <span class="${h.att_dead ? 'dead' : ''}">${esc(h.att.name)}</span>
        ${h.blk ? `<i>${svg('sword')}</i><span class="${h.blk_dead ? 'dead' : ''}">${esc(h.blk.name)}</span>` : '<i class="open">→</i><span class="face">unblocked</span>'}
        ${h.face ? `<em>${h.face} to ${nameOf(players, clash.tpid)}</em>` : ''}
      </div>`).join('');
    center = `<div class="sd-clash ${clash.lethal ? 'lethal' : ''}">
      <div class="sd-headline">${clash.n ? `<b>${clash.n}</b> damage to ${nameOf(players, clash.tpid)}` : 'Every attacker was blocked'}</div>
      <div class="sd-hits">${rows}</div></div>`;
  } else if (v.phase === 'mulligan') {
    center = `<div class="sd-headline">Opening hands</div><div class="sd-sub">Keep your seven cards or take one free mulligan, on your phone</div>`;
  } else if (v.phase === 'block') {
    const defender = v.order.find((p) => p !== v.turn);
    center = `<div class="sd-headline"><b>${up}</b> attacks with ${v.attackers.length}!</div>
      <div class="sd-sub pulse">${nameOf(players, defender)} is choosing blockers…</div>`;
  } else if (v.phase === 'over') {
    center = `<div class="sd-headline">${nameOf(players, v.winner)} wins the duel</div>`;
  } else {
    const recent = [...log].reverse().find((e) => e.kind !== 'turn' && e.kind !== 'duel');
    center = `<div class="sd-headline"><b>${up}</b>'s turn <small>· turn ${v.turn_no}</small></div>
      <div class="sd-sub">${recent ? say(recent, players) : 'Play cards, attack once, then end the turn.'}</div>`;
  }

  const lines = [...log].reverse().filter((e) => e.kind !== 'duel').slice(0, 5)
    .map((e) => `<li class="sd-l-${e.kind}" style="--pc:${pcol(players, e.by)}">${say(e, players)}</li>`).join('');
  return `<section class="sd-mid">
    ${stack}
    <div class="sd-center">${center}</div>
    <ol class="sd-log">${lines}</ol>
  </section>`;
}

/** Big moments: a huge creature lands, a lethal attack, the winner. */
function splashTV(v, players) {
  const log = v.log || [];
  if (v.phase === 'over') {
    const win = log.find((e) => e.kind === 'win');
    const age = win ? ageOf(win.seq) : 9;
    const lethal = log.find((e) => e.kind === 'combat' && e.lethal);
    const loser = v.order.find((p) => p !== v.winner);
    const why = v.reason === 'deck' ? `${nameOf(players, loser)} had no card left to draw` : lethal ? 'A lethal attack!' : `${nameOf(players, loser)} is out of life`;
    return `<div class="sd-splash over" style="${anim(age, lethal ? 1.2 : 0.4)}; --pc:${pcol(players, v.winner)}">
      <div class="sd-win">${avatar(players, v.winner, 'big')}<h2>${nameOf(players, v.winner)} wins!</h2><p>${why}</p>
      <p class="sd-foot">Tap Rematch on a phone for another duel</p></div></div>`;
  }
  const big = [...log].reverse().find((e) => (e.kind === 'summon' && e.big) || (e.kind === 'combat' && e.lethal));
  if (!big) return '';
  const age = ageOf(big.seq);
  if (age > 2.6) return '';
  if (big.kind === 'combat') {
    return `<div class="sd-splash lethal" style="${anim(age)}"><div class="sd-boom">LETHAL</div></div>`;
  }
  return `<div class="sd-splash arrive" style="${anim(age)}; --pc:${pcol(players, big.by)}">
    ${card(big.card, { cls: 'hero' })}
    <div class="sd-arrive-cap"><b>${esc(big.card.name)}</b> lands for ${nameOf(players, big.by)}!</div></div>`;
}

function pickTV(v, players) {
  const decks = v.decks.map((d) => `<div class="sd-decktile sd-${d.school}">
      <div class="sd-deckfan">${d.show.map((c, i) => card(c, { cls: 'fanned', style: `--i:${i - 1}` })).join('')}</div>
      <h3>${esc(d.name)}</h3><p>${esc(d.blurb)}</p>
    </div>`).join('');
  const who = v.order.map((p) => `<span class="sd-chip ${v.sides[p].picked ? 'done' : ''}">${avatar(players, p)}<b>${nameOf(players, p)}</b>
    <small>${v.sides[p].picked ? 'Deck picked ✓' : 'Choosing…'}</small></span>`).join('');
  return `<div class="sd-pick">
    <div class="sd-title"><h2>Spell Duel</h2><p>Summon creatures, cast spells and bring your rival from 20 life to 0. Pick a deck on your phone.</p></div>
    <div class="sd-decks">${decks}</div>
    <div class="sd-chips">${who}</div>
  </div>`;
}

// ------------------------------------------------------------------ phone

// Each render gets a new root so tap listeners never pile up.
function freshRoot(el) {
  const root = document.createElement('div');
  el.replaceChildren(root);
  return root;
}

const ui = { sel: null, mode: null, att: [], pairs: [], aim: null, blockKey: null, buzz: null, turnSeen: null, blockSeen: null, overSeen: null };

function chip(v, u, { cls = '', attrs = '', note = '' } = {}) {
  return `<button class="sd-chipcard sd-${u.card.school} ${u.spent ? 'spent' : ''} ${cls}" ${attrs}>
    <span class="sd-ci">${svg(u.card.icon)}</span>
    <span class="sd-cn">${esc(u.card.name)}</span>
    <span class="sd-cs"><b>${u.atk}</b>/<b class="${u.dmg ? 'hurt' : ''}">${u.hp - u.dmg}</b></span>
    ${u.kw.length ? `<span class="sd-ck">${u.kw.map((k) => svg(KW_ICON[k])).join('')}</span>` : ''}
    ${note ? `<span class="sd-cnote">${note}</span>` : ''}
  </button>`;
}

function handRow(h, { cls = '' } = {}) {
  const c = h.card;
  const stats = c.kind === 'creature' ? `<span class="sd-rs">${c.atk}/${c.hp}</span>` : `<span class="sd-rk">${KIND[c.kind]}</span>`;
  const sub = [c.kw.join(', '), c.text.startsWith('~') ? '' : c.text].filter(Boolean).join(' · ') || KIND[c.kind];
  return `<button class="sd-row sd-${c.school} ${h.playable ? 'live' : 'dim'} ${cls}" data-card="${h.uid}">
    <span class="sd-cost">${c.cost}</span>
    <span class="sd-ri">${svg(c.icon)}</span>
    <span class="sd-rt"><b>${esc(c.name)}</b><small>${esc(sub)}</small></span>
    ${stats}
  </button>`;
}

function renderPhone(el, v, ctx) {
  useGameCss('spell-duel');
  const { send, players } = ctx;
  if (v.spectator) {
    el.innerHTML = '<div class="sd-phone"><p class="muted center">Watching this duel on the main screen.</p></div>';
    return;
  }
  const rerender = () => renderPhone(el, v, ctx);
  const root = freshRoot(el);
  const me = v.sides[v.me];
  const foe = v.sides[v.opp];
  const oppName = nameOf(players, v.opp);

  // Buzz when you lose life, at the start of your turn and when you must block.
  if (ui.buzz != null && me.buzz > ui.buzz) vibrate([90, 50, 180]);
  ui.buzz = me.buzz;
  const turnKey = v.my_turn ? `${v.round}:${v.turn_no}` : null;
  if (turnKey && ui.turnSeen !== turnKey) { vibrate(40); ui.mode = null; ui.sel = null; ui.att = []; }
  ui.turnSeen = turnKey;
  const blockKey = v.block ? `${v.round}:${v.turn_no}:${v.block.attackers.join(',')}` : null;
  if (blockKey && ui.blockSeen !== blockKey) { vibrate([60, 40, 60]); ui.pairs = []; ui.aim = null; }
  ui.blockSeen = blockKey;
  if (v.phase === 'over' && ui.overSeen !== v.round) {
    ui.overSeen = v.round;
    sound(v.winner === v.me ? 'win' : 'lose');
  }

  const top = v.phase === 'pick' ? '' : `<div class="sd-ph-top">
    <div class="sd-me"><span class="sd-lifebadge">${svg('heart')}<b>${me.life}</b></span>${gems(me, 'ph')}<b class="sd-en">${me.energy}/${me.crystals}</b></div>
    <div class="sd-opp">${avatar(players, v.opp)}<span>${oppName}</span><span class="sd-lifebadge small">${svg('heart')}<b>${foe.life}</b></span><span class="sd-hc">${foe.hand} ✋</span></div>
  </div>`;

  let body;
  if (v.phase === 'pick') body = phonePick(v);
  else if (v.phase === 'mulligan') body = phoneMulligan(v, oppName);
  else if (v.phase === 'over') body = phoneOver(v, oppName);
  else if (v.block) body = phoneBlock(v, oppName);
  else body = phoneMain(v, oppName, players);

  root.innerHTML = `<div class="sd-phone ${v.my_turn ? 'myturn' : ''}">${top}${body}</div>`;

  onTap(root, '[data-pick]', (b) => send({ type: 'pick', deck: +b.dataset.pick }));
  onTap(root, '[data-a]', (b) => {
    if (b.disabled) return;
    const a = b.dataset.a;
    if (a === 'keep' || a === 'mulligan' || a === 'rematch' || a === 'end') { ui.mode = null; ui.sel = null; send({ type: a }); return; }
    if (a === 'attack-mode') { ui.mode = 'attack'; ui.att = v.can_attack.slice(); ui.sel = null; rerender(); return; }
    if (a === 'cancel') { ui.mode = null; ui.sel = null; rerender(); return; }
    if (a === 'attack') { if (ui.att.length) send({ type: 'attack', uids: ui.att }); ui.mode = null; ui.att = []; return; }
    if (a === 'play') { send({ type: 'play', uid: ui.sel }); ui.sel = null; return; }
    if (a === 'block') { send({ type: 'block', pairs: ui.pairs }); return; }
    if (a === 'clear') { ui.pairs = []; ui.aim = null; rerender(); }
  });
  onTap(root, '[data-card]', (b) => {
    const uid = +b.dataset.card;
    ui.sel = ui.sel === uid ? null : uid;
    ui.mode = null;
    rerender();
  });
  onTap(root, '[data-target]', (b) => {
    if (ui.sel == null) return;
    send({ type: 'play', uid: ui.sel, target: b.dataset.target });
    ui.sel = null;
  });
  onTap(root, '[data-att]', (b) => {
    const uid = +b.dataset.att;
    ui.att = ui.att.includes(uid) ? ui.att.filter((x) => x !== uid) : [...ui.att, uid];
    rerender();
  });
  onTap(root, '[data-incoming]', (b) => {
    const uid = +b.dataset.incoming;
    // Tapping a blocked attacker frees it again.
    if (ui.pairs.some((p) => p[1] === uid)) { ui.pairs = ui.pairs.filter((p) => p[1] !== uid); ui.aim = null; }
    else ui.aim = ui.aim === uid ? null : uid;
    rerender();
  });
  onTap(root, '[data-blocker]', (b) => {
    const uid = +b.dataset.blocker;
    const opt = v.block.options.find((o) => o.uid === uid);
    if (ui.pairs.some((p) => p[0] === uid)) { ui.pairs = ui.pairs.filter((p) => p[0] !== uid); rerender(); return; }
    let a = ui.aim;
    if (a == null || !opt.can.includes(a) || ui.pairs.some((p) => p[1] === a)) {
      a = v.block.attackers.find((x) => opt.can.includes(x) && !ui.pairs.some((p) => p[1] === x));
    }
    if (a == null) return;
    ui.pairs = [...ui.pairs, [uid, a]];
    ui.aim = null;
    rerender();
  });
}

function phonePick(v) {
  const tiles = v.decks.map((d) => {
    const on = v.pick === d.id;
    const was = v.pick == null && v.prev === d.id;
    return `<button class="sd-deckpick sd-${d.school} ${on ? 'on' : ''}" data-pick="${d.id}">
      <span class="sd-dp-ico">${svg(d.show[2].icon)}</span>
      <span class="sd-dp-t"><b>${esc(d.name)}</b><small>${SCHOOL[d.school]} · ${esc(d.blurb)}</small>
        <span class="sd-dp-cards">${d.show.map((c) => esc(c.name)).join(' · ')}</span></span>
      <span class="sd-dp-mark">${on ? '✓' : was ? 'last time' : ''}</span>
    </button>`;
  }).join('');
  return `<div class="sd-ph-pick">
    <h2>${v.pick == null ? 'Pick your deck' : 'Deck picked'}</h2>
    <p class="muted">${v.pick == null ? 'Thirty cards from one school of magic. Your rival won\'t see your choice until the duel starts.' : 'Waiting for your rival… You can still switch.'}</p>
    <div class="sd-deckpicks">${tiles}</div>
  </div>`;
}

function phoneMulligan(v, oppName) {
  const me = v.sides[v.me];
  const hand = v.hand.map((h) => handRow({ ...h, playable: true })).join('');
  const curve = v.hand.filter((h) => h.card.cost <= 3).length;
  return `<div class="sd-ph-body">
    <h2>Your opening hand</h2>
    <p class="muted">${me.kept ? `Waiting for ${oppName}…` : `${curve} card${curve === 1 ? '' : 's'} costing 3 or less. Keep it, or shuffle it back for seven new cards (once, for free).`}</p>
    <div class="sd-hand static">${hand}</div>
    ${v.can_mull ? `<div class="sd-foot two"><button class="btn" data-a="mulligan">Mulligan</button><button class="btn primary" data-a="keep">Keep</button></div>`
    : me.kept ? '<div class="pill">Look at the main screen</div>' : `<div class="sd-foot"><button class="btn primary" data-a="keep">Keep</button></div>`}
  </div>`;
}

function phoneOver(v, oppName) {
  const won = v.winner === v.me;
  const why = v.reason === 'deck'
    ? (won ? `${oppName} ran out of cards.` : 'You ran out of cards to draw.')
    : (won ? `${oppName} is out of life.` : `${oppName} brought you to 0.`);
  return `<div class="sd-ph-body center">
    <div class="sd-verdict ${won ? 'won' : 'lost'}">${svg(won ? 'crown' : 'moon')}<b>${won ? 'Victory!' : 'Defeated'}</b><span>${why}</span></div>
    <div class="sd-foot"><button class="btn primary big" data-a="rematch">Rematch</button></div>
  </div>`;
}

function phoneBlock(v, oppName) {
  const me = v.sides[v.me];
  const foe = v.sides[v.opp];
  const att = v.block.attackers.map((uid) => foe.field.find((u) => u.uid === uid)).filter(Boolean);
  ui.pairs = ui.pairs.filter(([b, a]) => v.block.options.some((o) => o.uid === b && o.can.includes(a)));
  if (ui.aim != null && !att.some((u) => u.uid === ui.aim)) ui.aim = null;
  const blockerOf = (a) => ui.pairs.find((p) => p[1] === a)?.[0];
  let incoming = 0;
  for (const a of att) {
    const b = me.field.find((u) => u.uid === blockerOf(a.uid));
    if (!b) incoming += a.atk;
    else if (a.kw.includes('Trample')) incoming += Math.max(0, a.atk - (b.hp - b.dmg));
  }
  const rowsA = att.map((a) => {
    const b = me.field.find((u) => u.uid === blockerOf(a.uid));
    return chip(v, a, {
      cls: `${ui.aim === a.uid ? 'aim' : ''} ${b ? 'held' : ''}`,
      attrs: `data-incoming="${a.uid}"`,
      note: b ? `blocked by ${esc(b.card.name)}` : 'unblocked',
    });
  }).join('');
  const rowsB = v.block.options.map((o) => {
    const u = me.field.find((x) => x.uid === o.uid);
    if (!u) return '';
    const paired = ui.pairs.find((p) => p[0] === o.uid);
    const target = paired ? foe.field.find((x) => x.uid === paired[1]) : null;
    const can = o.can.length > 0;
    const fits = ui.aim == null ? can : o.can.includes(ui.aim);
    return chip(v, u, {
      cls: `${paired ? 'on' : ''} ${fits || paired ? '' : 'off'}`,
      attrs: `data-blocker="${o.uid}" ${can ? '' : 'disabled'}`,
      note: paired ? `blocks ${esc(target?.card.name || '')}` : u.spent ? 'attacked' : can ? '' : 'can\'t reach',
    });
  }).join('');
  const lethal = incoming >= me.life;
  return `<div class="sd-ph-body">
    <h2>Block!</h2>
    <p class="muted">${oppName} attacks. Tap an attacker, then one of your creatures to block it.</p>
    <div class="sd-cap">Attackers</div>
    <div class="sd-chips col">${rowsA}</div>
    <div class="sd-cap">Your creatures</div>
    <div class="sd-chips col">${rowsB || '<p class="muted">No creatures</p>'}</div>
    <div class="sd-preview ${lethal ? 'lethal' : ''}">${incoming ? `You'll take <b>${incoming}</b> damage${lethal ? ' · that is lethal!' : ''}` : 'You take no damage'}</div>
    <div class="sd-foot two">
      <button class="btn" data-a="clear" ${ui.pairs.length ? '' : 'disabled'}>Clear</button>
      <button class="btn primary" data-a="block">${ui.pairs.length ? `Block (${ui.pairs.length})` : 'No blocks'}</button>
    </div>
  </div>`;
}

function phoneMain(v, oppName, players) {
  const me = v.sides[v.me];
  const foe = v.sides[v.opp];
  if (ui.sel != null && !v.hand.some((h) => h.uid === ui.sel)) ui.sel = null;
  if (!v.my_turn || v.attacked || !v.can_attack.length) { if (ui.mode === 'attack') ui.mode = null; }
  ui.att = ui.att.filter((u) => v.can_attack.includes(u));

  const board = (side, mine) => side.field.length
    ? side.field.map((u) => chip(v, u, { cls: 'mini', note: u.spent ? 'attacked' : u.fresh && !u.ready ? 'new' : '' })).join('')
    : `<span class="muted small">${mine ? 'You have no creatures' : 'No creatures'}</span>`;

  let head, extra = '', foot;
  if (v.phase === 'block') {
    head = `<h2>${oppName} is choosing blockers…</h2><p class="muted">Watch the main screen.</p>`;
    foot = '<div class="pill">Look at the main screen</div>';
  } else if (v.my_turn) {
    head = `<h2>Your turn</h2><p class="muted">${me.energy} energy to spend. Tap a card to play it.</p>`;
    foot = `<div class="sd-foot two">
      <button class="btn" data-a="attack-mode" ${!v.attacked && v.can_attack.length ? '' : 'disabled'}>${v.attacked ? 'Attacked ✓' : 'Attack…'}</button>
      <button class="btn primary" data-a="end">End turn</button></div>`;
  } else {
    head = `<h2>${oppName}'s turn</h2><p class="muted">Plan your next move. Look at the main screen.</p>`;
    foot = '';
  }

  if (ui.mode === 'attack') {
    const rows = me.field.filter((u) => v.can_attack.includes(u.uid))
      .map((u) => chip(v, u, { cls: ui.att.includes(u.uid) ? 'on' : '', attrs: `data-att="${u.uid}"`, note: ui.att.includes(u.uid) ? 'attacks' : 'stays home' })).join('');
    const sum = me.field.filter((u) => ui.att.includes(u.uid)).reduce((a, u) => a + u.atk, 0);
    extra = `<div class="sd-sheet">
      <div class="sd-cap">Who attacks ${oppName}?</div>
      <div class="sd-chips col">${rows}</div>
      <p class="muted small">Attackers can't block on ${oppName}'s next turn. ${oppName} picks blockers next.</p>
      <div class="sd-foot two"><button class="btn" data-a="cancel">Cancel</button>
      <button class="btn primary" data-a="attack" ${ui.att.length ? '' : 'disabled'}>Attack with ${ui.att.length} · ${sum} power</button></div>
    </div>`;
  } else if (ui.sel != null) {
    const h = v.hand.find((x) => x.uid === ui.sel);
    const kwHelp = h.card.kw.map((k) => `<li><b>${k}</b>: ${KW_HELP[k]}</li>`).join('');
    let act;
    if (!h.playable) {
      const why = { turn: v.my_turn ? 'Not now.' : 'You can play it on your turn.', energy: `Needs ${h.card.cost} energy; you have ${me.energy}.`, full: 'No room for it.', target: 'Nothing to aim it at right now.' }[h.why] || '';
      act = `<p class="muted center">${why}</p><div class="sd-foot"><button class="btn" data-a="cancel">Close</button></div>`;
    } else if (h.targets.length && (h.need || h.may)) {
      const opts = h.targets.map((k) => {
        const t = lookup(v, k);
        if (t.unit) return chip(v, t.unit, { attrs: `data-target="${k}"`, cls: t.pid === v.me ? 'own' : 'enemy', note: t.pid === v.me ? 'yours' : oppName });
        return `<button class="sd-chipcard face" data-target="${k}">${avatar(players, t.pid)}<span class="sd-cn">${nameOf(players, t.pid)}</span><span class="sd-cs">${svg('heart')}<b>${v.sides[t.pid].life}</b></span></button>`;
      }).join('');
      act = `<div class="sd-cap">${h.need ? 'Aim it at…' : 'When it enters, aim at… (optional)'}</div>
        <div class="sd-chips col">${opts}</div>
        <div class="sd-foot two"><button class="btn" data-a="cancel">Cancel</button>${h.may ? '<button class="btn" data-a="play">Play, no target</button>' : ''}</div>`;
    } else {
      act = `<div class="sd-foot two"><button class="btn" data-a="cancel">Cancel</button><button class="btn primary" data-a="play">Play · ${h.card.cost} energy</button></div>`;
    }
    extra = `<div class="sd-sheet">
      <div class="sd-big">${card(h.card, { cls: 'phone' })}</div>
      ${kwHelp ? `<ul class="sd-kwhelp">${kwHelp}</ul>` : ''}
      ${act}
    </div>`;
  }

  const hand = v.hand.map((h) => handRow(h, { cls: ui.sel === h.uid ? 'sel' : '' })).join('');
  return `<div class="sd-ph-body">
    ${head}
    ${extra}
    <div class="sd-cap">Your hand · ${v.hand.length}</div>
    <div class="sd-hand">${hand || '<p class="muted">No cards in hand</p>'}</div>
    ${foot}
    <div class="sd-cap">${oppName}'s battlefield</div>
    <div class="sd-chips">${board(foe, false)}</div>
    <div class="sd-cap">Your battlefield</div>
    <div class="sd-chips">${board(me, true)}</div>
    ${me.charms.length ? `<div class="sd-cap">Your charms</div><div class="sd-charms ph">${me.charms.map((c) => `<span class="sd-charm sd-${c.school}">${svg(c.icon)}<b>${esc(c.name)}</b></span>`).join('')}</div>` : ''}
  </div>`;
}

export default {
  id: 'spell-duel',
  name: 'Spell Duel',
  blurb: 'Summon creatures and sling spells from your phone. Bring your rival from 20 life to 0.',
  players: [2, 2],
  botDelay: 1500,
  renderTV,
  renderPhone,
};
