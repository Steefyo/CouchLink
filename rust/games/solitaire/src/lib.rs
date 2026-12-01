//! Solitaire (Klondike) as a race. Every player plays their own game on
//! their phone, all from the same deal, and the main screen shows how far
//! everyone has got. Alone, it is a plain relaxing game of patience with
//! the board big on the main screen.
//!
//! Rules: seven columns of 1..7 cards with the top one face up, the other
//! 24 cards in the stock. Columns build down in alternating colours, any
//! face-up run moves as a unit, only kings (with what lies on them) go into
//! an empty column. Foundations build up by suit from the ace; a card may
//! come back down from a foundation onto a column. Tapping the stock turns
//! over one or three cards; an empty stock turns the waste back over, as
//! often as the redeal setting allows. Undo is unlimited and counts as a
//! move. When everything is face up and the stock and waste are empty, the
//! rest goes home by itself.
//!
//! Ranking: players who finish, by time (then moves); then everyone else by
//! cards on the foundations, then fewer moves. A deal ends when everyone has
//! finished or given up, when the time limit runs out, or when the host
//! ends it.
//!
//! Time: the rules have no clock. Phones stamp each action with their wall
//! clock (`t`, ms) and the state keeps the latest (`clock`). Bot actions
//! carry no stamp and move the clock on by the main screen's bot pause, so an
//! all-bot table still has believable times. Phones send a `tick` when the
//! time limit runs out on their side.
//!
//! Winnable deals: the deal is checked with a solver (klondike::solve)
//! within a node budget, trying a few seeds; when none is proven in time a
//! random deal is used and the views say so.

pub mod klondike;

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use klondike::{bot_move, can_progress, code, Mv, Pos, Rec, Rules, COLS, DRAW, FOUND, STOCK};
use serde::{Deserialize, Serialize};

pub const DRAWS: [u8; 2] = [1, 3];
/// Redeal options: unlimited (-1), 3, 1.
pub const REDEALS: [i8; 3] = [-1, 3, 1];
/// Time limits in minutes (0: none).
pub const LIMITS: [u32; 4] = [0, 5, 10, 15];
/// Solver budget per tried seed, and how many seeds to try.
pub const SOLVE_BUDGET: usize = 5_000;
pub const SOLVE_TRIES: usize = 12;
/// Budget for the "anything left to do?" search after each move.
pub const STUCK_BUDGET: usize = 2_500;
/// The clock step of one bot move, shared by the bots still playing
/// (the main screen asks one bot per pause; js `botDelay` matches).
pub const BOT_STEP_MS: u64 = 1_000;
pub const BOT_STEP_MIN_MS: u64 = 280;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Setup,
    Play,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Playing,
    Won,
    /// Gave up (or the host ended the deal).
    Out,
    /// The time limit ran out.
    Time,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Settings {
    pub draw: u8,
    /// Times the waste may be turned over; -1: no limit.
    pub redeals: i8,
    pub winnable: bool,
    /// Minutes; 0: no limit.
    pub limit: u32,
    /// Safe cards go home by themselves.
    pub auto: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { draw: 1, redeals: -1, winnable: true, limit: 0, auto: true }
    }
}

impl Settings {
    pub fn rules(&self) -> Rules {
        Rules { draw: self.draw, redeals: self.redeals }
    }
}

/// One player's game.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Board {
    pub tab: Vec<Vec<u8>>,
    pub down: Vec<u8>,
    pub stock: Vec<u8>,
    pub waste: Vec<u8>,
    pub found: [u8; 4],
    pub passes: u8,
    pub moves: u32,
    pub undo: Vec<Rec>,
    pub status: Status,
    /// Nothing left that gets a card home or turns one up.
    pub stuck: bool,
    /// Time used (ms), once done.
    pub end_ms: Option<u64>,
    /// Moves since the last real progress (the bot gives up after a while).
    pub idle: u32,
    /// The last action came from a bot.
    pub bot: bool,
    /// Bumped on every change, with what happened (for sounds/animations).
    pub seq: u32,
    pub last: String,
}

impl Board {
    fn from_pos(p: &Pos, bot: bool) -> Self {
        let mut b = Board {
            tab: vec![],
            down: vec![],
            stock: vec![],
            waste: vec![],
            found: [0; 4],
            passes: 0,
            moves: 0,
            undo: vec![],
            status: Status::Playing,
            stuck: false,
            end_ms: None,
            idle: 0,
            bot,
            seq: 0,
            last: String::new(),
        };
        b.store(p);
        b
    }

    pub fn pos(&self) -> Pos {
        let mut p = Pos::empty();
        for c in 0..COLS {
            let col = self.tab.get(c).map(Vec::as_slice).unwrap_or(&[]);
            p.col[c][..col.len()].copy_from_slice(col);
            p.len[c] = col.len() as u8;
            p.down[c] = self.down.get(c).copied().unwrap_or(0);
        }
        p.stock[..self.stock.len()].copy_from_slice(&self.stock);
        p.slen = self.stock.len() as u8;
        p.waste[..self.waste.len()].copy_from_slice(&self.waste);
        p.wlen = self.waste.len() as u8;
        p.found = self.found;
        p.passes = self.passes;
        p
    }

    fn store(&mut self, p: &Pos) {
        self.tab = (0..COLS).map(|c| p.column(c).to_vec()).collect();
        self.down = p.down.to_vec();
        self.stock = p.stock_cards().to_vec();
        self.waste = p.waste_cards().to_vec();
        self.found = p.found;
        self.passes = p.passes;
    }

    pub fn playing(&self) -> bool {
        self.status == Status::Playing
    }

    pub fn found_total(&self) -> u32 {
        self.found.iter().map(|&x| x as u32).sum()
    }
}

/// Session totals for one seat.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tally {
    pub played: u32,
    pub solved: u32,
    /// Deals won outright (first place).
    pub firsts: u32,
    pub best_ms: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub settings: Settings,
    /// Deal number, from 1 (0 before the first).
    pub deal: u32,
    pub seed: u64,
    /// The deal was proven winnable by the solver.
    pub verified: bool,
    /// Winnable deals were asked for but none was found in time.
    pub fallback: bool,
    /// The solver's winning line for this deal (never shown; tests replay it).
    pub proof: Vec<[u8; 4]>,
    pub boards: BTreeMap<String, Board>,
    /// Latest known time (ms) and the start of this deal on that clock.
    pub clock: u64,
    pub t0: u64,
    /// Order in which players finished, this deal.
    pub finishers: Vec<String>,
    pub tally: BTreeMap<String, Tally>,
    /// Seats that started as bots.
    pub bots: Vec<String>,
    pub seq: u32,
    pub rng: Rng,
}

impl State {
    pub fn host(&self) -> &str {
        self.order.first().map(String::as_str).unwrap_or("")
    }

    fn seated(&self, pid: &str) -> bool {
        self.order.iter().any(|p| p == pid)
    }

    pub fn rules(&self) -> Rules {
        self.settings.rules()
    }

    pub fn limit_ms(&self) -> u64 {
        self.settings.limit as u64 * 60_000
    }

    pub fn elapsed(&self) -> u64 {
        self.clock.saturating_sub(self.t0)
    }

    /// Ranking key: finishers by time then moves, then the rest by cards
    /// home (more first) then moves. While the deal is on, fewer cards still
    /// face down counts before moves.
    fn rank_key(&self, pid: &str) -> (u8, u64, u32, u32) {
        let live = self.phase == Phase::Play;
        match self.boards.get(pid) {
            Some(b) if b.status == Status::Won => (0, b.end_ms.unwrap_or(u64::MAX), 0, b.moves),
            Some(b) => {
                let down = if live { b.down.iter().map(|&x| x as u32).sum() } else { 0 };
                (1, 52 - b.found_total() as u64, down, b.moves)
            }
            None => (2, 0, 0, 0),
        }
    }

    /// 1-based place (ties share a place).
    pub fn rank(&self, pid: &str) -> u32 {
        let k = self.rank_key(pid);
        1 + self.order.iter().filter(|p| self.rank_key(p) < k).count() as u32
    }

    /// Clock step for a bot move: the main screen's bot pause shared by the
    /// bots still playing.
    fn bot_step(&self, pid: &str) -> u64 {
        let active = self.boards.iter().filter(|(p, b)| b.playing() && (b.bot || p.as_str() == pid)).count().max(1) as u64;
        (BOT_STEP_MS / active).max(BOT_STEP_MIN_MS)
    }
}

pub struct Solitaire;

/// A deal for these rules: when winnable deals are asked for, the first of
/// a few seeds the solver can win; else (or when none is found) a random one.
pub fn pick_deal(rng: &mut Rng, s: &Settings) -> (u64, bool, Vec<[u8; 4]>) {
    let mut seed = rng.next_u64();
    if s.winnable {
        for _ in 0..SOLVE_TRIES {
            let (sol, _) = klondike::solve(&Pos::deal(seed), s.rules(), SOLVE_BUDGET);
            if let Some(steps) = sol {
                let proof = steps.iter().map(|(m, auto)| [m.from, m.n, m.to, *auto as u8]).collect();
                return (seed, true, proof);
            }
            seed = rng.next_u64();
        }
    }
    (seed, false, vec![])
}

fn new_deal(state: &mut State, now: u64) {
    let (seed, verified, proof) = pick_deal(&mut state.rng, &state.settings);
    let pos = Pos::deal(seed);
    state.deal += 1;
    state.seed = seed;
    state.verified = verified;
    state.fallback = state.settings.winnable && !verified;
    state.proof = proof;
    state.finishers.clear();
    let bots = state.bots.clone();
    state.boards = state.order.iter().map(|p| (p.clone(), Board::from_pos(&pos, bots.contains(p)))).collect();
    let r = state.rules();
    for b in state.boards.values_mut() {
        let mut p = b.pos();
        // Aces dealt face up go home at once when automatic moves are on.
        if state.settings.auto {
            p.run_autos(r, |rec| b.undo.push(rec));
            b.undo.clear();
            b.store(&p);
        }
        b.stuck = can_progress(&p, r, STUCK_BUDGET) == Some(false);
    }
    state.t0 = now;
    state.clock = now;
    state.phase = Phase::Play;
}

/// Ends the deal when everyone is done: tallies the results.
fn maybe_over(state: &mut State) {
    if state.phase != Phase::Play || state.boards.values().any(|b| b.playing()) {
        return;
    }
    state.phase = Phase::Over;
    let ranks: Vec<(String, u32)> = state.order.iter().map(|p| (p.clone(), state.rank(p))).collect();
    let many = state.order.len() > 1;
    for (p, rank) in ranks {
        let b = state.boards.get(&p).cloned();
        let t = state.tally.entry(p.clone()).or_default();
        t.played += 1;
        if let Some(b) = b {
            if b.status == Status::Won {
                t.solved += 1;
                let ms = b.end_ms.unwrap_or(0);
                t.best_ms = Some(t.best_ms.map_or(ms, |x| x.min(ms)));
                if many && rank == 1 {
                    t.firsts += 1;
                }
            }
        }
    }
}

/// The time limit ran out at `now`: everyone still playing stops.
fn check_time(state: &mut State, now: u64) -> bool {
    let limit = state.limit_ms();
    if state.phase != Phase::Play || limit == 0 || now.saturating_sub(state.t0) < limit {
        return false;
    }
    for b in state.boards.values_mut() {
        if b.playing() {
            b.status = Status::Time;
            b.end_ms = Some(limit);
            b.seq += 1;
            b.last = "time".into();
        }
    }
    state.clock = state.clock.max(state.t0 + limit);
    maybe_over(state);
    true
}

/// Applies one move (or draw) to a player's board, then the automatic
/// moves and the finish. Returns false when it was not legal.
fn play(state: &mut State, pid: &str, m: Mv, now: u64) -> bool {
    let r = state.rules();
    let auto = state.settings.auto;
    let t0 = state.t0;
    let Some(b) = state.boards.get_mut(pid) else { return false };
    if !b.playing() {
        return false;
    }
    let mut p = b.pos();
    let (f0, d0, s0) = (p.found_total(), p.down_total(), p.slen + p.wlen);
    let Some(rec) = p.apply(r, m) else { return false };
    b.undo.push(rec);
    let mut kind = if m.from == STOCK {
        if rec.drew() > 0 { "draw" } else { "recycle" }
    } else if m.to >= FOUND {
        "home"
    } else if m.from >= FOUND {
        "down"
    } else {
        "move"
    };
    if rec.flipped() {
        kind = "flip";
    }
    // Not straight after taking a card down from a foundation: it would go
    // right back up.
    if auto && (m.from < FOUND || m.from == STOCK) {
        p.run_autos(r, |x| b.undo.push(x));
    }
    if p.finishable() {
        while let Some(h) = p.any_home() {
            match p.apply(r, h) {
                Some(x) => b.undo.push(x.with_auto()),
                None => break,
            }
        }
    }
    b.moves += 1;
    let progress = p.found_total() > f0 || p.down_total() < d0 || p.slen + p.wlen < s0;
    b.idle = if progress { 0 } else { b.idle + 1 };
    b.store(&p);
    b.seq += 1;
    b.last = kind.into();
    if p.won() {
        b.status = Status::Won;
        b.end_ms = Some(now.saturating_sub(t0));
        b.stuck = false;
        b.last = "won".into();
        state.finishers.push(pid.to_string());
    } else {
        b.stuck = can_progress(&p, r, STUCK_BUDGET) == Some(false);
    }
    true
}

fn undo(state: &mut State, pid: &str) -> bool {
    let r = state.rules();
    let Some(b) = state.boards.get_mut(pid) else { return false };
    if !b.playing() || b.undo.is_empty() {
        return false;
    }
    let mut p = b.pos();
    // Take back the automatic moves with the move that caused them.
    while let Some(rec) = b.undo.pop() {
        p.undo(rec);
        if !rec.auto() {
            break;
        }
    }
    b.moves += 1;
    b.idle += 1;
    b.store(&p);
    b.stuck = can_progress(&p, r, STUCK_BUDGET) == Some(false);
    b.seq += 1;
    b.last = "undo".into();
    true
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Host, in setup: change a setting.
    Config {
        #[serde(default)]
        draw: Option<u8>,
        #[serde(default)]
        redeals: Option<i8>,
        #[serde(default)]
        winnable: Option<bool>,
        #[serde(default)]
        limit: Option<u32>,
        #[serde(default)]
        auto: Option<bool>,
    },
    /// Host, in setup: deal.
    Start {
        #[serde(default)]
        t: Option<u64>,
    },
    /// Move n cards from one place to another (see klondike for places).
    Move {
        from: u8,
        n: u8,
        to: u8,
        #[serde(default)]
        deal: Option<u32>,
        #[serde(default)]
        t: Option<u64>,
    },
    /// Turn cards from the stock (or the waste back over).
    Draw {
        #[serde(default)]
        deal: Option<u32>,
        #[serde(default)]
        t: Option<u64>,
    },
    Undo {
        #[serde(default)]
        deal: Option<u32>,
        #[serde(default)]
        t: Option<u64>,
    },
    #[serde(rename = "giveup")]
    GiveUp {
        #[serde(default)]
        deal: Option<u32>,
        #[serde(default)]
        t: Option<u64>,
    },
    /// A phone's clock passed the time limit.
    Tick {
        #[serde(default)]
        t: Option<u64>,
    },
    /// Host: end the deal for everyone.
    End {
        #[serde(default)]
        deal: Option<u32>,
        #[serde(default)]
        t: Option<u64>,
    },
    /// After a deal: the next deal with the same settings (any player).
    Next {
        #[serde(default)]
        deal: Option<u32>,
        #[serde(default)]
        t: Option<u64>,
    },
    /// Host, after a deal: back to the settings.
    Settings,
}

impl Action {
    fn stamp(&self) -> Option<u64> {
        match self {
            Action::Start { t }
            | Action::Move { t, .. }
            | Action::Draw { t, .. }
            | Action::Undo { t, .. }
            | Action::GiveUp { t, .. }
            | Action::Tick { t }
            | Action::End { t, .. }
            | Action::Next { t, .. } => *t,
            _ => None,
        }
    }
    fn deal(&self) -> Option<u32> {
        match self {
            Action::Move { deal, .. }
            | Action::Draw { deal, .. }
            | Action::Undo { deal, .. }
            | Action::GiveUp { deal, .. }
            | Action::End { deal, .. }
            | Action::Next { deal, .. } => *deal,
            _ => None,
        }
    }
}

impl Game for Solitaire {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let mut settings = Settings::default();
        // A table of only bots (the main screen's demo) plays quick deals.
        if !players.is_empty() && players.iter().all(|p| p.bot) {
            settings.limit = 5;
        }
        State {
            phase: Phase::Setup,
            tally: order.iter().map(|p| (p.clone(), Tally::default())).collect(),
            order,
            settings,
            deal: 0,
            seed: 0,
            verified: false,
            fallback: false,
            proof: vec![],
            boards: BTreeMap::new(),
            clock: 0,
            t0: 0,
            finishers: vec![],
            bots: players.iter().filter(|p| p.bot).map(|p| p.pid.clone()).collect(),
            seq: 0,
            rng: Rng::new(seed),
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.seated(pid) {
            return;
        }
        if let Some(d) = a.deal() {
            if d != state.deal {
                return;
            }
        }
        let host = state.host() == pid;
        let stamped = a.stamp();
        let now = match stamped {
            Some(t) => state.clock.max(t),
            None => state.clock + state.bot_step(pid),
        };
        // Time ran out: that is the change, whatever the action was.
        if check_time(state, now) {
            state.seq += 1;
            return;
        }
        let ok = match (state.phase, a) {
            (Phase::Setup, Action::Config { draw, redeals, winnable, limit, auto }) if host => {
                let s = &mut state.settings;
                let before = *s;
                if let Some(d) = draw.filter(|d| DRAWS.contains(d)) {
                    s.draw = d;
                }
                if let Some(r) = redeals.filter(|r| REDEALS.contains(r)) {
                    s.redeals = r;
                }
                if let Some(w) = winnable {
                    s.winnable = w;
                }
                if let Some(l) = limit.filter(|l| LIMITS.contains(l)) {
                    s.limit = l;
                }
                if let Some(x) = auto {
                    s.auto = x;
                }
                *s != before
            }
            (Phase::Setup, Action::Start { .. }) if host => {
                new_deal(state, now);
                true
            }
            (Phase::Play, Action::Move { from, n, to, .. }) => play(state, pid, Mv::new(from, n, to), now),
            (Phase::Play, Action::Draw { .. }) => play(state, pid, DRAW, now),
            (Phase::Play, Action::Undo { .. }) => undo(state, pid),
            (Phase::Play, Action::GiveUp { .. }) => match state.boards.get_mut(pid) {
                Some(b) if b.playing() => {
                    b.status = Status::Out;
                    b.end_ms = Some(now.saturating_sub(state.t0));
                    b.seq += 1;
                    b.last = "out".into();
                    true
                }
                _ => false,
            },
            (Phase::Play, Action::Tick { .. }) => stamped.is_some() && now > state.clock,
            (Phase::Play, Action::End { .. }) if host => {
                let t = now.saturating_sub(state.t0);
                for b in state.boards.values_mut() {
                    if b.playing() {
                        b.status = Status::Out;
                        b.end_ms = Some(t);
                        b.seq += 1;
                        b.last = "out".into();
                    }
                }
                true
            }
            (Phase::Over, Action::Next { .. }) => {
                new_deal(state, now);
                true
            }
            (Phase::Over, Action::Settings) if host => {
                state.phase = Phase::Setup;
                true
            }
            _ => false,
        };
        if !ok {
            return;
        }
        if let Some(b) = state.boards.get_mut(pid) {
            b.bot = stamped.is_none();
        }
        state.clock = state.clock.max(now);
        maybe_over(state);
        state.seq += 1;
    }

    const BOTS: bool = true;

    /// Setup: a bot host deals. Playing: one move of the bot's own game
    /// (see klondike::bot_move), giving up when stuck or after cycling the
    /// stock twice without getting anywhere. Afterwards: idle.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        if !state.seated(pid) {
            return None;
        }
        let deal = Some(state.deal);
        match state.phase {
            Phase::Setup => (state.host() == pid).then_some(Action::Start { t: None }),
            Phase::Play => {
                let b = state.boards.get(pid)?;
                if !b.playing() {
                    return None;
                }
                let p = b.pos();
                let r = state.rules();
                let cycle = (p.slen as u32 + p.wlen as u32).div_ceil(r.draw as u32) + 1;
                if b.stuck || b.idle > 3 * cycle + 6 {
                    return Some(Action::GiveUp { deal, t: None });
                }
                Some(match bot_move(&p, r) {
                    Some(m) if m == DRAW => Action::Draw { deal, t: None },
                    Some(m) => Action::Move { from: m.from, n: m.n, to: m.to, deal, t: None },
                    None => Action::GiveUp { deal, t: None },
                })
            }
            Phase::Over => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let boards = state
            .order
            .iter()
            .filter_map(|p| state.boards.get(p).map(|b| (p.clone(), pub_board(state, p, b))))
            .collect();
        Public {
            phase: state.phase,
            order: state.order.clone(),
            host: state.host().to_string(),
            settings: state.settings,
            draw_options: DRAWS.to_vec(),
            redeal_options: REDEALS.to_vec(),
            limit_options: LIMITS.to_vec(),
            deal: state.deal,
            verified: state.verified,
            fallback: state.fallback,
            elapsed: state.elapsed(),
            limit_ms: state.limit_ms(),
            boards,
            finishers: state.finishers.clone(),
            tally: state.tally.clone(),
            seq: state.seq,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        if !state.seated(pid) {
            return Private { public, spectator: true, me: pid.to_string(), can_config: false, moves: vec![], can_draw: false, can_undo: false };
        }
        let host = state.host() == pid;
        let b = state.boards.get(pid);
        let live = state.phase == Phase::Play && b.is_some_and(|b| b.playing());
        let (moves, can_draw) = match b {
            Some(b) if live => {
                let p = b.pos();
                let r = state.rules();
                (p.moves(r).into_iter().filter(|m| *m != DRAW).map(|m| [m.from, m.n, m.to]).collect(), p.can_draw(r))
            }
            _ => (vec![], false),
        };
        Private {
            spectator: false,
            me: pid.to_string(),
            can_config: host && state.phase == Phase::Setup,
            can_undo: live && b.is_some_and(|b| !b.undo.is_empty()),
            moves,
            can_draw,
            public,
        }
    }
}

fn pub_board(state: &State, pid: &str, b: &Board) -> PubBoard {
    let show = if state.settings.draw == 3 { 3 } else { 1 };
    let w = b.waste.len();
    PubBoard {
        cols: (0..COLS)
            .map(|c| {
                let d = b.down.get(c).copied().unwrap_or(0) as usize;
                let col = b.tab.get(c).map(Vec::as_slice).unwrap_or(&[]);
                PubCol { down: d as u8, up: col[d.min(col.len())..].iter().map(|&x| code(x)).collect() }
            })
            .collect(),
        stock: b.stock.len() as u8,
        waste: w as u8,
        waste_top: b.waste[w.saturating_sub(show)..].iter().map(|&x| code(x)).collect(),
        found: b.found,
        home: b.found_total(),
        left_down: b.down.iter().map(|&x| x as u32).sum(),
        passes: b.passes,
        redeals_left: if state.settings.redeals < 0 { -1 } else { (state.settings.redeals - b.passes as i8).max(0) },
        moves: b.moves,
        status: b.status,
        stuck: b.stuck,
        end_ms: b.end_ms,
        rank: state.rank(pid),
        seq: b.seq,
        last: b.last.clone(),
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PubCol {
    pub down: u8,
    pub up: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PubBoard {
    pub cols: Vec<PubCol>,
    pub stock: u8,
    pub waste: u8,
    /// The visible waste cards (top last): one, or up to three when drawing three.
    pub waste_top: Vec<String>,
    /// Cards on each foundation (clubs, diamonds, hearts, spades).
    pub found: [u8; 4],
    pub home: u32,
    /// Face-down cards still to turn up.
    pub left_down: u32,
    pub passes: u8,
    /// Redeals left; -1: no limit.
    pub redeals_left: i8,
    pub moves: u32,
    pub status: Status,
    pub stuck: bool,
    pub end_ms: Option<u64>,
    pub rank: u32,
    pub seq: u32,
    pub last: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    pub settings: Settings,
    pub draw_options: Vec<u8>,
    pub redeal_options: Vec<i8>,
    pub limit_options: Vec<u32>,
    pub deal: u32,
    pub verified: bool,
    pub fallback: bool,
    /// Time since the deal started, on the game clock (ms).
    pub elapsed: u64,
    pub limit_ms: u64,
    pub boards: BTreeMap<String, PubBoard>,
    pub finishers: Vec<String>,
    pub tally: BTreeMap<String, Tally>,
    pub seq: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Private {
    #[serde(flatten)]
    pub public: Public,
    pub spectator: bool,
    pub me: String,
    pub can_config: bool,
    pub can_undo: bool,
    pub can_draw: bool,
    /// Legal moves on this phone's board: [from, n, to].
    pub moves: Vec<[u8; 3]>,
}

export_game!(Solitaire);

#[cfg(test)]
mod tests;
