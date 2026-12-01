//! Shogi (Japanese chess). Two players and no hidden information: the main
//! screen shows the board from Sente's side with both hands (komadai), the
//! last move and the move list; each phone shows the board from its own side
//! with its legal moves and drops on its turn.
//!
//! Full standard rules: every piece with its promoted form, the three-rank
//! promotion zone (optional promotion, forced where the piece could never
//! move again), captured pieces going to the captor's hand and dropped back
//! later (no two unpromoted pawns on a file, no drop where the piece can't
//! move, no pawn drop that mates), no move that leaves your king in check.
//!
//! The game ends by:
//! - checkmate (or, in theory, having no legal move at all): that player loses;
//! - resignation;
//! - sennichite: the same position (board, hands, side to move) for the
//!   fourth time is a draw, unless every move one side made since the first
//!   of those four was a check; that side loses (perpetual check);
//! - impasse (a simple jishogi): when both kings stand in their promotion
//!   zones and the side to move is not in check, the game ends at once and
//!   is counted: rooks and bishops (promoted or not) score 5, every other
//!   piece except the king 1, on the board and in hand. Below 24 points
//!   loses; with 24 or more each, it is a draw;
//! - a move limit: 400 moves in all is a draw (a safety net for endless games).
//!
//! See `engine` for the board layout and letters.

pub mod bot;
pub mod engine;

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use engine::*;
use serde::{Deserialize, Serialize};

pub const MOVE_LIMIT: usize = 400;
pub const IMPASSE_POINTS: u32 = 24;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Play,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Reason {
    Checkmate,
    /// No legal move without being in check (practically never happens).
    Stuck,
    Resign,
    /// Sennichite: a draw by fourfold repetition.
    Repetition,
    /// Sennichite by perpetual check: the checking side loses.
    Perpetual,
    /// Both kings in camp, decided by points.
    Impasse,
    /// The move limit: a draw.
    Limit,
}

/// How the pieces are labelled on every screen.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Labels {
    #[default]
    Western,
    Kanji,
}

/// One move in the game record.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Mv {
    /// 0 = Sente, 1 = Gote.
    pub side: u8,
    /// None for a drop.
    pub from: Option<u8>,
    pub to: u8,
    /// The piece before the move (the dropped piece for a drop), as a board letter.
    pub piece: char,
    pub promote: bool,
    /// The captured piece as it stood on the board.
    pub captured: Option<char>,
    /// The move gave check.
    pub check: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Last {
    pub seq: u32,
    pub by: String,
    #[serde(flatten)]
    pub mv: Mv,
    pub mate: bool,
}

/// A position that occurred, for sennichite.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Seen {
    pub key: u64,
    /// The move that led here gave check.
    pub check: bool,
    /// Who made that move (0 Sente, 1 Gote); 2 for the starting position.
    pub by: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    /// `order[0]` plays Sente (Black, moves first), `order[1]` Gote (White).
    pub order: Vec<String>,
    pub board: String,
    pub hands: [Hand; 2],
    /// 0 = Sente to move, 1 = Gote.
    pub turn: usize,
    pub moves: Vec<Mv>,
    pub last: Option<Last>,
    pub seq: u32,
    pub winner: Option<String>,
    pub reason: Option<Reason>,
    /// Bumped whenever a player is put in check, so their phone vibrates.
    pub buzz: BTreeMap<String, u32>,
    pub round: u32,
    pub labels: Labels,
    pub seen: Vec<Seen>,
    /// Shogi has no chance; the bots use it to vary their play.
    pub rng: Rng,
}

impl State {
    pub fn pos(&self) -> Pos { Pos::parse(&self.board, self.hands, self.turn) }
    fn seat(&self, pid: &str) -> Option<usize> { self.order.iter().position(|p| p == pid) }
    fn other(&self, pid: &str) -> String { self.order.iter().find(|p| *p != pid).cloned().unwrap_or_default() }
    fn end(&mut self, winner: Option<String>, reason: Reason) {
        self.phase = Phase::Over;
        self.winner = winner;
        self.reason = Some(reason);
    }
    fn reset(&mut self) {
        let start = Pos::start();
        self.phase = Phase::Play;
        self.board = START.to_string();
        self.hands = [[0; 7]; 2];
        self.turn = 0;
        self.moves.clear();
        self.last = None;
        self.winner = None;
        self.reason = None;
        self.seen = vec![Seen { key: start.key(), check: false, by: 2 }];
    }

    /// Sets up a position (for tests and puzzles): the history restarts there.
    pub fn set_position(&mut self, pos: &Pos) {
        self.board = pos.board_string();
        self.hands = pos.hands;
        self.turn = pos.side;
        self.seen = vec![Seen { key: pos.key(), check: false, by: 2 }];
    }

    fn apply(&mut self, pid: &str, m: Move) {
        let mut pos = self.pos();
        if !pos.legal().contains(&m) {
            return;
        }
        let me = pos.side;
        let piece = if m.is_drop() { letter(piece(m.drop, me)) } else { letter(pos.b[m.from as usize]) };
        let cap = pos.make(m);
        let check = pos.checked();
        let stuck = pos.legal().is_empty();
        let mv = Mv {
            side: me as u8,
            from: (!m.is_drop()).then_some(m.from),
            to: m.to,
            piece,
            promote: m.promo,
            captured: (cap != 0).then(|| letter(cap)),
            check,
        };
        self.board = pos.board_string();
        self.hands = pos.hands;
        self.turn = pos.side;
        self.moves.push(mv.clone());
        self.seq += 1;
        self.seen.push(Seen { key: pos.key(), check, by: me as u8 });
        let opp = self.other(pid);
        if check {
            *self.buzz.entry(opp.clone()).or_insert(0) += 1;
        }
        self.last = Some(Last { seq: self.seq, by: pid.into(), mv, mate: stuck && check });
        if stuck {
            self.end(Some(pid.into()), if check { Reason::Checkmate } else { Reason::Stuck });
            return;
        }
        if let Some(loser) = sennichite(&self.seen) {
            let winner = loser.map(|l| self.order[1 - l].clone());
            self.end(winner, if loser.is_some() { Reason::Perpetual } else { Reason::Repetition });
            return;
        }
        if pos.king_in_camp(0) && pos.king_in_camp(1) && !check {
            let pts = [pos.points(0), pos.points(1)];
            let winner = (0..2).find(|&s| pts[s] >= IMPASSE_POINTS && pts[1 - s] < IMPASSE_POINTS).map(|s| self.order[s].clone());
            self.end(winner, Reason::Impasse);
            return;
        }
        if self.moves.len() >= MOVE_LIMIT {
            self.end(None, Reason::Limit);
        }
    }
}

/// Fourfold repetition of the latest position: `Some(None)` for a draw,
/// `Some(Some(side))` when `side` gave check with every move since the
/// first of the four (perpetual check, that side loses), `None` otherwise.
pub fn sennichite(seen: &[Seen]) -> Option<Option<usize>> {
    let last = seen.last()?;
    let hits: Vec<usize> = seen.iter().enumerate().filter(|(_, s)| s.key == last.key).map(|(i, _)| i).collect();
    if hits.len() < 4 {
        return None;
    }
    let span = &seen[hits[0] + 1..];
    for side in 0..2u8 {
        let mine: Vec<&Seen> = span.iter().filter(|s| s.by == side).collect();
        if !mine.is_empty() && mine.iter().all(|s| s.check) {
            let other_all = span.iter().filter(|s| s.by == 1 - side).all(|s| s.check);
            if !other_all {
                return Some(Some(side as usize));
            }
        }
    }
    Some(None)
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Move a piece; `promote` is required where promotion is forced.
    Move {
        from: u8,
        to: u8,
        #[serde(default)]
        promote: bool,
    },
    /// Drop a piece from your hand (`piece` is its letter, e.g. "P").
    Drop { piece: String, to: u8 },
    Resign,
    Rematch,
    /// Kanji or Western piece labels, for every screen.
    Labels { style: Labels },
}

pub struct Shogi;

impl Game for Shogi {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().take(2).map(|p| p.pid.clone()).collect();
        let buzz = order.iter().map(|p| (p.clone(), 0)).collect();
        let mut s = State {
            phase: Phase::Play,
            order,
            board: String::new(),
            hands: [[0; 7]; 2],
            turn: 0,
            moves: vec![],
            last: None,
            seq: 0,
            winner: None,
            reason: None,
            buzz,
            round: 1,
            labels: Labels::Western,
            seen: vec![],
            rng: Rng::new(seed),
        };
        s.reset();
        s
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        let Some(seat) = state.seat(pid) else { return };
        if state.order.len() != 2 {
            return;
        }
        match (state.phase, a) {
            (_, Action::Labels { style }) => state.labels = style,
            (Phase::Play, Action::Move { from, to, promote }) => {
                if seat == state.turn && from < 81 && to < 81 {
                    state.apply(pid, Move::step(from, to, promote));
                }
            }
            (Phase::Play, Action::Drop { piece, to }) => {
                let mut cs = piece.chars();
                let (Some(c), None) = (cs.next(), cs.next()) else { return };
                let k = from_letter(c.to_ascii_uppercase());
                if seat == state.turn && to < 81 && (PAWN..=ROOK).contains(&k) {
                    state.apply(pid, Move::put(k, to));
                }
            }
            (Phase::Play, Action::Resign) => {
                let opp = state.other(pid);
                state.end(Some(opp), Reason::Resign);
            }
            (Phase::Over, Action::Rematch) => {
                state.order.reverse(); // swap colours: the other player takes Sente
                state.reset();
                state.round += 1;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Searches for a move or drop on its turn; otherwise waits. After the
    /// game it waits for the humans to ask for a rematch.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let seat = state.seat(pid)?;
        if state.phase != Phase::Play || state.order.len() != 2 || seat != state.turn {
            return None;
        }
        let pos = state.pos();
        let keys: Vec<u64> = state.seen.iter().map(|s| s.key).collect();
        let m = bot::choose(&pos, &keys, &mut state.rng)?;
        Some(if m.is_drop() {
            Action::Drop { piece: kind_letter(m.drop).to_string(), to: m.to }
        } else {
            Action::Move { from: m.from, to: m.to, promote: m.promo }
        })
    }

    fn public_view(state: &State) -> Public {
        let pos = state.pos();
        let check = state.phase == Phase::Play && pos.checked();
        let key = state.seen.last().map(|s| s.key);
        let repeats = state.seen.iter().filter(|s| Some(s.key) == key).count() as u32;
        let from = state.moves.len().saturating_sub(RECENT);
        Public {
            phase: state.phase,
            order: state.order.clone(),
            sente: state.order.first().cloned().unwrap_or_default(),
            gote: state.order.get(1).cloned().unwrap_or_default(),
            turn: state.order.get(state.turn).cloned().unwrap_or_default(),
            board: state.board.clone(),
            hands: [hand_string(&state.hands[0]), hand_string(&state.hands[1])],
            check: check || state.reason == Some(Reason::Checkmate),
            ply: state.moves.len(),
            recent: state.moves[from..].to_vec(),
            last: state.last.clone(),
            winner: state.winner.clone(),
            reason: state.reason,
            round: state.round,
            labels: state.labels,
            camp: [pos.king_in_camp(0), pos.king_in_camp(1)],
            points: [pos.points(0), pos.points(1)],
            repeats,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(seat) = state.seat(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = state.phase == Phase::Play && seat == state.turn;
        let mut moves: Vec<[u8; 3]> = vec![];
        let mut drops: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        if my_turn {
            for m in state.pos().legal() {
                if m.is_drop() {
                    drops.entry(kind_letter(m.drop).to_string()).or_default().push(m.to);
                    continue;
                }
                // 0: stays unpromoted, 1: may promote, 2: must promote.
                let mode = if m.promo { 2 } else { 0 };
                match moves.iter_mut().find(|x| x[0] == m.from && x[1] == m.to) {
                    Some(x) => x[2] = 1,
                    None => moves.push([m.from, m.to, mode]),
                }
            }
        }
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                opp: state.other(pid),
                side: if seat == 0 { "sente" } else { "gote" },
                my_turn,
                moves,
                drops,
                buzz: state.buzz.get(pid).copied().unwrap_or(0),
            }),
        }
    }
}

/// How many recent moves the views carry.
const RECENT: usize = 16;

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub sente: String,
    pub gote: String,
    pub turn: String,
    pub board: String,
    /// Pieces in hand, Sente's then Gote's, as upper-case letters.
    pub hands: [String; 2],
    /// The side to move is in check (or was checkmated).
    pub check: bool,
    /// Moves played so far.
    pub ply: usize,
    /// The last few moves, oldest first (move number `ply - len + 1` onwards).
    pub recent: Vec<Mv>,
    pub last: Option<Last>,
    pub winner: Option<String>,
    pub reason: Option<Reason>,
    pub round: u32,
    pub labels: Labels,
    /// Each king stands in its promotion zone.
    pub camp: [bool; 2],
    /// Impasse points, Sente's and Gote's.
    pub points: [u32; 2],
    /// How often the current position has occurred (4 ends the game).
    pub repeats: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub opp: String,
    pub side: &'static str,
    pub my_turn: bool,
    /// Board moves as [from, to, promotion]: 0 none, 1 optional, 2 forced.
    pub moves: Vec<[u8; 3]>,
    /// Legal drop squares per piece letter in hand.
    pub drops: BTreeMap<String, Vec<u8>>,
    pub buzz: u32,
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

export_game!(Shogi);

#[cfg(test)]
mod tests;
