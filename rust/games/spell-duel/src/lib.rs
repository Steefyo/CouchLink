//! Spell Duel: a two-player duel of creatures, spells and charms with
//! original cards. The main screen shows both battlefields, life, energy,
//! hand and deck counts, and the last card played. Each phone holds its
//! own hand and chooses what to play, which creatures attack and, on the
//! other player's turn, which creatures block.
//!
//! A turn: gain an energy crystal (up to 10) and refill your energy, ready
//! your creatures, draw a card, then play cards and attack once, in any
//! order. The defender picks blockers on their phone; damage resolves at
//! once and wears off at the end of the turn.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

mod bot;
mod cards;
pub use cards::*;

#[cfg(test)]
mod tests;

pub const START_LIFE: i32 = 20;
pub const MAX_CRYSTALS: i32 = 10;
pub const HAND_MAX: usize = 10;
pub const FIELD_MAX: usize = 7;
pub const CHARM_MAX: usize = 4;
pub const OPENING: usize = 7;
const LOG_KEEP: usize = 12;

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Card {
    pub uid: u32,
    pub c: u16,
}

/// A creature on the battlefield. `atk`/`hp` include permanent buffs but
/// not charm auras; `dmg` wears off at the end of each turn.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Unit {
    pub uid: u32,
    pub c: u16,
    pub atk: i32,
    pub hp: i32,
    pub kw: u8,
    pub dmg: i32,
    /// Attacked this round: can't block until its owner's next turn.
    pub spent: bool,
    /// Entered this turn: can't attack yet unless it is Swift.
    pub fresh: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Side {
    pub pick: Option<usize>,
    /// The deck picked last game, offered again on a rematch.
    pub prev: Option<usize>,
    /// Top of the deck is the end.
    pub deck: Vec<Card>,
    pub hand: Vec<Card>,
    pub field: Vec<Unit>,
    pub charms: Vec<Card>,
    pub grave: u32,
    pub life: i32,
    pub crystals: i32,
    pub energy: i32,
    pub kept: bool,
    pub mulled: bool,
    /// Bumped whenever this player loses life, so the phone vibrates.
    pub buzz: u32,
}

impl Side {
    pub fn aura(&self) -> (i32, i32) {
        self.charms.iter().fold((0, 0), |(a, h), c| (a + def(c.c).aura.0, h + def(c.c).aura.1))
    }
    pub fn atk(&self, u: &Unit) -> i32 {
        (u.atk + self.aura().0).max(0)
    }
    pub fn hp(&self, u: &Unit) -> i32 {
        u.hp + self.aura().1
    }
    /// Health left this turn.
    pub fn left(&self, u: &Unit) -> i32 {
        self.hp(u) - u.dmg
    }
    pub fn unit(&self, uid: u32) -> Option<&Unit> {
        self.field.iter().find(|u| u.uid == uid)
    }
    pub fn has_guard(&self) -> bool {
        self.field.iter().any(|u| u.kw & GUARD != 0)
    }
}

pub fn can_attack(u: &Unit) -> bool {
    !u.spent && (!u.fresh || u.kw & SWIFT != 0)
}

/// Whether `b` may block `a`: it must not have attacked, and a flyer can
/// only be blocked by a flyer or a Guard.
pub fn can_block(b: &Unit, a: &Unit) -> bool {
    !b.spent && (a.kw & FLYING == 0 || b.kw & (FLYING | GUARD) != 0)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Everyone picks a deck.
    Pick,
    /// Everyone keeps their opening hand or takes one free mulligan.
    Mulligan,
    /// The player on turn plays cards, attacks once and ends the turn.
    Main,
    /// The defender picks blockers.
    Block,
    Over,
}

/// One combat clash: an attacker and the creature that blocked it, if any.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Hit {
    pub att: u16,
    pub auid: u32,
    pub blk: Option<u16>,
    pub buid: Option<u32>,
    pub to_blk: i32,
    pub to_att: i32,
    /// Damage to the defending player.
    pub face: i32,
    pub att_dead: bool,
    pub blk_dead: bool,
}

/// Something that happened, for the main screen. Kinds: `duel`, `mull`,
/// `turn`, `summon`, `cast`, `upkeep`, `attack`, `combat`, `burn`, `win`.
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct Event {
    pub seq: u32,
    pub kind: String,
    pub by: String,
    pub card: Option<u16>,
    pub n: i32,
    pub tcard: Option<u16>,
    pub tpid: Option<String>,
    pub hits: Vec<Hit>,
    pub lethal: bool,
    /// Creatures that died from it.
    pub fallen: Vec<u16>,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: usize,
    pub turn_no: u32,
    pub attacked: bool,
    pub attackers: Vec<u32>,
    pub sides: BTreeMap<String, Side>,
    pub log: Vec<Event>,
    pub seq: u32,
    pub next_uid: u32,
    pub winner: Option<String>,
    /// `life` or `deck`.
    pub reason: String,
    pub round: u32,
    /// Seat that takes the first turn.
    pub starter: usize,
    pub rng: Rng,
}

/// What a card is aimed at, as phones send it: `u:<uid>` or `p:<pid>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Unit(u32),
    Player(String),
}

impl Target {
    pub fn parse(s: &str) -> Option<Target> {
        if let Some(u) = s.strip_prefix("u:") {
            u.parse().ok().map(Target::Unit)
        } else {
            s.strip_prefix("p:").map(|p| Target::Player(p.to_string()))
        }
    }
    pub fn key(&self) -> String {
        match self {
            Target::Unit(u) => format!("u:{u}"),
            Target::Player(p) => format!("p:{p}"),
        }
    }
}

impl State {
    pub fn active(&self) -> &str {
        &self.order[self.turn]
    }
    pub fn other(&self, pid: &str) -> String {
        self.order.iter().find(|p| *p != pid).cloned().unwrap_or_default()
    }
    pub fn side(&self, pid: &str) -> &Side {
        &self.sides[pid]
    }
    fn side_mut(&mut self, pid: &str) -> &mut Side {
        self.sides.get_mut(pid).unwrap()
    }
    /// The owner of a creature and its index on their battlefield.
    pub fn find(&self, uid: u32) -> Option<(String, usize)> {
        self.order.iter().find_map(|p| self.sides[p].field.iter().position(|u| u.uid == uid).map(|i| (p.clone(), i)))
    }
    fn uid(&mut self) -> u32 {
        self.next_uid += 1;
        self.next_uid
    }
    fn log(&mut self, kind: &str, by: &str) -> &mut Event {
        self.seq += 1;
        self.log.push(Event { seq: self.seq, kind: kind.into(), by: by.into(), ..Default::default() });
        if self.log.len() > LOG_KEEP {
            self.log.remove(0);
        }
        self.log.last_mut().unwrap()
    }
}

// ------------------------------------------------------------------ rules

/// Where `pid` may aim card `c`. Enemy spells must aim at a Guard while
/// the enemy has one.
pub fn legal_targets(s: &State, pid: &str, c: u16) -> Vec<Target> {
    let opp = s.other(pid);
    let (me, foe) = (s.side(pid), s.side(&opp));
    let guard = foe.has_guard();
    let enemy = |pred: &dyn Fn(&Unit) -> bool| -> Vec<Target> {
        foe.field.iter().filter(|u| (!guard || u.kw & GUARD != 0) && pred(u)).map(|u| Target::Unit(u.uid)).collect()
    };
    let own = || me.field.iter().map(|u| Target::Unit(u.uid)).collect::<Vec<_>>();
    match def(c).tgt {
        Tgt::None => vec![],
        Tgt::Any => {
            let mut v = enemy(&|_| true);
            if !guard {
                v.push(Target::Player(opp.clone()));
            }
            v.extend(own());
            v
        }
        Tgt::Creature => {
            let mut v = enemy(&|_| true);
            v.extend(own());
            v
        }
        Tgt::Own => own(),
        Tgt::Big => enemy(&|u| foe.atk(u) >= 4),
    }
}

/// Why card `c` can't be played by `pid` now, or `None` if it can.
pub fn unplayable(s: &State, pid: &str, c: u16) -> Option<&'static str> {
    if s.phase != Phase::Main || s.active() != pid {
        return Some("turn");
    }
    let me = s.side(pid);
    let d = def(c);
    if me.energy < d.cost {
        return Some("energy");
    }
    match d.kind {
        Kind::Creature if me.field.len() >= FIELD_MAX => Some("full"),
        Kind::Charm if me.charms.len() >= CHARM_MAX => Some("full"),
        Kind::Spell if d.tgt != Tgt::None && legal_targets(s, pid, c).is_empty() => Some("target"),
        _ => None,
    }
}

fn shuffled_deck(s: &mut State, deck: usize) -> Vec<Card> {
    let mut cards: Vec<Card> = deck_cards(deck).into_iter().map(|c| Card { uid: s.uid(), c }).collect();
    s.rng.shuffle(&mut cards);
    cards
}

fn start_duel(s: &mut State) {
    for pid in s.order.clone() {
        let pick = s.side(&pid).pick.unwrap_or(0);
        let deck = shuffled_deck(s, pick);
        let side = s.side_mut(&pid);
        *side = Side { pick: Some(pick), prev: Some(pick), deck, life: START_LIFE, buzz: side.buzz, ..Default::default() };
        let n = side.deck.len() - OPENING;
        side.hand = side.deck.split_off(n);
    }
    s.phase = Phase::Mulligan;
    let first = s.order[s.starter].clone();
    s.log("duel", &first);
}

fn begin(s: &mut State) {
    s.turn = s.starter;
    s.turn_no = 1;
    s.phase = Phase::Main;
    start_turn(s, false);
}

fn start_turn(s: &mut State, draw: bool) {
    let pid = s.active().to_string();
    let side = s.side_mut(&pid);
    side.crystals = (side.crystals + 1).min(MAX_CRYSTALS);
    side.energy = side.crystals;
    for u in &mut side.field {
        u.spent = false;
        u.fresh = false;
    }
    let charms = side.charms.clone();
    let n = s.turn_no as i32;
    s.log("turn", &pid).n = n;
    for c in charms {
        let d = def(c.c);
        if d.upkeep.is_empty() {
            continue;
        }
        s.log("upkeep", &pid).card = Some(c.c);
        for &e in d.upkeep {
            apply(s, &pid, e, None);
        }
        cleanup(s);
        check_end(s);
        if s.phase == Phase::Over {
            return;
        }
    }
    if draw {
        draw_cards(s, &pid, 1);
    }
}

fn end_turn(s: &mut State) {
    for side in s.sides.values_mut() {
        for u in &mut side.field {
            u.dmg = 0;
        }
    }
    s.turn = 1 - s.turn;
    s.turn_no += 1;
    s.attacked = false;
    s.attackers.clear();
    s.phase = Phase::Main;
    start_turn(s, true);
}

fn draw_cards(s: &mut State, pid: &str, n: i32) {
    for _ in 0..n {
        if s.phase == Phase::Over {
            return;
        }
        let Some(card) = s.side_mut(pid).deck.pop() else {
            lose(s, pid, "deck");
            return;
        };
        let side = s.side_mut(pid);
        if side.hand.len() >= HAND_MAX {
            side.grave += 1;
            s.log("burn", pid).card = Some(card.c);
        } else {
            side.hand.push(card);
        }
    }
}

fn lose(s: &mut State, pid: &str, reason: &str) {
    if s.phase == Phase::Over {
        return;
    }
    let winner = s.other(pid);
    s.phase = Phase::Over;
    s.winner = Some(winner.clone());
    s.reason = reason.into();
    s.attackers.clear();
    let e = s.log("win", &winner);
    e.tpid = Some(pid.into());
    e.note = reason.into();
}

fn check_end(s: &mut State) {
    if s.phase == Phase::Over || s.phase == Phase::Pick || s.phase == Phase::Mulligan {
        return;
    }
    // Only the player not on turn can fall in a turn (no card hurts its own
    // player), but check the active one last just in case.
    let act = s.active().to_string();
    let other = s.other(&act);
    for p in [other, act] {
        if s.side(&p).life <= 0 {
            lose(s, &p, "life");
            return;
        }
    }
}

/// Removes creatures with no health left; returns the cards that fell.
fn cleanup(s: &mut State) -> Vec<u16> {
    let mut fallen = vec![];
    for pid in s.order.clone() {
        let side = s.side_mut(&pid);
        let aura = side.aura().1;
        let mut grave = 0;
        side.field.retain(|u| {
            let dead = u.dmg >= u.hp + aura;
            if dead {
                fallen.push(u.c);
                if !is_token(u.c) {
                    grave += 1;
                }
            }
            !dead
        });
        side.grave += grave;
    }
    if !fallen.is_empty() {
        if let Some(e) = s.log.last_mut() {
            e.fallen.extend(fallen.iter().copied());
        }
    }
    fallen
}

fn hurt_player(s: &mut State, pid: &str, n: i32) {
    if n <= 0 {
        return;
    }
    let side = s.side_mut(pid);
    side.life -= n;
    side.buzz += 1;
}

fn remove_unit(s: &mut State, uid: u32) -> Option<(String, Unit)> {
    let (owner, i) = s.find(uid)?;
    let u = s.side_mut(&owner).field.remove(i);
    Some((owner, u))
}

fn bounce(s: &mut State, uid: u32) {
    let Some((owner, u)) = remove_unit(s, uid) else { return };
    if is_token(u.c) {
        return;
    }
    let side = s.side_mut(&owner);
    if side.hand.len() < HAND_MAX {
        side.hand.push(Card { uid: u.uid, c: u.c });
    } else {
        side.grave += 1;
    }
}

fn apply(s: &mut State, pid: &str, e: Eff, target: Option<&Target>) {
    let opp = s.other(pid);
    let unit = |t: Option<&Target>| match t {
        Some(Target::Unit(u)) => Some(*u),
        _ => None,
    };
    match e {
        Eff::Damage(n) => match target {
            Some(Target::Unit(uid)) => {
                if let Some((o, i)) = s.find(*uid) {
                    s.side_mut(&o).field[i].dmg += n;
                }
            }
            Some(Target::Player(p)) => hurt_player(s, &p.clone(), n),
            None => {}
        },
        Eff::Face(n) => hurt_player(s, &opp, n),
        Eff::Sweep(n) => {
            for u in &mut s.side_mut(&opp).field {
                u.dmg += n;
            }
        }
        Eff::Heal(n) => s.side_mut(pid).life += n,
        Eff::Draw(n) => draw_cards(s, pid, n),
        Eff::Destroy => {
            if let Some(uid) = unit(target) {
                if let Some((o, u)) = remove_unit(s, uid) {
                    if !is_token(u.c) {
                        s.side_mut(&o).grave += 1;
                    }
                    if let Some(ev) = s.log.last_mut() {
                        ev.fallen.push(u.c);
                    }
                }
            }
        }
        Eff::Bounce => {
            if let Some(uid) = unit(target) {
                bounce(s, uid);
            }
        }
        Eff::BounceAll => {
            let uids: Vec<u32> = s.side(&opp).field.iter().map(|u| u.uid).collect();
            for uid in uids {
                bounce(s, uid);
            }
        }
        Eff::Buff(a, h) => {
            if let Some((o, i)) = unit(target).and_then(|u| s.find(u)) {
                let u = &mut s.side_mut(&o).field[i];
                u.atk += a;
                u.hp += h;
            }
        }
        Eff::BuffAll(a, h) => {
            for u in &mut s.side_mut(pid).field {
                u.atk += a;
                u.hp += h;
            }
        }
        Eff::Grant(k) => {
            if let Some((o, i)) = unit(target).and_then(|u| s.find(u)) {
                s.side_mut(&o).field[i].kw |= k;
            }
        }
        Eff::GrantAll(k) => {
            for u in &mut s.side_mut(pid).field {
                u.kw |= k;
            }
        }
        Eff::Summon(key, n) => {
            let c = card_index(key);
            for _ in 0..n {
                if s.side(pid).field.len() >= FIELD_MAX {
                    break;
                }
                let uid = s.uid();
                let d = def(c);
                s.side_mut(pid).field.push(Unit { uid, c, atk: d.atk, hp: d.hp, kw: d.kw, dmg: 0, spent: false, fresh: true });
            }
        }
        Eff::Ramp(n) => {
            let side = s.side_mut(pid);
            side.crystals = (side.crystals + n).min(MAX_CRYSTALS);
        }
    }
}

fn play(s: &mut State, pid: &str, uid: u32, target: Option<String>) {
    let Some(hi) = s.side(pid).hand.iter().position(|c| c.uid == uid) else { return };
    let c = s.side(pid).hand[hi].c;
    if unplayable(s, pid, c).is_some() {
        return;
    }
    let d = def(c);
    let target = match target.as_deref().and_then(Target::parse) {
        Some(t) if d.tgt != Tgt::None => {
            if !legal_targets(s, pid, c).contains(&t) {
                return;
            }
            Some(t)
        }
        _ if d.kind == Kind::Spell && d.tgt != Tgt::None => return,
        _ => None,
    };
    let side = s.side_mut(pid);
    side.energy -= d.cost;
    side.hand.remove(hi);
    match d.kind {
        Kind::Creature => side.field.push(Unit { uid, c, atk: d.atk, hp: d.hp, kw: d.kw, dmg: 0, spent: false, fresh: true }),
        Kind::Charm => side.charms.push(Card { uid, c }),
        Kind::Spell => side.grave += 1,
    }
    let e = s.log(if d.kind == Kind::Creature { "summon" } else { "cast" }, pid);
    e.card = Some(c);
    match &target {
        Some(Target::Unit(u)) => {
            let tc = s.find(*u).map(|(o, i)| s.side(&o).field[i].c);
            let tp = s.find(*u).map(|(o, _)| o);
            let e = s.log.last_mut().unwrap();
            e.tcard = tc;
            e.tpid = tp;
        }
        Some(Target::Player(p)) => s.log.last_mut().unwrap().tpid = Some(p.clone()),
        None => {}
    }
    for &e in d.fx {
        apply(s, pid, e, target.as_ref());
    }
    cleanup(s);
    check_end(s);
}

fn attack(s: &mut State, pid: &str, uids: Vec<u32>) {
    if s.phase != Phase::Main || s.active() != pid || s.attacked || uids.is_empty() {
        return;
    }
    let side = s.side(pid);
    let mut seen = vec![];
    for &u in &uids {
        if seen.contains(&u) || !side.unit(u).is_some_and(can_attack) {
            return;
        }
        seen.push(u);
    }
    for u in &mut s.side_mut(pid).field {
        if uids.contains(&u.uid) {
            u.spent = true;
        }
    }
    s.attacked = true;
    s.attackers = uids;
    let n = s.attackers.len() as i32;
    s.log("attack", pid).n = n;
    let opp = s.other(pid);
    let me = s.side(pid);
    let any_block = s.attackers.iter().any(|a| {
        let a = me.unit(*a).unwrap();
        s.side(&opp).field.iter().any(|b| can_block(b, a))
    });
    if any_block {
        s.phase = Phase::Block;
    } else {
        resolve_combat(s, &[]);
    }
}

/// Checks a defender's blocks: `[blocker, attacker]` pairs.
pub fn blocks_valid(s: &State, pairs: &[[u32; 2]]) -> bool {
    let att = s.active();
    let def_pid = s.other(att);
    let (a_side, d_side) = (s.side(att), s.side(&def_pid));
    let mut bs = vec![];
    let mut as_ = vec![];
    for &[b, a] in pairs {
        if bs.contains(&b) || as_.contains(&a) || !s.attackers.contains(&a) {
            return false;
        }
        let (Some(bu), Some(au)) = (d_side.unit(b), a_side.unit(a)) else { return false };
        if !can_block(bu, au) {
            return false;
        }
        bs.push(b);
        as_.push(a);
    }
    true
}

/// What a set of blocks would do, without changing anything.
pub fn combat_hits(s: &State, pairs: &[[u32; 2]]) -> Vec<Hit> {
    let att = s.active();
    let d_pid = s.other(att);
    let (a_side, d_side) = (s.side(att), s.side(&d_pid));
    let mut hits = vec![];
    for &auid in &s.attackers {
        let Some(a) = a_side.unit(auid) else { continue };
        let aatk = a_side.atk(a);
        let blk = pairs.iter().find(|p| p[1] == auid).and_then(|p| d_side.unit(p[0]));
        let hit = match blk {
            Some(b) => {
                let to_blk = if a.kw & TRAMPLE != 0 { aatk.min(d_side.left(b).max(0)) } else { aatk };
                let to_att = d_side.atk(b);
                Hit {
                    att: a.c, auid, blk: Some(b.c), buid: Some(b.uid), to_blk, to_att,
                    face: if a.kw & TRAMPLE != 0 { aatk - to_blk } else { 0 },
                    att_dead: to_att >= a_side.left(a),
                    blk_dead: to_blk >= d_side.left(b),
                }
            }
            None => Hit { att: a.c, auid, blk: None, buid: None, to_blk: 0, to_att: 0, face: aatk, att_dead: false, blk_dead: false },
        };
        hits.push(hit);
    }
    hits
}

fn resolve_combat(s: &mut State, pairs: &[[u32; 2]]) {
    let att = s.active().to_string();
    let d_pid = s.other(&att);
    let hits = combat_hits(s, pairs);
    let mut face = 0;
    let (mut heal_a, mut heal_d) = (0, 0);
    for h in &hits {
        let akw = s.side(&att).unit(h.auid).map_or(0, |u| u.kw);
        if let Some(b) = h.buid {
            let bkw = s.side(&d_pid).unit(b).map_or(0, |u| u.kw);
            if let Some(u) = s.side_mut(&d_pid).field.iter_mut().find(|u| u.uid == b) {
                u.dmg += h.to_blk;
            }
            if let Some(u) = s.side_mut(&att).field.iter_mut().find(|u| u.uid == h.auid) {
                u.dmg += h.to_att;
            }
            if bkw & LIFELINK != 0 {
                heal_d += h.to_att;
            }
        }
        face += h.face;
        if akw & LIFELINK != 0 {
            heal_a += h.to_blk + h.face;
        }
    }
    hurt_player(s, &d_pid, face);
    s.side_mut(&att).life += heal_a;
    s.side_mut(&d_pid).life += heal_d;
    let lethal = s.side(&d_pid).life <= 0;
    let e = s.log("combat", &att);
    e.hits = hits;
    e.n = face;
    e.tpid = Some(d_pid);
    e.lethal = lethal;
    cleanup(s);
    s.attackers.clear();
    s.phase = Phase::Main;
    check_end(s);
}

// ---------------------------------------------------------------- actions

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    Pick { deck: usize },
    Keep,
    Mulligan,
    Play {
        uid: u32,
        #[serde(default)]
        target: Option<String>,
    },
    Attack { uids: Vec<u32> },
    /// `[blocker, attacker]` pairs; empty takes every hit.
    Block {
        #[serde(default)]
        pairs: Vec<[u32; 2]>,
    },
    End,
    Rematch,
}

pub struct SpellDuel;

fn fresh_state(players: &[Player], seed: u64) -> State {
    let mut rng = Rng::new(seed);
    let order: Vec<String> = players.iter().take(2).map(|p| p.pid.clone()).collect();
    let starter = rng.below(order.len().max(1));
    let sides = order.iter().map(|p| (p.clone(), Side { life: START_LIFE, ..Default::default() })).collect();
    State {
        phase: Phase::Pick, order, turn: starter, turn_no: 0, attacked: false, attackers: vec![], sides, log: vec![],
        seq: 0, next_uid: 0, winner: None, reason: String::new(), round: 1, starter, rng,
    }
}

impl Game for SpellDuel {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        fresh_state(players, seed)
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        if !s.sides.contains_key(pid) || s.order.len() < 2 {
            return;
        }
        match (s.phase, a) {
            (Phase::Pick, Action::Pick { deck }) if deck < DECKS.len() => {
                s.side_mut(pid).pick = Some(deck);
                if s.order.iter().all(|p| s.sides[p].pick.is_some()) {
                    start_duel(s);
                }
            }
            (Phase::Mulligan, Action::Keep) => {
                let side = s.side_mut(pid);
                if side.kept {
                    return;
                }
                side.kept = true;
                if s.order.iter().all(|p| s.sides[p].kept) {
                    begin(s);
                }
            }
            (Phase::Mulligan, Action::Mulligan) => {
                let side = s.side(pid);
                if side.kept || side.mulled {
                    return;
                }
                let mut rng = s.rng.clone();
                let side = s.side_mut(pid);
                let hand = std::mem::take(&mut side.hand);
                side.deck.extend(hand);
                rng.shuffle(&mut side.deck);
                let n = side.deck.len() - OPENING;
                side.hand = side.deck.split_off(n);
                side.mulled = true;
                side.kept = true;
                s.rng = rng;
                s.log("mull", pid);
                if s.order.iter().all(|p| s.sides[p].kept) {
                    begin(s);
                }
            }
            (Phase::Main, Action::Play { uid, target }) => play(s, pid, uid, target),
            (Phase::Main, Action::Attack { uids }) => attack(s, pid, uids),
            (Phase::Block, Action::Block { pairs }) => {
                if s.active() == pid || !blocks_valid(s, &pairs) {
                    return;
                }
                resolve_combat(s, &pairs);
            }
            (Phase::Main, Action::End) if s.active() == pid => end_turn(s),
            (Phase::Over, Action::Rematch) => {
                // Whoever lost starts the next duel.
                let loser = s.winner.as_ref().map(|w| s.other(w)).unwrap_or_default();
                s.starter = s.order.iter().position(|p| *p == loser).unwrap_or(0);
                s.turn = s.starter;
                for side in s.sides.values_mut() {
                    *side = Side { prev: side.prev, buzz: side.buzz, life: START_LIFE, ..Default::default() };
                }
                s.phase = Phase::Pick;
                s.turn_no = 0;
                s.attacked = false;
                s.attackers.clear();
                s.log.clear();
                s.winner = None;
                s.reason.clear();
                s.round += 1;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        bot::bot(s, pid)
    }

    fn public_view(s: &State) -> Public {
        let reveal = s.phase != Phase::Pick;
        let sides = s
            .order
            .iter()
            .map(|p| {
                let side = &s.sides[p];
                let v = SideView {
                    life: side.life,
                    crystals: side.crystals,
                    energy: side.energy,
                    hand: side.hand.len(),
                    deck: side.deck.len(),
                    grave: side.grave,
                    field: side.field.iter().map(|u| unit_view(side, u)).collect(),
                    charms: side.charms.iter().map(|c| CardView::of(c.c)).collect(),
                    deck_name: side.pick.filter(|_| reveal).map(|d| DECKS[d].name),
                    school: side.pick.filter(|_| reveal).map(|d| SCHOOLS[DECKS[d].school as usize]),
                    picked: side.pick.is_some(),
                    kept: side.kept,
                    mulled: side.mulled,
                    buzz: side.buzz,
                };
                (p.clone(), v)
            })
            .collect();
        Public {
            phase: s.phase,
            order: s.order.clone(),
            turn: s.order.get(s.turn).cloned().unwrap_or_default(),
            turn_no: s.turn_no,
            attacked: s.attacked,
            attackers: s.attackers.clone(),
            sides,
            log: s.log.iter().map(EventView::of).collect(),
            seq: s.seq,
            winner: s.winner.clone(),
            reason: s.reason.clone(),
            round: s.round,
            decks: (0..DECKS.len()).map(DeckView::of).collect(),
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(side) = s.sides.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let hand = side
            .hand
            .iter()
            .map(|c| {
                let d = def(c.c);
                let why = unplayable(s, pid, c.c);
                let targets = if why.is_none() { legal_targets(s, pid, c.c).iter().map(Target::key).collect() } else { vec![] };
                HandCard {
                    uid: c.uid,
                    card: CardView::of(c.c),
                    playable: why.is_none(),
                    why: why.unwrap_or(""),
                    need: d.tgt != Tgt::None && d.kind == Kind::Spell,
                    may: d.tgt != Tgt::None && d.kind == Kind::Creature,
                    targets,
                }
            })
            .collect();
        let my_turn = s.phase == Phase::Main && s.active() == pid;
        let can_attack_now = if my_turn && !s.attacked { side.field.iter().filter(|u| can_attack(u)).map(|u| u.uid).collect() } else { vec![] };
        let block = (s.phase == Phase::Block && s.active() != pid).then(|| {
            let a_side = s.side(s.active());
            BlockView {
                attackers: s.attackers.clone(),
                options: side
                    .field
                    .iter()
                    .map(|b| BlockOpt {
                        uid: b.uid,
                        can: s.attackers.iter().filter(|a| a_side.unit(**a).is_some_and(|a| can_block(b, a))).copied().collect(),
                    })
                    .collect(),
            }
        });
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                opp: s.other(pid),
                hand,
                pick: side.pick,
                prev: side.prev,
                can_mull: s.phase == Phase::Mulligan && !side.kept && !side.mulled,
                my_turn,
                can_attack: can_attack_now,
                block,
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct CardView {
    pub key: &'static str,
    pub name: &'static str,
    pub school: &'static str,
    pub kind: &'static str,
    pub cost: i32,
    pub atk: i32,
    pub hp: i32,
    pub kw: Vec<&'static str>,
    pub text: &'static str,
    pub icon: &'static str,
}

impl CardView {
    pub fn of(c: u16) -> CardView {
        let d = def(c);
        CardView {
            key: d.key,
            name: d.name,
            school: SCHOOLS[d.school as usize],
            kind: match d.kind {
                Kind::Creature => "creature",
                Kind::Spell => "spell",
                Kind::Charm => "charm",
            },
            cost: d.cost,
            atk: d.atk,
            hp: d.hp,
            kw: keyword_names(d.kw),
            text: d.text,
            icon: d.icon,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct UnitView {
    pub uid: u32,
    pub card: CardView,
    /// Current attack and health, with buffs and auras.
    pub atk: i32,
    pub hp: i32,
    pub dmg: i32,
    pub kw: Vec<&'static str>,
    pub spent: bool,
    pub fresh: bool,
    pub ready: bool,
}

fn unit_view(side: &Side, u: &Unit) -> UnitView {
    UnitView {
        uid: u.uid,
        card: CardView::of(u.c),
        atk: side.atk(u),
        hp: side.hp(u),
        dmg: u.dmg,
        kw: keyword_names(u.kw),
        spent: u.spent,
        fresh: u.fresh,
        ready: can_attack(u),
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct SideView {
    pub life: i32,
    pub crystals: i32,
    pub energy: i32,
    /// Counts only: the cards themselves are on that player's phone.
    pub hand: usize,
    pub deck: usize,
    pub grave: u32,
    pub field: Vec<UnitView>,
    pub charms: Vec<CardView>,
    pub deck_name: Option<&'static str>,
    pub school: Option<&'static str>,
    pub picked: bool,
    pub kept: bool,
    pub mulled: bool,
    pub buzz: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct HitView {
    pub att: CardView,
    pub auid: u32,
    pub blk: Option<CardView>,
    pub buid: Option<u32>,
    pub to_blk: i32,
    pub to_att: i32,
    pub face: i32,
    pub att_dead: bool,
    pub blk_dead: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct EventView {
    pub seq: u32,
    pub kind: String,
    pub by: String,
    pub card: Option<CardView>,
    pub n: i32,
    pub tcard: Option<CardView>,
    pub tpid: Option<String>,
    pub hits: Vec<HitView>,
    pub lethal: bool,
    pub fallen: Vec<CardView>,
    pub note: String,
    pub big: bool,
}

impl EventView {
    fn of(e: &Event) -> EventView {
        EventView {
            seq: e.seq,
            kind: e.kind.clone(),
            by: e.by.clone(),
            card: e.card.map(CardView::of),
            n: e.n,
            tcard: e.tcard.map(CardView::of),
            tpid: e.tpid.clone(),
            hits: e
                .hits
                .iter()
                .map(|h| HitView {
                    att: CardView::of(h.att), auid: h.auid, blk: h.blk.map(CardView::of), buid: h.buid,
                    to_blk: h.to_blk, to_att: h.to_att, face: h.face, att_dead: h.att_dead, blk_dead: h.blk_dead,
                })
                .collect(),
            lethal: e.lethal,
            fallen: e.fallen.iter().map(|&c| CardView::of(c)).collect(),
            note: e.note.clone(),
            big: e.kind == "summon" && e.card.is_some_and(|c| def(c).cost >= 6),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct DeckView {
    pub id: usize,
    pub name: &'static str,
    pub school: &'static str,
    pub blurb: &'static str,
    pub show: Vec<CardView>,
}

impl DeckView {
    fn of(i: usize) -> DeckView {
        let d = &DECKS[i];
        DeckView {
            id: i,
            name: d.name,
            school: SCHOOLS[d.school as usize],
            blurb: d.blurb,
            show: d.show.iter().map(|k| CardView::of(card_index(k))).collect(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: String,
    pub turn_no: u32,
    pub attacked: bool,
    /// The attacking creatures while the defender picks blockers.
    pub attackers: Vec<u32>,
    pub sides: BTreeMap<String, SideView>,
    pub log: Vec<EventView>,
    pub seq: u32,
    pub winner: Option<String>,
    pub reason: String,
    pub round: u32,
    pub decks: Vec<DeckView>,
}

#[derive(Clone, Debug, Serialize)]
pub struct HandCard {
    pub uid: u32,
    pub card: CardView,
    pub playable: bool,
    /// Why not: `turn`, `energy`, `full` or `target`.
    pub why: &'static str,
    /// A spell that must be aimed.
    pub need: bool,
    /// A creature whose entry effect may be aimed.
    pub may: bool,
    pub targets: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BlockOpt {
    pub uid: u32,
    /// Attackers this creature may block.
    pub can: Vec<u32>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BlockView {
    pub attackers: Vec<u32>,
    pub options: Vec<BlockOpt>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub opp: String,
    pub hand: Vec<HandCard>,
    pub pick: Option<usize>,
    pub prev: Option<usize>,
    pub can_mull: bool,
    pub my_turn: bool,
    /// Creatures that may attack now.
    pub can_attack: Vec<u32>,
    pub block: Option<BlockView>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Private {
    #[serde(flatten)]
    pub public: Public,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub spectator: bool,
    #[serde(flatten)]
    pub mine: Option<Mine>,
}

export_game!(SpellDuel);
