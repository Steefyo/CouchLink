//! Checkers / draughts. Two players; the first seat picks the rules on their
//! phone: international draughts (10×10, flying kings, men capture
//! backwards, take the most pieces) or English draughts (8×8, men forwards
//! only, kings one square). The main screen shows the board, the last move's path,
//! taken pieces and crownings. Each phone shows the board from its own side
//! with that player's legal moves, whole capture sequences as one move.
//! There is no hidden information.
//!
//! A player with no legal move (no pieces left, or all blocked) loses.
//! Draws: threefold repetition, the no-progress rule (25 moves each in
//! international, 40 each in English, without a capture or a man moving),
//! agreement. Players can resign.

pub mod bot;
pub mod engine;

use couchlink_core::{export_game, Game, Player, Rng};
use engine::{is_king, piece_char, Mv, Pos, Variant};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The first seat picks the rules (and may swap colours).
    Setup,
    Play,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Reason {
    /// The loser had no legal move left (no pieces, or all blocked).
    NoMoves,
    Resignation,
    Repetition,
    NoProgress,
    Agreement,
}

impl Reason {
    fn text(self) -> &'static str {
        match self {
            Reason::NoMoves => "no moves left",
            Reason::Resignation => "by resignation",
            Reason::Repetition => "Draw by threefold repetition",
            Reason::NoProgress => "Draw: no capture or man moved for too long",
            Reason::Agreement => "Draw by agreement",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Outcome {
    /// None for a draw.
    pub winner: Option<String>,
    pub reason: Reason,
}

/// One move played, as the main screen and phones show it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Rec {
    pub by: String,
    /// "white" or "black".
    pub color: String,
    /// Cells visited, start first.
    pub path: Vec<u8>,
    /// Cells of the pieces taken, in the order they were jumped.
    pub caps: Vec<u8>,
    /// The pieces taken, as board letters ("b", "B", …), same order.
    pub taken: String,
    /// The man was crowned.
    pub promote: bool,
    /// "32-28", "28x19"…
    pub notation: String,
    /// The move's number in the game, from 1.
    pub ply: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    /// [White, Black].
    pub order: Vec<String>,
    /// The seat that picks the rules: the first person at the table.
    pub host: String,
    pub variant: Variant,
    pub pos: Pos,
    /// Repetition keys since the last capture or man move.
    pub keys: Vec<String>,
    /// Plies since the last capture or man move.
    pub quiet: u32,
    pub log: Vec<Rec>,
    pub draw_offer: Option<String>,
    pub result: Option<Outcome>,
    /// Bumped whenever [White, Black] loses pieces, so that phone vibrates.
    pub buzz: [u32; 2],
    /// Bumped on every change, so renderers know what is new.
    pub seq: u32,
    pub round: u32,
    pub rng: Rng,
}

impl State {
    fn turn_pid(&self) -> &str {
        let i = if self.pos.black { 1 } else { 0 };
        self.order.get(i).map(|s| s.as_str()).unwrap_or("")
    }
    fn other(&self, pid: &str) -> String {
        self.order.iter().find(|p| *p != pid).cloned().unwrap_or_default()
    }
    fn seated(&self, pid: &str) -> bool {
        self.order.iter().any(|p| p == pid)
    }
    fn color_of(&self, pid: &str) -> Option<&'static str> {
        match self.order.iter().position(|p| p == pid) {
            Some(0) => Some("white"),
            Some(1) => Some("black"),
            _ => None,
        }
    }
    fn reset_board(&mut self) {
        self.pos = Pos::start(self.variant);
        self.keys = vec![self.pos.key()];
        self.quiet = 0;
        self.log.clear();
        self.draw_offer = None;
        self.result = None;
    }
    fn finish(&mut self, winner: Option<String>, reason: Reason) {
        self.phase = Phase::Over;
        self.result = Some(Outcome { winner, reason });
        self.draw_offer = None;
    }
    /// Plays a legal move and checks whether the game ended.
    fn play(&mut self, pid: &str, m: &Mv) {
        let pos = &self.pos;
        let man = !is_king(pos.b[m.from() as usize]);
        let rec = Rec {
            by: pid.into(),
            color: if pos.black { "black" } else { "white" }.into(),
            path: m.path().to_vec(),
            caps: m.caps().to_vec(),
            taken: m.caps().iter().map(|&c| piece_char(pos.b[c as usize])).collect(),
            promote: m.promote,
            notation: pos.notation(m),
            ply: self.log.len() as u32 + 1,
        };
        let mover_black = pos.black;
        self.pos = pos.make(m);
        if m.is_capture() {
            self.buzz[if mover_black { 0 } else { 1 }] += 1;
        }
        if man || m.is_capture() {
            // Nothing before this move can come back.
            self.quiet = 0;
            self.keys.clear();
        } else {
            self.quiet += 1;
        }
        self.keys.push(self.pos.key());
        self.log.push(rec);
        if self.draw_offer.as_deref().is_some_and(|o| o != pid) {
            self.draw_offer = None; // moving declines the opponent's offer
        }
        if self.pos.legal().is_empty() {
            self.finish(Some(pid.into()), Reason::NoMoves);
        } else if self.keys.iter().filter(|k| **k == *self.keys.last().unwrap()).count() >= 3 {
            self.finish(None, Reason::Repetition);
        } else if self.quiet >= self.variant.quiet_limit() {
            self.finish(None, Reason::NoProgress);
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Setup (first seat): "international" or "english".
    Rules { variant: Variant },
    /// Setup (first seat): swap who plays White.
    Swap,
    /// Setup (first seat): start playing.
    Start,
    /// A whole move: the cells the piece visits, start first.
    Move { path: Vec<u8> },
    Resign,
    /// Offers a draw, or accepts the opponent's standing offer.
    OfferDraw,
    AcceptDraw,
    /// Declines the opponent's offer, or withdraws your own.
    DeclineDraw,
    /// After the game: back to the rules screen with colours swapped.
    Rematch,
}

pub struct Checkers;

impl Game for Checkers {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let mut rng = Rng::new(seed);
        let seated: Vec<&Player> = players.iter().take(2).collect();
        let host = seated.iter().find(|p| !p.bot).or(seated.first()).map(|p| p.pid.clone()).unwrap_or_default();
        let mut order: Vec<String> = seated.iter().map(|p| p.pid.clone()).collect();
        // A coin toss decides who plays White.
        if rng.chance(0.5) {
            order.reverse();
        }
        let variant = Variant::International;
        let pos = Pos::start(variant);
        State {
            phase: Phase::Setup,
            order,
            host,
            variant,
            keys: vec![pos.key()],
            pos,
            quiet: 0,
            log: vec![],
            draw_offer: None,
            result: None,
            buzz: [0, 0],
            seq: 0,
            round: 1,
            rng,
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.seated(pid) || state.order.len() < 2 {
            return;
        }
        let host = state.host == pid;
        match (state.phase, a) {
            (Phase::Setup, Action::Rules { variant }) if host => {
                if state.variant != variant {
                    state.variant = variant;
                    state.reset_board();
                    state.seq += 1;
                }
            }
            (Phase::Setup, Action::Swap) if host => {
                state.order.swap(0, 1);
                state.seq += 1;
            }
            (Phase::Setup, Action::Start) if host => {
                state.reset_board();
                state.phase = Phase::Play;
                state.seq += 1;
            }
            (Phase::Play, Action::Move { path }) => {
                if state.turn_pid() != pid {
                    return;
                }
                let Some(m) = state.pos.legal().into_iter().find(|m| m.path() == path.as_slice()) else { return };
                state.play(pid, &m);
                state.seq += 1;
            }
            (Phase::Play, Action::Resign) => {
                let w = state.other(pid);
                state.finish(Some(w), Reason::Resignation);
                state.seq += 1;
            }
            (Phase::Play, Action::OfferDraw) => match state.draw_offer.as_deref() {
                Some(o) if o == pid => {}
                Some(_) => {
                    state.finish(None, Reason::Agreement);
                    state.seq += 1;
                }
                None => {
                    state.draw_offer = Some(pid.into());
                    state.seq += 1;
                }
            },
            (Phase::Play, Action::AcceptDraw) => {
                if state.draw_offer.as_deref().is_some_and(|o| o != pid) {
                    state.finish(None, Reason::Agreement);
                    state.seq += 1;
                }
            }
            (Phase::Play, Action::DeclineDraw) => {
                if state.draw_offer.is_some() {
                    state.draw_offer = None;
                    state.seq += 1;
                }
            }
            (Phase::Over, Action::Rematch) => {
                state.order.swap(0, 1);
                state.reset_board();
                state.phase = Phase::Setup;
                state.round += 1;
                state.seq += 1;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// In setup a bot in the first seat starts with the rules as they are
    /// (it only runs there when that seat has no person: an all-bot table,
    /// or the chooser left). In play it declines draw offers and searches
    /// for a move on its turn. After the game it leaves the rematch to people.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        if !state.seated(pid) || state.order.len() < 2 {
            return None;
        }
        match state.phase {
            Phase::Setup => (state.host == pid).then_some(Action::Start),
            Phase::Play => {
                if state.draw_offer.as_deref().is_some_and(|o| o != pid) {
                    return Some(Action::DeclineDraw);
                }
                if state.turn_pid() != pid {
                    return None;
                }
                let m = bot::choose(&state.pos, &state.keys, &mut state.rng)?;
                Some(Action::Move { path: m.path().to_vec() })
            }
            Phase::Over => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let pos = &state.pos;
        let (wm, wk) = pos.count(false);
        let (bm, bk) = pos.count(true);
        let mut taken_by_white = String::new();
        let mut taken_by_black = String::new();
        for r in &state.log {
            if r.color == "white" { taken_by_white.push_str(&r.taken) } else { taken_by_black.push_str(&r.taken) }
        }
        Public {
            phase: state.phase,
            order: state.order.clone(),
            white: state.order.first().cloned().unwrap_or_default(),
            black: state.order.get(1).cloned().unwrap_or_default(),
            host: state.host.clone(),
            variant: state.variant,
            variant_name: state.variant.name(),
            size: pos.n(),
            board: pos.cells().iter().map(|&p| piece_char(p)).collect(),
            turn: if state.phase == Phase::Play { state.turn_pid().into() } else { String::new() },
            to_move: if pos.black { "black" } else { "white" },
            first: if state.variant.white_first() { "white" } else { "black" },
            last: state.log.last().cloned(),
            moves: state.log.iter().map(|r| r.notation.clone()).collect(),
            pieces: Counts { white: [wm, wk], black: [bm, bk] },
            taken: Taken { white: taken_by_white, black: taken_by_black },
            must_take: state.phase == Phase::Play && pos.legal().first().is_some_and(|m| m.is_capture()),
            quiet: state.quiet,
            quiet_limit: state.variant.quiet_limit(),
            result: state.result.as_ref().map(|r| ResultView { winner: r.winner.clone(), reason: r.reason, text: r.reason.text() }),
            draw_offer: state.draw_offer.clone(),
            buzz: state.buzz,
            round: state.round,
            seq: state.seq,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(color) = state.color_of(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = state.phase == Phase::Play && state.turn_pid() == pid;
        let legal = if my_turn { state.pos.legal() } else { vec![] };
        Private {
            public,
            spectator: false,
            mine: Some(Mine { me: pid.into(), opp: state.other(pid), color, my_turn, chooser: state.host == pid, legal }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct Counts {
    /// [men, kings] on the board.
    pub white: [u32; 2],
    pub black: [u32; 2],
}

#[derive(Clone, Debug, Serialize)]
pub struct Taken {
    /// Pieces White has taken ("b"/"B" letters), in the order taken.
    pub white: String,
    pub black: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ResultView {
    pub winner: Option<String>,
    pub reason: Reason,
    pub text: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub white: String,
    pub black: String,
    pub host: String,
    pub variant: Variant,
    pub variant_name: &'static str,
    /// 10 or 8.
    pub size: usize,
    /// size×size letters, top-left first: '.', 'w', 'W' (king), 'b', 'B'.
    pub board: String,
    /// Whose move it is (empty outside play).
    pub turn: String,
    pub to_move: &'static str,
    /// Which colour opens: White in international, Black in English.
    pub first: &'static str,
    pub last: Option<Rec>,
    /// Every move so far in standard notation.
    pub moves: Vec<String>,
    pub pieces: Counts,
    pub taken: Taken,
    /// The side to move has to capture.
    pub must_take: bool,
    pub quiet: u32,
    pub quiet_limit: u32,
    pub result: Option<ResultView>,
    pub draw_offer: Option<String>,
    pub buzz: [u32; 2],
    pub round: u32,
    pub seq: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub opp: String,
    pub color: &'static str,
    pub my_turn: bool,
    /// This seat picks the rules in setup.
    pub chooser: bool,
    /// This player's legal moves, whole capture sequences each (empty when
    /// it is not their turn).
    pub legal: Vec<Mv>,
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

export_game!(Checkers);

#[cfg(test)]
mod tests;
