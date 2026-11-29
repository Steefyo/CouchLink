//! Mastermind. Crack a secret code of coloured pegs. After every guess you
//! get feedback pins: a black pin for each peg of the right colour in the
//! right place, a white pin for each other peg of a right colour in the
//! wrong place (duplicates are counted once per matching peg).
//!
//! Two modes, chosen by the host seat (`order[0]`) at the start:
//! - **Codebreakers race** (1â€“8 players): the main screen picks one secret code and
//!   everyone cracks it at the same time on their own phone. Fewest guesses
//!   wins the round; equal guesses go to whoever finished first.
//! - **Duel** (exactly 2 players): each player sets a code on their phone
//!   for the other, then they take turns guessing. Fewer guesses wins the
//!   round; the player who guessed second always gets as many guesses as
//!   the first needed, so equal guesses are a drawn round.
//!
//! Options: 4 or 5 pegs, 6 or 8 colours, duplicate colours allowed or not,
//! 1, 3 or 5 rounds. Ten guesses with 4 pegs, twelve with 5. The match goes
//! to the most round wins, then to the fewest guesses over all rounds (an
//! unsolved round counts as one more than the limit).
//!
//! Hidden information: the codes and every player's guesses stay on their
//! own phone while a round is on. The main screen only sees the feedback pins and
//! how many guesses each player used, until the round's reveal.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const MAX_PEGS: usize = 5;
pub const MAX_COLOURS: u8 = 8;
pub const PEG_OPTIONS: [u8; 2] = [4, 5];
pub const COLOUR_OPTIONS: [u8; 2] = [6, 8];
pub const ROUND_OPTIONS: [u8; 3] = [1, 3, 5];
/// Bot calls the host bot waits on a round's reveal before moving on.
pub const LINGER: u8 = 4;

/// Guesses allowed per round.
pub fn max_guesses(pegs: u8) -> u8 {
    if pegs >= 5 { 12 } else { 10 }
}

// ---------------------------------------------------------------- scoring

/// Feedback for a guess against a secret: (black, white).
pub fn feedback(secret: &[u8], guess: &[u8]) -> (u8, u8) {
    let mut black = 0u8;
    let mut cs = [0u8; MAX_COLOURS as usize];
    let mut cg = [0u8; MAX_COLOURS as usize];
    for (s, g) in secret.iter().zip(guess) {
        if s == g {
            black += 1;
        } else {
            cs[*s as usize % MAX_COLOURS as usize] += 1;
            cg[*g as usize % MAX_COLOURS as usize] += 1;
        }
    }
    let white = cs.iter().zip(&cg).map(|(a, b)| (*a).min(*b)).sum();
    (black, white)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Race,
    Duel,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Opts {
    pub pegs: u8,
    pub colours: u8,
    /// Whether a code may use a colour more than once.
    pub dupes: bool,
    pub rounds: u8,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { pegs: 4, colours: 6, dupes: true, rounds: 3 }
    }
}

impl Opts {
    /// A guess: the right length, colours in range (repeats always allowed).
    pub fn valid_guess(&self, code: &[u8]) -> bool {
        code.len() == self.pegs as usize && code.iter().all(|&c| c < self.colours)
    }
    /// A secret code: also no repeated colour when duplicates are off.
    pub fn valid_code(&self, code: &[u8]) -> bool {
        self.valid_guess(code) && (self.dupes || (0..code.len()).all(|i| !code[..i].contains(&code[i])))
    }
    pub fn max_guesses(&self) -> u8 {
        max_guesses(self.pegs)
    }
    pub fn random_code(&self, rng: &mut Rng) -> Vec<u8> {
        if self.dupes {
            (0..self.pegs).map(|_| rng.below(self.colours as usize) as u8).collect()
        } else {
            let mut all: Vec<u8> = (0..self.colours).collect();
            rng.shuffle(&mut all);
            all.truncate(self.pegs as usize);
            all
        }
    }
    /// Every possible secret code.
    pub fn all_codes(&self) -> Vec<Vec<u8>> {
        let (p, c) = (self.pegs as u32, self.colours as usize);
        let total = c.pow(p);
        let mut out = Vec::with_capacity(total);
        for mut x in 0..total {
            let mut code = Vec::with_capacity(p as usize);
            for _ in 0..p {
                code.push((x % c) as u8);
                x /= c;
            }
            if self.valid_code(&code) {
                out.push(code);
            }
        }
        out
    }
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The host picks the mode and options.
    Setup,
    /// Duel: both players set a code for the other.
    Set,
    /// Guessing.
    Play,
    /// The round is over: codes and guesses are shown.
    Reveal,
    /// The match is over.
    Over,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Row {
    pub code: Vec<u8>,
    pub black: u8,
    pub white: u8,
}

/// One player's attempt at a code this round.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Board {
    pub rows: Vec<Row>,
    pub solved: bool,
    /// Solved, out of guesses, or (duel) no longer able to win or draw.
    pub done: bool,
    /// The order in which solvers finished this round (race), from 1.
    pub finish: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RoundResult {
    pub round: u32,
    /// `None` for a drawn duel round, or when nobody cracked the code.
    pub winner: Option<String>,
    pub used: BTreeMap<String, u8>,
    pub solved: BTreeMap<String, bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    /// Seats that started as bots (they keep pace with the people in a race).
    pub bots: Vec<String>,
    pub mode: Mode,
    pub opts: Opts,
    /// The current round, from 1 (0 before the first).
    pub round: u32,
    /// Race: the main screen's secret code.
    pub secret: Vec<u8>,
    /// Duel: the code each player set (for the other to crack).
    pub codes: BTreeMap<String, Vec<u8>>,
    pub boards: BTreeMap<String, Board>,
    /// Duel: index in `order` of the player guessing now.
    pub turn: usize,
    pub finished: u32,
    pub wins: BTreeMap<String, u32>,
    /// Guesses used over all rounds (unsolved rounds count limit + 1).
    pub used: BTreeMap<String, u32>,
    pub results: Vec<RoundResult>,
    pub seq: u32,
    pub winners: Vec<String>,
    /// Counts rematches, so screens know a new match started.
    pub game: u32,
    pub linger: u8,
    pub rng: Rng,
}

impl State {
    pub fn host(&self) -> &str {
        &self.order[0]
    }
    pub fn seated(&self, pid: &str) -> bool {
        self.order.iter().any(|p| p == pid)
    }
    /// Duel: the other player.
    pub fn opp(&self, pid: &str) -> Option<&str> {
        if self.mode != Mode::Duel || self.order.len() != 2 {
            return None;
        }
        self.order.iter().find(|p| *p != pid).map(|s| s.as_str())
    }
    /// The code `pid` is trying to crack.
    pub fn target(&self, pid: &str) -> Option<&[u8]> {
        match self.mode {
            Mode::Race => Some(&self.secret),
            Mode::Duel => self.opp(pid).and_then(|o| self.codes.get(o)).map(|c| c.as_slice()),
        }
    }
    pub fn current(&self) -> Option<&str> {
        (self.mode == Mode::Duel && self.phase == Phase::Play).then(|| self.order[self.turn].as_str())
    }
    pub fn can_guess(&self, pid: &str) -> bool {
        if self.phase != Phase::Play || !self.seated(pid) {
            return false;
        }
        if self.boards.get(pid).map_or(true, |b| b.done) {
            return false;
        }
        match self.mode {
            Mode::Race => true,
            Mode::Duel => self.current() == Some(pid),
        }
    }
    /// Race placing among those who solved: fewest guesses, then first done.
    pub fn place(&self, pid: &str) -> Option<u32> {
        let b = self.boards.get(pid)?;
        if !b.solved {
            return None;
        }
        let key = |b: &Board| (b.rows.len(), b.finish.unwrap_or(u32::MAX));
        Some(1 + self.boards.values().filter(|o| o.solved && key(o) < key(b)).count() as u32)
    }
    fn round_winner(&self) -> Option<String> {
        let solved: Vec<&String> = self.order.iter().filter(|p| self.boards[*p].solved).collect();
        match self.mode {
            Mode::Race => solved.into_iter().find(|p| self.place(p) == Some(1)).cloned(),
            Mode::Duel => match solved.as_slice() {
                [one] => Some((*one).clone()),
                [a, b] => {
                    let (x, y) = (self.boards[*a].rows.len(), self.boards[*b].rows.len());
                    if x < y { Some((*a).clone()) } else if y < x { Some((*b).clone()) } else { None }
                }
                _ => None,
            },
        }
    }
    fn begin_round(&mut self) {
        self.round += 1;
        self.boards = self.order.iter().map(|p| (p.clone(), Board::default())).collect();
        self.finished = 0;
        self.codes.clear();
        self.secret.clear();
        self.linger = 0;
        match self.mode {
            Mode::Race => {
                self.secret = self.opts.random_code(&mut self.rng);
                self.phase = Phase::Play;
            }
            Mode::Duel => {
                // The players take turns guessing first.
                self.turn = (self.round as usize + 1) % 2;
                self.phase = Phase::Set;
            }
        }
    }
    fn end_round(&mut self) {
        let winner = self.round_winner();
        let limit = self.opts.max_guesses() as u32 + 1;
        for p in &self.order {
            let b = &self.boards[p];
            *self.used.entry(p.clone()).or_default() += if b.solved { b.rows.len() as u32 } else { limit };
        }
        if let Some(w) = &winner {
            *self.wins.entry(w.clone()).or_default() += 1;
        }
        self.results.push(RoundResult {
            round: self.round,
            winner,
            used: self.boards.iter().map(|(p, b)| (p.clone(), b.rows.len() as u8)).collect(),
            solved: self.boards.iter().map(|(p, b)| (p.clone(), b.solved)).collect(),
        });
        self.phase = Phase::Reveal;
        self.linger = 0;
    }
    /// Duel: who is done, whose turn it is, whether the round is over.
    fn duel_after_guess(&mut self) {
        let max = self.opts.max_guesses() as usize;
        for i in 0..2 {
            let (p, o) = (&self.order[i], &self.order[1 - i]);
            let other = &self.boards[o];
            let beaten = other.solved && self.boards[p].rows.len() >= other.rows.len();
            let b = self.boards.get_mut(p).unwrap();
            b.done = b.solved || b.rows.len() >= max || beaten;
        }
        let (cur, other) = (self.turn, 1 - self.turn);
        if !self.boards[&self.order[other]].done {
            self.turn = other;
        } else if self.boards[&self.order[cur]].done {
            self.end_round();
        }
    }
    fn match_winners(&self) -> Vec<String> {
        let key = |p: &String| (self.wins.get(p).copied().unwrap_or(0), std::cmp::Reverse(self.used.get(p).copied().unwrap_or(0)));
        let best = self.order.iter().map(key).max();
        self.order.iter().filter(|p| Some(key(p)) == best).cloned().collect()
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Host, during setup: change any of the options.
    Config {
        #[serde(default)]
        mode: Option<Mode>,
        #[serde(default)]
        pegs: Option<u8>,
        #[serde(default)]
        colours: Option<u8>,
        #[serde(default)]
        dupes: Option<bool>,
        #[serde(default)]
        rounds: Option<u8>,
    },
    /// Host, during setup: start the first round.
    Start,
    /// Duel: set the code the other player has to crack.
    SetCode { code: Vec<u8> },
    /// Guess a code (colour indices from 0).
    Guess { code: Vec<u8> },
    /// Host, in a race: end the round now (once someone has cracked it).
    EndRound,
    /// Host bot: keep the reveal on screen a moment longer.
    Linger,
    /// Host, after a round: the next round, or the final results.
    Next,
    /// After the match: back to the setup for another one.
    Rematch,
}

pub struct Mastermind;

impl Game for Mastermind {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        State {
            phase: Phase::Setup,
            bots: players.iter().filter(|p| p.bot).map(|p| p.pid.clone()).collect(),
            mode: if order.len() == 2 { Mode::Duel } else { Mode::Race },
            opts: Opts::default(),
            round: 0,
            secret: vec![],
            codes: BTreeMap::new(),
            boards: order.iter().map(|p| (p.clone(), Board::default())).collect(),
            turn: 0,
            finished: 0,
            wins: order.iter().map(|p| (p.clone(), 0)).collect(),
            used: order.iter().map(|p| (p.clone(), 0)).collect(),
            results: vec![],
            seq: 0,
            winners: vec![],
            game: 1,
            linger: 0,
            order,
            rng: Rng::new(seed),
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.seated(pid) {
            return;
        }
        let host = state.host() == pid;
        let changed = match (state.phase, a) {
            (Phase::Setup, Action::Config { mode, pegs, colours, dupes, rounds }) if host => {
                let before = (state.mode, state.opts);
                if let Some(m) = mode {
                    if m == Mode::Race || state.order.len() == 2 {
                        state.mode = m;
                    }
                }
                if let Some(p) = pegs.filter(|p| PEG_OPTIONS.contains(p)) {
                    state.opts.pegs = p;
                }
                if let Some(c) = colours.filter(|c| COLOUR_OPTIONS.contains(c)) {
                    state.opts.colours = c;
                }
                if let Some(d) = dupes {
                    state.opts.dupes = d;
                }
                if let Some(r) = rounds.filter(|r| ROUND_OPTIONS.contains(r)) {
                    state.opts.rounds = r;
                }
                before != (state.mode, state.opts)
            }
            (Phase::Setup, Action::Start) if host => {
                state.begin_round();
                true
            }
            (Phase::Set, Action::SetCode { code }) => {
                if state.mode != Mode::Duel || !state.opts.valid_code(&code) || state.codes.get(pid) == Some(&code) {
                    return;
                }
                state.codes.insert(pid.to_string(), code);
                if state.order.iter().all(|p| state.codes.contains_key(p)) {
                    state.phase = Phase::Play;
                }
                true
            }
            (Phase::Play, Action::Guess { code }) => {
                if !state.can_guess(pid) || !state.opts.valid_guess(&code) {
                    return;
                }
                let Some(target) = state.target(pid) else { return };
                let (black, white) = feedback(target, &code);
                let max = state.opts.max_guesses() as usize;
                let solved = black == state.opts.pegs;
                if solved {
                    state.finished += 1;
                }
                let finish = state.finished;
                let b = state.boards.get_mut(pid).unwrap();
                b.rows.push(Row { code, black, white });
                if solved {
                    b.solved = true;
                    b.finish = Some(finish);
                }
                match state.mode {
                    Mode::Race => {
                        b.done = solved || b.rows.len() >= max;
                        if state.boards.values().all(|b| b.done) {
                            state.end_round();
                        }
                    }
                    Mode::Duel => state.duel_after_guess(),
                }
                true
            }
            (Phase::Play, Action::EndRound) if host => {
                if state.mode != Mode::Race || !state.boards.values().any(|b| b.solved) {
                    return;
                }
                for b in state.boards.values_mut() {
                    b.done = true;
                }
                state.end_round();
                true
            }
            (Phase::Reveal, Action::Linger) if host => {
                if state.linger >= LINGER {
                    return;
                }
                state.linger += 1;
                true
            }
            (Phase::Reveal, Action::Next) if host => {
                if state.round >= state.opts.rounds as u32 {
                    state.winners = state.match_winners();
                    state.phase = Phase::Over;
                } else {
                    state.begin_round();
                }
                true
            }
            (Phase::Over, Action::Rematch) => {
                state.phase = Phase::Setup;
                state.round = 0;
                state.results.clear();
                state.winners.clear();
                state.secret.clear();
                state.codes.clear();
                state.boards = state.order.iter().map(|p| (p.clone(), Board::default())).collect();
                state.wins = state.order.iter().map(|p| (p.clone(), 0)).collect();
                state.used = state.order.iter().map(|p| (p.clone(), 0)).collect();
                state.game += 1;
                true
            }
            _ => false,
        };
        if changed {
            state.seq += 1;
        }
    }

    const BOTS: bool = true;

    /// The host bot starts with the default options and lingers on each
    /// reveal before moving on. A duel bot sets a random code. Guessing,
    /// every bot only plays codes consistent with the pins it got (see
    /// [`bot_guess`]); its strength depends on the seat. In a race, bots
    /// that started as bots stay at most one guess ahead of the slowest
    /// person still cracking, so the race stays a race.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        if !state.seated(pid) {
            return None;
        }
        let host = state.host() == pid;
        match state.phase {
            Phase::Setup => host.then_some(Action::Start),
            Phase::Set => {
                if state.codes.contains_key(pid) {
                    return None;
                }
                let code = state.opts.random_code(&mut state.rng);
                Some(Action::SetCode { code })
            }
            Phase::Play => {
                if !state.can_guess(pid) {
                    return None;
                }
                let mine = state.boards[pid].rows.len();
                if state.mode == Mode::Race && state.bots.iter().any(|b| b == pid) {
                    let behind = state.order.iter().any(|p| {
                        !state.bots.contains(p) && !state.boards[p].done && state.boards[p].rows.len() < mine
                    });
                    if behind {
                        return None;
                    }
                }
                let level = bot_level(pid);
                let rows = state.boards[pid].rows.clone();
                let opts = state.opts;
                Some(Action::Guess { code: bot_guess(&opts, &rows, level, &mut state.rng) })
            }
            Phase::Reveal => host.then(|| if state.linger < LINGER { Action::Linger } else { Action::Next }),
            Phase::Over => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let shown = matches!(state.phase, Phase::Reveal | Phase::Over) && state.round > 0;
        let reveal = shown.then(|| PubReveal {
            secret: (state.mode == Mode::Race).then(|| state.secret.clone()),
            codes: if state.mode == Mode::Duel { state.codes.clone() } else { BTreeMap::new() },
            guesses: state.boards.iter().map(|(p, b)| (p.clone(), b.rows.iter().map(|r| r.code.clone()).collect())).collect(),
            winner: state.results.last().and_then(|r| r.winner.clone()),
        });
        let boards = state
            .order
            .iter()
            .map(|p| {
                let b = &state.boards[p];
                (p.clone(), PubBoard {
                    used: b.rows.len() as u8,
                    pins: b.rows.iter().map(|r| [r.black, r.white]).collect(),
                    solved: b.solved,
                    done: b.done,
                    finish: b.finish,
                    place: state.place(p),
                    ready: state.codes.contains_key(p),
                    target: state.opp(p).map(String::from),
                })
            })
            .collect();
        Public {
            phase: state.phase,
            mode: state.mode,
            opts: state.opts,
            max_guesses: state.opts.max_guesses(),
            round: state.round,
            order: state.order.clone(),
            host: state.host().to_string(),
            turn: state.current().map(String::from),
            boards,
            reveal,
            wins: state.wins.clone(),
            used: state.used.clone(),
            results: state.results.clone(),
            winners: state.winners.clone(),
            duel_ok: state.order.len() == 2,
            game: state.game,
            seq: state.seq,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        if !state.seated(pid) {
            return Private { public, spectator: true, mine: None };
        }
        let host = state.host() == pid;
        let b = &state.boards[pid];
        let opp = state.opp(pid).map(String::from);
        let their_rows = opp.as_ref().map(|o| state.boards[o].rows.clone()).unwrap_or_default();
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                is_host: host,
                can_config: state.phase == Phase::Setup && host,
                can_set: state.phase == Phase::Set && state.mode == Mode::Duel,
                can_guess: state.can_guess(pid),
                can_end: state.phase == Phase::Play
                    && host
                    && state.mode == Mode::Race
                    && state.boards.values().any(|b| b.solved)
                    && !state.boards.values().all(|b| b.done),
                can_next: state.phase == Phase::Reveal && host,
                rows: b.rows.clone(),
                solved: b.solved,
                done: b.done,
                my_code: state.codes.get(pid).cloned(),
                opp,
                their_rows,
            }),
        }
    }
}

// -------------------------------------------------------------------- bot

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Sometimes forgets older pins.
    Loose,
    /// A random code consistent with every pin so far.
    Good,
    /// A consistent code that splits the remaining codes best (minimax).
    Sharp,
}

pub fn bot_level(pid: &str) -> Level {
    let h = pid.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    [Level::Loose, Level::Good, Level::Sharp][(h % 3) as usize]
}

/// The codes consistent with every row.
pub fn consistent<'a>(all: &'a [Vec<u8>], rows: &[Row]) -> Vec<&'a Vec<u8>> {
    all.iter().filter(|c| rows.iter().all(|r| feedback(c, &r.code) == (r.black, r.white))).collect()
}

/// Remaining codes above which the sharp bot just picks at random.
const MINIMAX_LIMIT: usize = 400;

/// The bot's next guess. It never repeats an earlier guess.
pub fn bot_guess(opts: &Opts, rows: &[Row], level: Level, rng: &mut Rng) -> Vec<u8> {
    let all = opts.all_codes();
    let tried = |c: &Vec<u8>| rows.iter().any(|r| &r.code == c);
    if rows.is_empty() && level == Level::Sharp && opts.dupes {
        // A classic opener: two pairs (plus one more colour with 5 pegs).
        let mut cols: Vec<u8> = (0..opts.colours).collect();
        rng.shuffle(&mut cols);
        let mut code = vec![cols[0], cols[0], cols[1], cols[1], cols[2]];
        code.truncate(opts.pegs as usize);
        return code;
    }
    let use_rows = if level == Level::Loose && rows.len() >= 2 && rng.chance(0.45) {
        &rows[rows.len() / 2..]
    } else {
        rows
    };
    let mut cands: Vec<&Vec<u8>> = consistent(&all, use_rows).into_iter().filter(|c| !tried(c)).collect();
    if cands.is_empty() {
        cands = consistent(&all, rows);
    }
    if level == Level::Sharp && cands.len() > 2 && cands.len() <= MINIMAX_LIMIT {
        // Pick the candidate whose worst feedback leaves the fewest codes.
        let mut best: Vec<&Vec<u8>> = vec![];
        let mut best_worst = usize::MAX;
        let mut counts = [0usize; (MAX_PEGS + 1) * (MAX_PEGS + 1)];
        for g in &cands {
            counts.iter_mut().for_each(|c| *c = 0);
            for s in &cands {
                let (b, w) = feedback(s, g);
                counts[b as usize * (MAX_PEGS + 1) + w as usize] += 1;
            }
            let worst = *counts.iter().max().unwrap();
            if worst < best_worst {
                best_worst = worst;
                best.clear();
            }
            if worst == best_worst {
                best.push(g);
            }
        }
        cands = best;
    }
    match rng.pick(&cands) {
        Some(c) => (*c).clone(),
        None => opts.random_code(rng),
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubBoard {
    pub used: u8,
    /// [black, white] per guess; never the guessed colours.
    pub pins: Vec<[u8; 2]>,
    pub solved: bool,
    pub done: bool,
    /// Race: the order in which solvers finished, from 1.
    pub finish: Option<u32>,
    /// Race: current place among those who solved.
    pub place: Option<u32>,
    /// Duel: this player has set their code.
    pub ready: bool,
    /// Duel: whose code this player is cracking.
    pub target: Option<String>,
}

/// Only present after a round: the code(s) and everyone's guesses.
#[derive(Clone, Debug, Serialize)]
pub struct PubReveal {
    pub secret: Option<Vec<u8>>,
    /// Duel: the code each player set.
    pub codes: BTreeMap<String, Vec<u8>>,
    pub guesses: BTreeMap<String, Vec<Vec<u8>>>,
    pub winner: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub mode: Mode,
    pub opts: Opts,
    pub max_guesses: u8,
    pub round: u32,
    pub order: Vec<String>,
    pub host: String,
    /// Duel: who is guessing now.
    pub turn: Option<String>,
    pub boards: BTreeMap<String, PubBoard>,
    pub reveal: Option<PubReveal>,
    pub wins: BTreeMap<String, u32>,
    pub used: BTreeMap<String, u32>,
    pub results: Vec<RoundResult>,
    pub winners: Vec<String>,
    pub duel_ok: bool,
    pub game: u32,
    pub seq: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub is_host: bool,
    pub can_config: bool,
    pub can_set: bool,
    pub can_guess: bool,
    pub can_end: bool,
    pub can_next: bool,
    /// Your guesses this round with their pins.
    pub rows: Vec<Row>,
    pub solved: bool,
    pub done: bool,
    /// Duel: the code you set for the other player.
    pub my_code: Option<Vec<u8>>,
    pub opp: Option<String>,
    /// Duel: the other player's guesses at your code.
    pub their_rows: Vec<Row>,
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

export_game!(Mastermind);

#[cfg(test)]
mod tests;
