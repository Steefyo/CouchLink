//! Chess. Two players; the main screen shows the board, the last move, captured
//! pieces and the move list. Each phone shows the board from its own side
//! with that player's legal moves. There is no hidden information.
//!
//! Full rules: castling, en passant, promotion to any piece, check,
//! checkmate and stalemate, and automatic draws by threefold repetition,
//! the fifty-move rule and insufficient material. Players can also resign,
//! or offer and accept a draw.

pub mod bot;
pub mod engine;

use couchlink_core::{export_game, Game, Player, Rng};
use engine::{is_black, kind, kind_from_letter, piece_char, Mv, Pos, KING};
use serde::{Deserialize, Serialize};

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
    Resignation,
    Stalemate,
    Fifty,
    Repetition,
    Material,
    Agreement,
}

impl Reason {
    fn text(self) -> &'static str {
        match self {
            Reason::Checkmate => "by checkmate",
            Reason::Resignation => "by resignation",
            Reason::Stalemate => "Draw by stalemate",
            Reason::Fifty => "Draw by the fifty-move rule",
            Reason::Repetition => "Draw by threefold repetition",
            Reason::Material => "Draw: insufficient material",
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
    pub from: u8,
    pub to: u8,
    /// FEN letter of the piece that moved, e.g. "N" or "p".
    pub piece: char,
    /// FEN letter of the piece taken, if any.
    pub captured: Option<char>,
    pub promo: Option<char>,
    pub san: String,
    pub check: bool,
    pub mate: bool,
    pub castle: bool,
    pub en_passant: bool,
    /// Where the rook went when castling, so the main screen can slide it too.
    pub rook: Option<[u8; 2]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    /// [White, Black].
    pub order: Vec<String>,
    pub pos: Pos,
    /// Repetition keys of every position since the game began.
    pub keys: Vec<String>,
    pub log: Vec<Rec>,
    pub draw_offer: Option<String>,
    pub result: Option<Outcome>,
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
        self.pos = Pos::start();
        self.keys = vec![self.pos.key()];
        self.log.clear();
        self.draw_offer = None;
        self.result = None;
        self.phase = Phase::Play;
    }
    fn finish(&mut self, winner: Option<String>, reason: Reason) {
        self.phase = Phase::Over;
        self.result = Some(Outcome { winner, reason });
        self.draw_offer = None;
    }
}

/// Why the game ended after the last move, if it did.
fn auto_end(pos: &Pos, keys: &[String]) -> Option<Reason> {
    if pos.legal().is_empty() {
        return Some(if pos.in_check() { Reason::Checkmate } else { Reason::Stalemate });
    }
    if pos.halfmove >= 100 {
        return Some(Reason::Fifty);
    }
    if let Some(now) = keys.last() {
        if keys.iter().filter(|k| *k == now).count() >= 3 {
            return Some(Reason::Repetition);
        }
    }
    if pos.insufficient_material() {
        return Some(Reason::Material);
    }
    None
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// `promo` is "q", "r", "b" or "n", required when a pawn reaches the last rank.
    Move { from: u8, to: u8, #[serde(default)] promo: Option<String> },
    Resign,
    /// Offers a draw, or accepts the opponent's standing offer.
    OfferDraw,
    AcceptDraw,
    /// Declines the opponent's offer, or withdraws your own.
    DeclineDraw,
    /// After the game: a new game with colours swapped.
    Rematch,
}

pub struct Chess;

impl Game for Chess {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let mut rng = Rng::new(seed);
        let mut order: Vec<String> = players.iter().take(2).map(|p| p.pid.clone()).collect();
        // A coin toss decides who plays White.
        if rng.chance(0.5) {
            order.reverse();
        }
        let pos = Pos::start();
        State {
            phase: Phase::Play,
            order,
            keys: vec![pos.key()],
            pos,
            log: vec![],
            draw_offer: None,
            result: None,
            seq: 0,
            round: 1,
            rng,
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.seated(pid) || state.order.len() < 2 {
            return;
        }
        match (state.phase, a) {
            (Phase::Play, Action::Move { from, to, promo }) => {
                if state.turn_pid() != pid || from > 63 || to > 63 {
                    return;
                }
                let promo = match promo.as_deref() {
                    None | Some("") => 0,
                    Some(p) => match kind_from_letter(p) {
                        Some(k) => k,
                        None => return,
                    },
                };
                let m = Mv { from, to, promo };
                let pos = &state.pos;
                if !pos.legal().contains(&m) {
                    return;
                }
                let san = pos.san(m);
                let captured = pos.captured(m);
                let castle = pos.is_castle(m);
                let rook = castle.then(|| if to > from { [to + 1, to - 1] } else { [to - 2, to + 1] });
                let mut rec = Rec {
                    by: pid.into(),
                    from,
                    to,
                    piece: piece_char(pos.b[from as usize]),
                    captured: (captured != 0).then(|| piece_char(captured)),
                    promo: (promo != 0).then(|| piece_char(promo | (pos.b[from as usize] & engine::BLACK))),
                    check: false,
                    mate: false,
                    castle,
                    en_passant: pos.is_en_passant(m),
                    rook,
                    san,
                };
                state.pos = pos.make(m);
                state.keys.push(state.pos.key());
                rec.check = state.pos.in_check();
                let end = auto_end(&state.pos, &state.keys);
                rec.mate = end == Some(Reason::Checkmate);
                state.log.push(rec);
                // Moving declines the opponent's standing offer.
                if state.draw_offer.as_deref().is_some_and(|o| o != pid) {
                    state.draw_offer = None;
                }
                match end {
                    Some(Reason::Checkmate) => state.finish(Some(pid.into()), Reason::Checkmate),
                    Some(r) => state.finish(None, r),
                    None => {}
                }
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
                state.order.reverse(); // swap colours
                state.reset_board();
                state.round += 1;
                state.seq += 1;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Declines draw offers, otherwise searches for a move on its turn.
    /// After the game it waits for the humans to ask for a rematch.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        if state.phase != Phase::Play || !state.seated(pid) || state.order.len() < 2 {
            return None;
        }
        if state.draw_offer.as_deref().is_some_and(|o| o != pid) {
            return Some(Action::DeclineDraw);
        }
        if state.turn_pid() != pid {
            return None;
        }
        let m = bot::choose(&state.pos, &state.keys, &mut state.rng)?;
        let promo = match m.promo {
            0 => None,
            k => Some(piece_char(k).to_ascii_lowercase().to_string()),
        };
        Some(Action::Move { from: m.from, to: m.to, promo })
    }

    fn public_view(state: &State) -> Public {
        let pos = &state.pos;
        let board: String = pos.b.iter().map(|&p| piece_char(p)).collect();
        let check = state.phase == Phase::Play && pos.in_check()
            || state.result.as_ref().is_some_and(|r| r.reason == Reason::Checkmate);
        let check_sq = if check { pos.king_square(pos.black).map(|s| s as u8) } else { None };
        let mut taken_by_white = String::new();
        let mut taken_by_black = String::new();
        for r in &state.log {
            if let Some(c) = r.captured {
                if c.is_ascii_lowercase() { taken_by_white.push(c) } else { taken_by_black.push(c) }
            }
        }
        let value = |c: char| match c.to_ascii_lowercase() {
            'p' => 1,
            'n' | 'b' => 3,
            'r' => 5,
            'q' => 9,
            _ => 0,
        };
        let material: i32 = pos
            .b
            .iter()
            .filter(|&&p| p != 0 && kind(p) != KING)
            .map(|&p| {
                let v = value(piece_char(p));
                if is_black(p) { -v } else { v }
            })
            .sum();
        sort_by_value(&mut taken_by_white);
        sort_by_value(&mut taken_by_black);
        Public {
            phase: state.phase,
            order: state.order.clone(),
            white: state.order.first().cloned().unwrap_or_default(),
            black: state.order.get(1).cloned().unwrap_or_default(),
            turn: state.turn_pid().into(),
            to_move: if pos.black { "black" } else { "white" },
            board,
            fen: pos.fen(),
            last: state.log.last().cloned(),
            moves: state.log.iter().map(|r| r.san.clone()).collect(),
            captured: Captured { white: taken_by_white, black: taken_by_black },
            material,
            check,
            check_sq,
            result: state.result.as_ref().map(|r| ResultView {
                winner: r.winner.clone(),
                reason: r.reason,
                text: r.reason.text(),
            }),
            draw_offer: state.draw_offer.clone(),
            halfmove: pos.halfmove,
            fullmove: pos.fullmove,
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
        let mut legal: Vec<Legal> = Vec::new();
        if my_turn {
            for m in state.pos.legal() {
                if !legal.iter().any(|l| l.from == m.from && l.to == m.to) {
                    legal.push(Legal { from: m.from, to: m.to, promo: m.promo != 0 });
                }
            }
        }
        Private {
            public,
            spectator: false,
            mine: Some(Mine { me: pid.into(), opp: state.other(pid), color, my_turn, legal }),
        }
    }
}

fn sort_by_value(s: &mut String) {
    let rank = |c: char| "qrbnp".find(c.to_ascii_lowercase()).unwrap_or(9);
    let mut v: Vec<char> = s.chars().collect();
    v.sort_by_key(|&c| rank(c));
    *s = v.into_iter().collect();
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct Captured {
    /// Pieces White has taken (lowercase letters), most valuable first.
    pub white: String,
    /// Pieces Black has taken (uppercase letters).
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
    pub turn: String,
    pub to_move: &'static str,
    /// 64 FEN letters, a1 first, '.' for empty.
    pub board: String,
    pub fen: String,
    pub last: Option<Rec>,
    /// Every move so far in algebraic notation.
    pub moves: Vec<String>,
    pub captured: Captured,
    /// Material balance, White minus Black, in pawns.
    pub material: i32,
    /// The side to move is in check (or was mated).
    pub check: bool,
    pub check_sq: Option<u8>,
    pub result: Option<ResultView>,
    pub draw_offer: Option<String>,
    pub halfmove: u32,
    pub fullmove: u32,
    pub round: u32,
    pub seq: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Legal {
    pub from: u8,
    pub to: u8,
    /// A pawn reaching the last rank: the phone asks which piece.
    pub promo: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub opp: String,
    pub color: &'static str,
    pub my_turn: bool,
    /// This player's legal moves (empty when it is not their turn).
    pub legal: Vec<Legal>,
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

export_game!(Chess);

#[cfg(test)]
mod tests;
