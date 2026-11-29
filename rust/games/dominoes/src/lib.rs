//! Dominoes: the double-six Draw game for 2 to 4 players.
//!
//! The main screen shows the line of play with its two numbered open ends, how many
//! tiles each player holds and how many are left in the boneyard. Each phone
//! holds its own tiles and shows which ends each of them fits.
//!
//! Rules (after the original standalone Triominos & Dominoes game):
//! - 28 tiles, 0-0 to 6-6. Seven each for two players, five each for three
//!   or four; the rest is the face-down boneyard.
//! - The opener plays any tile. Then each player in turn plays one tile that
//!   matches an open end. Doubles lie crosswise but are otherwise ordinary.
//! - A player who can't play draws from the boneyard, one tile at a time,
//!   until they can. With the boneyard empty they pass.
//! - Going out (playing your last tile) ends the hand: you score the pips
//!   left in every other hand.
//! - If nobody can play and the boneyard is empty the line is blocked: the
//!   lightest hand scores the difference to each other hand. A tie for the
//!   lightest hand scores nothing.
//! - Scores carry over from hand to hand; the next hand is opened by the
//!   next player in turn.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

/// A tile, kept with the smaller number first in hands and the boneyard.
pub type Tile = [u8; 2];

pub const LEFT: u8 = 0;
pub const RIGHT: u8 = 1;

pub fn full_set() -> Vec<Tile> {
    let mut v = Vec::with_capacity(28);
    for a in 0..=6u8 {
        for b in a..=6u8 {
            v.push([a, b]);
        }
    }
    v
}

pub fn hand_size(players: usize) -> usize {
    if players <= 2 { 7 } else { 5 }
}

fn norm(t: Tile) -> Tile {
    if t[0] <= t[1] { t } else { [t[1], t[0]] }
}

pub fn pips(hand: &[Tile]) -> u32 {
    hand.iter().map(|t| (t[0] + t[1]) as u32).sum()
}

/// A tile on the table, oriented left to right as it lies in the line.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Placed {
    pub a: u8,
    pub b: u8,
    pub by: String,
    /// 1 for the opening tile, 2 for the next one played, …
    pub n: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Play,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Play,
    Draw,
    Pass,
}

/// The latest move, for the main screen narration and animation. A draw never says
/// which tile was drawn.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Last {
    pub seq: u32,
    pub by: String,
    pub kind: Kind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tile: Option<Tile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<u8>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum EndKind {
    /// Someone played their last tile.
    Out,
    /// Nobody could play and the boneyard was empty.
    Blocked,
}

/// How a hand ended. Hands are revealed once it is over.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Outcome {
    pub kind: EndKind,
    /// None when a blocked hand ties for the lightest hand.
    pub winner: Option<String>,
    pub points: u32,
    pub pips: BTreeMap<String, u32>,
    pub hands: BTreeMap<String, Vec<Tile>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: usize,
    /// Index into `order` of this hand's opener.
    pub opener: usize,
    pub hands: BTreeMap<String, Vec<Tile>>,
    pub boneyard: Vec<Tile>,
    pub line: Vec<Placed>,
    /// Running totals over all hands.
    pub scores: BTreeMap<String, u32>,
    /// The tile each player drew most recently, until they play.
    pub drawn: BTreeMap<String, Tile>,
    pub last: Option<Last>,
    pub outcome: Option<Outcome>,
    pub seq: u32,
    pub round: u32,
    pub rng: Rng,
    /// Seats the main screen filled with bots when the game started. When every seat
    /// is a bot, the bots also deal the next hand; otherwise people do, so
    /// nobody misses the revealed hands.
    #[serde(default)]
    pub bots: Vec<String>,
}

impl State {
    pub fn ends(&self) -> Option<[u8; 2]> {
        let first = self.line.first()?;
        let last = self.line.last()?;
        Some([first.a, last.b])
    }

    /// The ends (LEFT / RIGHT) a tile fits right now. Any tile opens the
    /// line. When both ends would give the same line (a double on two equal
    /// ends) only LEFT is offered.
    pub fn fits(&self, t: Tile) -> Vec<u8> {
        let Some([l, r]) = self.ends() else { return vec![LEFT, RIGHT] };
        let mut v = vec![];
        if t[0] == l || t[1] == l {
            v.push(LEFT);
        }
        if (t[0] == r || t[1] == r) && !(l == r && t[0] == t[1] && !v.is_empty()) {
            v.push(RIGHT);
        }
        v
    }

    pub fn can_move(&self, pid: &str) -> bool {
        self.hands.get(pid).is_some_and(|h| h.iter().any(|&t| !self.fits(t).is_empty()))
    }

    fn current(&self) -> &str {
        &self.order[self.turn]
    }

    fn deal(&mut self) {
        let mut set = full_set();
        self.rng.shuffle(&mut set);
        let k = hand_size(self.order.len());
        self.hands = self.order.iter().map(|p| (p.clone(), set.drain(..k).collect())).collect();
        self.boneyard = set;
        self.line.clear();
        self.drawn.clear();
        self.last = None;
        self.outcome = None;
        self.phase = Phase::Play;
        self.turn = self.opener;
    }

    fn finish(&mut self, kind: EndKind) {
        let pip: BTreeMap<String, u32> = self.order.iter().map(|p| (p.clone(), pips(&self.hands[p]))).collect();
        let (winner, points) = match kind {
            EndKind::Out => {
                let w = self.current().to_string();
                let pts = pip.iter().filter(|(p, _)| **p != w).map(|(_, v)| v).sum();
                (Some(w), pts)
            }
            EndKind::Blocked => {
                let low = *pip.values().min().unwrap_or(&0);
                let lightest: Vec<&String> = pip.iter().filter(|(_, v)| **v == low).map(|(p, _)| p).collect();
                if lightest.len() == 1 {
                    let pts = pip.values().map(|v| v - low).sum();
                    (Some(lightest[0].clone()), pts)
                } else {
                    (None, 0)
                }
            }
        };
        if let Some(w) = &winner {
            *self.scores.entry(w.clone()).or_default() += points;
        }
        self.outcome = Some(Outcome { kind, winner, points, pips: pip, hands: self.hands.clone() });
        self.phase = Phase::Over;
    }

    fn blocked(&self) -> bool {
        self.boneyard.is_empty() && self.order.iter().all(|p| !self.can_move(p))
    }

    fn advance(&mut self) {
        if self.blocked() {
            self.finish(EndKind::Blocked);
        } else {
            self.turn = (self.turn + 1) % self.order.len();
        }
    }

    fn note(&mut self, by: &str, kind: Kind, tile: Option<Tile>, end: Option<u8>) {
        self.seq += 1;
        self.last = Some(Last { seq: self.seq, by: by.into(), kind, tile, end });
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Play tile a-b (either order) on `end` (0 = left / end 1, 1 = right / end 2).
    Play { a: u8, b: u8, end: u8 },
    Draw,
    Pass,
    /// Deal the next hand once this one is over.
    Rematch,
}

pub struct Dominoes;

impl Game for Dominoes {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().take(4).map(|p| p.pid.clone()).collect();
        let mut s = State {
            phase: Phase::Play,
            scores: order.iter().map(|p| (p.clone(), 0)).collect(),
            order,
            turn: 0,
            opener: 0,
            hands: BTreeMap::new(),
            boneyard: vec![],
            line: vec![],
            drawn: BTreeMap::new(),
            last: None,
            outcome: None,
            seq: 0,
            round: 1,
            rng: Rng::new(seed),
            bots: players.iter().take(4).filter(|p| p.bot).map(|p| p.pid.clone()).collect(),
        };
        s.deal();
        s
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        if !s.hands.contains_key(pid) {
            return;
        }
        match (s.phase, a) {
            (Phase::Play, Action::Play { a, b, end }) => {
                if s.current() != pid || end > RIGHT {
                    return;
                }
                let t = norm([a, b]);
                let Some(idx) = s.hands[pid].iter().position(|&x| x == t) else { return };
                if !s.fits(t).contains(&end) {
                    return;
                }
                let n = s.line.len() as u32 + 1;
                let placed = match s.ends() {
                    None => Placed { a: t[0], b: t[1], by: pid.into(), n },
                    Some([l, _]) if end == LEFT => {
                        let (x, y) = if t[1] == l { (t[0], t[1]) } else { (t[1], t[0]) };
                        Placed { a: x, b: y, by: pid.into(), n }
                    }
                    Some([_, r]) => {
                        let (x, y) = if t[0] == r { (t[0], t[1]) } else { (t[1], t[0]) };
                        Placed { a: x, b: y, by: pid.into(), n }
                    }
                };
                if end == LEFT && !s.line.is_empty() {
                    s.line.insert(0, placed);
                } else {
                    s.line.push(placed);
                }
                s.hands.get_mut(pid).unwrap().remove(idx);
                s.drawn.remove(pid);
                let end = if n == 1 { None } else { Some(end) };
                s.note(pid, Kind::Play, Some(t), end);
                if s.hands[pid].is_empty() {
                    s.finish(EndKind::Out);
                } else {
                    s.advance();
                }
            }
            (Phase::Play, Action::Draw) => {
                if s.current() != pid || s.can_move(pid) || s.boneyard.is_empty() {
                    return;
                }
                let t = s.boneyard.pop().unwrap();
                s.hands.get_mut(pid).unwrap().push(t);
                s.drawn.insert(pid.into(), t);
                s.note(pid, Kind::Draw, None, None);
            }
            (Phase::Play, Action::Pass) => {
                if s.current() != pid || s.can_move(pid) || !s.boneyard.is_empty() {
                    return;
                }
                s.note(pid, Kind::Pass, None, None);
                s.advance();
            }
            (Phase::Over, Action::Rematch) => {
                s.opener = (s.opener + 1) % s.order.len();
                s.round += 1;
                s.seq += 1;
                s.deal();
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Plays its heaviest playable tile (doubles first among equals, then the
    /// placement that leaves ends it can still match), draws or passes only
    /// when stuck. Deals the next hand only at an all-bot table.
    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        let hand = s.hands.get(pid)?;
        match s.phase {
            Phase::Play if s.current() == pid => {
                if let Some((t, end)) = bot_play(s, pid) {
                    return Some(Action::Play { a: t[0], b: t[1], end });
                }
                debug_assert!(hand.iter().all(|&t| s.fits(t).is_empty()));
                Some(if s.boneyard.is_empty() { Action::Pass } else { Action::Draw })
            }
            Phase::Over if s.order.iter().all(|p| s.bots.contains(p)) => Some(Action::Rematch),
            _ => None,
        }
    }

    fn public_view(s: &State) -> Public {
        Public {
            phase: s.phase,
            order: s.order.clone(),
            turn: s.current().to_string(),
            opener: s.order[s.opener].clone(),
            line: s.line.clone(),
            ends: s.ends(),
            tiles: s.order.iter().map(|p| (p.clone(), s.hands[p].len())).collect(),
            boneyard: s.boneyard.len(),
            scores: s.scores.clone(),
            last: s.last.clone(),
            outcome: s.outcome.clone(),
            seq: s.seq,
            round: s.round,
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(hand) = s.hands.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = s.phase == Phase::Play && s.current() == pid;
        let can_move = s.can_move(pid);
        let tiles = hand
            .iter()
            .map(|&t| HandTile { a: t[0], b: t[1], ends: s.fits(t), fresh: s.drawn.get(pid) == Some(&t) })
            .collect();
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                hand: tiles,
                pips: pips(hand),
                my_turn,
                can_draw: my_turn && !can_move && !s.boneyard.is_empty(),
                can_pass: my_turn && !can_move && s.boneyard.is_empty(),
            }),
        }
    }
}

// ------------------------------------------------------------------- bots

/// The open ends after playing `t` on `end`.
fn ends_after(s: &State, t: Tile, end: u8) -> [u8; 2] {
    match s.ends() {
        None => t,
        Some([l, r]) if end == LEFT => [if t[1] == l { t[0] } else { t[1] }, r],
        Some([l, r]) => [l, if t[0] == r { t[1] } else { t[0] }],
    }
}

/// The bot's pick among `pid`'s legal plays: most pips, then a double, then
/// the most tiles left in hand that still fit one of the new ends.
pub fn bot_play(s: &State, pid: &str) -> Option<(Tile, u8)> {
    let hand = s.hands.get(pid)?;
    let mut best: Option<((u8, bool, usize), Tile, u8)> = None;
    for (i, &t) in hand.iter().enumerate() {
        for end in s.fits(t) {
            let [l, r] = ends_after(s, t, end);
            let keep = hand
                .iter()
                .enumerate()
                .filter(|&(j, x)| j != i && (x.contains(&l) || x.contains(&r)))
                .count();
            let key = (t[0] + t[1], t[0] == t[1], keep);
            if best.as_ref().map_or(true, |b| key > b.0) {
                best = Some((key, t, end));
            }
        }
    }
    best.map(|(_, t, end)| (t, end))
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: String,
    pub opener: String,
    pub line: Vec<Placed>,
    /// [end 1 (left), end 2 (right)] open values, None before the opening tile.
    pub ends: Option<[u8; 2]>,
    /// How many tiles each player holds.
    pub tiles: BTreeMap<String, usize>,
    pub boneyard: usize,
    pub scores: BTreeMap<String, u32>,
    pub last: Option<Last>,
    pub outcome: Option<Outcome>,
    pub seq: u32,
    pub round: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct HandTile {
    pub a: u8,
    pub b: u8,
    /// Ends this tile fits right now (0 = end 1 / left, 1 = end 2 / right).
    pub ends: Vec<u8>,
    /// Just drawn from the boneyard.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fresh: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub hand: Vec<HandTile>,
    pub pips: u32,
    pub my_turn: bool,
    pub can_draw: bool,
    pub can_pass: bool,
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

export_game!(Dominoes);

#[cfg(test)]
mod tests {
    use super::*;
    use couchlink_core::{json_action, json_private_view, json_public_view, json_setup, players};
    use serde_json::{json, Value};

    fn act(s: &mut State, pid: &str, a: Value) {
        Dominoes::action(s, pid, serde_json::from_value(a).unwrap());
    }

    fn fresh(n: usize) -> State {
        Dominoes::setup(&players(n), 42)
    }

    fn total_tiles(s: &State) -> usize {
        s.hands.values().map(|h| h.len()).sum::<usize>() + s.boneyard.len() + s.line.len()
    }

    fn all_tiles(s: &State) -> Vec<Tile> {
        let mut v: Vec<Tile> = s.hands.values().flatten().copied().collect();
        v.extend(s.boneyard.iter().copied());
        v.extend(s.line.iter().map(|p| norm([p.a, p.b])));
        v.sort();
        v
    }

    /// A hand-built position: given hands, boneyard and line, `turn` to move.
    fn rigged(hands: &[&[Tile]], boneyard: &[Tile], line: &[Tile], turn: usize) -> State {
        let mut s = fresh(hands.len());
        for (i, p) in s.order.clone().iter().enumerate() {
            s.hands.insert(p.clone(), hands[i].to_vec());
        }
        s.boneyard = boneyard.to_vec();
        s.line = line
            .iter()
            .enumerate()
            .map(|(i, t)| Placed { a: t[0], b: t[1], by: "a".into(), n: i as u32 + 1 })
            .collect();
        s.turn = turn;
        s
    }

    /// Plays the first legal move for whoever's turn it is (draws or passes when stuck).
    fn step(s: &mut State) {
        let p = s.current().to_string();
        let hand = s.hands[&p].clone();
        for t in hand {
            if let Some(&e) = s.fits(t).first() {
                act(s, &p, json!({"type": "play", "a": t[0], "b": t[1], "end": e}));
                return;
            }
        }
        let a = if s.boneyard.is_empty() { "pass" } else { "draw" };
        act(s, &p, json!({ "type": a }));
    }

    #[test]
    fn full_set_has_28_distinct_tiles_and_168_pips() {
        let set = full_set();
        assert_eq!(set.len(), 28);
        assert_eq!(pips(&set), 168);
        let mut d = set.clone();
        d.dedup();
        assert_eq!(d.len(), 28);
    }

    #[test]
    fn deal_sizes_by_player_count() {
        for (n, k) in [(2, 7), (3, 5), (4, 5)] {
            let s = fresh(n);
            assert_eq!(s.order.len(), n);
            for p in &s.order {
                assert_eq!(s.hands[p].len(), k);
            }
            assert_eq!(s.boneyard.len(), 28 - n * k);
            assert_eq!(all_tiles(&s), full_set());
            assert_eq!(s.turn, 0);
            assert!(s.line.is_empty());
            assert_eq!(s.phase, Phase::Play);
        }
    }

    #[test]
    fn seeds_change_the_deal() {
        let a = Dominoes::setup(&players(2), 1);
        let b = Dominoes::setup(&players(2), 2);
        assert_ne!(a.hands, b.hands);
        let c = Dominoes::setup(&players(2), 1);
        assert_eq!(a.hands, c.hands);
    }

    #[test]
    fn opener_plays_any_tile() {
        let mut s = fresh(2);
        let t = s.hands["a"][3];
        act(&mut s, "a", json!({"type": "play", "a": t[1], "b": t[0], "end": 1}));
        assert_eq!(s.line.len(), 1);
        assert_eq!([s.line[0].a, s.line[0].b], t);
        assert_eq!(s.hands["a"].len(), 6);
        assert_eq!(s.order[s.turn], "b");
        assert_eq!(s.last.as_ref().unwrap().kind, Kind::Play);
    }

    #[test]
    fn out_of_turn_and_unowned_tiles_are_ignored() {
        let mut s = fresh(2);
        let before = serde_json::to_string(&s).unwrap();
        let tb = s.hands["b"][0];
        act(&mut s, "b", json!({"type": "play", "a": tb[0], "b": tb[1], "end": 0}));
        act(&mut s, "a", json!({"type": "play", "a": tb[0], "b": tb[1], "end": 0}));
        act(&mut s, "zz", json!({"type": "draw"}));
        act(&mut s, "a", json!({"type": "rematch"}));
        let ta = s.hands["a"][0];
        act(&mut s, "a", json!({"type": "play", "a": ta[0], "b": ta[1], "end": 2}));
        act(&mut s, "a", json!({"type": "play", "a": 9, "b": 9, "end": 0}));
        assert_eq!(serde_json::to_string(&s).unwrap(), before);
    }

    #[test]
    fn matching_and_orientation_on_both_ends() {
        // line 2-5, a holds 1-2, 5-6, 3-4
        let mut s = rigged(&[&[[1, 2], [5, 6], [3, 4]], &[[0, 0]]], &[[6, 6]], &[[2, 5]], 0);
        assert_eq!(s.fits([1, 2]), vec![LEFT]);
        assert_eq!(s.fits([5, 6]), vec![RIGHT]);
        assert!(s.fits([3, 4]).is_empty());
        // wrong end for the tile: nothing happens
        act(&mut s, "a", json!({"type": "play", "a": 1, "b": 2, "end": 1}));
        assert_eq!(s.line.len(), 1);
        act(&mut s, "a", json!({"type": "play", "a": 3, "b": 4, "end": 0}));
        assert_eq!(s.line.len(), 1);
        act(&mut s, "a", json!({"type": "play", "a": 2, "b": 1, "end": 0}));
        assert_eq!(s.ends(), Some([1, 5]));
        assert_eq!([s.line[0].a, s.line[0].b], [1, 2]);
        assert_eq!(s.last.as_ref().unwrap().end, Some(LEFT));
        s.turn = 0;
        act(&mut s, "a", json!({"type": "play", "a": 5, "b": 6, "end": 1}));
        assert_eq!(s.ends(), Some([1, 6]));
        assert_eq!([s.line[2].a, s.line[2].b], [5, 6]);
        // every adjacent pair matches
        for w in s.line.windows(2) {
            assert_eq!(w[0].b, w[1].a);
        }
    }

    #[test]
    fn tile_fitting_both_ends_offers_both_and_double_on_equal_ends_offers_one() {
        let s = rigged(&[&[[3, 4]], &[[0, 0]]], &[], &[[3, 6], [6, 4]], 0);
        assert_eq!(s.fits([3, 4]), vec![LEFT, RIGHT]);
        let s = rigged(&[&[[3, 3]], &[[0, 0]]], &[], &[[3, 6], [6, 3]], 0);
        assert_eq!(s.fits([3, 3]), vec![LEFT]);
        assert_eq!(s.fits([3, 5]), vec![LEFT, RIGHT]);
    }

    #[test]
    fn draw_only_when_stuck_and_keeps_the_turn() {
        let mut s = rigged(&[&[[0, 1], [3, 4]], &[[6, 6]]], &[[2, 2], [1, 5]], &[[5, 6]], 0);
        // a can play 5-? no: a holds 0-1 and 3-4, line ends 5 and 6: stuck
        assert!(!s.can_move("a"));
        act(&mut s, "a", json!({"type": "pass"}));
        assert_eq!(s.turn, 0, "can't pass while the boneyard has tiles");
        act(&mut s, "a", json!({"type": "draw"}));
        assert_eq!(s.hands["a"].len(), 3);
        assert_eq!(s.boneyard.len(), 1);
        assert_eq!(s.turn, 0);
        assert_eq!(s.drawn["a"], [1, 5]);
        assert!(s.can_move("a"));
        act(&mut s, "a", json!({"type": "draw"}));
        assert_eq!(s.boneyard.len(), 1, "no drawing once you can play");
        let v = serde_json::to_value(Dominoes::private_view(&s, "a")).unwrap();
        let fresh: Vec<&Value> = v["hand"].as_array().unwrap().iter().filter(|t| t["fresh"] == true).collect();
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0]["a"], 1);
        act(&mut s, "a", json!({"type": "play", "a": 1, "b": 5, "end": 0}));
        assert!(s.drawn.get("a").is_none());
        assert_eq!(s.order[s.turn], "b");
    }

    #[test]
    fn pass_only_with_empty_boneyard_and_no_move() {
        let mut s = rigged(&[&[[0, 1], [6, 6], [0, 2]], &[[3, 4], [2, 5]]], &[], &[[5, 6]], 1);
        // b can play 2-5 on the left
        act(&mut s, "b", json!({"type": "pass"}));
        assert_eq!(s.turn, 1);
        act(&mut s, "b", json!({"type": "play", "a": 2, "b": 5, "end": 0}));
        assert_eq!(s.ends(), Some([2, 6]));
        // a can play 6-6
        act(&mut s, "a", json!({"type": "play", "a": 6, "b": 6, "end": 1}));
        // b holds 3-4, ends 2 and 6: must pass
        assert_eq!(s.order[s.turn], "b");
        let v = serde_json::to_value(Dominoes::private_view(&s, "b")).unwrap();
        assert_eq!(v["can_pass"], true);
        assert_eq!(v["can_draw"], false);
        act(&mut s, "b", json!({"type": "pass"}));
        assert_eq!(s.last.as_ref().unwrap().kind, Kind::Pass);
        assert_eq!(s.order[s.turn], "a");
        assert_eq!(s.phase, Phase::Play);
    }

    #[test]
    fn going_out_scores_every_other_hand() {
        let mut s = rigged(&[&[[1, 4]], &[[6, 6], [5, 5]], &[[0, 3]]], &[[2, 2]], &[[4, 4]], 0);
        act(&mut s, "a", json!({"type": "play", "a": 1, "b": 4, "end": 1}));
        assert_eq!(s.phase, Phase::Over);
        let o = s.outcome.as_ref().unwrap();
        assert_eq!(o.kind, EndKind::Out);
        assert_eq!(o.winner.as_deref(), Some("a"));
        assert_eq!(o.points, 12 + 10 + 3);
        assert_eq!(s.scores["a"], 25);
        assert_eq!(s.scores["b"], 0);
        assert_eq!(o.hands["b"].len(), 2);
        // nothing but a rematch is accepted now
        act(&mut s, "b", json!({"type": "pass"}));
        assert_eq!(s.phase, Phase::Over);
    }

    #[test]
    fn blocked_game_lightest_hand_scores_the_difference() {
        // ends 6/6 after a plays 6-6; nobody holds a 6 and the boneyard is empty
        // line 5-6; a plays 6-6 to the right and nobody holds a 5 or a 6
        let mut s = rigged(&[&[[6, 6], [0, 1]], &[[2, 3], [4, 4]], &[[0, 0], [1, 2]]], &[], &[[5, 6]], 0);
        act(&mut s, "a", json!({"type": "play", "a": 6, "b": 6, "end": 1}));
        assert_eq!(s.phase, Phase::Over);
        let o = s.outcome.as_ref().unwrap();
        assert_eq!(o.kind, EndKind::Blocked);
        // pips: a 1, b 13, c 3 -> a scores (13-1) + (3-1) = 14
        assert_eq!(o.pips["a"], 1);
        assert_eq!(o.winner.as_deref(), Some("a"));
        assert_eq!(o.points, 14);
        assert_eq!(s.scores["a"], 14);
    }

    #[test]
    fn blocked_tie_scores_nothing() {
        // a plays 6-6 and is left with 0-3; b holds 1-2: three pips each
        let mut s = rigged(&[&[[6, 6], [0, 3]], &[[1, 2]]], &[], &[[5, 6]], 0);
        act(&mut s, "a", json!({"type": "play", "a": 6, "b": 6, "end": 1}));
        let o = s.outcome.as_ref().unwrap();
        assert_eq!(o.kind, EndKind::Blocked);
        assert_eq!(o.winner, None);
        assert_eq!(o.points, 0);
        assert!(s.scores.values().all(|&v| v == 0));
    }

    #[test]
    fn blocked_after_a_pass() {
        // b passes, then a can't move either: blocked straight away
        let mut s = rigged(&[&[[0, 1]], &[[2, 3]]], &[], &[[5, 6]], 1);
        // already blocked position: detection happens on the pass
        act(&mut s, "b", json!({"type": "pass"}));
        assert_eq!(s.phase, Phase::Over);
        assert_eq!(s.outcome.as_ref().unwrap().winner.as_deref(), Some("a"));
        assert_eq!(s.outcome.as_ref().unwrap().points, 4);
    }

    #[test]
    fn turn_order_rotates_through_four_players() {
        let mut s = fresh(4);
        let mut seen = vec![];
        for _ in 0..4 {
            let p = s.current().to_string();
            seen.push(p.clone());
            // draws keep the turn; step until it moves on
            while s.phase == Phase::Play && s.current() == p {
                step(&mut s);
            }
            if s.phase == Phase::Over {
                break;
            }
        }
        assert_eq!(seen, vec!["a", "b", "c", "d"]);
    }

    #[test]
    fn full_games_conserve_tiles_and_end() {
        for n in 2..=4 {
            for seed in 0..40 {
                let mut s = Dominoes::setup(&players(n), seed);
                let mut guard = 0;
                while s.phase == Phase::Play {
                    step(&mut s);
                    assert_eq!(total_tiles(&s), 28);
                    for w in s.line.windows(2) {
                        assert_eq!(w[0].b, w[1].a, "the line always matches");
                    }
                    guard += 1;
                    assert!(guard < 200, "game must end");
                }
                assert_eq!(all_tiles(&s), full_set());
                let o = s.outcome.clone().unwrap();
                match o.kind {
                    EndKind::Out => assert!(s.hands[o.winner.as_ref().unwrap()].is_empty()),
                    EndKind::Blocked => {
                        assert!(s.boneyard.is_empty());
                        assert!(s.order.iter().all(|p| !s.can_move(p)));
                    }
                }
                let total: u32 = s.scores.values().sum();
                assert_eq!(total, o.points);
            }
        }
    }

    #[test]
    fn rematch_deals_again_keeps_scores_and_rotates_opener() {
        let mut s = fresh(3);
        while s.phase == Phase::Play {
            step(&mut s);
        }
        let scores = s.scores.clone();
        act(&mut s, "c", json!({"type": "rematch"}));
        assert_eq!(s.phase, Phase::Play);
        assert_eq!(s.round, 2);
        assert_eq!(s.scores, scores);
        assert_eq!(s.opener, 1);
        assert_eq!(s.order[s.turn], "b");
        assert!(s.line.is_empty());
        assert!(s.outcome.is_none());
        assert_eq!(all_tiles(&s), full_set());
        // spectators can't rematch
        while s.phase == Phase::Play {
            step(&mut s);
        }
        act(&mut s, "zz", json!({"type": "rematch"}));
        assert_eq!(s.phase, Phase::Over);
    }

    #[test]
    fn public_view_hides_hands_and_boneyard() {
        let mut s = fresh(3);
        step(&mut s);
        // force a draw to be the last move
        let p = s.current().to_string();
        s.hands.insert(p.clone(), vec![]);
        // hand of one tile that can't fit
        let ends = s.ends().unwrap();
        let stuck = full_set()
            .into_iter()
            .find(|t| !t.contains(&ends[0]) && !t.contains(&ends[1]) && !s.line.iter().any(|x| norm([x.a, x.b]) == *t))
            .unwrap();
        s.hands.insert(p.clone(), vec![stuck]);
        s.boneyard.retain(|t| *t != stuck);
        act(&mut s, &p, json!({"type": "draw"}));
        assert_eq!(s.last.as_ref().unwrap().kind, Kind::Draw);

        let mut v = serde_json::to_value(Dominoes::public_view(&s)).unwrap();
        assert!(v.get("hands").is_none());
        assert!(v.get("hand").is_none());
        assert!(v.get("drawn").is_none());
        assert!(v.get("rng").is_none());
        assert!(v["boneyard"].is_u64());
        assert!(v["outcome"].is_null());
        assert!(v["last"].get("tile").is_none(), "a draw never names the tile");
        assert_eq!(v["tiles"][&p], 2);
        // No hidden tile appears anywhere in the main screen's JSON as a pair (the open
        // end values are a pair too, so leave them out of the scan).
        v["ends"] = Value::Null;
        let text = v.to_string();
        for (pid, hand) in &s.hands {
            for t in hand {
                for pat in [format!("[{},{}]", t[0], t[1]), format!("[{},{}]", t[1], t[0])] {
                    assert!(!text.contains(&pat), "{pid}'s tile {pat} leaked: {text}");
                }
                assert!(!text.contains(&format!("\"a\":{},\"b\":{},\"ends\"", t[0], t[1])));
            }
        }
        for t in &s.boneyard {
            assert!(!text.contains(&format!("[{},{}]", t[0], t[1])));
        }
    }

    #[test]
    fn private_view_shows_only_own_hand_with_fits() {
        let mut s = fresh(2);
        let t = s.hands["a"][0];
        act(&mut s, "a", json!({"type": "play", "a": t[0], "b": t[1], "end": 0}));
        let v = serde_json::to_value(Dominoes::private_view(&s, "b")).unwrap();
        assert_eq!(v["me"], "b");
        assert_eq!(v["my_turn"], true);
        let hand = v["hand"].as_array().unwrap();
        assert_eq!(hand.len(), 7);
        for (h, t) in hand.iter().zip(&s.hands["b"]) {
            assert_eq!(h["a"], t[0]);
            let ends: Vec<u8> = serde_json::from_value(h["ends"].clone()).unwrap();
            assert_eq!(ends, s.fits(*t));
        }
        assert_eq!(v["pips"], pips(&s.hands["b"]));
        let va = serde_json::to_value(Dominoes::private_view(&s, "a")).unwrap();
        assert_eq!(va["my_turn"], false);
        assert_eq!(va["can_draw"], false);
        let spect = serde_json::to_value(Dominoes::private_view(&s, "zz")).unwrap();
        assert_eq!(spect["spectator"], true);
        assert!(spect.get("hand").is_none());
    }

    #[test]
    fn outcome_reveals_hands_at_the_end() {
        let mut s = fresh(2);
        while s.phase == Phase::Play {
            step(&mut s);
        }
        let v = serde_json::to_value(Dominoes::public_view(&s)).unwrap();
        assert_eq!(v["phase"], "over");
        assert!(v["outcome"]["hands"]["a"].is_array());
        assert!(v["outcome"]["kind"] == "out" || v["outcome"]["kind"] == "blocked");
    }

    #[test]
    fn json_bridge_round_trip() {
        let st = json_setup::<Dominoes>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"},{"pid":"c"}]"#, 9).unwrap();
        let s: State = serde_json::from_str(&st).unwrap();
        let t = s.hands["a"][0];
        let st = json_action::<Dominoes>(&st, "a", &format!(r#"{{"type":"play","a":{},"b":{},"end":0}}"#, t[0], t[1])).unwrap();
        assert!(json_action::<Dominoes>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
        let pv: Value = serde_json::from_str(&json_public_view::<Dominoes>(&st).unwrap()).unwrap();
        assert_eq!(pv["line"].as_array().unwrap().len(), 1);
        assert_eq!(pv["turn"], "b");
        assert_eq!(pv["tiles"]["a"], 4);
        let me: Value = serde_json::from_str(&json_private_view::<Dominoes>(&st, "b").unwrap()).unwrap();
        assert_eq!(me["hand"].as_array().unwrap().len(), 5);
        // state survives a round trip unchanged
        let s2: State = serde_json::from_str(&st).unwrap();
        assert_eq!(serde_json::to_string(&s2).unwrap(), st);
    }

    // ---- bots

    fn bot_players(n: usize) -> Vec<Player> {
        players(n).into_iter().map(|p| Player { bot: true, ..p }).collect()
    }

    #[test]
    fn bots_play_several_hands_at_every_table_size() {
        for n in 2..=4 {
            for seed in 0..12 {
                // People at the table: the bots play, a person deals the next hand.
                let mut s = Dominoes::setup(&players(n), seed);
                let pids = s.order.clone();
                for hand in 1..=5 {
                    couchlink_core::bot_playout::<Dominoes>(&mut s, &pids, 500);
                    assert_eq!(s.phase, Phase::Over, "n {n} seed {seed} hand {hand}: bots stalled");
                    assert_eq!(total_tiles(&s), 28);
                    assert_eq!(s.round, hand);
                    act(&mut s, "a", json!({"type": "rematch"}));
                }
                assert!(s.scores.values().sum::<u32>() > 0);
            }
        }
    }

    #[test]
    fn an_all_bot_table_deals_its_own_hands() {
        for n in 2..=4 {
            let mut s = Dominoes::setup(&bot_players(n), 3);
            let pids = s.order.clone();
            let steps = couchlink_core::bot_playout::<Dominoes>(&mut s, &pids, 400);
            assert_eq!(steps, 400, "the bots keep dealing");
            assert!(s.round >= 4, "n {n}: only {} hands", s.round);
            assert_eq!(total_tiles(&s), 28);
        }
    }

    #[test]
    fn bot_waits_for_its_turn_and_for_people_to_deal() {
        let mut s = fresh(3);
        for p in ["b", "c"] {
            let json = serde_json::to_string(&s).unwrap();
            assert!(couchlink_core::json_bot_step::<Dominoes>(&json, p).unwrap().is_none());
        }
        assert!(Dominoes::bot(&mut s, "a").is_some());
        assert!(Dominoes::bot(&mut s, "zz").is_none());
        let mut s = rigged(&[&[[6, 6]], &[[0, 1]]], &[], &[[5, 6]], 0);
        act(&mut s, "a", json!({"type": "play", "a": 6, "b": 6, "end": 1}));
        assert_eq!(s.phase, Phase::Over);
        assert!(Dominoes::bot(&mut s, "a").is_none());
        assert!(Dominoes::bot(&mut s, "b").is_none());
    }

    #[test]
    fn bot_plays_its_heaviest_legal_tile() {
        // Ends 2 and 5. 6-6 is heavier but does not fit; 5-4 and 2-6 are the
        // heaviest that do (9 and 8 pips): 5-4 it is, on the right end.
        let mut s = rigged(&[&[[6, 6], [2, 6], [4, 5], [0, 2], [1, 1]], &[[0, 0]]], &[[0, 3]], &[[2, 5]], 0);
        assert_eq!(bot_play(&s, "a"), Some(([4, 5], RIGHT)));
        let json = serde_json::to_string(&s).unwrap();
        let next: State = serde_json::from_str(&couchlink_core::json_bot_step::<Dominoes>(&json, "a").unwrap().unwrap()).unwrap();
        assert!(!next.hands["a"].contains(&[4, 5]));
        assert_eq!(next.ends(), Some([2, 4]));
        // Equal pips: the double goes first.
        s.hands.insert("a".into(), vec![[1, 5], [3, 3], [0, 2]]);
        s.line = vec![Placed { a: 3, b: 5, by: "b".into(), n: 1 }];
        assert_eq!(bot_play(&s, "a").map(|x| x.0), Some([3, 3]));
        // Opening: the heaviest tile, doubles first among equals.
        let s = rigged(&[&[[5, 6], [6, 6], [1, 2]], &[[0, 0]]], &[], &[], 0);
        assert_eq!(bot_play(&s, "a").map(|x| x.0), Some([6, 6]));
    }

    #[test]
    fn bot_keeps_ends_it_can_match() {
        // 3-4 fits both ends (3 and 4). Playing it on the left leaves ends 4/4,
        // on the right 3/3; the hand holds 4-0, so the left is better.
        let s = rigged(&[&[[3, 4], [0, 4]], &[[0, 0]]], &[[1, 1]], &[[3, 4]], 0);
        assert_eq!(bot_play(&s, "a"), Some(([3, 4], LEFT)));
    }

    #[test]
    fn bot_draws_then_passes_only_when_stuck() {
        let mut s = rigged(&[&[[0, 1]], &[[0, 0]]], &[[6, 6], [5, 5]], &[[2, 3]], 0);
        assert!(matches!(Dominoes::bot(&mut s, "a"), Some(Action::Draw)));
        let mut s = rigged(&[&[[0, 1]], &[[0, 0]]], &[], &[[2, 3]], 0);
        assert!(matches!(Dominoes::bot(&mut s, "a"), Some(Action::Pass)));
    }
}
