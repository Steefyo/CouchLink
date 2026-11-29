//! Ganzenbord, the Game of the Goose: the classic public-domain race along a
//! spiral of 63 squares with two dice.
//!
//! The rule set (see docs/games/ganzenbord/README.md):
//! - Tokens start off the board (square 0). Roll two dice, move the total.
//! - Goose squares (5, 9, 14, 18, 23, 27, 32, 36, 41, 45, 50, 54, 59): move
//!   again by the same total, in the same direction (chains are possible).
//! - First throw of the game only: 6+3 jumps to 26, 5+4 jumps to 53.
//! - 6 the bridge (Brug): on to 12.
//! - 19 the inn (Herberg): miss one turn.
//! - 31 the well (Put) and 52 the prison (Gevangenis): wait until another
//!   player lands there, who frees you and takes your place. If every player
//!   is waiting in the well or prison, the one who has waited longest is
//!   let out (otherwise the game could never end).
//! - 42 the maze (Doolhof): back to 39.
//! - 58 death (Dood): back to the start.
//! - 63 must be reached exactly; the extra pips bounce you back, and a goose
//!   met on the way back sends you further back.
//! - No extra throw for doubles; tokens may share squares.
//!
//! There is no hidden information except the RNG.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const FINISH: u8 = 63;
pub const GEESE: [u8; 13] = [5, 9, 14, 18, 23, 27, 32, 36, 41, 45, 50, 54, 59];
pub const BRIDGE: (u8, u8) = (6, 12);
pub const INN: u8 = 19;
pub const WELL: u8 = 31;
pub const MAZE: (u8, u8) = (42, 39);
pub const PRISON: u8 = 52;
pub const DEATH: u8 = 58;
pub const LUCKY_63: u8 = 26; // first throw 6+3
pub const LUCKY_54: u8 = 53; // first throw 5+4
const LOG_LEN: usize = 12;

pub fn is_goose(s: u8) -> bool {
    GEESE.contains(&s)
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Setup,
    Play,
    Over,
}

/// Where a roll stopped a token.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Stop {
    Inn,
    Well,
    Prison,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Seat {
    /// 0 = at the start, off the board.
    pub pos: u8,
    /// Turns still to miss (the inn).
    pub skip: u8,
    /// Waiting in the well or the prison until rescued.
    pub trap: Option<Stop>,
    /// The seq when the trap closed (who has waited longest).
    pub since: u32,
    /// Has thrown at least once this game (first-throw specials are over).
    pub thrown: bool,
    pub geese: u32,
    pub deaths: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LegKind {
    /// The dice walk.
    Move,
    /// A goose sends the token on by the same total.
    Goose,
    Bridge,
    Maze,
    Death,
    /// A first-throw 6+3 or 5+4.
    Lucky,
}

/// One part of a roll. Walking legs list every square hopped; jumps list
/// only the square they land on.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Leg {
    pub kind: LegKind,
    pub path: Vec<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event {
    Roll {
        seq: u32,
        by: String,
        dice: [u8; 2],
        from: u8,
        legs: Vec<Leg>,
        to: u8,
        bounce: bool,
        stop: Option<Stop>,
        /// The player this roll let out of the well or prison.
        freed: Option<String>,
        win: bool,
    },
    /// A turn missed at the inn.
    Skip { seq: u32, by: String },
    /// Everyone was stuck: the longest waiter is let out.
    Release { seq: u32, by: String, from: Stop },
}

impl Event {
    pub fn seq(&self) -> u32 {
        match self {
            Event::Roll { seq, .. } | Event::Skip { seq, .. } | Event::Release { seq, .. } => *seq,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    pub turn: usize,
    pub seats: BTreeMap<String, Seat>,
    pub round: u32,
    pub winner: Option<String>,
    pub log: Vec<Event>,
    pub seq: u32,
    pub game: u32,
    pub rng: Rng,
}

/// Where a throw takes a token, before it happens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub legs: Vec<Leg>,
    pub to: u8,
    pub bounce: bool,
    pub stop: Option<Stop>,
    pub win: bool,
}

/// Walks `n` squares from `pos`, bouncing off 63. Returns the path, the end
/// square and whether the token now moves backwards.
fn walk(pos: u8, n: u8, back: bool) -> (Vec<u8>, u8, bool) {
    let (mut p, mut back) = (pos, back);
    let mut path = Vec::with_capacity(n as usize);
    for _ in 0..n {
        if !back && p == FINISH {
            back = true;
        }
        p = if back { p.saturating_sub(1) } else { p + 1 };
        path.push(p);
    }
    (path, p, back)
}

/// The whole effect of a throw of `dice` from `from`. `first` is true for
/// the player's first throw of the game.
pub fn outcome(from: u8, dice: [u8; 2], first: bool) -> Outcome {
    let total = dice[0] + dice[1];
    let mut legs = Vec::new();
    if first && from == 0 && total == 9 {
        let to = if dice.contains(&6) { LUCKY_63 } else { LUCKY_54 };
        legs.push(Leg { kind: LegKind::Lucky, path: vec![to] });
        return Outcome { legs, to, bounce: false, stop: None, win: false };
    }
    let (path, mut pos, mut back) = walk(from, total, false);
    legs.push(Leg { kind: LegKind::Move, path });
    let mut bounce = back;
    let mut stop = None;
    for _ in 0..40 {
        if is_goose(pos) {
            let (path, p, b) = walk(pos, total, back);
            legs.push(Leg { kind: LegKind::Goose, path });
            pos = p;
            back = b;
            bounce |= b;
            continue;
        }
        let jump = match pos {
            p if p == BRIDGE.0 => Some((LegKind::Bridge, BRIDGE.1)),
            p if p == MAZE.0 => Some((LegKind::Maze, MAZE.1)),
            DEATH => Some((LegKind::Death, 0)),
            INN => {
                stop = Some(Stop::Inn);
                None
            }
            WELL => {
                stop = Some(Stop::Well);
                None
            }
            PRISON => {
                stop = Some(Stop::Prison);
                None
            }
            _ => None,
        };
        if let Some((kind, to)) = jump {
            legs.push(Leg { kind, path: vec![to] });
            pos = to;
        }
        break;
    }
    Outcome { legs, to: pos, bounce, stop, win: pos == FINISH }
}

impl State {
    fn current(&self) -> &str {
        &self.order[self.turn]
    }

    fn push(&mut self, e: Event) {
        self.log.push(e);
        if self.log.len() > LOG_LEN {
            self.log.remove(0);
        }
    }

    fn next_seq(&mut self) -> u32 {
        self.seq += 1;
        self.seq
    }

    fn reset(&mut self, phase: Phase) {
        self.seats = self.order.iter().map(|p| (p.clone(), Seat::default())).collect();
        self.phase = phase;
        self.turn = 0;
        self.round = 1;
        self.winner = None;
        self.log.clear();
    }

    fn roll(&mut self, pid: &str) {
        let dice = [self.rng.d6(), self.rng.d6()];
        let seat = &self.seats[pid];
        let from = seat.pos;
        let o = outcome(from, dice, !seat.thrown);
        let seq = self.next_seq();
        // Landing in the well or prison frees whoever was waiting there.
        let mut freed = None;
        if matches!(o.stop, Some(Stop::Well) | Some(Stop::Prison)) {
            for (p, s) in self.seats.iter_mut() {
                if p != pid && s.trap == o.stop && s.pos == o.to {
                    s.trap = None;
                    freed = Some(p.clone());
                }
            }
        }
        let seat = self.seats.get_mut(pid).unwrap();
        seat.thrown = true;
        seat.pos = o.to;
        seat.geese += o.legs.iter().filter(|l| l.kind == LegKind::Goose).count() as u32;
        if o.legs.iter().any(|l| l.kind == LegKind::Death) {
            seat.deaths += 1;
        }
        match o.stop {
            Some(Stop::Inn) => seat.skip = 1,
            Some(t) => {
                seat.trap = Some(t);
                seat.since = seq;
            }
            None => {}
        }
        self.push(Event::Roll {
            seq,
            by: pid.into(),
            dice,
            from,
            legs: o.legs,
            to: o.to,
            bounce: o.bounce,
            stop: o.stop,
            freed,
            win: o.win,
        });
        if o.win {
            self.phase = Phase::Over;
            self.winner = Some(pid.into());
            return;
        }
        self.advance();
    }

    /// Passes the turn to the next player who may roll, skipping inn
    /// guests (one missed turn each) and players waiting to be rescued.
    fn advance(&mut self) {
        let n = self.order.len();
        for _ in 0..(4 * n + 4) {
            if self.seats.values().all(|s| s.trap.is_some()) {
                let (p, from) = self
                    .seats
                    .iter()
                    .min_by_key(|(_, s)| s.since)
                    .map(|(p, s)| (p.clone(), s.trap.unwrap()))
                    .unwrap();
                self.seats.get_mut(&p).unwrap().trap = None;
                let seq = self.next_seq();
                self.push(Event::Release { seq, by: p, from });
            }
            self.turn = (self.turn + 1) % n;
            if self.turn == 0 {
                self.round += 1;
            }
            let pid = self.current().to_string();
            let seat = self.seats.get_mut(&pid).unwrap();
            if seat.trap.is_some() {
                continue;
            }
            if seat.skip > 0 {
                seat.skip -= 1;
                let seq = self.next_seq();
                self.push(Event::Skip { seq, by: pid });
                continue;
            }
            return;
        }
    }
}

// ---------------------------------------------------------------- actions

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Host only, before the game.
    Start,
    /// Current player: throw the dice.
    Roll,
    /// Anyone, after the game: play again, the next player starts.
    Rematch,
}

pub struct Ganzenbord;

impl Game for Ganzenbord {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let mut s = State {
            phase: Phase::Setup,
            host: order.first().cloned().unwrap_or_default(),
            order,
            turn: 0,
            seats: BTreeMap::new(),
            round: 1,
            winner: None,
            log: vec![],
            seq: 0,
            game: 1,
            rng: Rng::new(seed),
        };
        s.reset(Phase::Setup);
        s
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        if !s.seats.contains_key(pid) {
            return;
        }
        match (s.phase, a) {
            (Phase::Setup, Action::Start) if s.host == pid => s.phase = Phase::Play,
            (Phase::Play, Action::Roll) if s.current() == pid => s.roll(pid),
            (Phase::Over, Action::Rematch) => {
                s.order.rotate_left(1);
                s.game += 1;
                s.reset(Phase::Play);
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// There are no choices in the Game of the Goose: a bot starts the game
    /// from the host seat and throws on its turn. After the game the people
    /// decide on a rematch.
    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        s.seats.get(pid)?;
        match s.phase {
            Phase::Setup if s.host == pid => Some(Action::Start),
            Phase::Play if s.current() == pid => Some(Action::Roll),
            _ => None,
        }
    }

    fn public_view(s: &State) -> Public {
        Public {
            phase: s.phase,
            order: s.order.clone(),
            host: s.host.clone(),
            turn: s.order.get(s.turn).cloned().unwrap_or_default(),
            seats: s.seats.clone(),
            round: s.round,
            winner: s.winner.clone(),
            log: s.log.clone(),
            seq: s.seq,
            game: s.game,
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(seat) = s.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = s.phase == Phase::Play && s.current() == pid;
        let first = !seat.thrown;
        let outcomes = (2..=12u8)
            .map(|total| {
                let dice = if total == 9 { [6, 3] } else { [total.div_ceil(2), total / 2] };
                let o = outcome(seat.pos, dice, first);
                let alt = if total == 9 && first && seat.pos == 0 { Some(outcome(0, [5, 4], true).to) } else { None };
                Choice { total, to: o.to, alt, effect: effect(&o).into() }
            })
            .collect();
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                is_host: s.host == pid,
                my_turn,
                can_roll: my_turn,
                pos: seat.pos,
                skip: seat.skip,
                trap: seat.trap,
                geese: seat.geese,
                deaths: seat.deaths,
                outcomes,
            }),
        }
    }
}

/// The headline of an outcome, for the phone's preview chips.
pub fn effect(o: &Outcome) -> &'static str {
    let has = |k: LegKind| o.legs.iter().any(|l| l.kind == k);
    if o.win {
        "win"
    } else if has(LegKind::Death) {
        "death"
    } else if o.stop == Some(Stop::Prison) {
        "prison"
    } else if o.stop == Some(Stop::Well) {
        "well"
    } else if o.stop == Some(Stop::Inn) {
        "inn"
    } else if has(LegKind::Maze) {
        "maze"
    } else if has(LegKind::Lucky) {
        "lucky"
    } else if has(LegKind::Bridge) {
        "bridge"
    } else if has(LegKind::Goose) {
        "goose"
    } else if o.bounce {
        "bounce"
    } else {
        "move"
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    pub turn: String,
    pub seats: BTreeMap<String, Seat>,
    pub round: u32,
    pub winner: Option<String>,
    pub log: Vec<Event>,
    pub seq: u32,
    pub game: u32,
}

/// What one dice total would do for this player right now.
#[derive(Clone, Debug, Serialize)]
pub struct Choice {
    pub total: u8,
    pub to: u8,
    /// On a first throw of 9: where 5+4 goes (6+3 goes to `to`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alt: Option<u8>,
    pub effect: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub is_host: bool,
    pub my_turn: bool,
    pub can_roll: bool,
    pub pos: u8,
    pub skip: u8,
    pub trap: Option<Stop>,
    pub geese: u32,
    pub deaths: u32,
    pub outcomes: Vec<Choice>,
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

export_game!(Ganzenbord);

#[cfg(test)]
mod tests {
    use super::*;
    use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
    use serde_json::{json, Value};

    fn act(s: &mut State, pid: &str, a: Value) {
        Ganzenbord::action(s, pid, serde_json::from_value(a).unwrap());
    }

    fn playing(n: usize) -> State {
        let mut s = Ganzenbord::setup(&players(n), 42);
        act(&mut s, "a", json!({"type": "start"}));
        s
    }

    /// The dice the state's RNG throws next.
    fn next_dice(s: &State) -> [u8; 2] {
        let mut r = s.rng.clone();
        [r.d6(), r.d6()]
    }

    fn kinds(o: &Outcome) -> Vec<LegKind> {
        o.legs.iter().map(|l| l.kind).collect()
    }

    fn last_roll(s: &State) -> Event {
        s.log.iter().rev().find(|e| matches!(e, Event::Roll { .. })).cloned().unwrap()
    }

    #[test]
    fn setup_waits_for_the_host() {
        let mut s = Ganzenbord::setup(&players(3), 1);
        assert_eq!(s.phase, Phase::Setup);
        assert_eq!(s.order, vec!["a", "b", "c"]);
        assert!(s.seats.values().all(|x| *x == Seat::default()));
        act(&mut s, "b", json!({"type": "start"}));
        assert_eq!(s.phase, Phase::Setup);
        act(&mut s, "a", json!({"type": "roll"}));
        assert!(s.log.is_empty());
        act(&mut s, "a", json!({"type": "start"}));
        assert_eq!(s.phase, Phase::Play);
    }

    #[test]
    fn out_of_turn_and_unseated_actions_change_nothing() {
        let mut s = playing(3);
        act(&mut s, "b", json!({"type": "roll"}));
        act(&mut s, "zz", json!({"type": "roll"}));
        act(&mut s, "a", json!({"type": "rematch"}));
        act(&mut s, "a", json!({"type": "start"}));
        assert!(s.log.is_empty());
        assert_eq!((s.turn, s.seq), (0, 0));
    }

    #[test]
    fn plain_moves_and_turn_order() {
        let o = outcome(10, [1, 2], false);
        assert_eq!(kinds(&o), vec![LegKind::Move]);
        assert_eq!(o.legs[0].path, vec![11, 12, 13]);
        assert_eq!(o.to, 13);
        let mut s = playing(3);
        for _ in 0..30 {
            if s.phase != Phase::Play {
                break;
            }
            let cur = s.order[s.turn].clone();
            let skipping = s.seats.values().any(|x| x.skip > 0 || x.trap.is_some());
            act(&mut s, &cur, json!({"type": "roll"}));
            let Event::Roll { by, .. } = last_roll(&s) else { unreachable!() };
            assert_eq!(by, cur);
            if !skipping && s.phase == Phase::Play && s.seats.values().all(|x| x.skip == 0 && x.trap.is_none()) {
                let i = s.order.iter().position(|p| *p == cur).unwrap();
                assert_eq!(s.turn, (i + 1) % 3);
            }
        }
    }

    #[test]
    fn geese_repeat_the_throw_and_chain() {
        // 1 + 4 = 5 (goose) -> 9 (goose again) -> 13.
        let o = outcome(1, [2, 2], false);
        assert_eq!(kinds(&o), vec![LegKind::Move, LegKind::Goose, LegKind::Goose]);
        assert_eq!(o.to, 13);
        assert_eq!(o.legs[2].path, vec![10, 11, 12, 13]);
    }

    #[test]
    fn a_nine_from_the_start_after_the_first_throw_flies_home() {
        // 9, 18, 27, 36, 45, 54, 63: the reason for the first-throw rule.
        let o = outcome(0, [6, 3], false);
        assert_eq!(o.to, FINISH);
        assert!(o.win);
        assert_eq!(o.legs.len(), 7);
    }

    #[test]
    fn first_throw_specials() {
        let o = outcome(0, [6, 3], true);
        assert_eq!((kinds(&o), o.to), (vec![LegKind::Lucky], 26));
        let o = outcome(0, [3, 6], true);
        assert_eq!(o.to, 26);
        let o = outcome(0, [4, 5], true);
        assert_eq!((kinds(&o), o.to), (vec![LegKind::Lucky], 53));
        // Other first throws walk as usual.
        assert_eq!(outcome(0, [4, 4], true).to, 8);
    }

    #[test]
    fn bridge_maze_and_death() {
        let o = outcome(2, [2, 2], false);
        assert_eq!((kinds(&o), o.to), (vec![LegKind::Move, LegKind::Bridge], 12));
        let o = outcome(38, [2, 2], false);
        assert_eq!((kinds(&o), o.to), (vec![LegKind::Move, LegKind::Maze], 39));
        let o = outcome(55, [1, 2], false);
        assert_eq!((kinds(&o), o.to), (vec![LegKind::Move, LegKind::Death], 0));
        assert_eq!(effect(&o), "death");
    }

    #[test]
    fn inn_well_and_prison_stop_you() {
        assert_eq!(outcome(15, [2, 2], false).stop, Some(Stop::Inn));
        assert_eq!(outcome(29, [1, 1], false).stop, Some(Stop::Well));
        assert_eq!(outcome(49, [1, 2], false).stop, Some(Stop::Prison));
    }

    #[test]
    fn overshooting_bounces_and_geese_send_you_further_back() {
        // 60 + 3 = 63 exactly.
        let o = outcome(60, [1, 2], false);
        assert!(o.win && !o.bounce);
        // 61 + 4: 62, 63, 62, 61.
        let o = outcome(61, [2, 2], false);
        assert_eq!(o.legs[0].path, vec![62, 63, 62, 61]);
        assert!(o.bounce && !o.win);
        assert_eq!(o.to, 61);
        // 60 + 7: 63 then back to 59 (goose) and 7 further back to 52, the prison.
        let o = outcome(60, [3, 4], false);
        assert_eq!(kinds(&o), vec![LegKind::Move, LegKind::Goose]);
        assert_eq!(o.legs[1].path, vec![58, 57, 56, 55, 54, 53, 52]);
        assert_eq!((o.to, o.stop), (52, Some(Stop::Prison)));
        // 61 + 7: bounces back onto 58, death.
        let o = outcome(61, [3, 4], false);
        assert_eq!(o.to, 0);
        assert_eq!(kinds(&o), vec![LegKind::Move, LegKind::Death]);
    }

    fn rig(s: &mut State, pid: &str, pos: u8) {
        let seat = s.seats.get_mut(pid).unwrap();
        seat.pos = pos;
        seat.thrown = true;
    }

    /// Places `pid` so the next throw lands on `target`, and throws.
    fn throw_onto(s: &mut State, pid: &str, target: u8) {
        let d = next_dice(s);
        let total = d[0] + d[1];
        assert!(target > total);
        rig(s, pid, target - total);
        act(s, pid, json!({"type": "roll"}));
    }

    fn make_current(s: &mut State, pid: &str) {
        s.turn = s.order.iter().position(|p| p == pid).unwrap();
    }

    #[test]
    fn inn_misses_one_turn() {
        let mut s = playing(2);
        throw_onto(&mut s, "a", INN);
        assert_eq!(s.seats["a"].skip, 1);
        assert_eq!(s.current(), "b");
        rig(&mut s, "b", 1);
        act(&mut s, "b", json!({"type": "roll"}));
        // a misses this turn, so b throws again.
        if s.seats["b"].trap.is_none() && s.seats["b"].skip == 0 && s.phase == Phase::Play {
            assert_eq!(s.current(), "b");
            assert_eq!(s.seats["a"].skip, 0);
            assert!(s.log.iter().any(|e| matches!(e, Event::Skip { by, .. } if by == "a")));
            act(&mut s, "b", json!({"type": "roll"}));
            if s.phase == Phase::Play && s.seats["b"].skip == 0 {
                assert_eq!(s.current(), "a");
            }
        }
    }

    #[test]
    fn the_well_holds_you_until_someone_else_falls_in() {
        let mut s = playing(3);
        throw_onto(&mut s, "a", WELL);
        assert_eq!(s.seats["a"].trap, Some(Stop::Well));
        // a is skipped while the others play.
        for _ in 0..4 {
            let cur = s.current().to_string();
            assert_ne!(cur, "a");
            rig(&mut s, &cur, 1);
            make_current(&mut s, &cur);
            act(&mut s, &cur, json!({"type": "roll"}));
            assert_eq!(s.seats["a"].trap, Some(Stop::Well));
        }
        make_current(&mut s, "b");
        s.seats.get_mut("b").unwrap().trap = None;
        s.seats.get_mut("b").unwrap().skip = 0;
        throw_onto(&mut s, "b", WELL);
        assert_eq!(s.seats["a"].trap, None, "rescued");
        assert_eq!(s.seats["b"].trap, Some(Stop::Well));
        let Event::Roll { freed, .. } = last_roll(&s) else { unreachable!() };
        assert_eq!(freed.as_deref(), Some("a"));
    }

    #[test]
    fn the_prison_frees_its_prisoner_when_another_arrives() {
        let mut s = playing(2);
        throw_onto(&mut s, "a", PRISON);
        assert_eq!(s.seats["a"].trap, Some(Stop::Prison));
        assert_eq!(s.current(), "b");
        throw_onto(&mut s, "b", PRISON);
        assert_eq!(s.seats["a"].trap, None);
        assert_eq!(s.seats["b"].trap, Some(Stop::Prison));
        assert_eq!(s.current(), "a");
    }

    #[test]
    fn when_everyone_waits_the_longest_waiter_is_let_out() {
        let mut s = playing(2);
        throw_onto(&mut s, "a", WELL);
        assert_eq!(s.current(), "b");
        throw_onto(&mut s, "b", PRISON);
        assert_eq!(s.seats["a"].trap, None, "a waited longest");
        assert_eq!(s.seats["b"].trap, Some(Stop::Prison));
        assert_eq!(s.current(), "a");
        assert!(s.log.iter().any(|e| matches!(e, Event::Release { by, from: Stop::Well, .. } if by == "a")));
    }

    #[test]
    fn death_sends_you_home_and_first_throw_rules_do_not_return() {
        let mut s = playing(2);
        throw_onto(&mut s, "a", DEATH);
        assert_eq!(s.seats["a"].pos, 0);
        assert_eq!(s.seats["a"].deaths, 1);
        assert!(s.seats["a"].thrown);
    }

    #[test]
    fn exact_finish_wins_and_ends_the_game() {
        let mut s = playing(2);
        let d = next_dice(&s);
        rig(&mut s, "a", FINISH - d[0] - d[1]);
        act(&mut s, "a", json!({"type": "roll"}));
        assert_eq!(s.phase, Phase::Over);
        assert_eq!(s.winner.as_deref(), Some("a"));
        let seq = s.seq;
        act(&mut s, "b", json!({"type": "roll"}));
        assert_eq!(s.seq, seq);
        act(&mut s, "b", json!({"type": "rematch"}));
        assert_eq!(s.phase, Phase::Play);
        assert_eq!(s.order, vec!["b", "a"]);
        assert!(s.seats.values().all(|x| *x == Seat::default()));
        assert_eq!(s.game, 2);
        assert_eq!(s.seq, seq, "seq keeps counting");
    }

    #[test]
    fn every_throw_from_every_square_ends_somewhere_sane() {
        for from in 0..FINISH {
            for a in 1..=6 {
                for b in 1..=6 {
                    for first in [false, true] {
                        let o = outcome(from, [a, b], first && from == 0);
                        assert!(o.to <= FINISH);
                        assert!(!is_goose(o.to), "{from} {a}+{b}: ends on a goose");
                        assert!(![BRIDGE.0, MAZE.0, DEATH].contains(&o.to));
                        assert_eq!(o.win, o.to == FINISH);
                    }
                }
            }
        }
    }

    #[test]
    fn full_games_for_every_table_size() {
        for n in 2..=6 {
            for seed in 0..15 {
                let mut s = Ganzenbord::setup(&players(n), seed);
                let pids = s.order.clone();
                let steps = bot_playout::<Ganzenbord>(&mut s, &pids, 50_000);
                assert_eq!(s.phase, Phase::Over, "n {n} seed {seed}: stalled after {steps}");
                let w = s.winner.clone().unwrap();
                assert_eq!(s.seats[&w].pos, FINISH);
                assert_eq!(s.seats.values().filter(|x| x.pos == FINISH).count(), 1);
                for p in &pids {
                    assert!(Ganzenbord::bot(&mut s, p).is_none(), "bots leave the rematch to people");
                }
            }
        }
    }

    #[test]
    fn bot_starts_from_the_host_seat_and_waits_its_turn() {
        let mut s = Ganzenbord::setup(&players(3), 5);
        for p in ["b", "c", "zz"] {
            assert!(Ganzenbord::bot(&mut s, p).is_none());
        }
        assert!(matches!(Ganzenbord::bot(&mut s, "a"), Some(Action::Start)));
        act(&mut s, "a", json!({"type": "start"}));
        for p in ["b", "c"] {
            let j = serde_json::to_string(&s).unwrap();
            assert!(json_bot_step::<Ganzenbord>(&j, p).unwrap().is_none());
        }
        // Every bot action changes the state (never a no-op).
        for _ in 0..200 {
            if s.phase != Phase::Play {
                break;
            }
            let cur = s.current().to_string();
            let j = serde_json::to_string(&s).unwrap();
            let next = json_bot_step::<Ganzenbord>(&j, &cur).unwrap().expect("bot acts on its turn");
            s = serde_json::from_str(&next).unwrap();
        }
    }

    #[test]
    fn public_view_holds_no_hidden_information() {
        let mut s = playing(3);
        act(&mut s, "a", json!({"type": "roll"}));
        let v = serde_json::to_value(Ganzenbord::public_view(&s)).unwrap();
        let text = v.to_string();
        let rng_state = serde_json::to_value(&s.rng).unwrap()["s"].to_string();
        assert!(!text.contains("\"rng\"") && !text.contains(&rng_state));
        assert!(!text.contains("outcomes") && !text.contains("can_roll"));
        assert_eq!(v["seats"].as_object().unwrap().len(), 3);
    }

    #[test]
    fn private_view_has_previews_and_spectators_get_none() {
        let s = playing(2);
        let a = serde_json::to_value(Ganzenbord::private_view(&s, "a")).unwrap();
        assert_eq!(a["me"], "a");
        assert_eq!(a["can_roll"], true);
        let outs = a["outcomes"].as_array().unwrap();
        assert_eq!(outs.len(), 11);
        assert_eq!(outs[7]["total"], 9);
        assert_eq!((outs[7]["to"].as_u64(), outs[7]["alt"].as_u64()), (Some(26), Some(53)));
        assert_eq!(outs[7]["effect"], "lucky");
        assert_eq!(outs[4]["effect"], "bridge"); // 6 from the start
        assert_eq!(outs[3]["effect"], "goose"); // 5 from the start
        let b = serde_json::to_value(Ganzenbord::private_view(&s, "b")).unwrap();
        assert_eq!(b["my_turn"], false);
        let z = serde_json::to_value(Ganzenbord::private_view(&s, "zz")).unwrap();
        assert_eq!(z["spectator"], true);
        assert!(z.get("outcomes").is_none());
        // The preview matches the real throw.
        let mut s2 = s.clone();
        let d = next_dice(&s2);
        let total = (d[0] + d[1]) as usize;
        act(&mut s2, "a", json!({"type": "roll"}));
        if total != 9 {
            assert_eq!(s2.seats["a"].pos as u64, outs[total - 2]["to"].as_u64().unwrap());
        }
    }

    #[test]
    fn json_bridge_round_trip() {
        let st = json_setup::<Ganzenbord>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"}]"#, 9).unwrap();
        let st = json_action::<Ganzenbord>(&st, "a", r#"{"type":"start"}"#).unwrap();
        let st = json_action::<Ganzenbord>(&st, "a", r#"{"type":"roll"}"#).unwrap();
        assert!(json_action::<Ganzenbord>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
        let state: State = serde_json::from_str(&st).unwrap();
        assert_eq!(serde_json::to_string(&state).unwrap(), st);
        let pv: Value = serde_json::from_str(&json_public_view::<Ganzenbord>(&st).unwrap()).unwrap();
        assert_eq!(pv["phase"], "play");
        assert_eq!(pv["log"][0]["type"], "roll");
        let me: Value = serde_json::from_str(&json_private_view::<Ganzenbord>(&st, "b").unwrap()).unwrap();
        assert_eq!(me["me"], "b");
    }

    #[test]
    fn log_is_capped() {
        let mut s = playing(2);
        for _ in 0..60 {
            if s.phase != Phase::Play {
                break;
            }
            let cur = s.current().to_string();
            act(&mut s, &cur, json!({"type": "roll"}));
        }
        assert!(s.log.len() <= LOG_LEN);
        assert_eq!(s.log.last().unwrap().seq(), s.seq);
    }
}
