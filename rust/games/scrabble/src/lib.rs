//! Scrabble. The main screen shows the board, the scores, the bag and the last play;
//! each phone holds its own rack and lays tiles on a private copy of the
//! board, with a live score preview, before submitting.
//!
//! Words come from an embedded list (`words.txt`, plain lowercase, one word
//! per line). Words in the list are accepted at once. A play that forms a
//! word not in the list goes to a table vote: the other players accept or
//! reject it, and a strict majority of accepts lets it stand. A rejected
//! play goes back to the rack and the turn is lost.
//!
//! Board encoding: 225 characters, row by row. `.` is empty, `A`–`Z` a
//! letter tile, `a`–`z` a blank played as that letter.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

mod bot;
pub use bot::{all_moves, Move};

pub const N: usize = 15;
pub const CELLS: usize = N * N;
pub const CENTRE: usize = 7 * N + 7;
pub const RACK: usize = 7;
pub const BINGO: i32 = 50;
/// Six scoreless turns in a row end the game.
pub const SCORELESS_END: u32 = 6;
pub const BLANK: u8 = b'?';

/// (letter, count, value). Two blanks are added separately.
pub const TILES: [(u8, u32, i32); 26] = [
    (b'A', 9, 1), (b'B', 2, 3), (b'C', 2, 3), (b'D', 4, 2), (b'E', 12, 1), (b'F', 2, 4), (b'G', 3, 2),
    (b'H', 2, 4), (b'I', 9, 1), (b'J', 1, 8), (b'K', 1, 5), (b'L', 4, 1), (b'M', 2, 3), (b'N', 6, 1),
    (b'O', 8, 1), (b'P', 2, 3), (b'Q', 1, 10), (b'R', 6, 1), (b'S', 4, 1), (b'T', 6, 1), (b'U', 4, 1),
    (b'V', 2, 4), (b'W', 2, 4), (b'X', 1, 8), (b'Y', 2, 4), (b'Z', 1, 10),
];

/// Points for a rack tile or a board letter (blanks and lowercase are 0).
pub fn value(t: u8) -> i32 {
    if t.is_ascii_uppercase() { TILES[(t - b'A') as usize].2 } else { 0 }
}

pub fn full_bag() -> Vec<u8> {
    let mut bag = Vec::with_capacity(100);
    for (l, n, _) in TILES {
        for _ in 0..n { bag.push(l); }
    }
    bag.push(BLANK);
    bag.push(BLANK);
    bag
}

// --------------------------------------------------------------- premiums

/// 0 plain, 1 double letter, 2 triple letter, 3 double word, 4 triple word.
pub fn premium(r: usize, c: usize) -> u8 {
    // Fold into the top-left quadrant; the board is symmetric.
    let r = r.min(14 - r);
    let c = c.min(14 - c);
    let (r, c) = (r.min(c), r.max(c));
    match (r, c) {
        (0, 0) | (0, 7) => 4,
        (1, 1) | (2, 2) | (3, 3) | (4, 4) | (7, 7) => 3,
        (1, 5) | (5, 5) => 2,
        (0, 3) | (2, 6) | (3, 7) | (6, 6) => 1,
        _ => 0,
    }
}

pub fn premium_string() -> String {
    (0..CELLS).map(|i| (b'0' + premium(i / N, i % N)) as char).collect()
}

// ------------------------------------------------------------- dictionary

const WORD_LIST: &str = include_str!("words.txt");

/// The embedded word list, sorted and deduplicated, in lowercase.
pub fn words() -> &'static [&'static str] {
    static W: OnceLock<Vec<&'static str>> = OnceLock::new();
    W.get_or_init(|| {
        let mut v: Vec<&str> = WORD_LIST
            .split_whitespace()
            .filter(|w| (2..=15).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_lowercase()))
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    })
}

/// Whether a word (any case) is in the embedded list.
pub fn is_word(w: &str) -> bool {
    let lw = w.to_ascii_lowercase();
    words().binary_search(&lw.as_str()).is_ok()
}

// ------------------------------------------------------------------ state

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Place {
    /// Index into the player's rack.
    pub i: usize,
    pub r: usize,
    pub c: usize,
    /// The letter a blank stands for (ignored for letter tiles).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub l: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Cell {
    pub r: usize,
    pub c: usize,
    /// The letter, uppercase.
    pub l: String,
    pub blank: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct WordScore {
    pub word: String,
    pub score: i32,
    pub known: bool,
}

/// A checked placement: the new tiles, every word it forms and its score.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Eval {
    pub cells: Vec<Cell>,
    /// The main word first, then the cross-words.
    pub words: Vec<WordScore>,
    pub score: i32,
    pub bingo: bool,
}

impl Eval {
    pub fn all_known(&self) -> bool {
        self.words.iter().all(|w| w.known)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    pub pid: String,
    pub rack: Vec<u8>,
    pub score: i32,
    /// Filled by a bot from the lobby (a seat a person left is not).
    #[serde(default)]
    pub bot: bool,
    /// Bumped when this seat's play is rejected, so the phone vibrates.
    pub buzz: u32,
    /// The tentative placement this phone is showing, for its score preview.
    #[serde(default)]
    pub preview: Vec<Place>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Play,
    Vote,
    Over,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pending {
    pub by: String,
    pub tiles: Vec<Place>,
    pub eval: Eval,
    /// The players who vote, and their votes so far.
    pub voters: Vec<String>,
    pub votes: BTreeMap<String, bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Play,
    Exchange,
    Pass,
    Rejected,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub seq: u32,
    pub by: String,
    pub kind: Kind,
    /// Main word of a play (or the rejected one).
    #[serde(default)]
    pub word: String,
    pub score: i32,
    /// Tiles played or exchanged.
    pub count: usize,
    #[serde(default)]
    pub bingo: bool,
    /// The play went through a vote.
    #[serde(default)]
    pub voted: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LastPlay {
    pub seq: u32,
    pub by: String,
    pub eval: Eval,
    /// Covered a triple-word square.
    pub triple: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum EndReason {
    Out,
    Scoreless,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EndInfo {
    pub reason: EndReason,
    /// Who went out (reason Out).
    pub out: Option<String>,
    /// Points left on each rack, and the final adjustment per player.
    pub left: BTreeMap<String, i32>,
    pub delta: BTreeMap<String, i32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub seats: Vec<Seat>,
    pub turn: usize,
    pub board: String,
    pub bag: Vec<u8>,
    pub scoreless: u32,
    pub seq: u32,
    pub log: Vec<Event>,
    pub last: Option<LastPlay>,
    pub pending: Option<Pending>,
    pub end: Option<EndInfo>,
    pub winners: Vec<String>,
    pub round: u32,
    pub rng: Rng,
}

impl State {
    fn seat(&self, pid: &str) -> Option<usize> {
        self.seats.iter().position(|s| s.pid == pid)
    }
    pub fn grid(&self) -> [u8; CELLS] {
        let mut g = [b'.'; CELLS];
        for (i, b) in self.board.bytes().take(CELLS).enumerate() { g[i] = b; }
        g
    }
    fn draw(&mut self, s: usize) {
        while self.seats[s].rack.len() < RACK {
            let Some(t) = self.bag.pop() else { break };
            self.seats[s].rack.push(t);
        }
    }
    fn push_event(&mut self, e: Event) {
        self.log.push(e);
        if self.log.len() > 12 {
            self.log.remove(0);
        }
    }
}

// ---------------------------------------------------------------- scoring

const ERR_EMPTY: &str = "Place some tiles";
const ERR_RACK: &str = "Those tiles are not on your rack";
const ERR_SQUARE: &str = "That square is taken";
const ERR_BLANK: &str = "Pick a letter for the blank";
const ERR_LINE: &str = "Keep the tiles in one line";
const ERR_GAP: &str = "Leave no gaps";
const ERR_CENTRE: &str = "The first word covers the centre star";
const ERR_SHORT: &str = "A word needs two letters";
const ERR_CONNECT: &str = "Connect to the tiles on the board";

fn letter_of(rack_tile: u8, p: &Place) -> Option<u8> {
    if rack_tile == BLANK {
        let l = p.l.as_deref()?.as_bytes();
        if l.len() != 1 || !l[0].is_ascii_alphabetic() { return None; }
        Some(l[0].to_ascii_lowercase())
    } else {
        Some(rack_tile)
    }
}

/// Checks a placement against the board and a rack, and scores it.
/// Word knowledge is reported per word; unknown words do not make it fail.
pub fn evaluate(board: &[u8; CELLS], rack: &[u8], tiles: &[Place]) -> Result<Eval, &'static str> {
    if tiles.is_empty() { return Err(ERR_EMPTY); }
    if tiles.len() > rack.len() { return Err(ERR_RACK); }
    let mut used = [false; RACK + 1];
    let mut g = *board;
    let mut fresh = [false; CELLS];
    for p in tiles {
        if p.i >= rack.len() || p.i > RACK || used[p.i] { return Err(ERR_RACK); }
        used[p.i] = true;
        if p.r >= N || p.c >= N { return Err(ERR_SQUARE); }
        let k = p.r * N + p.c;
        if g[k] != b'.' { return Err(ERR_SQUARE); }
        g[k] = letter_of(rack[p.i], p).ok_or(ERR_BLANK)?;
        fresh[k] = true;
    }
    let rows: Vec<usize> = tiles.iter().map(|p| p.r).collect();
    let cols: Vec<usize> = tiles.iter().map(|p| p.c).collect();
    let one_row = rows.iter().all(|&r| r == rows[0]);
    let one_col = cols.iter().all(|&c| c == cols[0]);
    if !one_row && !one_col { return Err(ERR_LINE); }
    // No gaps between the first and last new tile.
    if tiles.len() > 1 {
        let (lo, hi, fixed) = if one_row {
            (*cols.iter().min().unwrap(), *cols.iter().max().unwrap(), rows[0])
        } else {
            (*rows.iter().min().unwrap(), *rows.iter().max().unwrap(), cols[0])
        };
        for x in lo..=hi {
            let k = if one_row { fixed * N + x } else { x * N + fixed };
            if g[k] == b'.' { return Err(ERR_GAP); }
        }
    }
    let empty_board = board.iter().all(|&b| b == b'.');
    if empty_board {
        if !fresh[CENTRE] { return Err(ERR_CENTRE); }
        if tiles.len() < 2 { return Err(ERR_SHORT); }
    } else {
        let touches = tiles.iter().any(|p| {
            let (r, c) = (p.r as i32, p.c as i32);
            [(0, 1), (1, 0), (0, -1), (-1, 0)].iter().any(|(dr, dc)| {
                let (rr, cc) = (r + dr, c + dc);
                (0..N as i32).contains(&rr) && (0..N as i32).contains(&cc) && board[(rr as usize) * N + cc as usize] != b'.'
            })
        });
        if !touches { return Err(ERR_CONNECT); }
    }

    // Words: along the line, then across each new tile.
    let mut words = Vec::new();
    let horiz_main = if tiles.len() > 1 { one_row } else {
        // A single tile: whichever direction forms the longer word leads.
        let h = run(&g, tiles[0].r, tiles[0].c, true).len();
        let v = run(&g, tiles[0].r, tiles[0].c, false).len();
        h >= v
    };
    let main = run(&g, tiles[0].r, tiles[0].c, horiz_main);
    if main.len() >= 2 { words.push(score_word(&g, &fresh, &main)); }
    for p in tiles {
        let cross = run(&g, p.r, p.c, !horiz_main);
        if cross.len() >= 2 { words.push(score_word(&g, &fresh, &cross)); }
    }
    if words.is_empty() { return Err(ERR_SHORT); }
    let bingo = tiles.len() == RACK;
    let score = words.iter().map(|w| w.score).sum::<i32>() + if bingo { BINGO } else { 0 };
    let cells = tiles
        .iter()
        .map(|p| {
            let b = g[p.r * N + p.c];
            Cell { r: p.r, c: p.c, l: (b.to_ascii_uppercase() as char).to_string(), blank: b.is_ascii_lowercase() }
        })
        .collect();
    Ok(Eval { cells, words, score, bingo })
}

/// The squares of the run of tiles through (r, c) in one direction.
fn run(g: &[u8; CELLS], r: usize, c: usize, horiz: bool) -> Vec<usize> {
    let at = |x: usize| if horiz { r * N + x } else { x * N + c };
    let mut lo = if horiz { c } else { r };
    while lo > 0 && g[at(lo - 1)] != b'.' { lo -= 1; }
    let mut hi = if horiz { c } else { r };
    while hi + 1 < N && g[at(hi + 1)] != b'.' { hi += 1; }
    (lo..=hi).map(at).collect()
}

fn score_word(g: &[u8; CELLS], fresh: &[bool; CELLS], cells: &[usize]) -> WordScore {
    let mut sum = 0;
    let mut mult = 1;
    for &k in cells {
        let mut v = value(g[k]);
        if fresh[k] {
            match premium(k / N, k % N) {
                1 => v *= 2,
                2 => v *= 3,
                3 => mult *= 2,
                4 => mult *= 3,
                _ => {}
            }
        }
        sum += v;
    }
    let word: String = cells.iter().map(|&k| g[k].to_ascii_uppercase() as char).collect();
    let known = is_word(&word);
    WordScore { word, score: sum * mult, known }
}

// ------------------------------------------------------------------ rules

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// The tentative placement on this phone, for its live score.
    Preview { tiles: Vec<Place> },
    Play { tiles: Vec<Place> },
    /// Swap these rack tiles for new ones (needs 7 or more in the bag).
    Exchange { idx: Vec<usize> },
    Pass,
    Vote { accept: bool },
    Rematch,
}

fn deal(players: &[(String, bool)], rng: &mut Rng) -> (Vec<Seat>, Vec<u8>) {
    let mut bag = full_bag();
    rng.shuffle(&mut bag);
    let mut seats: Vec<Seat> = players
        .iter()
        .map(|(pid, bot)| Seat { pid: pid.clone(), rack: vec![], score: 0, bot: *bot, buzz: 0, preview: vec![] })
        .collect();
    for s in seats.iter_mut() {
        for _ in 0..RACK {
            if let Some(t) = bag.pop() { s.rack.push(t); }
        }
    }
    (seats, bag)
}

fn rack_points(rack: &[u8]) -> i32 {
    rack.iter().map(|&t| value(t)).sum()
}

fn finish(state: &mut State, reason: EndReason) {
    let left: BTreeMap<String, i32> = state.seats.iter().map(|s| (s.pid.clone(), rack_points(&s.rack))).collect();
    let mut delta: BTreeMap<String, i32> = BTreeMap::new();
    let out = if reason == EndReason::Out { Some(state.seats[state.turn].pid.clone()) } else { None };
    match &out {
        Some(o) => {
            let total: i32 = left.values().sum();
            for s in &state.seats {
                delta.insert(s.pid.clone(), if &s.pid == o { total } else { -left[&s.pid] });
            }
        }
        None => {
            for s in &state.seats { delta.insert(s.pid.clone(), -left[&s.pid]); }
        }
    }
    for s in state.seats.iter_mut() { s.score += delta[&s.pid]; }
    let best = state.seats.iter().map(|s| s.score).max().unwrap_or(0);
    state.winners = state.seats.iter().filter(|s| s.score == best).map(|s| s.pid.clone()).collect();
    state.end = Some(EndInfo { reason, out, left, delta });
    state.phase = Phase::Over;
    state.pending = None;
    for s in state.seats.iter_mut() { s.preview.clear(); }
}

/// Ends the turn: checks the end of the game, otherwise passes the turn on.
fn next_turn(state: &mut State) {
    if state.seats[state.turn].rack.is_empty() && state.bag.is_empty() {
        finish(state, EndReason::Out);
    } else if state.scoreless >= SCORELESS_END {
        finish(state, EndReason::Scoreless);
    } else {
        state.turn = (state.turn + 1) % state.seats.len();
    }
}

fn apply_play(state: &mut State, s: usize, tiles: &[Place], eval: Eval, voted: bool) {
    let mut g = state.grid();
    let rack = state.seats[s].rack.clone();
    for p in tiles {
        g[p.r * N + p.c] = letter_of(rack[p.i], p).unwrap_or(b'?');
    }
    state.board = g.iter().map(|&b| b as char).collect();
    let mut idx: Vec<usize> = tiles.iter().map(|p| p.i).collect();
    idx.sort_unstable_by(|a, b| b.cmp(a));
    for i in idx { state.seats[s].rack.remove(i); }
    state.seats[s].score += eval.score;
    state.seats[s].preview.clear();
    state.draw(s);
    if eval.score > 0 { state.scoreless = 0 } else { state.scoreless += 1 }
    state.seq += 1;
    let triple = tiles.iter().any(|p| premium(p.r, p.c) == 4);
    let by = state.seats[s].pid.clone();
    state.push_event(Event {
        seq: state.seq, by: by.clone(), kind: Kind::Play, word: eval.words[0].word.clone(), score: eval.score,
        count: tiles.len(), bingo: eval.bingo, voted,
    });
    state.last = Some(LastPlay { seq: state.seq, by, eval, triple });
    next_turn(state);
}

/// Settles a vote once its outcome is certain.
fn settle_vote(state: &mut State) {
    let Some(p) = &state.pending else { return };
    let n = p.voters.len();
    let yes = p.votes.values().filter(|&&v| v).count();
    let no = p.votes.values().filter(|&&v| !v).count();
    let accepted = yes * 2 > n;
    let rejected = no * 2 >= n && n > 0; // a tie rejects
    if !accepted && !rejected { return; }
    let p = state.pending.take().unwrap();
    state.phase = Phase::Play;
    let s = state.seat(&p.by).unwrap();
    if accepted {
        apply_play(state, s, &p.tiles, p.eval, true);
    } else {
        state.seats[s].buzz += 1;
        state.seats[s].preview.clear();
        state.scoreless += 1;
        state.seq += 1;
        let word = p.eval.words.iter().find(|w| !w.known).map(|w| w.word.clone()).unwrap_or_default();
        state.push_event(Event {
            seq: state.seq, by: p.by.clone(), kind: Kind::Rejected, word, score: 0, count: p.tiles.len(), bingo: false, voted: true,
        });
        next_turn(state);
    }
}

pub struct Scrabble;

impl Game for Scrabble {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let mut rng = Rng::new(seed);
        let ps: Vec<(String, bool)> = players.iter().map(|p| (p.pid.clone(), p.bot)).collect();
        let (seats, bag) = deal(&ps, &mut rng);
        State {
            phase: Phase::Play,
            order: players.iter().map(|p| p.pid.clone()).collect(),
            seats,
            turn: 0,
            board: ".".repeat(CELLS),
            bag,
            scoreless: 0,
            seq: 0,
            log: vec![],
            last: None,
            pending: None,
            end: None,
            winners: vec![],
            round: 1,
            rng,
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        let Some(s) = state.seat(pid) else { return };
        let my_turn = state.phase == Phase::Play && state.turn == s;
        match a {
            Action::Preview { tiles } => {
                if state.phase != Phase::Over && tiles.len() <= RACK {
                    state.seats[s].preview = tiles;
                }
            }
            Action::Play { tiles } if my_turn => {
                let Ok(eval) = evaluate(&state.grid(), &state.seats[s].rack, &tiles) else { return };
                if eval.all_known() {
                    apply_play(state, s, &tiles, eval, false);
                } else {
                    let voters: Vec<String> = state.seats.iter().filter(|x| x.pid != pid).map(|x| x.pid.clone()).collect();
                    state.seats[s].preview = tiles.clone();
                    state.pending = Some(Pending { by: pid.into(), tiles, eval, voters, votes: BTreeMap::new() });
                    state.phase = Phase::Vote;
                    state.seq += 1;
                    if state.pending.as_ref().unwrap().voters.is_empty() {
                        // Nobody to ask: the play stands.
                        let p = state.pending.take().unwrap();
                        state.phase = Phase::Play;
                        apply_play(state, s, &p.tiles, p.eval, true);
                    }
                }
            }
            Action::Exchange { idx } if my_turn => {
                let rack_len = state.seats[s].rack.len();
                let mut idx = idx;
                idx.sort_unstable();
                idx.dedup();
                if idx.is_empty() || state.bag.len() < RACK || idx.iter().any(|&i| i >= rack_len) { return; }
                let mut out = Vec::new();
                for &i in idx.iter().rev() { out.push(state.seats[s].rack.remove(i)); }
                state.draw(s);
                state.bag.extend(out);
                let mut bag = std::mem::take(&mut state.bag);
                state.rng.shuffle(&mut bag);
                state.bag = bag;
                state.seats[s].preview.clear();
                state.scoreless += 1;
                state.seq += 1;
                state.push_event(Event {
                    seq: state.seq, by: pid.into(), kind: Kind::Exchange, word: String::new(), score: 0, count: idx.len(), bingo: false, voted: false,
                });
                next_turn(state);
            }
            Action::Pass if my_turn => {
                state.scoreless += 1;
                state.seq += 1;
                state.seats[s].preview.clear();
                state.push_event(Event {
                    seq: state.seq, by: pid.into(), kind: Kind::Pass, word: String::new(), score: 0, count: 0, bingo: false, voted: false,
                });
                next_turn(state);
            }
            Action::Vote { accept } if state.phase == Phase::Vote => {
                let Some(p) = state.pending.as_mut() else { return };
                if !p.voters.iter().any(|v| v == pid) || p.votes.contains_key(pid) { return; }
                p.votes.insert(pid.into(), accept);
                state.seq += 1;
                settle_vote(state);
            }
            Action::Rematch if state.phase == Phase::Over => {
                // The next player in the old order starts.
                state.order.rotate_left(1);
                let ps: Vec<(String, bool)> = state
                    .order
                    .iter()
                    .map(|pid| (pid.clone(), state.seats.iter().find(|x| &x.pid == pid).is_some_and(|x| x.bot)))
                    .collect();
                let (seats, bag) = deal(&ps, &mut state.rng);
                state.seats = seats;
                state.bag = bag;
                state.board = ".".repeat(CELLS);
                state.turn = 0;
                state.phase = Phase::Play;
                state.scoreless = 0;
                state.seq += 1;
                state.log.clear();
                state.last = None;
                state.pending = None;
                state.end = None;
                state.winners.clear();
                state.round += 1;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Plays the best word it finds (weaker seats pick less greedily),
    /// exchanges or passes when nothing fits, and votes on unknown words.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        bot::bot(state, pid)
    }

    fn public_view(state: &State) -> Public {
        let cur = &state.seats[state.turn];
        Public {
            phase: state.phase,
            order: state.order.clone(),
            turn: cur.pid.clone(),
            board: state.board.clone(),
            premiums: premium_string(),
            players: state
                .seats
                .iter()
                .map(|s| PublicSeat { pid: s.pid.clone(), score: s.score, tiles: s.rack.len() })
                .collect(),
            bag: state.bag.len(),
            scoreless: state.scoreless,
            seq: state.seq,
            log: state.log.clone(),
            last: state.last.clone(),
            pending: state.pending.as_ref().map(|p| PublicPending {
                by: p.by.clone(),
                eval: p.eval.clone(),
                voters: p.voters.clone(),
                votes: p.votes.clone(),
            }),
            placing: state.phase == Phase::Play && !cur.preview.is_empty(),
            end: state.end.clone(),
            winners: state.winners.clone(),
            round: state.round,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(s) = state.seat(pid) else {
            return Private { public, spectator: true, ..Default::default() };
        };
        let seat = &state.seats[s];
        let my_turn = state.phase == Phase::Play && state.turn == s;
        let preview = (!seat.preview.is_empty()).then(|| {
            let r = evaluate(&state.grid(), &seat.rack, &seat.preview);
            PreviewView {
                tiles: seat.preview.clone(),
                error: r.as_ref().err().map(|e| e.to_string()),
                eval: r.ok(),
            }
        });
        let can_vote = state.pending.as_ref().is_some_and(|p| p.voters.iter().any(|v| v == pid) && !p.votes.contains_key(pid));
        let my_vote = state.pending.as_ref().and_then(|p| p.votes.get(pid).copied());
        Private {
            public,
            spectator: false,
            me: pid.into(),
            rack: seat.rack.iter().map(|&t| (t as char).to_string()).collect(),
            values: seat.rack.iter().map(|&t| value(t)).collect(),
            my_turn,
            can_exchange: my_turn && state.bag.len() >= RACK,
            preview,
            can_vote,
            my_vote,
            buzz: seat.buzz,
        }
    }
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct PublicSeat {
    pub pid: String,
    pub score: i32,
    /// Tiles on the rack (the letters stay private).
    pub tiles: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct PublicPending {
    pub by: String,
    pub eval: Eval,
    pub voters: Vec<String>,
    pub votes: BTreeMap<String, bool>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: String,
    pub board: String,
    pub premiums: String,
    pub players: Vec<PublicSeat>,
    pub bag: usize,
    pub scoreless: u32,
    pub seq: u32,
    pub log: Vec<Event>,
    pub last: Option<LastPlay>,
    pub pending: Option<PublicPending>,
    /// The player on turn has tiles out on their phone.
    pub placing: bool,
    pub end: Option<EndInfo>,
    pub winners: Vec<String>,
    pub round: u32,
}

impl Default for Public {
    fn default() -> Self {
        Public {
            phase: Phase::Play, order: vec![], turn: String::new(), board: String::new(), premiums: String::new(),
            players: vec![], bag: 0, scoreless: 0, seq: 0, log: vec![], last: None, pending: None, placing: false,
            end: None, winners: vec![], round: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PreviewView {
    /// The placement this preview is for.
    pub tiles: Vec<Place>,
    pub eval: Option<Eval>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct Private {
    #[serde(flatten)]
    pub public: Public,
    pub spectator: bool,
    pub me: String,
    /// Rack letters; "?" is a blank.
    pub rack: Vec<String>,
    pub values: Vec<i32>,
    pub my_turn: bool,
    pub can_exchange: bool,
    pub preview: Option<PreviewView>,
    pub can_vote: bool,
    pub my_vote: Option<bool>,
    pub buzz: u32,
}

export_game!(Scrabble);

#[cfg(test)]
mod tests;
