//! Family Feud: two families guess the most popular answers to a survey
//! question. The main screen is the answer board; every phone is a buzzer and,
//! on your turn, a text box for your answer.
//!
//! Rules:
//! - 2–8 players in two families, dealt alternately and switchable before
//!   the start. Four rounds worth single, single, double and triple points.
//! - Face-off: one player of each family is at the buzzers (each round the
//!   next member). The first buzz answers; the top answer wins at once,
//!   otherwise the other player answers too and the higher answer wins. When
//!   both miss, the buzzers open again. The winner chooses to play or pass.
//! - The family in control answers in turn (members rotate). A hidden answer
//!   flips over and its points go into the round's bank; a miss or an answer
//!   already on the board is a strike. Uncovering every answer wins the bank.
//! - Three strikes: the other family gets one answer to steal the bank (plus
//!   that answer's points); if it misses, the family in control keeps it.
//! - Answers are typed and matched generously (see `matcher`). When nothing
//!   matches, a person's family may ask the host seat to accept it anyway; an
//!   accepted answer counts as the closest answer still hidden. Bots trust
//!   the matcher, and a bot host rejects.
//! - House rule (on by default): Fast Money. The winning family answers five
//!   new questions, one member after another, and wins it by reaching 100
//!   points. It does not change the scores. A tie skips it.
//! - Your own survey: before the start any player can paste questions
//!   (`Question | answer = 38 | answer / other wording = 24 | …`) and play
//!   them only (at least four, one per round) or mixed with the built-in
//!   bank. Bots don't know those answers and guess right less often.
//! - Buzz order is action order: the rules never read a clock.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub mod matcher;
pub mod survey;
pub use couchlink_content::PackInfo;
use survey::{bank, packs, parse_survey, Question};

pub const MULTS: [u32; 4] = [1, 1, 2, 3];
pub const ROUNDS: usize = MULTS.len();
pub const MAX_STRIKES: u32 = 3;
pub const FAST_QS: usize = 5;
pub const FAST_TARGET: u32 = 100;
pub const MAX_LEN: usize = 40;
/// "Mine only" needs a question for every round.
pub const MIN_MINE: usize = ROUNDS;
/// The built-in packs switched on must hold every round and Fast Money.
pub const MIN_PACKS: usize = ROUNDS + FAST_QS;
/// How likely a bot is to come up with an answer on a survey it has never seen.
pub const BOT_CUSTOM_KNOW: f64 = 0.4;

/// Where the questions come from.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ListMode {
    /// The built-in survey bank.
    #[default]
    Builtin,
    /// Only the pasted questions.
    Mine,
    /// The pasted questions first, alternating with built-in ones.
    Mix,
}

const FAMILY_NAMES: &[&str] = &[
    "Appleton", "Bramble", "Cobble", "Dimple", "Fiddle", "Goodwin", "Huckle", "Juniper", "Kettle", "Lemon",
    "Marble", "Noodle", "Pepper", "Quill", "Rumble", "Sprout", "Tumble", "Waffle", "Pickle", "Button",
];

// ----------------------------------------------------------------- state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Picking families.
    Teams,
    /// Face-off: the two players at the buzzers.
    Buzz,
    /// `answerer` types an answer.
    Answer,
    /// An answer matched nothing: its family may ask the host to accept it.
    Judge,
    /// The face-off winner plays or passes.
    Choose,
    /// The round's bank is paid out and the whole board is shown.
    RoundEnd,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// The first face-off answer.
    FaceFirst,
    /// The other face-off player answers.
    FaceSecond,
    /// The family in control answers in turn.
    Play,
    /// The other family's one answer after three strikes.
    Steal,
    /// Fast Money.
    Fast,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Team {
    pub name: String,
    pub members: Vec<String>,
    pub score: u32,
    /// Index into `members` of whoever answers next.
    pub next: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    /// Bot: how well it knows what people say, 0..1.
    pub acc: f64,
    /// Bot: the face-off clock at which it buzzes.
    pub react: u32,
    /// Bumped when this player wins the buzz.
    pub buzzed: u32,
    /// Bumped when this player's answer is on the board.
    pub hits: u32,
    /// Bumped for every member of a family that gets a strike.
    pub struck: u32,
    /// Bumped for every member of a family that wins a round.
    pub wins: u32,
}

/// A revealed answer on the board.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Claim {
    /// The family that found it; `None` when shown at the end of the round.
    pub by: Option<u8>,
    /// `State::seq` when it flipped (the main screen animates new ones).
    pub at: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// On the board: `slot` flips over.
    Hit,
    /// The host accepted it as `slot`.
    Accepted,
    /// Matched an answer that is already showing.
    Repeat,
    /// Matched nothing.
    Miss,
    /// The host turned it down.
    Rejected,
}

/// The last answer given, as everyone saw it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Said {
    pub seq: u32,
    pub pid: String,
    pub text: String,
    pub outcome: Outcome,
    pub slot: Option<usize>,
    pub points: u32,
}

/// An answer that matched nothing, waiting for a ruling.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pending {
    pub pid: String,
    pub text: String,
    /// The family asked the host to accept it.
    pub asked: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// The family in control uncovered every answer.
    Cleared,
    /// The other family stole the bank.
    Stole,
    /// The steal missed.
    Held,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoundResult {
    pub round: usize,
    pub team: u8,
    pub bank: u32,
    pub mult: u32,
    pub points: u32,
    pub how: How,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FastAnswer {
    pub pid: String,
    pub question: String,
    pub text: String,
    /// The board answer it counted as, if any.
    pub answer: Option<String>,
    pub points: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fast {
    pub team: u8,
    /// Question ids (see `State::q_of`).
    pub qs: Vec<usize>,
    /// Points to reach: 100 for five questions, less for fewer.
    #[serde(default)]
    pub target: u32,
    pub answers: Vec<FastAnswer>,
}

impl Fast {
    pub fn total(&self) -> u32 {
        self.answers.iter().map(|a| a.points).sum()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub stage: Stage,
    pub order: Vec<String>,
    /// People at setup (bots start the game only when there are none).
    pub humans: Vec<String>,
    /// The host seat: judges answers the matcher missed and moves players.
    pub host: String,
    pub teams: [Team; 2],
    pub seats: BTreeMap<String, Seat>,
    /// House rule: Fast Money after the last round.
    pub fast_rule: bool,
    /// Where questions come from, the pasted ones, who pasted them and how
    /// many lines were skipped.
    #[serde(default)]
    pub mode: ListMode,
    #[serde(default)]
    pub custom: Vec<Question>,
    #[serde(default)]
    pub list_by: Option<String>,
    #[serde(default)]
    pub skipped: u32,
    /// Ids of the built-in survey packs switched on, in display order (at
    /// least one, with at least [`MIN_PACKS`] surveys).
    #[serde(default = "survey::default_packs")]
    pub packs: Vec<String>,
    /// The shuffled question ids and how far into them we are.
    pub deck: Vec<usize>,
    pub deck_pos: usize,
    /// 0-based round.
    pub round: usize,
    /// The question on the board (see `q_of`).
    pub q: usize,
    pub slots: Vec<Option<Claim>>,
    pub bank: u32,
    pub strikes: u32,
    /// The family in control.
    pub control: u8,
    /// The two face-off players, family 0's first.
    pub face: Vec<String>,
    pub buzzer: Option<String>,
    /// The first face-off answer's slot (`None` for a miss).
    pub face_first: Option<usize>,
    /// Who answers now (or chooses, in `Choose`).
    pub answerer: String,
    pub pending: Option<Pending>,
    pub last: Option<Said>,
    pub result: Option<RoundResult>,
    pub fast: Option<Fast>,
    /// The winning family at the end; `None` for a tie.
    pub winner: Option<u8>,
    pub seq: u32,
    /// Bumped on every strike, with how many Xs the main screen shows.
    pub strike_seq: u32,
    pub strike_x: u32,
    pub buzz_seq: u32,
    /// Bot steps since the phase began: bots wait for it so people get a
    /// fair chance to buzz first.
    pub clock: u32,
    pub game: u32,
    pub rng: Rng,
}

impl State {
    pub fn team_of(&self, pid: &str) -> Option<u8> {
        (0..2u8).find(|&t| self.teams[t as usize].members.iter().any(|m| m == pid))
    }

    pub fn can_start(&self) -> bool {
        self.phase == Phase::Teams && self.teams.iter().all(|t| !t.members.is_empty())
    }

    /// A question id: the built-in bank first, then the pasted questions.
    pub fn q_of(&self, id: usize) -> &Question {
        let b = bank();
        if id < b.len() { &b[id] } else { &self.custom[id - b.len()] }
    }

    pub fn is_custom(&self, id: usize) -> bool {
        id >= bank().len()
    }

    pub fn question(&self) -> &Question {
        match (&self.fast, self.stage) {
            (Some(f), Stage::Fast) => self.q_of(f.qs[f.answers.len().min(f.qs.len() - 1)]),
            _ => self.q_of(self.q),
        }
    }

    /// The question ids of the current list, shuffled.
    fn fresh_deck(&mut self) -> Vec<usize> {
        let n = bank().len();
        let mut built: Vec<usize> = survey::pool(&self.packs);
        self.rng.shuffle(&mut built);
        let mut mine: Vec<usize> = (n..n + self.custom.len()).collect();
        self.rng.shuffle(&mut mine);
        match self.mode {
            ListMode::Builtin => built,
            ListMode::Mine if !mine.is_empty() => mine,
            ListMode::Mine => built,
            ListMode::Mix => {
                let mut d = vec![];
                let mut b = built.into_iter();
                for m in mine {
                    d.push(m);
                    d.extend(b.next());
                }
                d.extend(b);
                d
            }
        }
    }

    /// How many questions the current list holds.
    pub fn list_size(&self) -> usize {
        match self.mode {
            ListMode::Builtin => survey::pool(&self.packs).len(),
            ListMode::Mine => self.custom.len(),
            ListMode::Mix => survey::pool(&self.packs).len() + self.custom.len(),
        }
    }

    pub fn revealed(&self) -> Vec<bool> {
        if self.stage == Stage::Fast {
            return vec![false; self.question().answers.len()];
        }
        self.slots.iter().map(|s| s.is_some()).collect()
    }

    pub fn mult(&self) -> u32 {
        MULTS[self.round.min(ROUNDS - 1)]
    }

    fn draw(&mut self) -> usize {
        if self.deck_pos >= self.deck.len() {
            self.deck = self.fresh_deck();
            self.deck_pos = 0;
        }
        self.deck_pos += 1;
        self.deck[self.deck_pos - 1]
    }

    /// The member of family `t` who answers next, moving the pointer on.
    fn take_turn(&mut self, t: u8) -> String {
        let team = &mut self.teams[t as usize];
        let n = team.members.len().max(1);
        let p = team.members[team.next % n].clone();
        team.next = (team.next + 1) % n;
        p
    }

    fn start_round(&mut self) {
        self.q = self.draw();
        self.slots = vec![None; self.q_of(self.q).answers.len()];
        self.bank = 0;
        self.strikes = 0;
        self.buzzer = None;
        self.face_first = None;
        self.pending = None;
        self.last = None;
        self.result = None;
        self.stage = Stage::FaceFirst;
        let k = self.round + self.game as usize;
        self.face = (0..2)
            .map(|t| {
                let m = &self.teams[t].members;
                m[k % m.len()].clone()
            })
            .collect();
        for t in 0..2 {
            let n = self.teams[t].members.len();
            self.teams[t].next = (k + 1) % n;
        }
        self.seq += 1;
        self.open_buzzers();
    }

    fn open_buzzers(&mut self) {
        self.phase = Phase::Buzz;
        self.buzzer = None;
        self.face_first = None;
        self.stage = Stage::FaceFirst;
        for p in self.face.clone() {
            let react = 2 + self.rng.below(4) as u32;
            self.seats.get_mut(&p).unwrap().react = react;
        }
        self.clock = 0;
    }

    fn strike(&mut self, team: u8, xs: u32) {
        self.strike_seq += 1;
        self.strike_x = xs;
        for m in self.teams[team as usize].members.clone() {
            self.seats.get_mut(&m).unwrap().struck += 1;
        }
    }

    fn reveal(&mut self, slot: usize, by: u8) -> u32 {
        self.seq += 1;
        self.slots[slot] = Some(Claim { by: Some(by), at: self.seq });
        self.q_of(self.q).answers[slot].points
    }

    /// A typed answer: matched, or held for the host when a person's answer
    /// matched nothing.
    fn submit(&mut self, pid: &str, text: &str, bot: bool) {
        let text: String = text.trim().chars().take(MAX_LEN).collect();
        if text.is_empty() {
            return;
        }
        let revealed = self.revealed();
        match self.question().best(&text, &revealed) {
            Some(s) if !revealed[s] => self.apply(pid, text, Outcome::Hit, Some(s)),
            Some(s) => self.apply(pid, text, Outcome::Repeat, Some(s)),
            None if bot => self.apply(pid, text, Outcome::Miss, None),
            None => {
                self.pending = Some(Pending { pid: pid.to_string(), text, asked: false });
                self.phase = Phase::Judge;
                self.clock = 0;
            }
        }
    }

    /// The host's ruling on the pending answer.
    fn rule(&mut self, accept: bool) {
        let Some(p) = self.pending.take() else { return };
        if accept {
            let slot = self.question().closest(&p.text, &self.revealed());
            self.apply(&p.pid, p.text, if slot.is_some() { Outcome::Accepted } else { Outcome::Rejected }, slot);
        } else {
            self.apply(&p.pid, p.text, Outcome::Rejected, None);
        }
    }

    fn apply(&mut self, pid: &str, text: String, outcome: Outcome, slot: Option<usize>) {
        let hit = matches!(outcome, Outcome::Hit | Outcome::Accepted);
        let team = self.team_of(pid).unwrap_or(0);
        let q = self.question().clone();
        let points = if hit { slot.map_or(0, |s| q.answers[s].points) } else { 0 };
        self.seq += 1;
        self.last = Some(Said { seq: self.seq, pid: pid.to_string(), text: text.clone(), outcome, slot, points });
        self.pending = None;
        self.clock = 0;
        if hit {
            self.seats.get_mut(pid).unwrap().hits += 1;
        }
        let slot = if hit { slot } else { None };
        match self.stage {
            Stage::Fast => {
                let f = self.fast.as_mut().unwrap();
                let question = q.text.clone();
                f.answers.push(FastAnswer {
                    pid: pid.to_string(),
                    question,
                    text,
                    answer: slot.map(|s| q.answers[s].text.clone()),
                    points,
                });
                if f.answers.len() >= f.qs.len() {
                    self.phase = Phase::Over;
                    self.seq += 1;
                    if f.total() >= f.target {
                        let t = f.team;
                        for m in self.teams[t as usize].members.clone() {
                            self.seats.get_mut(&m).unwrap().wins += 1;
                        }
                    }
                } else {
                    let t = f.team;
                    self.answerer = self.take_turn(t);
                    self.phase = Phase::Answer;
                }
                return;
            }
            Stage::FaceFirst => {
                if let Some(s) = slot {
                    self.bank += self.reveal(s, team);
                    if s == 0 {
                        self.won_face(team);
                        return;
                    }
                } else {
                    self.strike(team, 1);
                }
                self.face_first = slot;
                self.stage = Stage::FaceSecond;
                self.answerer = self.face[1 - team as usize].clone();
                self.phase = Phase::Answer;
            }
            Stage::FaceSecond => {
                if let Some(s) = slot {
                    self.bank += self.reveal(s, team);
                } else {
                    self.strike(team, 1);
                }
                let other = 1 - team;
                match (self.face_first, slot) {
                    (Some(a), Some(b)) => self.won_face(if b < a { team } else { other }),
                    (Some(_), None) => self.won_face(other),
                    (None, Some(_)) => self.won_face(team),
                    (None, None) => self.open_buzzers(),
                }
            }
            Stage::Play => {
                if let Some(s) = slot {
                    self.bank += self.reveal(s, team);
                    if self.slots.iter().all(|x| x.is_some()) {
                        self.end_round(self.control, How::Cleared);
                        return;
                    }
                } else {
                    self.strikes += 1;
                    self.strike(team, self.strikes);
                    if self.strikes >= MAX_STRIKES {
                        let other = 1 - self.control;
                        self.stage = Stage::Steal;
                        self.answerer = self.take_turn(other);
                        self.phase = Phase::Answer;
                        return;
                    }
                }
                self.answerer = self.take_turn(self.control);
                self.phase = Phase::Answer;
            }
            Stage::Steal => {
                if let Some(s) = slot {
                    self.bank += self.reveal(s, team);
                    self.end_round(team, How::Stole);
                } else {
                    self.strike(team, 1);
                    self.end_round(self.control, How::Held);
                }
            }
        }
    }

    fn won_face(&mut self, team: u8) {
        self.control = team;
        self.answerer = self.face[team as usize].clone();
        self.phase = Phase::Choose;
        self.clock = 0;
        if self.slots.iter().all(|x| x.is_some()) {
            self.end_round(team, How::Cleared);
        }
    }

    fn start_play(&mut self) {
        self.stage = Stage::Play;
        self.strikes = 0;
        self.answerer = self.take_turn(self.control);
        self.phase = Phase::Answer;
        self.clock = 0;
    }

    fn end_round(&mut self, team: u8, how: How) {
        let mult = self.mult();
        let points = self.bank * mult;
        self.teams[team as usize].score += points;
        self.seq += 1;
        let at = self.seq;
        for s in self.slots.iter_mut().filter(|s| s.is_none()) {
            *s = Some(Claim { by: None, at });
        }
        for m in self.teams[team as usize].members.clone() {
            self.seats.get_mut(&m).unwrap().wins += 1;
        }
        self.result = Some(RoundResult { round: self.round, team, bank: self.bank, mult, points, how });
        self.pending = None;
        self.phase = Phase::RoundEnd;
        self.clock = 0;
    }

    fn next_round(&mut self) {
        self.round += 1;
        if self.round < ROUNDS {
            self.start_round();
            return;
        }
        let (a, b) = (self.teams[0].score, self.teams[1].score);
        self.winner = if a > b { Some(0) } else if b > a { Some(1) } else { None };
        self.result = None;
        self.last = None;
        self.seq += 1;
        match self.winner {
            // A short list of your own may have nothing left for Fast Money.
            Some(t) if self.fast_rule && self.fast_left() > 0 => {
                let k = self.fast_left();
                let qs = (0..k).map(|_| self.draw()).collect();
                let target = (FAST_TARGET * k as u32).div_ceil(FAST_QS as u32);
                self.fast = Some(Fast { team: t, qs, target, answers: vec![] });
                self.stage = Stage::Fast;
                self.teams[t as usize].next = 0;
                self.answerer = self.take_turn(t);
                self.phase = Phase::Answer;
                self.clock = 0;
            }
            _ => self.phase = Phase::Over,
        }
    }

    /// Questions for Fast Money: five, or what a list of your own has left.
    fn fast_left(&self) -> usize {
        if self.mode == ListMode::Mine {
            FAST_QS.min(self.deck.len().saturating_sub(self.deck_pos))
        } else {
            FAST_QS
        }
    }

    fn begin(&mut self) {
        // A fresh deck when this game would run out (no repeats in a game).
        let need = (ROUNDS + FAST_QS).min(self.list_size());
        if self.deck.len().saturating_sub(self.deck_pos) < need {
            self.deck = self.fresh_deck();
            self.deck_pos = 0;
        }
        for t in self.teams.iter_mut() {
            t.score = 0;
        }
        self.round = 0;
        self.fast = None;
        self.winner = None;
        self.start_round();
    }
}

// --------------------------------------------------------------- actions

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Teams: join family 0 or 1.
    Team { team: u8 },
    /// Teams, the host: move a player (a bot, say) to a family.
    Move { pid: String, team: u8 },
    /// Teams, the host: the Fast Money house rule.
    Rule { fast: bool },
    /// Teams, the host: the built-in packs switched on (at least one, with
    /// at least [`MIN_PACKS`] surveys).
    Packs { ids: Vec<String> },
    /// Teams, anyone: your own survey (`text`, see `survey::parse_survey`).
    Custom { mode: ListMode, text: String },
    Start,
    Buzz,
    /// A typed answer from a phone.
    Answer { text: String },
    /// A bot's answer: it trusts the matcher and never appeals.
    BotAnswer { text: String },
    /// The answer matched nothing: ask the host to accept it.
    Appeal,
    /// The answer matched nothing: take the miss.
    Concede,
    /// The host's ruling on an answer the matcher missed.
    Accept,
    Reject,
    /// The face-off winner's choice.
    Play,
    Pass,
    /// After a round.
    Next,
    /// A bot thinking: advances the clock. Phones never send it.
    Wait,
    /// At the end: back to picking families.
    Rematch,
}

pub struct FamilyFeud;

fn deal_teams(order: &[String]) -> [Team; 2] {
    let mut teams = [Team::default(), Team::default()];
    for (i, p) in order.iter().enumerate() {
        teams[i % 2].members.push(p.clone());
    }
    teams
}

impl Game for FamilyFeud {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let mut rng = Rng::new(seed);
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let seats = players
            .iter()
            .map(|p| {
                let acc = 0.5 + rng.f64() * 0.35;
                (p.pid.clone(), Seat { acc, react: 3, buzzed: 0, hits: 0, struck: 0, wins: 0 })
            })
            .collect();
        let mut teams = deal_teams(&order);
        let a = rng.below(FAMILY_NAMES.len());
        let b = (a + 1 + rng.below(FAMILY_NAMES.len() - 1)) % FAMILY_NAMES.len();
        teams[0].name = FAMILY_NAMES[a].to_string();
        teams[1].name = FAMILY_NAMES[b].to_string();
        let host = players.iter().find(|p| !p.bot).or(players.first()).map(|p| p.pid.clone()).unwrap_or_default();
        State {
            phase: Phase::Teams,
            stage: Stage::FaceFirst,
            humans: players.iter().filter(|p| !p.bot).map(|p| p.pid.clone()).collect(),
            order,
            host,
            teams,
            seats,
            fast_rule: true,
            mode: ListMode::Builtin,
            custom: vec![],
            list_by: None,
            skipped: 0,
            packs: survey::default_packs(),
            deck: vec![],
            deck_pos: 0,
            round: 0,
            q: 0,
            slots: vec![],
            bank: 0,
            strikes: 0,
            control: 0,
            face: vec![],
            buzzer: None,
            face_first: None,
            answerer: String::new(),
            pending: None,
            last: None,
            result: None,
            fast: None,
            winner: None,
            seq: 0,
            strike_seq: 0,
            strike_x: 0,
            buzz_seq: 0,
            clock: 0,
            game: 1,
            rng,
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        let Some(my_team) = state.team_of(pid) else { return };
        let host = state.host == pid;
        match (state.phase, a) {
            (_, Action::Wait) => {
                if state.phase != Phase::Over && state.phase != Phase::Teams && state.clock < 1000 {
                    state.clock += 1;
                }
            }
            (Phase::Teams, Action::Team { team }) => move_to(state, pid, team),
            (Phase::Teams, Action::Move { pid: who, team }) => {
                if host && state.team_of(&who).is_some() {
                    move_to(state, &who, team);
                }
            }
            (Phase::Teams, Action::Rule { fast }) => {
                if host {
                    state.fast_rule = fast;
                }
            }
            (Phase::Teams, Action::Packs { ids }) => {
                let on = couchlink_content::select(packs(), &ids);
                if !host || on.is_empty() || survey::pool(&on).len() < MIN_PACKS || on == state.packs {
                    return;
                }
                state.packs = on;
                // New packs: deal from them from now on.
                state.deck.clear();
                state.deck_pos = 0;
            }
            (Phase::Teams, Action::Custom { mode, text }) => {
                let (custom, bad) = if mode == ListMode::Builtin { (vec![], vec![]) } else { parse_survey(&text) };
                let enough = match mode {
                    ListMode::Builtin => true,
                    ListMode::Mine => custom.len() >= MIN_MINE,
                    ListMode::Mix => !custom.is_empty(),
                };
                if !enough || (mode == state.mode && custom == state.custom) {
                    return;
                }
                state.list_by = (mode != ListMode::Builtin).then(|| pid.to_string());
                state.skipped = bad.len() as u32;
                state.custom = custom;
                state.mode = mode;
                // A new list: deal from it from now on.
                state.deck.clear();
                state.deck_pos = 0;
            }
            (Phase::Teams, Action::Start) => {
                if state.can_start() {
                    state.begin();
                }
            }
            (Phase::Buzz, Action::Buzz) => {
                if state.face.iter().any(|p| p == pid) {
                    state.buzzer = Some(pid.to_string());
                    state.answerer = pid.to_string();
                    state.stage = Stage::FaceFirst;
                    state.phase = Phase::Answer;
                    state.buzz_seq += 1;
                    state.clock = 0;
                    state.seats.get_mut(pid).unwrap().buzzed += 1;
                }
            }
            (Phase::Answer, Action::Answer { text }) => {
                if state.answerer == pid {
                    state.submit(pid, &text, false);
                }
            }
            (Phase::Answer, Action::BotAnswer { text }) => {
                if state.answerer == pid {
                    state.submit(pid, &text, true);
                }
            }
            (Phase::Judge, Action::Appeal) => {
                let p = state.pending.as_ref().unwrap();
                if !p.asked && state.team_of(&p.pid) == Some(my_team) {
                    state.pending.as_mut().unwrap().asked = true;
                    state.clock = 0;
                }
            }
            (Phase::Judge, Action::Concede) => {
                let p = state.pending.as_ref().unwrap();
                if state.team_of(&p.pid) == Some(my_team) {
                    state.rule(false);
                }
            }
            (Phase::Judge, Action::Accept) => {
                if host {
                    state.rule(true);
                }
            }
            (Phase::Judge, Action::Reject) => {
                if host {
                    state.rule(false);
                }
            }
            (Phase::Choose, Action::Play) => {
                if state.answerer == pid {
                    state.start_play();
                }
            }
            (Phase::Choose, Action::Pass) => {
                if state.answerer == pid {
                    state.control = 1 - state.control;
                    state.start_play();
                }
            }
            (Phase::RoundEnd, Action::Next) => state.next_round(),
            (Phase::Over, Action::Rematch) => {
                state.phase = Phase::Teams;
                state.game += 1;
                state.fast = None;
                state.result = None;
                state.last = None;
                state.slots.clear();
                state.clock = 0;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Buzzes after a reaction of a few bot steps; answers from the survey
    /// with its own knowledge, favouring popular answers (the top one in a
    /// face-off), and otherwise says something that is not on the board;
    /// always plays after winning the face-off; as host it trusts the
    /// matcher and rejects.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let seat = state.seats.get(pid)?.clone();
        let clock = state.clock;
        match state.phase {
            Phase::Teams => (state.humans.is_empty() && state.host == pid && state.can_start()).then_some(Action::Start),
            Phase::Buzz => {
                if !state.face.iter().any(|p| p == pid) {
                    return None;
                }
                Some(if clock >= seat.react { Action::Buzz } else { Action::Wait })
            }
            Phase::Answer => {
                if state.answerer != pid {
                    return None;
                }
                if clock < 1 {
                    return Some(Action::Wait);
                }
                Some(Action::BotAnswer { text: bot_guess(state, pid) })
            }
            Phase::Judge => {
                let p = state.pending.as_ref()?;
                if p.pid == pid && !p.asked {
                    return Some(Action::Concede);
                }
                if state.host == pid && (p.asked || clock >= 3) {
                    return Some(Action::Reject);
                }
                if state.host == pid { Some(Action::Wait) } else { None }
            }
            Phase::Choose => {
                if state.answerer != pid {
                    return None;
                }
                Some(if clock < 1 { Action::Wait } else { Action::Play })
            }
            Phase::RoundEnd => Some(if clock < 3 { Action::Wait } else { Action::Next }),
            Phase::Over => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let in_round = !matches!(state.phase, Phase::Teams | Phase::Over) && state.stage != Stage::Fast;
        let q = (in_round || state.phase == Phase::Over && !state.slots.is_empty() && state.fast.is_none()).then(|| state.q_of(state.q));
        let slots = q
            .map(|q| {
                state
                    .slots
                    .iter()
                    .enumerate()
                    .map(|(i, s)| match s {
                        Some(c) => PubSlot { text: Some(q.answers[i].text.clone()), points: Some(q.answers[i].points), by: c.by, at: c.at },
                        None => PubSlot { text: None, points: None, by: None, at: 0 },
                    })
                    .collect()
            })
            .unwrap_or_default();
        let fast = state.fast.as_ref().map(|f| PubFast {
            team: f.team,
            question: (state.phase != Phase::Over && f.answers.len() < f.qs.len()).then(|| state.q_of(f.qs[f.answers.len()]).text.clone()),
            k: f.answers.len(),
            of: f.qs.len(),
            answers: f.answers.clone(),
            total: f.total(),
            target: f.target,
            won: f.total() >= f.target,
        });
        Public {
            phase: state.phase,
            stage: state.stage,
            order: state.order.clone(),
            host: state.host.clone(),
            teams: state.teams.iter().map(|t| PubTeam { name: t.name.clone(), members: t.members.clone(), score: t.score }).collect(),
            round: state.round + 1,
            rounds: ROUNDS,
            mult: state.mult(),
            question: q.map(|q| q.text.clone()),
            slots,
            bank: state.bank,
            strikes: state.strikes,
            control: state.control,
            face: state.face.clone(),
            buzzer: state.buzzer.clone(),
            answerer: (state.phase == Phase::Answer || state.phase == Phase::Choose).then(|| state.answerer.clone()),
            pending: state.pending.clone(),
            last: state.last.clone(),
            result: state.result.clone(),
            fast,
            winner: state.winner,
            fast_rule: state.fast_rule,
            packs: couchlink_content::infos(packs(), &state.packs, |p| p.surveys.len()),
            list: PubList {
                mode: state.mode,
                count: state.custom.len(),
                size: state.list_size(),
                by: state.list_by.clone(),
                skipped: state.skipped,
            },
            can_start: state.can_start(),
            seq: state.seq,
            strike_seq: state.strike_seq,
            strike_x: state.strike_x,
            buzz_seq: state.buzz_seq,
            game: state.game,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let (Some(seat), Some(team)) = (state.seats.get(pid), state.team_of(pid)) else {
            return Private { public, spectator: true, mine: None };
        };
        let host = state.host == pid;
        let p = state.pending.as_ref();
        let mine_pending = p.is_some_and(|p| state.team_of(&p.pid) == Some(team));
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.to_string(),
                team,
                is_host: host,
                can_switch: state.phase == Phase::Teams,
                can_move: state.phase == Phase::Teams && host,
                can_buzz: state.phase == Phase::Buzz && state.face.iter().any(|p| p == pid),
                at_buzzer: state.face.iter().any(|p| p == pid),
                can_answer: state.phase == Phase::Answer && state.answerer == pid,
                can_appeal: state.phase == Phase::Judge && mine_pending && !p.unwrap().asked,
                can_concede: state.phase == Phase::Judge && mine_pending,
                can_judge: state.phase == Phase::Judge && host,
                can_choose: state.phase == Phase::Choose && state.answerer == pid,
                can_next: state.phase == Phase::RoundEnd,
                can_rematch: state.phase == Phase::Over,
                buzzed: seat.buzzed,
                hits: seat.hits,
                struck: seat.struck,
                wins: seat.wins,
            }),
        }
    }
}

fn move_to(state: &mut State, pid: &str, team: u8) {
    if team > 1 || state.team_of(pid) == Some(team) {
        return;
    }
    for t in state.teams.iter_mut() {
        t.members.retain(|m| m != pid);
    }
    state.teams[team as usize].members.push(pid.to_string());
}

/// What a bot says: a survey answer it "knows" (popular answers come to
/// mind first), or something that is not on the board.
fn bot_guess(state: &mut State, pid: &str) -> String {
    let acc = state.seats[pid].acc;
    let q = state.question().clone();
    let revealed = state.revealed();
    let hidden: Vec<usize> = (0..q.answers.len()).filter(|&i| !revealed[i]).collect();
    // The last few answers are harder to think of; a survey of your own
    // is new to the bot, so it only guesses right now and then.
    let qid = match (&state.fast, state.stage) {
        (Some(f), Stage::Fast) => f.qs[f.answers.len().min(f.qs.len() - 1)],
        _ => state.q,
    };
    let base = if state.is_custom(qid) { BOT_CUSTOM_KNOW } else { acc };
    let p_know = (base - 0.06 * (q.answers.len() - hidden.len()) as f64).clamp(0.15, 0.9);
    let face = matches!(state.stage, Stage::FaceFirst | Stage::FaceSecond);
    if !hidden.is_empty() && state.rng.chance(p_know) {
        let w: Vec<u32> = hidden.iter().map(|&i| if face { q.answers[i].points.pow(2) } else { q.answers[i].points + 5 }).collect();
        let mut r = state.rng.below(w.iter().sum::<u32>() as usize) as u32;
        let mut pick = hidden[0];
        for (k, &i) in hidden.iter().enumerate() {
            if r < w[k] {
                pick = i;
                break;
            }
            r -= w[k];
        }
        // Said the way people say it: any accepted wording.
        let alts = &q.answers[pick].alts;
        return alts[state.rng.below(alts.len())].clone();
    }
    // A repeat of an answer on the board, now and then.
    let shown: Vec<usize> = (0..q.answers.len()).filter(|&i| revealed[i]).collect();
    if !shown.is_empty() && state.rng.chance(0.1) {
        return q.answers[shown[state.rng.below(shown.len())]].text.clone();
    }
    // Something from another survey that matches nothing here.
    let b = bank();
    for _ in 0..20 {
        let other = &b[state.rng.below(b.len())];
        let a = &other.answers[state.rng.below(other.answers.len())];
        if q.best(&a.text, &revealed).is_none() {
            return a.text.clone();
        }
    }
    "Pass".to_string()
}

// ------------------------------------------------------------------ views

/// One answer slot: empty until it flips.
#[derive(Clone, Debug, Serialize)]
pub struct PubSlot {
    pub text: Option<String>,
    pub points: Option<u32>,
    pub by: Option<u8>,
    pub at: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct PubList {
    pub mode: ListMode,
    /// How many pasted questions.
    pub count: usize,
    /// How many questions the deal draws from.
    pub size: usize,
    pub by: Option<String>,
    pub skipped: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct PubTeam {
    pub name: String,
    pub members: Vec<String>,
    pub score: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct PubFast {
    pub team: u8,
    pub question: Option<String>,
    pub k: usize,
    pub of: usize,
    pub answers: Vec<FastAnswer>,
    pub total: u32,
    pub target: u32,
    pub won: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub stage: Stage,
    pub order: Vec<String>,
    pub host: String,
    pub teams: Vec<PubTeam>,
    /// 1-based.
    pub round: usize,
    pub rounds: usize,
    pub mult: u32,
    pub question: Option<String>,
    pub slots: Vec<PubSlot>,
    pub bank: u32,
    pub strikes: u32,
    pub control: u8,
    pub face: Vec<String>,
    pub buzzer: Option<String>,
    pub answerer: Option<String>,
    pub pending: Option<Pending>,
    pub last: Option<Said>,
    pub result: Option<RoundResult>,
    pub fast: Option<PubFast>,
    pub winner: Option<u8>,
    pub fast_rule: bool,
    /// Which questions are in use, and how many (never what they are).
    /// The built-in survey packs (names and counts only), and which are on.
    pub packs: Vec<PackInfo>,
    pub list: PubList,
    pub can_start: bool,
    pub seq: u32,
    pub strike_seq: u32,
    pub strike_x: u32,
    pub buzz_seq: u32,
    pub game: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub team: u8,
    pub is_host: bool,
    pub can_switch: bool,
    pub can_move: bool,
    pub can_buzz: bool,
    pub at_buzzer: bool,
    pub can_answer: bool,
    pub can_appeal: bool,
    pub can_concede: bool,
    pub can_judge: bool,
    pub can_choose: bool,
    pub can_next: bool,
    pub can_rematch: bool,
    pub buzzed: u32,
    pub hits: u32,
    pub struck: u32,
    pub wins: u32,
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

export_game!(FamilyFeud);

#[cfg(test)]
mod tests;
