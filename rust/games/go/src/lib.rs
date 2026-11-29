//! Go (围棋) for two players. The main screen shows the board; each phone places its
//! own stones. Rules follow the original game: 9×9, 13×13 or 19×19, area
//! (Chinese) scoring with komi 7.5, simple ko, no suicide, two passes end
//! play and the players then mark dead groups (the computer guesses first)
//! and accept the count. Either player may resign.
//!
//! Points are numbered `y * size + x`, with y = 0 the top row.

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const EMPTY: u8 = 0;
pub const BLACK: u8 = 1;
pub const WHITE: u8 = 2;
pub const SIZES: [usize; 3] = [9, 13, 19];
pub const DEFAULT_SIZE: usize = 9;
/// Komi times two (7.5 points for White).
pub const KOMI_X2: i32 = 15;
/// Column letters; Go skips the letter I.
pub const COLS: &str = "ABCDEFGHJKLMNOPQRST";

/// Human name of a point, e.g. "D4" (row 1 is the bottom row).
pub fn point_name(p: usize, size: usize) -> String {
    let x = p % size;
    let y = p / size;
    format!("{}{}", COLS.as_bytes()[x] as char, size - y)
}

// ------------------------------------------------------------------ board

fn nbrs(p: usize, n: usize) -> ([usize; 4], usize) {
    let (x, y) = (p % n, p / n);
    let mut a = [0; 4];
    let mut k = 0;
    if x > 0 {
        a[k] = p - 1;
        k += 1;
    }
    if x + 1 < n {
        a[k] = p + 1;
        k += 1;
    }
    if y > 0 {
        a[k] = p - n;
        k += 1;
    }
    if y + 1 < n {
        a[k] = p + n;
        k += 1;
    }
    (a, k)
}

/// A position with scratch space for flood fills.
#[derive(Clone)]
struct Pos {
    n: usize,
    board: Vec<u8>,
    to_move: u8,
    ko: Option<usize>,
    passes: u32,
    mark: Vec<u32>,
    stamp: u32,
    stack: Vec<usize>,
}

impl Pos {
    fn new(n: usize, board: Vec<u8>, to_move: u8, ko: Option<usize>, passes: u32) -> Self {
        Pos { n, mark: vec![0; board.len()], board, to_move, ko, passes, stamp: 0, stack: Vec::new() }
    }

    fn next_stamp(&mut self) -> u32 {
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.mark.iter_mut().for_each(|m| *m = 0);
            self.stamp = 1;
        }
        self.stamp
    }

    /// Liberties of the group at `p`, counting up to `limit`.
    fn liberties(&mut self, p: usize, limit: usize) -> usize {
        let st = self.next_stamp();
        let color = self.board[p];
        let mut libs = 0;
        self.stack.clear();
        self.stack.push(p);
        self.mark[p] = st;
        while let Some(q) = self.stack.pop() {
            let (ns, k) = nbrs(q, self.n);
            for &x in &ns[..k] {
                if self.mark[x] == st {
                    continue;
                }
                let c = self.board[x];
                if c == EMPTY {
                    self.mark[x] = st;
                    libs += 1;
                    if libs >= limit {
                        return libs;
                    }
                } else if c == color {
                    self.mark[x] = st;
                    self.stack.push(x);
                }
            }
        }
        libs
    }

    fn remove_group(&mut self, p: usize, out: &mut Vec<usize>) {
        let color = self.board[p];
        self.stack.clear();
        self.stack.push(p);
        self.board[p] = EMPTY;
        while let Some(q) = self.stack.pop() {
            out.push(q);
            let (ns, k) = nbrs(q, self.n);
            for &x in &ns[..k] {
                if self.board[x] == color {
                    self.board[x] = EMPTY;
                    self.stack.push(x);
                }
            }
        }
    }

    /// Empty, not the ko point, and not suicide.
    fn is_legal(&mut self, p: usize) -> bool {
        if p >= self.board.len() || self.board[p] != EMPTY || self.ko == Some(p) {
            return false;
        }
        let me = self.to_move;
        let opp = 3 - me;
        let (ns, k) = nbrs(p, self.n);
        for &x in &ns[..k] {
            let c = self.board[x];
            if c == EMPTY {
                return true;
            }
            if c == opp && self.liberties(x, 2) == 1 {
                return true;
            }
            if c == me && self.liberties(x, 2) >= 2 {
                return true;
            }
        }
        false
    }

    /// Plays a stone; returns the captured points, or None if illegal.
    fn play(&mut self, p: usize) -> Option<Vec<usize>> {
        if !self.is_legal(p) {
            return None;
        }
        let me = self.to_move;
        let opp = 3 - me;
        self.board[p] = me;
        let (ns, k) = nbrs(p, self.n);
        let mut captured = Vec::new();
        let mut last_capture = 0;
        for &x in &ns[..k] {
            if self.board[x] == opp && self.liberties(x, 1) == 0 {
                self.remove_group(x, &mut captured);
                last_capture = x;
            }
        }
        let lone = ns[..k].iter().all(|&x| self.board[x] != me);
        self.ko = if captured.len() == 1 && lone && self.liberties(p, 2) == 1 { Some(last_capture) } else { None };
        self.passes = 0;
        self.to_move = opp;
        Some(captured)
    }

    fn pass(&mut self) {
        self.passes += 1;
        self.ko = None;
        self.to_move = 3 - self.to_move;
    }

    /// A point surrounded by `color` (used by the playouts, not by the rules).
    fn is_eye(&self, p: usize, color: u8) -> bool {
        if self.board[p] != EMPTY {
            return false;
        }
        let (ns, k) = nbrs(p, self.n);
        if ns[..k].iter().any(|&x| self.board[x] != color) {
            return false;
        }
        let (x, y) = ((p % self.n) as i32, (p / self.n) as i32);
        let s = self.n as i32;
        let mut enemy = 0;
        let mut off = false;
        for (dx, dy) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (x2, y2) = (x + dx, y + dy);
            if x2 < 0 || y2 < 0 || x2 >= s || y2 >= s {
                off = true;
            } else if self.board[(y2 * s + x2) as usize] == 3 - color {
                enemy += 1;
            }
        }
        if off { enemy == 0 } else { enemy <= 1 }
    }

    /// Random play until both pass, never filling its own eyes.
    fn playout(&mut self, rng: &mut Rng) {
        let n = self.board.len();
        let mut empties: Vec<usize> = (0..n).filter(|&p| self.board[p] == EMPTY).collect();
        let limit = n * 3;
        let mut steps = 0;
        while self.passes < 2 && steps < limit {
            steps += 1;
            let mut k = empties.len();
            let mut played = false;
            while k > 0 {
                let i = rng.below(k);
                let p = empties[i];
                if !self.is_eye(p, self.to_move) {
                    if let Some(cap) = self.play(p) {
                        if cap.is_empty() {
                            empties.swap_remove(i);
                        } else {
                            empties = (0..n).filter(|&q| self.board[q] == EMPTY).collect();
                        }
                        played = true;
                        break;
                    }
                }
                k -= 1;
                empties.swap(i, k);
            }
            if !played {
                self.pass();
            }
        }
    }
}

/// Owner of every point under area scoring once `dead` stones are lifted:
/// a stone owns its point; an empty region owns to a colour only if it
/// touches stones of that colour alone.
pub fn ownership(board: &[u8], n: usize, dead: Option<&[bool]>) -> Vec<u8> {
    let b: Vec<u8> = board
        .iter()
        .enumerate()
        .map(|(p, &c)| if dead.is_some_and(|d| d[p]) { EMPTY } else { c })
        .collect();
    let mut owner = b.clone();
    let mut seen = vec![false; b.len()];
    for start in 0..b.len() {
        if b[start] != EMPTY || seen[start] {
            continue;
        }
        let mut region = vec![start];
        seen[start] = true;
        let mut borders = 0u8;
        let mut i = 0;
        while i < region.len() {
            let (ns, k) = nbrs(region[i], n);
            for &x in &ns[..k] {
                if b[x] == EMPTY {
                    if !seen[x] {
                        seen[x] = true;
                        region.push(x);
                    }
                } else {
                    borders |= b[x];
                }
            }
            i += 1;
        }
        let who = if borders == BLACK || borders == WHITE { borders } else { EMPTY };
        for q in region {
            owner[q] = who;
        }
    }
    owner
}

/// The stones in the group at `p` (empty if `p` is empty).
pub fn group(board: &[u8], n: usize, p: usize) -> Vec<usize> {
    if p >= board.len() || board[p] == EMPTY {
        return vec![];
    }
    let c = board[p];
    let mut seen = vec![false; board.len()];
    let mut g = vec![p];
    seen[p] = true;
    let mut i = 0;
    while i < g.len() {
        let (ns, k) = nbrs(g[i], n);
        for &x in &ns[..k] {
            if board[x] == c && !seen[x] {
                seen[x] = true;
                g.push(x);
            }
        }
        i += 1;
    }
    g
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Score {
    pub black_stones: u32,
    pub black_territory: u32,
    pub white_stones: u32,
    pub white_territory: u32,
    pub komi: f64,
    /// Black's area.
    pub black: f64,
    /// White's area plus komi.
    pub white: f64,
}

pub fn score(board: &[u8], n: usize, dead: &[bool]) -> Score {
    let own = ownership(board, n, Some(dead));
    let mut s = Score {
        black_stones: 0, black_territory: 0, white_stones: 0, white_territory: 0,
        komi: KOMI_X2 as f64 / 2.0, black: 0.0, white: 0.0,
    };
    for p in 0..board.len() {
        let stone = board[p] != EMPTY && !dead[p];
        match (own[p], stone) {
            (BLACK, true) => s.black_stones += 1,
            (BLACK, false) => s.black_territory += 1,
            (WHITE, true) => s.white_stones += 1,
            (WHITE, false) => s.white_territory += 1,
            _ => {}
        }
    }
    s.black = (s.black_stones + s.black_territory) as f64;
    s.white = (s.white_stones + s.white_territory) as f64 + s.komi;
    s
}

/// Monte Carlo guess at which stones are dead, as the original does when
/// both players pass: a stone is dead if the other colour owns its point in
/// most random playouts.
fn guess_dead(state: &mut State) -> Vec<bool> {
    let n = state.size;
    let playouts: i32 = match n {
        9 => 300,
        13 => 160,
        _ => 100,
    };
    let base = Pos::new(n, state.board.clone(), state.to_move, None, 0);
    let mut black = vec![0i32; n * n];
    for _ in 0..playouts {
        let mut pos = base.clone();
        pos.playout(&mut state.rng);
        let own = ownership(&pos.board, n, None);
        for p in 0..n * n {
            black[p] += match own[p] {
                BLACK => 1,
                WHITE => -1,
                _ => 0,
            };
        }
    }
    (0..n * n)
        .map(|p| {
            let est = 100 + 100 * black[p] / playouts;
            match state.board[p] {
                BLACK => est < 70,
                WHITE => est > 130,
                _ => false,
            }
        })
        .collect()
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Choosing the board size and colours.
    Setup,
    Play,
    /// Both passed: marking dead groups.
    Scoring,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Play,
    Pass,
    Resign,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Last {
    pub seq: u32,
    pub kind: Kind,
    pub color: u8,
    pub by: String,
    pub p: Option<usize>,
    pub name: Option<String>,
    /// Stones this move captured.
    pub captured: Vec<usize>,
    pub num: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Outcome {
    pub winner: u8,
    pub winner_pid: String,
    /// "points" or "resignation".
    pub by: String,
    pub margin: f64,
    pub score: Option<Score>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    /// `order[0]` plays Black, `order[1]` plays White.
    pub order: Vec<String>,
    pub size: usize,
    pub board: Vec<u8>,
    pub to_move: u8,
    pub ko: Option<usize>,
    pub passes: u32,
    /// Stones captured by Black and by White.
    pub captures: [u32; 2],
    pub moves: u32,
    pub last: Option<Last>,
    pub seq: u32,
    /// Stones marked dead while scoring.
    pub dead: Vec<bool>,
    /// Bumped on every dead/alive toggle so screens can follow.
    pub mark_seq: u32,
    pub accepted: [bool; 2],
    pub result: Option<Outcome>,
    /// Bumped whenever a player loses stones, so their phone vibrates.
    pub buzz: [u32; 2],
    pub round: u32,
    pub rng: Rng,
    /// Seats the main screen plays (from setup). A bot only starts the game on its
    /// own when nobody at the table is a person.
    #[serde(default)]
    pub bots: Vec<String>,
}

impl State {
    fn color_of(&self, pid: &str) -> Option<u8> {
        self.order.iter().position(|p| p == pid).filter(|&i| i < 2).map(|i| i as u8 + 1)
    }
    fn pid_of(&self, color: u8) -> String {
        self.order.get(color as usize - 1).cloned().unwrap_or_default()
    }
    fn pos(&self) -> Pos {
        Pos::new(self.size, self.board.clone(), self.to_move, self.ko, self.passes)
    }
    fn reset_board(&mut self) {
        let n = self.size * self.size;
        self.board = vec![EMPTY; n];
        self.dead = vec![false; n];
        self.to_move = BLACK;
        self.ko = None;
        self.passes = 0;
        self.captures = [0, 0];
        self.moves = 0;
        self.last = None;
        self.accepted = [false, false];
        self.result = None;
    }
    pub fn legal_moves(&self) -> Vec<usize> {
        if self.phase != Phase::Play {
            return vec![];
        }
        let mut pos = self.pos();
        (0..self.board.len()).filter(|&p| pos.is_legal(p)).collect()
    }
    pub fn score(&self) -> Score {
        score(&self.board, self.size, &self.dead)
    }
    fn record(&mut self, kind: Kind, color: u8, p: Option<usize>, captured: Vec<usize>) {
        self.seq += 1;
        self.last = Some(Last {
            seq: self.seq,
            kind,
            color,
            by: self.pid_of(color),
            p,
            name: p.map(|p| point_name(p, self.size)),
            captured,
            num: self.moves,
        });
    }
    fn finish(&mut self, winner: u8, by: &str, margin: f64, score: Option<Score>) {
        self.phase = Phase::Over;
        self.result = Some(Outcome { winner, winner_pid: self.pid_of(winner), by: by.into(), margin, score });
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Setup: pick the board size.
    Size { size: usize },
    /// Setup: swap who plays Black.
    Swap,
    /// Setup: start playing.
    Start,
    Play { p: usize },
    Pass,
    Resign,
    /// Scoring: mark the group at `p` dead or alive.
    Toggle { p: usize },
    /// Scoring: agree with the count.
    Accept,
    /// Scoring: go back to playing.
    Resume,
    /// Over: back to setup, colours swapped.
    Rematch,
}

pub struct Go;

impl Game for Go {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().take(2).map(|p| p.pid.clone()).collect();
        let mut s = State {
            phase: Phase::Setup,
            order,
            size: DEFAULT_SIZE,
            board: vec![],
            to_move: BLACK,
            ko: None,
            passes: 0,
            captures: [0, 0],
            moves: 0,
            last: None,
            seq: 0,
            dead: vec![],
            mark_seq: 0,
            accepted: [false, false],
            result: None,
            buzz: [0, 0],
            round: 1,
            rng: Rng::new(seed),
            bots: players.iter().take(2).filter(|p| p.bot).map(|p| p.pid.clone()).collect(),
        };
        s.reset_board();
        s
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        let Some(me) = state.color_of(pid) else { return };
        if state.order.len() < 2 {
            return;
        }
        match (state.phase, a) {
            (Phase::Setup, Action::Size { size }) => {
                if SIZES.contains(&size) {
                    state.size = size;
                    state.reset_board();
                }
            }
            (Phase::Setup, Action::Swap) => state.order.swap(0, 1),
            (Phase::Setup, Action::Start) => {
                state.reset_board();
                state.phase = Phase::Play;
            }
            (Phase::Play, Action::Play { p }) => {
                if state.to_move != me {
                    return;
                }
                let mut pos = state.pos();
                let Some(captured) = pos.play(p) else { return };
                state.board = pos.board;
                state.ko = pos.ko;
                state.passes = 0;
                state.to_move = pos.to_move;
                state.moves += 1;
                if !captured.is_empty() {
                    state.captures[me as usize - 1] += captured.len() as u32;
                    state.buzz[2 - me as usize] += 1;
                }
                state.record(Kind::Play, me, Some(p), captured);
            }
            (Phase::Play, Action::Pass) => {
                if state.to_move != me {
                    return;
                }
                let mut pos = state.pos();
                pos.pass();
                state.ko = None;
                state.passes = pos.passes;
                state.to_move = pos.to_move;
                state.moves += 1;
                state.record(Kind::Pass, me, None, vec![]);
                if state.passes >= 2 {
                    state.phase = Phase::Scoring;
                    state.dead = guess_dead(state);
                    state.accepted = [false, false];
                    state.mark_seq += 1;
                }
            }
            (Phase::Play | Phase::Scoring, Action::Resign) => {
                let winner = 3 - me;
                state.record(Kind::Resign, me, None, vec![]);
                state.finish(winner, "resignation", 0.0, None);
            }
            (Phase::Scoring, Action::Toggle { p }) => {
                let g = group(&state.board, state.size, p);
                if g.is_empty() {
                    return;
                }
                let v = !state.dead[p];
                for q in g {
                    state.dead[q] = v;
                }
                state.accepted = [false, false];
                state.mark_seq += 1;
            }
            (Phase::Scoring, Action::Accept) => {
                state.accepted[me as usize - 1] = true;
                if state.accepted == [true, true] {
                    let s = state.score();
                    let winner = if s.black > s.white { BLACK } else { WHITE };
                    let margin = (s.black - s.white).abs();
                    state.finish(winner, "points", margin, Some(s));
                }
            }
            (Phase::Scoring, Action::Resume) => {
                // Take back the two passes: the player who passed first moves.
                state.phase = Phase::Play;
                state.passes = 0;
                state.dead = vec![false; state.board.len()];
                state.accepted = [false, false];
                state.mark_seq += 1;
            }
            (Phase::Over, Action::Rematch) => {
                state.order.swap(0, 1);
                state.phase = Phase::Setup;
                state.round += 1;
                state.reset_board();
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Starts a bots-only table on 9×9 (people choose the size and start
    /// themselves), plays [`bot_move`] on its turn, accepts the count, and
    /// leaves the rematch to the people.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let me = state.color_of(pid)?;
        if state.order.len() < 2 {
            return None;
        }
        match state.phase {
            Phase::Setup => {
                let all_bots = state.order.iter().all(|p| state.bots.contains(p));
                (all_bots && state.order[0] == pid).then_some(Action::Start)
            }
            Phase::Play if state.to_move == me => Some(match bot_move(state, me) {
                Some(p) => Action::Play { p },
                None => Action::Pass,
            }),
            Phase::Scoring if !state.accepted[me as usize - 1] => Some(Action::Accept),
            _ => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let counting = matches!(state.phase, Phase::Scoring | Phase::Over) && state.result.as_ref().is_none_or(|r| r.score.is_some());
        Public {
            phase: state.phase,
            order: state.order.clone(),
            black: state.pid_of(BLACK),
            white: state.pid_of(WHITE),
            size: state.size,
            board: state.board.clone(),
            to_move: state.to_move,
            turn: state.pid_of(state.to_move),
            ko: state.ko,
            passes: state.passes,
            captures: state.captures,
            moves: state.moves,
            komi: KOMI_X2 as f64 / 2.0,
            last: state.last.clone(),
            dead: if counting { state.dead.clone() } else { vec![] },
            owner: if counting { ownership(&state.board, state.size, Some(&state.dead)) } else { vec![] },
            score: if counting { Some(state.score()) } else { None },
            mark_seq: state.mark_seq,
            accepted: state.accepted,
            result: state.result.clone(),
            round: state.round,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(color) = state.color_of(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = state.phase == Phase::Play && state.to_move == color;
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                opp: state.pid_of(3 - color),
                color,
                my_turn,
                legal: if my_turn { state.legal_moves() } else { vec![] },
                buzz: state.buzz[color as usize - 1],
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub black: String,
    pub white: String,
    pub size: usize,
    /// 0 empty, 1 black, 2 white; index y * size + x.
    pub board: Vec<u8>,
    pub to_move: u8,
    pub turn: String,
    pub ko: Option<usize>,
    pub passes: u32,
    pub captures: [u32; 2],
    pub moves: u32,
    pub komi: f64,
    pub last: Option<Last>,
    /// While counting: stones marked dead, and who owns each point.
    pub dead: Vec<bool>,
    pub owner: Vec<u8>,
    pub score: Option<Score>,
    pub mark_seq: u32,
    pub accepted: [bool; 2],
    pub result: Option<Outcome>,
    pub round: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub opp: String,
    pub color: u8,
    pub my_turn: bool,
    /// Points this player may play on right now.
    pub legal: Vec<usize>,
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

// ------------------------------------------------------------------- bot

/// Empty regions: who owns each point (as in [`ownership`]) and how big the
/// region holding it is.
fn regions(board: &[u8], n: usize) -> (Vec<u8>, Vec<usize>) {
    let mut owner = board.to_vec();
    let mut size = vec![0; board.len()];
    let mut seen = vec![false; board.len()];
    for start in 0..board.len() {
        if board[start] != EMPTY || seen[start] {
            continue;
        }
        let mut region = vec![start];
        seen[start] = true;
        let mut borders = 0u8;
        let mut i = 0;
        while i < region.len() {
            let (ns, k) = nbrs(region[i], n);
            for &x in &ns[..k] {
                if board[x] == EMPTY {
                    if !seen[x] {
                        seen[x] = true;
                        region.push(x);
                    }
                } else {
                    borders |= board[x];
                }
            }
            i += 1;
        }
        let who = if borders == BLACK || borders == WHITE { borders } else { EMPTY };
        for &q in &region {
            owner[q] = who;
            size[q] = region.len();
        }
    }
    (owner, size)
}

/// Area count with komi, from `color`'s side, without lifting dead stones.
fn rough_lead(board: &[u8], n: usize, color: u8) -> f64 {
    let (owner, _) = regions(board, n);
    let black = owner.iter().filter(|&&o| o == BLACK).count() as f64;
    let white = owner.iter().filter(|&&o| o == WHITE).count() as f64 + KOMI_X2 as f64 / 2.0;
    if color == BLACK { black - white } else { white - black }
}

/// An opponent's empty region at least this big is worth invading.
const INVADE: usize = 20;
/// Moves scoring below this are pointless: the bot passes instead.
const POINTLESS: i32 = -100;

/// The bot's move for `me`, or None to pass. One-ply heuristics: never fill
/// its own eyes, capture, rescue groups in atari, avoid self-atari, play
/// near the last move on good lines, a little randomness; pointless moves
/// inside settled territory are skipped so games end.
pub fn bot_move(state: &mut State, me: u8) -> Option<usize> {
    let n = state.size;
    let opp = 3 - me;
    // Ahead after the opponent passed: pass too and count.
    let opp_passed = state.passes == 1 && state.last.as_ref().is_some_and(|l| l.kind == Kind::Pass && l.color == opp);
    if opp_passed && rough_lead(&state.board, n, me) > 0.0 {
        return None;
    }
    // A safety net against endless games.
    if state.moves as usize > n * n * 3 {
        return None;
    }
    let (owner, rsize) = regions(&state.board, n);
    let last = state.last.as_ref().and_then(|l| l.p);
    let stones = state.board.iter().filter(|&&c| c != EMPTY).count();
    let mut pos = state.pos();
    let mut best: Option<(i32, usize)> = None;
    for p in 0..n * n {
        if !pos.is_legal(p) || pos.is_eye(p, me) {
            continue;
        }
        let (ns, k) = nbrs(p, n);
        // My groups next to p that are in atari now.
        let mut rescue = 0usize;
        let mut counted: Vec<usize> = Vec::new();
        for &x in &ns[..k] {
            if pos.board[x] == me && !counted.contains(&x) && pos.liberties(x, 2) == 1 {
                let g = group(&pos.board, n, x);
                rescue += g.len();
                counted.extend(g);
            }
        }
        let mut after = pos.clone();
        let Some(cap) = after.play(p) else { continue };
        let libs = after.liberties(p, 4);
        let mut score: i32 = 120 * cap.len().min(10) as i32;
        if rescue > 0 {
            if libs >= 3 {
                score += 100 + 30 * rescue.min(10) as i32;
            } else if libs == 2 {
                score += 40 + 10 * rescue.min(10) as i32;
            }
        }
        if libs == 1 && cap.is_empty() {
            score -= 300; // self-atari
        } else if libs == 2 && cap.is_empty() {
            score -= 8;
        }
        // Ataris on the opponent, when not itself short of liberties.
        if libs >= 2 {
            for &x in &ns[..k] {
                if after.board[x] == opp && after.liberties(x, 2) == 1 {
                    score += 25;
                }
            }
        }
        // Settled territory: nothing to gain there.
        let urgent = !cap.is_empty() || rescue > 0;
        if !urgent {
            if owner[p] == me {
                score -= 1000;
            } else if owner[p] == opp {
                score -= if rsize[p] >= INVADE { 30 } else { 1000 };
            }
            // Filling a point whose neighbours are all mine is slack.
            if ns[..k].iter().all(|&x| pos.board[x] == me) {
                score -= 40;
            }
        }
        // Near the last move.
        let (x, y) = ((p % n) as i32, (p / n) as i32);
        if let Some(l) = last {
            let d = (x - (l % n) as i32).abs().max((y - (l / n) as i32).abs());
            if d <= 2 {
                score += 14 - 4 * d;
            }
        }
        // Lines: the edge is poor, the third and fourth lines are good early.
        let line = x.min(y).min(n as i32 - 1 - x).min(n as i32 - 1 - y);
        let early = stones < n * n / 4;
        score += match (line, early) {
            (0, _) => -15,
            (1, true) => -6,
            (2 | 3, true) => 8,
            (_, true) => 4,
            (2 | 3, false) => 2,
            _ => 0,
        };
        score += state.rng.below(12) as i32;
        if best.is_none_or(|(b, _)| score > b) {
            best = Some((score, p));
        }
    }
    best.filter(|&(s, _)| s > POINTLESS).map(|(_, p)| p)
}

export_game!(Go);

#[cfg(test)]
mod tests {
    use super::*;
    use couchlink_core::{json_action, json_private_view, json_public_view, json_setup, players};
    use serde_json::{json, Value};

    fn act(s: &mut State, pid: &str, a: Value) {
        Go::action(s, pid, serde_json::from_value(a).unwrap());
    }

    fn started(size: usize) -> State {
        let mut s = Go::setup(&players(2), 7);
        act(&mut s, "a", json!({"type": "size", "size": size}));
        act(&mut s, "a", json!({"type": "start"}));
        s
    }

    /// Point from x, y.
    fn pt(s: &State, x: usize, y: usize) -> usize {
        y * s.size + x
    }

    /// Plays alternately from the side to move, passing nothing.
    fn play_seq(s: &mut State, moves: &[(usize, usize)]) {
        for &(x, y) in moves {
            let pid = s.pid_of(s.to_move);
            let p = pt(s, x, y);
            let before = s.moves;
            act(s, &pid, json!({"type": "play", "p": p}));
            assert_eq!(s.moves, before + 1, "move {x},{y} should be legal");
        }
    }

    /// Sets up a board directly from rows of '.', 'X' (black), 'O' (white).
    fn board_from(rows: &[&str], to_move: u8) -> State {
        let mut s = started(rows.len());
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                s.board[y * s.size + x] = match ch {
                    'X' => BLACK,
                    'O' => WHITE,
                    _ => EMPTY,
                };
            }
        }
        s.to_move = to_move;
        s
    }

    #[test]
    fn setup_defaults_to_9x9_and_waits() {
        let s = Go::setup(&players(2), 1);
        assert_eq!(s.phase, Phase::Setup);
        assert_eq!(s.size, 9);
        assert_eq!(s.board.len(), 81);
        assert_eq!(s.order, vec!["a", "b"]);
        assert_eq!(s.pid_of(BLACK), "a");
    }

    #[test]
    fn setup_size_and_swap() {
        let mut s = Go::setup(&players(2), 1);
        act(&mut s, "b", json!({"type": "size", "size": 19}));
        assert_eq!(s.board.len(), 361);
        act(&mut s, "a", json!({"type": "size", "size": 10}));
        assert_eq!(s.size, 19, "unsupported size ignored");
        act(&mut s, "b", json!({"type": "swap"}));
        assert_eq!(s.pid_of(BLACK), "b");
        act(&mut s, "zz", json!({"type": "start"}));
        assert_eq!(s.phase, Phase::Setup, "spectators cannot start");
        act(&mut s, "a", json!({"type": "play", "p": 0}));
        assert_eq!(s.moves, 0, "no moves before start");
        act(&mut s, "a", json!({"type": "start"}));
        assert_eq!(s.phase, Phase::Play);
        assert_eq!(s.to_move, BLACK);
        act(&mut s, "a", json!({"type": "size", "size": 9}));
        assert_eq!(s.size, 19, "size is fixed once playing");
    }

    #[test]
    fn turn_order_and_occupied_points() {
        let mut s = started(9);
        act(&mut s, "b", json!({"type": "play", "p": 40}));
        assert_eq!(s.board[40], EMPTY, "white cannot move first");
        act(&mut s, "a", json!({"type": "play", "p": 40}));
        assert_eq!(s.board[40], BLACK);
        assert_eq!(s.to_move, WHITE);
        act(&mut s, "a", json!({"type": "play", "p": 41}));
        assert_eq!(s.board[41], EMPTY, "black cannot move twice");
        act(&mut s, "b", json!({"type": "play", "p": 40}));
        assert_eq!(s.board[40], BLACK, "occupied point");
        assert_eq!(s.to_move, WHITE);
        act(&mut s, "b", json!({"type": "play", "p": 81}));
        assert_eq!(s.to_move, WHITE, "off the board");
        act(&mut s, "b", json!({"type": "play", "p": 41}));
        assert_eq!(s.board[41], WHITE);
        assert_eq!(s.last.as_ref().unwrap().name.as_deref(), Some("F5"));
    }

    #[test]
    fn point_names_skip_i() {
        assert_eq!(point_name(0, 9), "A9");
        assert_eq!(point_name(80, 9), "J1");
        assert_eq!(point_name(360, 19), "T1");
        assert_eq!(point_name(3 * 19 + 3, 19), "D16");
    }

    #[test]
    fn single_stone_capture_counts_and_buzzes() {
        // White stone at B2 surrounded on three sides; black plays the fourth.
        let mut s = board_from(
            &[".........", ".X.......", "XO.......", ".X.......", ".........", ".........", ".........", ".........", "........."],
            BLACK,
        );
        let p = pt(&s, 2, 2);
        act(&mut s, "a", json!({"type": "play", "p": p}));
        assert_eq!(s.board[pt(&s, 1, 2)], EMPTY);
        assert_eq!(s.captures, [1, 0]);
        assert_eq!(s.buzz, [0, 1], "white's phone buzzes");
        assert_eq!(s.last.as_ref().unwrap().captured, vec![pt(&s, 1, 2)]);
    }

    #[test]
    fn group_capture_in_the_corner() {
        let mut s = board_from(
            &["OOX......", "XXX......", ".........", ".........", ".........", ".........", ".........", ".........", "........."],
            BLACK,
        );
        // White A9-B9 has no liberties already except none; place white in atari first.
        s.board[2] = EMPTY; // C9 open: white has one liberty
        act(&mut s, "a", json!({"type": "play", "p": 2}));
        assert_eq!(s.board[0], EMPTY);
        assert_eq!(s.board[1], EMPTY);
        assert_eq!(s.captures[0], 2);
        assert_eq!(s.buzz[1], 1);
    }

    #[test]
    fn suicide_is_illegal_but_capturing_is_not() {
        // A1 corner: black stones at A2 and B1; white playing A1 is suicide.
        let mut s = board_from(
            &[".........", ".........", ".........", ".........", ".........", ".........", ".........", "X........", ".X......."],
            WHITE,
        );
        let a1 = pt(&s, 0, 8);
        act(&mut s, "b", json!({"type": "play", "p": a1}));
        assert_eq!(s.board[a1], EMPTY, "suicide rejected");
        assert_eq!(s.to_move, WHITE);
        assert!(!s.legal_moves().contains(&a1));
        // Multi-stone suicide: white group with one liberty filling it.
        let s = board_from(
            &["O.X......", "XXX......", ".........", ".........", ".........", ".........", ".........", ".........", "........."],
            WHITE,
        );
        assert!(!s.legal_moves().contains(&1));
        // But a move that captures is legal even without liberties of its own.
        let mut s = board_from(
            &["O.XO.....", "XXO......", ".........", ".........", ".........", ".........", ".........", ".........", "........."],
            WHITE,
        );
        assert!(s.legal_moves().contains(&1));
        act(&mut s, "b", json!({"type": "play", "p": 1}));
        assert_eq!(s.board[2], EMPTY, "black C9 captured");
        assert_eq!(s.board[1], WHITE);
        assert_eq!(s.captures, [0, 1]);
    }

    #[test]
    fn simple_ko_forbids_immediate_recapture() {
        let mut s = board_from(
            &[".XO......", "X.XO.....", ".XO......", ".........", ".........", ".........", ".........", ".........", "........."],
            WHITE,
        );
        // White plays B8 capturing nothing? set it so B8 captures C8.
        // Layout: black at B9, A8, C8, B7; white at C9, D8, C7.
        // White plays B8 (inside black's mouth) capturing C8 -> ko.
        let b8 = pt(&s, 1, 1);
        let c8 = pt(&s, 2, 1);
        act(&mut s, "b", json!({"type": "play", "p": b8}));
        assert_eq!(s.board[c8], EMPTY, "white captured C8");
        assert_eq!(s.ko, Some(c8));
        assert!(!s.legal_moves().contains(&c8));
        act(&mut s, "a", json!({"type": "play", "p": c8}));
        assert_eq!(s.board[c8], EMPTY, "immediate recapture rejected");
        assert_eq!(s.to_move, BLACK);
        // A ko threat elsewhere, an answer, then the recapture is fine.
        play_seq(&mut s, &[(8, 8), (8, 7)]);
        act(&mut s, "a", json!({"type": "play", "p": c8}));
        assert_eq!(s.board[c8], BLACK);
        assert_eq!(s.board[b8], EMPTY);
        assert_eq!(s.ko, Some(b8));
    }

    #[test]
    fn a_pass_clears_ko() {
        let mut s = board_from(
            &[".XO......", "X.XO.....", ".XO......", ".........", ".........", ".........", ".........", ".........", "........."],
            WHITE,
        );
        let b8 = pt(&s, 1, 1);
        act(&mut s, "b", json!({"type": "play", "p": b8}));
        assert!(s.ko.is_some());
        act(&mut s, "a", json!({"type": "pass"}));
        assert_eq!(s.ko, None);
        assert_eq!(s.passes, 1);
        act(&mut s, "b", json!({"type": "play", "p": 80}));
        assert_eq!(s.passes, 0, "a stone resets the pass count");
    }

    #[test]
    fn two_passes_start_scoring_then_accept() {
        let mut s = started(9);
        act(&mut s, "a", json!({"type": "pass"}));
        assert_eq!(s.phase, Phase::Play);
        act(&mut s, "a", json!({"type": "pass"}));
        assert_eq!(s.passes, 1, "out-of-turn pass ignored");
        act(&mut s, "b", json!({"type": "pass"}));
        assert_eq!(s.phase, Phase::Scoring);
        act(&mut s, "a", json!({"type": "accept"}));
        assert_eq!(s.phase, Phase::Scoring);
        act(&mut s, "b", json!({"type": "accept"}));
        assert_eq!(s.phase, Phase::Over);
        let r = s.result.as_ref().unwrap();
        assert_eq!(r.winner, WHITE, "empty board: komi wins");
        assert_eq!(r.margin, 7.5);
        assert_eq!(r.winner_pid, "b");
    }

    #[test]
    fn area_scoring_with_komi() {
        // Black owns columns A-E (5×9 = 45), white F-J minus a wall: a split board.
        let rows: Vec<String> = (0..9).map(|_| "....XO...".to_string()).collect();
        let refs: Vec<&str> = rows.iter().map(|r| r.as_str()).collect();
        let s = board_from(&refs, BLACK);
        let sc = s.score();
        assert_eq!(sc.black_stones, 9);
        assert_eq!(sc.black_territory, 36);
        assert_eq!(sc.white_stones, 9);
        assert_eq!(sc.white_territory, 27);
        assert_eq!(sc.black, 45.0);
        assert_eq!(sc.white, 36.0 + 7.5);
    }

    #[test]
    fn neutral_points_belong_to_nobody() {
        let s = board_from(
            &["X.O......", ".........", ".........", ".........", ".........", ".........", ".........", ".........", "........."],
            BLACK,
        );
        let own = ownership(&s.board, 9, None);
        assert_eq!(own[1], EMPTY);
        assert_eq!(s.score().black, 1.0);
    }

    #[test]
    fn dead_stones_count_for_the_other_side() {
        // A lone white stone inside a black-walled area.
        let mut rows: Vec<String> = (0..9).map(|_| "....XO...".to_string()).collect();
        rows[4] = ".O..XO...".to_string();
        let refs: Vec<&str> = rows.iter().map(|r| r.as_str()).collect();
        let mut s = board_from(&refs, BLACK);
        s.phase = Phase::Scoring;
        s.dead = vec![false; 81];
        let before = s.score();
        assert_eq!(before.black_territory, 0, "a white stone spoils black's area");
        let p = pt(&s, 1, 4);
        act(&mut s, "a", json!({"type": "toggle", "p": p}));
        assert!(s.dead[p]);
        let after = s.score();
        assert_eq!(after.black_territory, 36);
        assert_eq!(after.white_stones, 9);
        // Toggling clears agreement, toggling again revives.
        act(&mut s, "b", json!({"type": "accept"}));
        act(&mut s, "b", json!({"type": "toggle", "p": p}));
        assert!(!s.dead[p]);
        assert_eq!(s.accepted, [false, false]);
        act(&mut s, "a", json!({"type": "toggle", "p": 3}));
        assert!(!s.dead.iter().any(|&d| d), "toggling an empty point does nothing");
    }

    #[test]
    fn toggle_marks_the_whole_group() {
        let mut s = board_from(
            &["OO.......", "O........", ".........", ".........", ".........", ".........", ".........", ".........", "........."],
            BLACK,
        );
        s.phase = Phase::Scoring;
        act(&mut s, "a", json!({"type": "toggle", "p": 9}));
        assert!(s.dead[0] && s.dead[1] && s.dead[9]);
    }

    #[test]
    fn computer_guesses_dead_stones() {
        // Black owns a big area containing one hopeless white stone.
        let rows: Vec<String> = vec![
            "....XO...", "....XO...", "....XO...", ".X..XO...", "XO..XO...", ".X..XO...", "....XO...", "....XO...", "....XO...",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        let refs: Vec<&str> = rows.iter().map(|r| r.as_str()).collect();
        let mut s = board_from(&refs, BLACK);
        act(&mut s, "a", json!({"type": "pass"}));
        act(&mut s, "b", json!({"type": "pass"}));
        assert_eq!(s.phase, Phase::Scoring);
        assert!(s.dead[pt(&s, 1, 4)], "lone white stone guessed dead");
        assert!(!s.dead[pt(&s, 4, 0)], "black wall alive");
        assert!(!s.dead[pt(&s, 6, 0)], "white wall alive");
    }

    #[test]
    fn resume_takes_back_the_passes() {
        let mut s = started(9);
        play_seq(&mut s, &[(4, 4)]);
        act(&mut s, "b", json!({"type": "pass"}));
        act(&mut s, "a", json!({"type": "pass"}));
        assert_eq!(s.phase, Phase::Scoring);
        act(&mut s, "a", json!({"type": "resume"}));
        assert_eq!(s.phase, Phase::Play);
        assert_eq!(s.passes, 0);
        assert_eq!(s.to_move, WHITE, "the player who passed first moves");
        assert!(!s.dead.iter().any(|&d| d));
    }

    #[test]
    fn resign_ends_the_game() {
        let mut s = started(13);
        play_seq(&mut s, &[(3, 3), (9, 9)]);
        act(&mut s, "zz", json!({"type": "resign"}));
        assert_eq!(s.phase, Phase::Play);
        act(&mut s, "a", json!({"type": "resign"}));
        assert_eq!(s.phase, Phase::Over);
        let r = s.result.as_ref().unwrap();
        assert_eq!(r.winner, WHITE);
        assert_eq!(r.by, "resignation");
        act(&mut s, "a", json!({"type": "play", "p": 0}));
        assert_eq!(s.board[0], EMPTY, "no moves after the end");
    }

    #[test]
    fn rematch_swaps_colours_and_keeps_size() {
        let mut s = started(13);
        act(&mut s, "b", json!({"type": "rematch"}));
        assert_eq!(s.phase, Phase::Play, "rematch only once over");
        act(&mut s, "b", json!({"type": "resign"}));
        act(&mut s, "b", json!({"type": "rematch"}));
        assert_eq!(s.phase, Phase::Setup);
        assert_eq!(s.size, 13);
        assert_eq!(s.pid_of(BLACK), "b");
        assert_eq!(s.round, 2);
        assert!(s.board.iter().all(|&c| c == EMPTY));
        assert!(s.result.is_none());
    }

    #[test]
    fn full_random_game_on_9x9() {
        // Both sides play random legal non-eye moves until passing, then count.
        let mut s = started(9);
        let mut rng = Rng::new(99);
        let mut total_caps = 0;
        for _ in 0..400 {
            if s.phase != Phase::Play {
                break;
            }
            let pid = s.pid_of(s.to_move);
            let pos = s.pos();
            let legal: Vec<usize> = s.legal_moves().into_iter().filter(|&p| !pos.is_eye(p, s.to_move)).collect();
            if legal.is_empty() {
                act(&mut s, &pid, json!({"type": "pass"}));
            } else {
                let p = legal[rng.below(legal.len())];
                act(&mut s, &pid, json!({"type": "play", "p": p}));
                total_caps += s.last.as_ref().unwrap().captured.len();
            }
            // Stone count invariant.
            let stones = s.board.iter().filter(|&&c| c != EMPTY).count() as u32;
            assert!(stones <= 81);
        }
        assert_eq!(s.phase, Phase::Scoring, "random game ends in two passes");
        assert_eq!((s.captures[0] + s.captures[1]) as usize, total_caps);
        act(&mut s, "a", json!({"type": "accept"}));
        act(&mut s, "b", json!({"type": "accept"}));
        assert_eq!(s.phase, Phase::Over);
        let r = s.result.clone().unwrap();
        let sc = r.score.unwrap();
        assert!(sc.black + sc.white - 7.5 <= 81.0);
        assert_eq!(r.margin, (sc.black - sc.white).abs());
        assert_ne!(r.margin, 0.0, "half-point komi: no draws");
    }

    #[test]
    fn counting_a_19x19_game() {
        let mut s = started(19);
        let mut rng = Rng::new(5);
        for _ in 0..120 {
            let pid = s.pid_of(s.to_move);
            let legal = s.legal_moves();
            let p = legal[rng.below(legal.len())];
            act(&mut s, &pid, json!({"type": "play", "p": p}));
        }
        let pid = s.pid_of(s.to_move);
        act(&mut s, &pid, json!({"type": "pass"}));
        let pid = s.pid_of(s.to_move);
        act(&mut s, &pid, json!({"type": "pass"}));
        assert_eq!(s.phase, Phase::Scoring);
        assert_eq!(s.dead.len(), 361);
        let v = serde_json::to_value(Go::public_view(&s)).unwrap();
        assert_eq!(v["owner"].as_array().unwrap().len(), 361);
        assert!(v["score"]["black"].as_f64().unwrap() >= 0.0);
        assert!(s.dead.iter().enumerate().all(|(p, &d)| !d || s.board[p] != EMPTY), "only stones are dead");
    }

    #[test]
    fn private_view_lists_legal_moves_on_your_turn_only() {
        let mut s = started(9);
        let v = serde_json::to_value(Go::private_view(&s, "a")).unwrap();
        assert_eq!(v["color"], 1);
        assert_eq!(v["my_turn"], true);
        assert_eq!(v["legal"].as_array().unwrap().len(), 81);
        let w = serde_json::to_value(Go::private_view(&s, "b")).unwrap();
        assert_eq!(w["my_turn"], false);
        assert_eq!(w["legal"].as_array().unwrap().len(), 0);
        play_seq(&mut s, &[(4, 4)]);
        let w = serde_json::to_value(Go::private_view(&s, "b")).unwrap();
        assert_eq!(w["legal"].as_array().unwrap().len(), 80);
        let spect = serde_json::to_value(Go::private_view(&s, "zz")).unwrap();
        assert_eq!(spect["spectator"], true);
        assert!(spect.get("legal").is_none());
    }

    #[test]
    fn public_view_holds_no_hidden_state() {
        let mut s = started(9);
        play_seq(&mut s, &[(2, 2), (6, 6)]);
        let v = serde_json::to_value(Go::public_view(&s)).unwrap();
        let text = v.to_string();
        assert!(v.get("rng").is_none());
        assert!(!text.contains("\"rng\""));
        assert!(!text.contains("\"buzz\""));
        assert!(!text.contains("\"legal\""));
        assert_eq!(v["board"].as_array().unwrap().len(), 81);
        assert!(v["score"].is_null(), "no count while playing");
        // Phones get the same table.
        let a = serde_json::to_value(Go::private_view(&s, "a")).unwrap();
        assert_eq!(a["board"], v["board"]);
    }

    #[test]
    fn json_bridge_round_trip() {
        let st = json_setup::<Go>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"}]"#, 9).unwrap();
        let st = json_action::<Go>(&st, "a", r#"{"type":"size","size":13}"#).unwrap();
        let st = json_action::<Go>(&st, "b", r#"{"type":"start"}"#).unwrap();
        let st = json_action::<Go>(&st, "a", r#"{"type":"play","p":84}"#).unwrap();
        assert!(json_action::<Go>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
        let pv: Value = serde_json::from_str(&json_public_view::<Go>(&st).unwrap()).unwrap();
        assert_eq!(pv["size"], 13);
        assert_eq!(pv["board"][84], 1);
        assert_eq!(pv["turn"], "b");
        assert_eq!(pv["last"]["name"], "G7");
        let me: Value = serde_json::from_str(&json_private_view::<Go>(&st, "b").unwrap()).unwrap();
        assert_eq!(me["my_turn"], true);
        assert_eq!(me["legal"].as_array().unwrap().len(), 168);
        let back: State = serde_json::from_str(&st).unwrap();
        assert_eq!(serde_json::to_string(&back).unwrap(), st);
    }

    // ---------------------------------------------------------------- bots

    fn bot_table() -> Vec<Player> {
        let mut ps = players(2);
        for p in &mut ps {
            p.bot = true;
        }
        ps
    }

    /// Plays bots until nobody acts, checking every bot action changes something.
    fn checked_playout(s: &mut State, max: usize) -> usize {
        let pids = s.order.clone();
        let mut steps = 0;
        loop {
            let mut acted = false;
            for pid in &pids {
                if let Some(a) = Go::bot(s, pid) {
                    let before = serde_json::to_string(&*s).unwrap();
                    Go::action(s, pid, a);
                    assert_ne!(serde_json::to_string(&*s).unwrap(), before, "bot {pid} stalled");
                    steps += 1;
                    acted = true;
                }
            }
            if !acted || steps >= max {
                return steps;
            }
        }
    }

    #[test]
    fn bots_play_whole_games() {
        for size in [9, 13] {
            for seed in 0..4 {
                let mut s = Go::setup(&bot_table(), seed);
                if size != 9 {
                    act(&mut s, "a", json!({"type": "size", "size": size}));
                }
                let mut other = s.clone();
                let steps = checked_playout(&mut s, 5000);
                assert_eq!(s.phase, Phase::Over, "size {size} seed {seed}");
                assert_eq!(s.result.as_ref().unwrap().by, "points");
                assert!(s.moves as usize <= size * size * 2, "size {size} seed {seed}: {} moves", s.moves);
                assert!(steps < 5000);
                let pids = other.order.clone();
                couchlink_core::bot_playout::<Go>(&mut other, &pids, 5000);
                assert_eq!(other.phase, Phase::Over);
            }
        }
    }

    #[test]
    fn a_bot_game_on_19x19_ends() {
        let mut s = Go::setup(&bot_table(), 3);
        act(&mut s, "b", json!({"type": "size", "size": 19}));
        checked_playout(&mut s, 5000);
        assert_eq!(s.phase, Phase::Over);
    }

    #[test]
    fn bot_waits_for_its_turn() {
        // With a person at the table, the person picks the size and starts.
        let mut s = Go::setup(&players(2), 1);
        assert!(Go::bot(&mut s, "a").is_none());
        assert!(Go::bot(&mut s, "b").is_none());
        act(&mut s, "a", json!({"type": "start"}));
        let json = serde_json::to_string(&s).unwrap();
        assert!(couchlink_core::json_bot_step::<Go>(&json, "b").unwrap().is_none(), "White waits");
        assert!(Go::bot(&mut s, "zz").is_none(), "spectators never act");
        assert!(matches!(Go::bot(&mut s, "a"), Some(Action::Play { .. })));
        // Counting: the bot accepts, once.
        act(&mut s, "a", json!({"type": "pass"}));
        act(&mut s, "b", json!({"type": "pass"}));
        assert!(matches!(Go::bot(&mut s, "b"), Some(Action::Accept)));
        act(&mut s, "b", json!({"type": "accept"}));
        assert!(Go::bot(&mut s, "b").is_none());
        act(&mut s, "a", json!({"type": "accept"}));
        assert_eq!(s.phase, Phase::Over);
        assert!(Go::bot(&mut s, "a").is_none() && Go::bot(&mut s, "b").is_none(), "people pick the rematch");
    }

    #[test]
    fn bot_captures_a_stone_in_atari() {
        for seed in 0..10 {
            let mut s = board_from(
                &[".........", ".........", ".........", "....X....", "...XO....", "....X....", ".........", ".........", "........."],
                BLACK,
            );
            s.rng = Rng::new(seed);
            let want = pt(&s, 5, 4);
            assert_eq!(bot_move(&mut s, BLACK), Some(want));
        }
    }

    #[test]
    fn bot_saves_its_group_in_atari() {
        for seed in 0..10 {
            let mut s = board_from(
                &[".........", ".........", ".........", "....O....", "...OXO...", ".........", ".........", ".........", "........."],
                BLACK,
            );
            s.rng = Rng::new(seed);
            let want = pt(&s, 4, 5);
            assert_eq!(bot_move(&mut s, BLACK), Some(want), "seed {seed}");
        }
    }

    #[test]
    fn bot_avoids_self_atari_and_eyes_and_passes_when_done() {
        // Black owns the whole board with two eyes: nothing left to do.
        let mut rows = vec!["XXXXXXXXX".to_string(); 9];
        rows[1] = "X.XXXXXXX".into();
        rows[7] = "XXXXXXX.X".into();
        let r: Vec<&str> = rows.iter().map(|x| x.as_str()).collect();
        let mut s = board_from(&r, BLACK);
        assert_eq!(bot_move(&mut s, BLACK), None, "never fills its own eyes");
        s.to_move = WHITE;
        assert_eq!(bot_move(&mut s, WHITE), None, "no legal move for White");
        // E5 would be a stone in atari, with nothing captured.
        let mut s = board_from(
            &[".........", ".........", ".........", "....O....", "...O.O...", ".........", ".........", ".........", "........."],
            BLACK,
        );
        for seed in 0..10 {
            s.rng = Rng::new(seed);
            let p = bot_move(&mut s, BLACK).unwrap();
            assert_ne!(p, pt(&s, 4, 4), "E5 would be self-atari");
        }
    }

    #[test]
    fn bot_passes_back_when_ahead() {
        let mut s = board_from(
            &["...X.O...", "...X.O...", "...X.O...", "...X.O...", "...X.O...", "...X.O...", "...X.O...", "...X.O...", "...X.O..."],
            BLACK,
        );
        // White is ahead (3 columns + 7.5 komi against 4) after Black passes.
        act(&mut s, "a", json!({"type": "pass"}));
        assert_eq!(s.to_move, WHITE);
        assert_eq!(bot_move(&mut s, WHITE), None);
    }
}
