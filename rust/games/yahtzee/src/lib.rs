//! Yahtzee. Thirteen rounds; on your turn roll five dice up to three times,
//! holding any between rolls, then score the dice in one empty box of your
//! scorecard (or scratch a box for 0). Upper section bonus of 35 at 63 or
//! more, a 100-point bonus for every extra Yahtzee and the official (forced)
//! joker rules. Highest total wins.
//!
//! There is no hidden information except the RNG: the main screen shows every
//! scorecard and what each open box would score for the current dice, and
//! each phone gets the same table plus its own buttons.

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const ROLLS: u8 = 3;
pub const BOXES: usize = 13;
pub const UPPER_BONUS: u16 = 35;
pub const UPPER_TARGET: u16 = 63;
pub const YAHTZEE_BONUS: u16 = 100;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Cat {
    Ones,
    Twos,
    Threes,
    Fours,
    Fives,
    Sixes,
    ThreeKind,
    FourKind,
    FullHouse,
    SmallStraight,
    LargeStraight,
    Yahtzee,
    Chance,
}

pub const CATS: [Cat; BOXES] = [
    Cat::Ones,
    Cat::Twos,
    Cat::Threes,
    Cat::Fours,
    Cat::Fives,
    Cat::Sixes,
    Cat::ThreeKind,
    Cat::FourKind,
    Cat::FullHouse,
    Cat::SmallStraight,
    Cat::LargeStraight,
    Cat::Yahtzee,
    Cat::Chance,
];

impl Cat {
    pub fn idx(self) -> usize {
        CATS.iter().position(|&c| c == self).unwrap()
    }
    pub fn upper(self) -> bool {
        self.idx() < 6
    }
}

// ---------------------------------------------------------------- scoring

/// How many of each face (index 0 = ones).
pub fn counts(dice: &[u8; 5]) -> [u8; 6] {
    let mut c = [0u8; 6];
    for &d in dice {
        if (1..=6).contains(&d) {
            c[d as usize - 1] += 1;
        }
    }
    c
}

fn sum(dice: &[u8; 5]) -> u16 {
    dice.iter().map(|&d| d as u16).sum()
}

fn run(c: &[u8; 6], len: usize) -> bool {
    (0..=6 - len).any(|s| c[s..s + len].iter().all(|&n| n > 0))
}

pub fn is_yahtzee(dice: &[u8; 5]) -> bool {
    counts(dice).contains(&5)
}

pub fn is_large_straight(dice: &[u8; 5]) -> bool {
    run(&counts(dice), 5)
}

/// What the dice score in a box under the normal rules.
pub fn score(cat: Cat, dice: &[u8; 5]) -> u16 {
    let c = counts(dice);
    let max = *c.iter().max().unwrap();
    match cat {
        Cat::Ones | Cat::Twos | Cat::Threes | Cat::Fours | Cat::Fives | Cat::Sixes => {
            let face = cat.idx() + 1;
            c[face - 1] as u16 * face as u16
        }
        Cat::ThreeKind => if max >= 3 { sum(dice) } else { 0 },
        Cat::FourKind => if max >= 4 { sum(dice) } else { 0 },
        Cat::FullHouse => if c.contains(&3) && c.contains(&2) { 25 } else { 0 },
        Cat::SmallStraight => if run(&c, 4) { 30 } else { 0 },
        Cat::LargeStraight => if run(&c, 5) { 40 } else { 0 },
        Cat::Yahtzee => if max == 5 { 50 } else { 0 },
        Cat::Chance => sum(dice),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Sheet {
    /// One entry per box in `CATS` order; `None` while the box is open.
    pub boxes: [Option<u16>; BOXES],
    /// Extra Yahtzees scored while the Yahtzee box held 50.
    pub yahtzee_bonus: u16,
}

impl Sheet {
    pub fn get(&self, cat: Cat) -> Option<u16> {
        self.boxes[cat.idx()]
    }
    pub fn open(&self, cat: Cat) -> bool {
        self.get(cat).is_none()
    }
    pub fn full(&self) -> bool {
        self.boxes.iter().all(|b| b.is_some())
    }
    pub fn filled(&self) -> usize {
        self.boxes.iter().filter(|b| b.is_some()).count()
    }
    pub fn upper(&self) -> u16 {
        self.boxes[..6].iter().flatten().sum()
    }
    pub fn bonus(&self) -> u16 {
        if self.upper() >= UPPER_TARGET { UPPER_BONUS } else { 0 }
    }
    pub fn lower(&self) -> u16 {
        self.boxes[6..].iter().flatten().sum()
    }
    pub fn total(&self) -> u16 {
        self.upper() + self.bonus() + self.lower() + self.yahtzee_bonus * YAHTZEE_BONUS
    }

    /// What each box may take for these dice: `None` for a box that is
    /// filled or (under the joker rules) not allowed. Zero is a scratch.
    pub fn options(&self, dice: &[u8; 5]) -> [Option<u16>; BOXES] {
        let mut out = [None; BOXES];
        if !dice.iter().all(|d| (1..=6).contains(d)) {
            return out;
        }
        let joker = is_yahtzee(dice) && !self.open(Cat::Yahtzee);
        if !joker {
            for cat in CATS {
                if self.open(cat) {
                    out[cat.idx()] = Some(score(cat, dice));
                }
            }
            return out;
        }
        // Joker rules: the matching upper box first, then any lower box at
        // full value, and only then a zero in an open upper box.
        let face = dice[0] as usize;
        let mine = CATS[face - 1];
        if self.open(mine) {
            out[mine.idx()] = Some(score(mine, dice));
            return out;
        }
        let lower_open = CATS[6..].iter().any(|&c| self.open(c));
        for cat in CATS {
            if !self.open(cat) {
                continue;
            }
            out[cat.idx()] = if lower_open {
                match cat {
                    Cat::ThreeKind | Cat::FourKind | Cat::Chance => Some(sum(dice)),
                    Cat::FullHouse => Some(25),
                    Cat::SmallStraight => Some(30),
                    Cat::LargeStraight => Some(40),
                    _ => None,
                }
            } else {
                cat.upper().then_some(0)
            };
        }
        out
    }

    /// Whether scoring these dice now earns the +100 Yahtzee bonus.
    pub fn earns_bonus(&self, dice: &[u8; 5]) -> bool {
        is_yahtzee(dice) && self.get(Cat::Yahtzee) == Some(50)
    }
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Play,
    Over,
}

/// The latest roll, so both screens can tumble the dice that moved.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RollEvt {
    pub seq: u32,
    pub by: String,
    /// Which roll of the turn this was (1..=3).
    pub n: u8,
    pub dice: [u8; 5],
    /// The dice that were thrown (not held).
    pub rolled: [bool; 5],
    /// "yahtzee", "large" or "small" for a roll worth a fanfare.
    pub moment: Option<String>,
}

/// The latest scored box.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScoreEvt {
    pub seq: u32,
    pub by: String,
    pub cat: Cat,
    pub points: u16,
    pub dice: [u8; 5],
    /// This box earned the +100 Yahtzee bonus.
    pub yahtzee_bonus: bool,
    /// This box took the upper section to 63 or more.
    pub upper_bonus: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: usize,
    pub sheets: BTreeMap<String, Sheet>,
    pub dice: [u8; 5],
    pub held: [bool; 5],
    /// Rolls used this turn (0..=3).
    pub rolls: u8,
    pub seq: u32,
    pub last_roll: Option<RollEvt>,
    pub last_score: Option<ScoreEvt>,
    pub winners: Vec<String>,
    /// Counts rematches, so screens know a new game started.
    pub game: u32,
    pub rng: Rng,
}

impl State {
    pub fn current(&self) -> &str {
        &self.order[self.turn]
    }
    fn my_turn(&self, pid: &str) -> bool {
        self.phase == Phase::Play && self.current() == pid
    }
    pub fn round(&self) -> usize {
        (self.sheets[self.current()].filled() + 1).min(BOXES)
    }
    fn reset_turn(&mut self) {
        self.rolls = 0;
        self.held = [false; 5];
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Throw every die that is not held.
    Roll,
    /// Toggle holding one die.
    Hold { i: usize },
    /// Set which dice are held.
    Keep { held: [bool; 5] },
    /// Score the dice in an open box.
    Score { cat: Cat },
    /// After the game: play again, the next player starts.
    Rematch,
}

fn fresh_sheets(order: &[String]) -> BTreeMap<String, Sheet> {
    order.iter().map(|p| (p.clone(), Sheet::default())).collect()
}

fn roll_moment(dice: &[u8; 5]) -> Option<String> {
    let c = counts(dice);
    if c.contains(&5) {
        Some("yahtzee".into())
    } else if run(&c, 5) {
        Some("large".into())
    } else {
        None
    }
}

pub struct Yahtzee;

impl Game for Yahtzee {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        State {
            phase: Phase::Play,
            sheets: fresh_sheets(&order),
            order,
            turn: 0,
            dice: [1, 2, 3, 4, 5],
            held: [false; 5],
            rolls: 0,
            seq: 0,
            last_roll: None,
            last_score: None,
            winners: vec![],
            game: 1,
            rng: Rng::new(seed),
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.sheets.contains_key(pid) {
            return;
        }
        match a {
            Action::Roll => {
                if !state.my_turn(pid) || state.rolls >= ROLLS {
                    return;
                }
                if state.rolls == 0 {
                    state.held = [false; 5];
                }
                let rolled = state.held.map(|h| !h);
                if !rolled.iter().any(|&r| r) {
                    return; // everything held: nothing to throw
                }
                for i in 0..5 {
                    if rolled[i] {
                        state.dice[i] = state.rng.d6();
                    }
                }
                state.rolls += 1;
                state.seq += 1;
                state.last_roll = Some(RollEvt {
                    seq: state.seq,
                    by: pid.into(),
                    n: state.rolls,
                    dice: state.dice,
                    rolled,
                    moment: roll_moment(&state.dice),
                });
            }
            Action::Hold { i } => {
                if state.my_turn(pid) && (1..ROLLS).contains(&state.rolls) && i < 5 {
                    state.held[i] = !state.held[i];
                }
            }
            Action::Keep { held } => {
                if state.my_turn(pid) && (1..ROLLS).contains(&state.rolls) {
                    state.held = held;
                }
            }
            Action::Score { cat } => {
                if !state.my_turn(pid) || state.rolls == 0 {
                    return;
                }
                let dice = state.dice;
                let sheet = state.sheets.get_mut(pid).unwrap();
                let Some(points) = sheet.options(&dice)[cat.idx()] else { return };
                let bonus = sheet.earns_bonus(&dice);
                let had_upper = sheet.bonus() > 0;
                sheet.boxes[cat.idx()] = Some(points);
                if bonus {
                    sheet.yahtzee_bonus += 1;
                }
                let upper_bonus = !had_upper && sheet.bonus() > 0;
                state.seq += 1;
                state.last_score = Some(ScoreEvt {
                    seq: state.seq, by: pid.into(), cat, points, dice, yahtzee_bonus: bonus, upper_bonus,
                });
                state.reset_turn();
                state.turn = (state.turn + 1) % state.order.len();
                if state.sheets.values().all(|s| s.full()) {
                    state.phase = Phase::Over;
                    let best = state.sheets.values().map(|s| s.total()).max().unwrap_or(0);
                    state.winners = state.order.iter().filter(|p| state.sheets[*p].total() == best).cloned().collect();
                }
            }
            Action::Rematch => {
                if state.phase != Phase::Over {
                    return;
                }
                // The next player starts the rematch.
                state.order.rotate_left(1);
                state.sheets = fresh_sheets(&state.order);
                state.phase = Phase::Play;
                state.turn = 0;
                state.reset_turn();
                state.last_roll = None;
                state.last_score = None;
                state.winners.clear();
                state.game += 1;
            }
        }
    }

    const BOTS: bool = true;

    /// Rolls, then holds toward the dice with the best expected value
    /// (an exact look-ahead over the rolls left), then scores the box that
    /// beats its usual worth the most. One action per call.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        if !state.my_turn(pid) {
            return None;
        }
        if state.rolls == 0 {
            return Some(Action::Roll);
        }
        let sheet = &state.sheets[pid];
        if state.rolls < ROLLS {
            let brain = Brain::new(sheet);
            let keep = brain.best_keep(&state.dice, ROLLS - state.rolls);
            match keep {
                Some(held) if held != state.held => return Some(Action::Keep { held }),
                Some(_) => return Some(Action::Roll),
                None => {} // keeping everything: score now
            }
        }
        best_box(sheet, &state.dice).map(|cat| Action::Score { cat })
    }

    fn public_view(state: &State) -> Public {
        let dice_live = state.rolls > 0;
        let cur = state.current();
        let sheet = &state.sheets[cur];
        let potential = if dice_live && state.phase == Phase::Play { sheet.options(&state.dice) } else { [None; BOXES] };
        Public {
            phase: state.phase,
            order: state.order.clone(),
            turn: cur.to_string(),
            round: state.round(),
            rolls: state.rolls,
            dice: state.dice,
            held: state.held,
            potential,
            bonus_now: dice_live && state.phase == Phase::Play && sheet.earns_bonus(&state.dice),
            sheets: state.order.iter().map(|p| (p.clone(), SheetView::of(&state.sheets[p]))).collect(),
            seq: state.seq,
            last_roll: state.last_roll.clone(),
            last_score: state.last_score.clone(),
            winners: state.winners.clone(),
            game: state.game,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        if !state.sheets.contains_key(pid) {
            return Private { public, spectator: true, mine: None };
        }
        let mine = state.my_turn(pid);
        let best = if mine && state.rolls > 0 { best_box(&state.sheets[pid], &state.dice) } else { None };
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                my_turn: mine,
                can_roll: mine && state.rolls < ROLLS,
                can_hold: mine && (1..ROLLS).contains(&state.rolls),
                can_score: mine && state.rolls > 0,
                best,
            }),
        }
    }
}

// -------------------------------------------------------------------- bot

/// The usual worth of each box over a game, so a bot scores where the dice
/// beat the average most and scratches where it hurts least.
const PAR: [f64; BOXES] = [2.1, 5.3, 8.6, 12.2, 15.7, 19.2, 21.7, 13.1, 22.6, 29.5, 32.7, 16.9, 22.0];

/// How good it is to score `points` in `cat` now, for a bot.
fn box_value(sheet: &Sheet, cat: Cat, points: u16) -> f64 {
    let mut v = points as f64 - PAR[cat.idx()];
    if cat.upper() && sheet.upper() < UPPER_TARGET {
        // Push toward the upper bonus: three of a face is par.
        let face = (cat.idx() + 1) as f64;
        let open_upper = CATS[..6].iter().filter(|&&c| sheet.open(c)).count() as f64;
        let need = (UPPER_TARGET - sheet.upper()) as f64;
        let reach: f64 = CATS[..6].iter().filter(|&&c| sheet.open(c)).map(|c| 5.0 * (c.idx() + 1) as f64).sum();
        if reach >= need {
            let weight = if open_upper <= 2.0 { 1.4 } else { 1.0 };
            v += weight * (points as f64 - 3.0 * face);
        }
        // Crossing 63 with this box earns 35 outright.
        if sheet.upper() + points >= UPPER_TARGET {
            v += UPPER_BONUS as f64 * 0.6;
        }
    }
    if cat == Cat::Yahtzee && points == 0 {
        // Scratching the Yahtzee also gives up every future 100 bonus.
        v -= 4.0;
    }
    v
}

/// The box a bot scores these dice in.
pub fn best_box(sheet: &Sheet, dice: &[u8; 5]) -> Option<Cat> {
    let opts = sheet.options(dice);
    CATS.iter()
        .filter_map(|&c| opts[c.idx()].map(|p| (c, box_value(sheet, c, p))))
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
        .map(|(c, _)| c)
}

type Counts = [u8; 6];

fn dice_of(c: &Counts) -> [u8; 5] {
    let mut d = [0u8; 5];
    let mut k = 0;
    for f in 0..6 {
        for _ in 0..c[f] {
            if k < 5 {
                d[k] = f as u8 + 1;
                k += 1;
            }
        }
    }
    d
}

fn add(a: &Counts, b: &Counts) -> Counts {
    let mut c = *a;
    for i in 0..6 {
        c[i] += b[i];
    }
    c
}

/// Every sub-multiset of `c`.
fn subsets(c: &Counts) -> Vec<Counts> {
    let mut out = vec![[0u8; 6]];
    for f in 0..6 {
        let mut next = Vec::new();
        for s in &out {
            for n in 0..=c[f] {
                let mut t = *s;
                t[f] = n;
                next.push(t);
            }
        }
        out = next;
    }
    out
}

/// Exact look-ahead over the dice that can still be thrown this turn.
struct Brain<'a> {
    sheet: &'a Sheet,
    /// Outcomes of throwing k dice, as face counts with their chance.
    throws: Vec<Rc<Vec<(Counts, f64)>>>,
    /// Value of standing on five dice with n throws left.
    stand: Vec<HashMap<Counts, f64>>,
    /// Expected value of keeping some dice with n throws left (n >= 1).
    keep: Vec<HashMap<Counts, f64>>,
}

impl<'a> Brain<'a> {
    fn new(sheet: &'a Sheet) -> Self {
        let mut throws = vec![Rc::new(vec![([0u8; 6], 1.0)])];
        for k in 1..=5usize {
            let mut m: BTreeMap<Counts, f64> = BTreeMap::new();
            let total = 6usize.pow(k as u32);
            for code in 0..total {
                let mut c = [0u8; 6];
                let mut x = code;
                for _ in 0..k {
                    c[x % 6] += 1;
                    x /= 6;
                }
                *m.entry(c).or_default() += 1.0 / total as f64;
            }
            throws.push(Rc::new(m.into_iter().collect()));
        }
        Brain { sheet, throws, stand: vec![HashMap::new(); ROLLS as usize], keep: vec![HashMap::new(); ROLLS as usize] }
    }

    /// Value of five dice when scoring now.
    fn now(&self, c: &Counts) -> f64 {
        let dice = dice_of(c);
        let opts = self.sheet.options(&dice);
        let extra = if self.sheet.earns_bonus(&dice) { YAHTZEE_BONUS as f64 } else { 0.0 };
        CATS.iter()
            .filter_map(|&cat| opts[cat.idx()].map(|p| box_value(self.sheet, cat, p)))
            .fold(f64::MIN, f64::max)
            + extra
    }

    /// Value of five dice with `left` throws still allowed.
    fn stand(&mut self, c: &Counts, left: u8) -> f64 {
        if left == 0 {
            if let Some(&v) = self.stand[0].get(c) {
                return v;
            }
            let v = self.now(c);
            self.stand[0].insert(*c, v);
            return v;
        }
        if let Some(&v) = self.stand[left as usize].get(c) {
            return v;
        }
        let mut best = f64::MIN;
        for k in subsets(c) {
            best = best.max(self.kept(&k, left));
        }
        self.stand[left as usize].insert(*c, best);
        best
    }

    /// Expected value of keeping `k` and throwing the rest, `left` throws allowed.
    fn kept(&mut self, k: &Counts, left: u8) -> f64 {
        let held: u8 = k.iter().sum();
        if held == 5 {
            return self.stand(k, 0);
        }
        if let Some(&v) = self.keep[left as usize - 1].get(k) {
            return v;
        }
        let outs = Rc::clone(&self.throws[5 - held as usize]);
        let mut ev = 0.0;
        for &(o, p) in outs.iter() {
            ev += p * self.stand(&add(k, &o), left - 1);
        }
        self.keep[left as usize - 1].insert(*k, ev);
        ev
    }

    /// Which dice to hold before the next throw, or `None` to score now.
    fn best_keep(mut self, dice: &[u8; 5], left: u8) -> Option<[bool; 5]> {
        let c = counts(dice);
        let mut best = (self.now(&c), c);
        for k in subsets(&c) {
            if k == c {
                continue;
            }
            let v = self.kept(&k, left);
            if v > best.0 + 1e-9 {
                best = (v, k);
            }
        }
        if best.1 == c {
            return None;
        }
        // Map the kept faces back onto dice positions.
        let mut want = best.1;
        let mut held = [false; 5];
        for i in 0..5 {
            let f = dice[i] as usize - 1;
            if want[f] > 0 {
                want[f] -= 1;
                held[i] = true;
            }
        }
        Some(held)
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct SheetView {
    pub boxes: [Option<u16>; BOXES],
    pub upper: u16,
    pub bonus: u16,
    pub lower: u16,
    pub yahtzee_bonus: u16,
    pub total: u16,
    pub filled: usize,
}

impl SheetView {
    fn of(s: &Sheet) -> Self {
        SheetView {
            boxes: s.boxes,
            upper: s.upper(),
            bonus: s.bonus(),
            lower: s.lower(),
            yahtzee_bonus: s.yahtzee_bonus,
            total: s.total(),
            filled: s.filled(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: String,
    pub round: usize,
    pub rolls: u8,
    pub dice: [u8; 5],
    pub held: [bool; 5],
    /// What each box of the current player would score now (`null` when
    /// filled, not allowed, or before the first roll).
    pub potential: [Option<u16>; BOXES],
    /// The current dice would earn the +100 Yahtzee bonus.
    pub bonus_now: bool,
    pub sheets: BTreeMap<String, SheetView>,
    pub seq: u32,
    pub last_roll: Option<RollEvt>,
    pub last_score: Option<ScoreEvt>,
    pub winners: Vec<String>,
    pub game: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub my_turn: bool,
    pub can_roll: bool,
    pub can_hold: bool,
    pub can_score: bool,
    /// The box a bot would pick, as a hint.
    pub best: Option<Cat>,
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

export_game!(Yahtzee);

#[cfg(test)]
mod tests;
