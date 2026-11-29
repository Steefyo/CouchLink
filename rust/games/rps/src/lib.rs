//! Rock Paper Scissors tournament. A single-elimination bracket, seeded at
//! random, with byes when the player count is not a power of two. One match
//! is live at a time (the main screen follows it); both players pick in secret on
//! their phones and the throw resolves once both have picked. Ties replay.
//! Players who are not in the live match may predict its winner for fun
//! points. Optional twist: Rock Paper Scissors Lizard Spock.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Hand {
    Rock,
    Paper,
    Scissors,
    Lizard,
    Spock,
}

use Hand::*;

pub const CLASSIC: [Hand; 3] = [Rock, Paper, Scissors];
pub const TWIST: [Hand; 5] = [Rock, Paper, Scissors, Lizard, Spock];

/// Who beats whom, and how it is said.
const BEATS: [(Hand, Hand, &str); 10] = [
    (Scissors, Paper, "cuts"),
    (Paper, Rock, "covers"),
    (Rock, Lizard, "crushes"),
    (Lizard, Spock, "poisons"),
    (Spock, Scissors, "smashes"),
    (Scissors, Lizard, "decapitates"),
    (Lizard, Paper, "eats"),
    (Paper, Spock, "disproves"),
    (Spock, Rock, "vaporizes"),
    (Rock, Scissors, "crushes"),
];

pub fn beats(a: Hand, b: Hand) -> bool {
    BEATS.iter().any(|&(w, l, _)| w == a && l == b)
}

fn name(h: Hand) -> &'static str {
    match h {
        Rock => "Rock",
        Paper => "Paper",
        Scissors => "Scissors",
        Lizard => "Lizard",
        Spock => "Spock",
    }
}

/// "Paper covers rock", or "Both threw rock" for a tie.
pub fn describe(a: Hand, b: Hand) -> String {
    if a == b {
        return format!("Both threw {}", name(a).to_lowercase());
    }
    let (w, l) = if beats(a, b) { (a, b) } else { (b, a) };
    let verb = BEATS.iter().find(|&&(x, y, _)| x == w && y == l).map(|t| t.2).unwrap_or("beats");
    let loser = if l == Spock { "Spock".to_string() } else { name(l).to_lowercase() };
    format!("{} {verb} {loser}", name(w))
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Setup,
    Play,
    Over,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Throw {
    pub a: Hand,
    pub b: Hand,
    /// 0 when `a` won the throw, 1 for `b`, None for a tie.
    pub win: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Match {
    pub a: Option<String>,
    pub b: Option<String>,
    pub wins: [u32; 2],
    pub winner: Option<String>,
    /// One player and no opponent: they go through without playing.
    pub bye: bool,
    pub throws: Vec<Throw>,
}

impl Match {
    fn side(&self, pid: &str) -> Option<usize> {
        if self.a.as_deref() == Some(pid) {
            Some(0)
        } else if self.b.as_deref() == Some(pid) {
            Some(1)
        } else {
            None
        }
    }
    fn pid(&self, side: usize) -> Option<&String> {
        if side == 0 { self.a.as_ref() } else { self.b.as_ref() }
    }
    fn ready(&self) -> bool {
        self.a.is_some() && self.b.is_some() && self.winner.is_none()
    }
}

/// The most recent throw, for the main screen's countdown and reveal.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Last {
    pub seq: u32,
    pub round: usize,
    pub idx: usize,
    pub a: String,
    pub b: String,
    pub ha: Hand,
    pub hb: Hand,
    pub win: Option<usize>,
    pub winner: Option<String>,
    pub loser: Option<String>,
    pub text: String,
    /// Score after this throw.
    pub score: [u32; 2],
    pub match_over: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub best_of: u32,
    pub lizard: bool,
    pub rounds: Vec<Vec<Match>>,
    /// The live match: [round, index].
    pub cur: Option<[usize; 2]>,
    /// Secret picks for the live throw. Never in a public view.
    pub picks: BTreeMap<String, Hand>,
    pub last: Option<Last>,
    pub seq: u32,
    pub champion: Option<String>,
    /// Predictions for the live match: predictor -> predicted winner.
    pub predictions: BTreeMap<String, String>,
    pub points: BTreeMap<String, u32>,
    pub tournament: u32,
    /// Seats that were bots at setup, so a bots-only table can start itself.
    pub bots: Vec<String>,
    pub rng: Rng,
}

pub const BEST_OF: [u32; 3] = [1, 3, 5];

impl State {
    pub fn need(&self) -> u32 {
        self.best_of / 2 + 1
    }

    pub fn hands(&self) -> &'static [Hand] {
        if self.lizard { &TWIST } else { &CLASSIC }
    }

    fn live(&self) -> Option<&Match> {
        self.cur.map(|[r, i]| &self.rounds[r][i])
    }

    /// Builds a fresh bracket: random seeds, byes spread across the halves.
    fn build_bracket(&mut self) {
        let mut seeds = self.order.clone();
        self.rng.shuffle(&mut seeds);
        let n = seeds.len();
        let size = n.max(2).next_power_of_two();
        let rounds = size.trailing_zeros() as usize;
        let first = size / 2;
        let byes = size - n;
        let bye_at = bye_slots(first);
        let mut it = seeds.into_iter();
        let mut r0 = Vec::with_capacity(first);
        for i in 0..first {
            let bye = bye_at[..byes].contains(&i);
            let a = it.next();
            let b = if bye { None } else { it.next() };
            r0.push(Match { a, b, bye, ..Match::default() });
        }
        self.rounds = vec![r0];
        for r in 1..rounds {
            self.rounds.push(vec![Match::default(); size >> (r + 1)]);
        }
        for i in 0..first {
            if self.rounds[0][i].bye {
                self.rounds[0][i].winner = self.rounds[0][i].a.clone();
                self.advance(0, i);
            }
        }
        self.cur = self.next_match();
    }

    /// Moves the winner of match `i` in round `r` into the next round.
    fn advance(&mut self, r: usize, i: usize) {
        let w = self.rounds[r][i].winner.clone();
        if r + 1 < self.rounds.len() {
            let next = &mut self.rounds[r + 1][i / 2];
            if i % 2 == 0 { next.a = w } else { next.b = w }
        } else {
            self.champion = w;
        }
    }

    fn next_match(&self) -> Option<[usize; 2]> {
        for (r, round) in self.rounds.iter().enumerate() {
            for (i, m) in round.iter().enumerate() {
                if m.ready() {
                    return Some([r, i]);
                }
            }
        }
        None
    }

    fn start(&mut self) {
        self.tournament += 1;
        self.picks.clear();
        self.predictions.clear();
        self.champion = None;
        self.build_bracket();
        self.phase = if self.cur.is_some() { Phase::Play } else { Phase::Over };
    }

    pub fn eliminated(&self, pid: &str) -> bool {
        self.rounds.iter().flatten().any(|m| m.winner.is_some() && m.side(pid).is_some() && m.winner.as_deref() != Some(pid))
    }

    /// Whether `pid` may predict the live match now.
    pub fn can_predict(&self, pid: &str) -> bool {
        self.phase == Phase::Play
            && self.order.iter().any(|p| p == pid)
            && self.live().is_some_and(|m| m.side(pid).is_none() && m.wins == [0, 0])
    }

    fn resolve(&mut self) {
        let Some([r, i]) = self.cur else { return };
        let m = &self.rounds[r][i];
        let (Some(a), Some(b)) = (m.a.clone(), m.b.clone()) else { return };
        let (Some(&ha), Some(&hb)) = (self.picks.get(&a), self.picks.get(&b)) else { return };
        self.picks.clear();
        let win = if beats(ha, hb) { Some(0) } else if beats(hb, ha) { Some(1) } else { None };
        let need = self.need();
        let m = &mut self.rounds[r][i];
        m.throws.push(Throw { a: ha, b: hb, win });
        if let Some(w) = win {
            m.wins[w] += 1;
        }
        let over = win.is_some_and(|w| m.wins[w] >= need);
        let winner = win.and_then(|w| m.pid(w).cloned());
        let loser = win.and_then(|w| m.pid(1 - w).cloned());
        let score = m.wins;
        if over {
            m.winner = winner.clone();
        }
        self.seq += 1;
        self.last = Some(Last {
            seq: self.seq, round: r, idx: i, a, b, ha, hb, win, winner: winner.clone(), loser, text: describe(ha, hb), score, match_over: over,
        });
        if over {
            let w = winner.unwrap_or_default();
            for (who, pick) in std::mem::take(&mut self.predictions) {
                if pick == w {
                    *self.points.entry(who).or_default() += 1;
                }
            }
            self.advance(r, i);
            self.cur = self.next_match();
            if self.cur.is_none() {
                self.phase = Phase::Over;
            }
        }
    }
}

/// Which first-round matches get a bye, in order: spread over the bracket so
/// that bye players do not all meet each other.
fn bye_slots(matches: usize) -> Vec<usize> {
    match matches {
        1 => vec![0],
        2 => vec![0, 1],
        4 => vec![0, 3, 1, 2],
        n => (0..n).collect(),
    }
}

/// A bot's throw. It only looks at the opponent's earlier throws in this
/// match: people often repeat, so it leans slightly towards a hand that beats
/// the opponent's last decisive throw, and otherwise picks at random.
pub fn bot_hand(hands: &[Hand], history: &[Throw], my_side: usize, rng: &mut Rng) -> Hand {
    // After a tie both bots would lean the same way, so they don't.
    let opp_last = history.last().filter(|t| t.win.is_some()).map(|t| if my_side == 0 { t.b } else { t.a });
    if let Some(o) = opp_last {
        if rng.chance(0.4) {
            let beaters: Vec<Hand> = hands.iter().copied().filter(|&h| beats(h, o)).collect();
            if let Some(&h) = rng.pick(&beaters) {
                return h;
            }
        }
    }
    *rng.pick(hands).expect("hands")
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Setup: best of 1, 3 or 5.
    BestOf { n: u32 },
    /// Setup: Rock Paper Scissors Lizard Spock on or off.
    Twist { on: bool },
    Start,
    Throw { hand: Hand },
    Predict { pick: String },
    /// After the final: back to setup for a new tournament.
    Rematch,
}

pub struct Rps;

impl Game for Rps {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().take(8).map(|p| p.pid.clone()).collect();
        State {
            phase: Phase::Setup,
            points: order.iter().map(|p| (p.clone(), 0)).collect(),
            order,
            best_of: 3,
            lizard: false,
            rounds: vec![],
            cur: None,
            picks: BTreeMap::new(),
            last: None,
            seq: 0,
            champion: None,
            predictions: BTreeMap::new(),
            tournament: 0,
            bots: players.iter().take(8).filter(|p| p.bot).map(|p| p.pid.clone()).collect(),
            rng: Rng::new(seed),
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.order.iter().any(|p| p == pid) || state.order.len() < 2 {
            return;
        }
        match (state.phase, a) {
            (Phase::Setup, Action::BestOf { n }) => {
                if BEST_OF.contains(&n) {
                    state.best_of = n;
                }
            }
            (Phase::Setup, Action::Twist { on }) => state.lizard = on,
            (Phase::Setup, Action::Start) => state.start(),
            (Phase::Play, Action::Throw { hand }) => {
                if !state.hands().contains(&hand) || state.picks.contains_key(pid) {
                    return;
                }
                if state.live().and_then(|m| m.side(pid)).is_none() {
                    return;
                }
                state.picks.insert(pid.to_string(), hand);
                if state.picks.len() == 2 {
                    state.resolve();
                }
            }
            (Phase::Play, Action::Predict { pick }) => {
                if state.can_predict(pid) && state.live().is_some_and(|m| m.side(&pick).is_some()) {
                    state.predictions.insert(pid.to_string(), pick);
                }
            }
            (Phase::Over, Action::Rematch) => {
                state.phase = Phase::Setup;
                state.rounds.clear();
                state.cur = None;
                state.picks.clear();
                state.predictions.clear();
                state.champion = None;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Starts a bots-only table, then throws when its match is live and it
    /// has not picked yet. Bots do not predict and leave the rematch to people.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        if !state.order.iter().any(|p| p == pid) || state.order.len() < 2 {
            return None;
        }
        match state.phase {
            Phase::Setup => {
                let all_bots = state.order.iter().all(|p| state.bots.contains(p));
                (all_bots && state.order[0] == pid).then_some(Action::Start)
            }
            Phase::Play => {
                let [r, i] = state.cur?;
                let side = state.rounds[r][i].side(pid)?;
                if state.picks.contains_key(pid) {
                    return None;
                }
                let history = state.rounds[r][i].throws.clone();
                let hand = bot_hand(state.hands(), &history, side, &mut state.rng);
                Some(Action::Throw { hand })
            }
            Phase::Over => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let total = state.rounds.len();
        let rounds = state
            .rounds
            .iter()
            .enumerate()
            .map(|(r, ms)| RoundView {
                name: round_name(r, total),
                matches: ms
                    .iter()
                    .enumerate()
                    .map(|(i, m)| MatchView {
                        a: m.a.clone(),
                        b: m.b.clone(),
                        wins: m.wins,
                        winner: m.winner.clone(),
                        bye: m.bye,
                        throws: m.throws.clone(),
                        live: state.cur == Some([r, i]),
                    })
                    .collect(),
            })
            .collect();
        let current = state.cur.map(|[r, i]| {
            let m = &state.rounds[r][i];
            let locked = [&m.a, &m.b].iter().map(|p| p.as_ref().is_some_and(|p| state.picks.contains_key(p))).collect::<Vec<_>>();
            Current {
                round: r,
                idx: i,
                name: round_name(r, total),
                a: m.a.clone().unwrap_or_default(),
                b: m.b.clone().unwrap_or_default(),
                wins: m.wins,
                locked: [locked[0], locked[1]],
                throws: m.throws.len(),
                predicting: m.wins == [0, 0],
            }
        });
        Public {
            phase: state.phase,
            order: state.order.clone(),
            best_of: state.best_of,
            need: state.need(),
            lizard: state.lizard,
            hands: state.hands().to_vec(),
            rounds,
            current,
            last: state.last.clone(),
            champion: state.champion.clone(),
            predictions: state.predictions.clone(),
            points: state.points.clone(),
            tournament: state.tournament,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        if !state.order.iter().any(|p| p == pid) {
            return Private { public, spectator: true, mine: None };
        }
        let live = state.live();
        let side = live.and_then(|m| m.side(pid));
        let in_match = state.phase == Phase::Play && side.is_some();
        let status = match state.phase {
            Phase::Setup => "setup",
            Phase::Over if state.champion.as_deref() == Some(pid) => "champion",
            Phase::Over => "out",
            Phase::Play if in_match => "playing",
            Phase::Play if state.eliminated(pid) => "out",
            Phase::Play => "waiting",
        };
        let opp = side.and_then(|s| live.and_then(|m| m.pid(1 - s).cloned()));
        // The round a knocked-out player went out in, or the one they are waiting for.
        let total = state.rounds.len();
        let reached = state.rounds.iter().enumerate().filter(|(_, ms)| ms.iter().any(|m| m.side(pid).is_some())).map(|(r, _)| r).max();
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.to_string(),
                status: status.to_string(),
                in_match,
                side,
                opp,
                pick: if in_match { state.picks.get(pid).copied() } else { None },
                can_predict: state.can_predict(pid),
                predicted: state.predictions.get(pid).cloned(),
                reached: reached.map(|r| round_name(r, total)),
                points: state.points.get(pid).copied().unwrap_or(0),
            }),
        }
    }
}

pub fn round_name(r: usize, total: usize) -> String {
    match total.saturating_sub(r + 1) {
        0 => "Final".into(),
        1 => "Semi-final".into(),
        2 => "Quarter-final".into(),
        _ => format!("Round {}", r + 1),
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct MatchView {
    pub a: Option<String>,
    pub b: Option<String>,
    pub wins: [u32; 2],
    pub winner: Option<String>,
    pub bye: bool,
    pub throws: Vec<Throw>,
    pub live: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct RoundView {
    pub name: String,
    pub matches: Vec<MatchView>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Current {
    pub round: usize,
    pub idx: usize,
    pub name: String,
    pub a: String,
    pub b: String,
    pub wins: [u32; 2],
    /// Whether each side has locked in a pick (never which one).
    pub locked: [bool; 2],
    pub throws: usize,
    /// Predictions are open until the first decisive throw.
    pub predicting: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub best_of: u32,
    pub need: u32,
    pub lizard: bool,
    pub hands: Vec<Hand>,
    pub rounds: Vec<RoundView>,
    pub current: Option<Current>,
    pub last: Option<Last>,
    pub champion: Option<String>,
    pub predictions: BTreeMap<String, String>,
    pub points: BTreeMap<String, u32>,
    pub tournament: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    /// setup, playing, waiting, out or champion.
    pub status: String,
    pub in_match: bool,
    pub side: Option<usize>,
    pub opp: Option<String>,
    /// Your own locked pick for the live throw.
    pub pick: Option<Hand>,
    pub can_predict: bool,
    pub predicted: Option<String>,
    pub reached: Option<String>,
    pub points: u32,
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

export_game!(Rps);

#[cfg(test)]
mod tests {
    use super::*;
    use couchlink_core::{bot_playout, json_action, json_bot_step, json_private_view, json_public_view, json_setup, players};
    use serde_json::{json, Value};

    fn act(s: &mut State, pid: &str, a: Value) {
        Rps::action(s, pid, serde_json::from_value(a).unwrap());
    }

    fn started(n: usize, seed: u64) -> State {
        let mut s = Rps::setup(&players(n), seed);
        act(&mut s, "a", json!({"type": "start"}));
        s
    }

    fn live(s: &State) -> (String, String) {
        let [r, i] = s.cur.unwrap();
        let m = &s.rounds[r][i];
        (m.a.clone().unwrap(), m.b.clone().unwrap())
    }

    /// Plays one throw of the live match.
    fn throw(s: &mut State, ha: &str, hb: &str) {
        let (a, b) = live(s);
        act(s, &a, json!({"type": "throw", "hand": ha}));
        act(s, &b, json!({"type": "throw", "hand": hb}));
    }

    /// The live match's `a` side wins it outright.
    fn a_wins_match(s: &mut State) -> String {
        let (a, _) = live(s);
        for _ in 0..s.need() {
            throw(s, "rock", "scissors");
        }
        a
    }

    #[test]
    fn rules_of_the_hands() {
        assert!(beats(Rock, Scissors) && beats(Scissors, Paper) && beats(Paper, Rock));
        assert!(!beats(Rock, Paper) && !beats(Rock, Rock));
        // RPSLS: every hand beats exactly two others and loses to two.
        for &h in &TWIST {
            assert_eq!(TWIST.iter().filter(|&&o| beats(h, o)).count(), 2, "{h:?}");
            assert_eq!(TWIST.iter().filter(|&&o| beats(o, h)).count(), 2, "{h:?}");
        }
        assert!(beats(Spock, Rock) && beats(Lizard, Spock) && beats(Paper, Spock) && beats(Rock, Lizard));
        assert_eq!(describe(Paper, Rock), "Paper covers rock");
        assert_eq!(describe(Rock, Paper), "Paper covers rock");
        assert_eq!(describe(Lizard, Spock), "Lizard poisons Spock");
        assert_eq!(describe(Scissors, Scissors), "Both threw scissors");
    }

    #[test]
    fn brackets_for_two_to_eight() {
        for n in 2..=8 {
            for seed in 0..10 {
                let s = started(n, seed);
                let size = n.next_power_of_two();
                assert_eq!(s.rounds.len(), size.trailing_zeros() as usize, "n={n}");
                assert_eq!(s.rounds[0].len(), size / 2);
                let byes = s.rounds[0].iter().filter(|m| m.bye).count();
                assert_eq!(byes, size - n, "n={n}");
                // Every player is seeded exactly once, nobody has two byes.
                let mut seen: Vec<String> = s.rounds[0].iter().flat_map(|m| [m.a.clone(), m.b.clone()]).flatten().collect();
                seen.sort();
                let mut want = s.order.clone();
                want.sort();
                assert_eq!(seen, want);
                for m in &s.rounds[0] {
                    assert!(m.a.is_some(), "no empty first-round match");
                    if m.bye {
                        assert!(m.b.is_none() && m.winner == m.a);
                    }
                }
                assert_eq!(s.phase, Phase::Play);
                assert!(s.cur.is_some());
                assert_eq!(s.round_name_of_cur(), if n == 2 { "Final" } else if n <= 4 { "Semi-final" } else { "Quarter-final" });
            }
        }
    }

    impl State {
        fn round_name_of_cur(&self) -> String {
            round_name(self.cur.unwrap()[0], self.rounds.len())
        }
    }

    #[test]
    fn byes_advance_into_round_two() {
        let s = started(5, 3);
        // Three byes in an 8-bracket: those players already sit in round 2.
        let in_r2 = s.rounds[1].iter().flat_map(|m| [m.a.clone(), m.b.clone()]).flatten().count();
        assert_eq!(in_r2, 3);
        // Spread out: one bye per half at least.
        assert!(s.rounds[0][..2].iter().any(|m| m.bye) && s.rounds[0][2..].iter().any(|m| m.bye));
        assert_eq!(s.cur.unwrap()[0], 0, "the one real first-round match is live");
    }

    #[test]
    fn seeding_is_random_but_deterministic() {
        let a = started(8, 1);
        let b = started(8, 1);
        assert_eq!(a.rounds, b.rounds);
        let firsts: std::collections::BTreeSet<Option<String>> = (0..20).map(|seed| started(8, seed).rounds[0][0].a.clone()).collect();
        assert!(firsts.len() > 2, "seeds vary with the seed");
    }

    #[test]
    fn best_of_three_and_ties() {
        let mut s = started(2, 7);
        let (a, b) = live(&s);
        throw(&mut s, "rock", "rock");
        assert_eq!(s.rounds[0][0].wins, [0, 0]);
        assert_eq!(s.rounds[0][0].throws.len(), 1);
        assert_eq!(s.last.as_ref().unwrap().win, None);
        assert_eq!(s.last.as_ref().unwrap().text, "Both threw rock");
        throw(&mut s, "paper", "rock");
        assert_eq!(s.rounds[0][0].wins, [1, 0]);
        throw(&mut s, "paper", "scissors");
        assert_eq!(s.rounds[0][0].wins, [1, 1]);
        assert_eq!(s.last.as_ref().unwrap().loser.as_deref(), Some(a.as_str()));
        assert_eq!(s.phase, Phase::Play);
        throw(&mut s, "scissors", "rock");
        assert_eq!(s.phase, Phase::Over);
        assert_eq!(s.champion.as_deref(), Some(b.as_str()));
        assert!(s.last.as_ref().unwrap().match_over);
        assert_eq!(s.seq, 4);
    }

    #[test]
    fn best_of_one_and_five() {
        let mut s = Rps::setup(&players(2), 1);
        act(&mut s, "b", json!({"type": "bestof", "n": 1}));
        act(&mut s, "a", json!({"type": "start"}));
        assert_eq!(s.need(), 1);
        throw(&mut s, "rock", "scissors");
        assert_eq!(s.phase, Phase::Over);

        let mut s = Rps::setup(&players(2), 1);
        act(&mut s, "a", json!({"type": "bestof", "n": 5}));
        act(&mut s, "a", json!({"type": "bestof", "n": 4})); // not allowed
        assert_eq!(s.best_of, 5);
        act(&mut s, "a", json!({"type": "start"}));
        for _ in 0..2 {
            throw(&mut s, "rock", "scissors");
            throw(&mut s, "rock", "paper");
        }
        assert_eq!(s.rounds[0][0].wins, [2, 2]);
        assert_eq!(s.phase, Phase::Play);
        throw(&mut s, "rock", "scissors");
        assert_eq!(s.phase, Phase::Over);
    }

    #[test]
    fn illegal_throws_change_nothing() {
        let mut s = started(4, 2);
        let (a, b) = live(&s);
        let outsider = s.order.iter().find(|p| **p != a && **p != b).unwrap().clone();
        let before = serde_json::to_string(&s).unwrap();
        act(&mut s, &outsider, json!({"type": "throw", "hand": "rock"}));
        act(&mut s, "zz", json!({"type": "throw", "hand": "rock"}));
        act(&mut s, &a, json!({"type": "throw", "hand": "spock"})); // no twist
        assert_eq!(serde_json::to_string(&s).unwrap(), before);
        // A locked pick cannot change.
        act(&mut s, &a, json!({"type": "throw", "hand": "rock"}));
        act(&mut s, &a, json!({"type": "throw", "hand": "paper"}));
        assert_eq!(s.picks[&a], Rock);
        // Options are fixed once the tournament runs.
        act(&mut s, &a, json!({"type": "bestof", "n": 5}));
        act(&mut s, &a, json!({"type": "twist", "on": true}));
        assert_eq!((s.best_of, s.lizard), (3, false));
        // No throwing in setup.
        let mut t = Rps::setup(&players(2), 1);
        act(&mut t, "a", json!({"type": "throw", "hand": "rock"}));
        assert!(t.picks.is_empty());
    }

    #[test]
    fn twist_allows_lizard_and_spock() {
        let mut s = Rps::setup(&players(2), 5);
        act(&mut s, "a", json!({"type": "twist", "on": true}));
        act(&mut s, "a", json!({"type": "start"}));
        throw(&mut s, "spock", "rock");
        assert_eq!(s.rounds[0][0].wins, [1, 0]);
        assert_eq!(s.last.as_ref().unwrap().text, "Spock vaporizes rock");
        throw(&mut s, "lizard", "paper");
        assert_eq!(s.phase, Phase::Over);
        let v = serde_json::to_value(Rps::public_view(&s)).unwrap();
        assert_eq!(v["hands"].as_array().unwrap().len(), 5);
    }

    #[test]
    fn tournament_advances_to_a_champion_then_rematch() {
        let mut s = started(6, 11);
        let mut winners = vec![];
        while s.phase == Phase::Play {
            winners.push(a_wins_match(&mut s));
        }
        assert_eq!(winners.len(), 5, "six players, five matches");
        assert_eq!(s.champion.as_ref(), winners.last());
        assert!(s.rounds.last().unwrap()[0].winner.is_some());
        let others: Vec<&String> = s.order.iter().filter(|p| Some(*p) != s.champion.as_ref()).collect();
        assert!(others.iter().all(|p| s.eliminated(p)));
        let pv = serde_json::to_value(Rps::private_view(&s, s.champion.as_ref().unwrap())).unwrap();
        assert_eq!(pv["status"], "champion");

        act(&mut s, "c", json!({"type": "rematch"}));
        assert_eq!(s.phase, Phase::Setup);
        act(&mut s, "c", json!({"type": "start"}));
        assert_eq!(s.phase, Phase::Play);
        assert_eq!(s.tournament, 2);
        assert!(s.rounds.iter().flatten().all(|m| m.throws.is_empty()));
    }

    #[test]
    fn predictions_score_fun_points() {
        let mut s = started(4, 4);
        let (a, b) = live(&s);
        let others: Vec<String> = s.order.iter().filter(|p| **p != a && **p != b).cloned().collect();
        act(&mut s, &a, json!({"type": "predict", "pick": a})); // players can't predict their own match
        act(&mut s, &others[0], json!({"type": "predict", "pick": a}));
        act(&mut s, &others[1], json!({"type": "predict", "pick": b}));
        act(&mut s, &others[1], json!({"type": "predict", "pick": "zz"}));
        assert_eq!(s.predictions.len(), 2);
        assert_eq!(s.predictions[&others[1]], b);
        throw(&mut s, "rock", "rock"); // a tie keeps predictions open
        assert!(s.can_predict(&others[0]));
        throw(&mut s, "rock", "scissors");
        assert!(!s.can_predict(&others[0]), "closed after the first decisive throw");
        throw(&mut s, "rock", "scissors");
        assert_eq!(s.points[&others[0]], 1);
        assert_eq!(s.points[&others[1]], 0);
        assert!(s.predictions.is_empty());
        // The knocked-out player can predict the next match.
        assert!(s.eliminated(&b));
        assert!(s.can_predict(&b));
    }

    #[test]
    fn tv_never_sees_a_pick_before_both_throw() {
        let s0 = started(2, 9);
        let (a, b) = live(&s0);
        // Whatever `a` locks in, the main screen, the opponent and spectators see the same thing.
        let seen = |hand: &str, pid: Option<&str>| {
            let mut s = s0.clone();
            act(&mut s, &a, json!({"type": "throw", "hand": hand}));
            assert_eq!(s.picks.len(), 1);
            match pid {
                None => serde_json::to_string(&Rps::public_view(&s)).unwrap(),
                Some(p) => serde_json::to_string(&Rps::private_view(&s, p)).unwrap(),
            }
        };
        for pid in [None, Some(b.as_str()), Some("zz")] {
            let views: Vec<String> = ["rock", "paper", "scissors"].iter().map(|h| seen(h, pid)).collect();
            assert!(views.windows(2).all(|w| w[0] == w[1]), "{pid:?} sees the pick");
            assert!(!views[0].contains("\"picks\""));
        }
        let mut s = s0.clone();
        act(&mut s, &a, json!({"type": "throw", "hand": "scissors"}));
        let tv = serde_json::to_value(Rps::public_view(&s)).unwrap();
        assert_eq!(tv["current"]["locked"], json!([true, false]));
        assert!(tv["last"].is_null());
        let mine = serde_json::to_value(Rps::private_view(&s, &a)).unwrap();
        assert_eq!(mine["pick"], "scissors");
        act(&mut s, &b, json!({"type": "throw", "hand": "paper"}));
        let tv = serde_json::to_value(Rps::public_view(&s)).unwrap();
        assert_eq!(tv["last"]["ha"], "scissors");
        assert_eq!(tv["last"]["text"], "Scissors cuts paper");
    }

    #[test]
    fn phone_views() {
        let s = started(3, 1);
        let (a, b) = live(&s);
        let bye = s.order.iter().find(|p| **p != a && **p != b).unwrap();
        let va = serde_json::to_value(Rps::private_view(&s, &a)).unwrap();
        assert_eq!(va["status"], "playing");
        assert_eq!(va["in_match"], true);
        assert_eq!(va["opp"], json!(b));
        assert!(va.get("spectator").is_none());
        let vw = serde_json::to_value(Rps::private_view(&s, bye)).unwrap();
        assert_eq!(vw["status"], "waiting");
        assert_eq!(vw["can_predict"], true);
        assert_eq!(vw["reached"], "Final");
        let sp = serde_json::to_value(Rps::private_view(&s, "zz")).unwrap();
        assert_eq!(sp["spectator"], true);
        assert!(sp.get("status").is_none());
    }

    #[test]
    fn bots_play_whole_tournaments() {
        for n in 2..=8 {
            for seed in 0..15 {
                let ps: Vec<Player> = players(n).into_iter().map(|mut p| { p.bot = true; p }).collect();
                let mut s = Rps::setup(&ps, seed);
                if seed % 3 == 0 {
                    s.best_of = 5;
                    s.lizard = true;
                }
                let pids = s.order.clone();
                let steps = bot_playout::<Rps>(&mut s, &pids, 5000);
                assert_eq!(s.phase, Phase::Over, "n={n} seed={seed}");
                assert!(s.champion.is_some());
                assert!(steps < 2000);
                let played = s.rounds.iter().flatten().filter(|m| !m.bye).count();
                assert_eq!(played, n - 1, "n-1 real matches");
            }
        }
    }

    #[test]
    fn bots_wait_for_people_in_setup_and_their_turn() {
        let mut ps = players(3);
        ps[1].bot = true;
        ps[2].bot = true;
        let mut s = Rps::setup(&ps, 1);
        assert!(Rps::bot(&mut s, "b").is_none(), "a person starts");
        act(&mut s, "a", json!({"type": "start"}));
        let (a, b) = live(&s);
        let idle = s.order.iter().find(|p| **p != a && **p != b).unwrap().clone();
        assert!(Rps::bot(&mut s, &idle).is_none(), "not in the live match");
        let bot = if a == "a" { b.clone() } else { a.clone() };
        let json = serde_json::to_string(&s).unwrap();
        let next = json_bot_step::<Rps>(&json, &bot).unwrap().expect("bot throws");
        let t: State = serde_json::from_str(&next).unwrap();
        assert!(t.picks.contains_key(&bot));
        assert!(json_bot_step::<Rps>(&next, &bot).unwrap().is_none(), "one throw, then waits");
    }

    #[test]
    fn bot_never_peeks_at_the_opponents_pick() {
        for seed in 0..50 {
            let mut s = started(2, seed);
            throw(&mut s, "rock", "paper");
            let (a, b) = live(&s);
            let mut picks = vec![];
            for opp in [None, Some(Rock), Some(Paper), Some(Scissors)] {
                let mut t = s.clone();
                if let Some(h) = opp {
                    t.picks.insert(b.clone(), h);
                }
                picks.push(Rps::bot(&mut t, &a));
            }
            assert!(picks.windows(2).all(|w| w[0] == w[1]), "seed {seed}: {picks:?}");
        }
    }

    #[test]
    fn bot_leans_on_the_opponents_last_throw() {
        let mut rng = Rng::new(3);
        let history = vec![Throw { a: Scissors, b: Rock, win: Some(1) }];
        let n = 3000;
        let paper = (0..n).filter(|_| bot_hand(&CLASSIC, &history, 0, &mut rng) == Paper).count();
        // 40% lean plus a third of the rest: about 60%.
        assert!(paper > n / 2 && paper < n * 3 / 4, "{paper}");
    }

    #[test]
    fn json_bridge_round_trip() {
        let st = json_setup::<Rps>(r#"[{"pid":"a","name":"A","color":"blue"},{"pid":"b"},{"pid":"c","bot":true}]"#, 9).unwrap();
        let st = json_action::<Rps>(&st, "a", r#"{"type":"twist","on":true}"#).unwrap();
        let st = json_action::<Rps>(&st, "b", r#"{"type":"start"}"#).unwrap();
        assert!(json_action::<Rps>(&st, "a", r#"{"type":"nonsense"}"#).is_err());
        let parsed: State = serde_json::from_str(&st).unwrap();
        assert_eq!(serde_json::to_string(&parsed).unwrap(), st);
        let pv: Value = serde_json::from_str(&json_public_view::<Rps>(&st).unwrap()).unwrap();
        assert_eq!(pv["phase"], "play");
        assert_eq!(pv["lizard"], true);
        assert_eq!(pv["rounds"].as_array().unwrap().len(), 2);
        let me: Value = serde_json::from_str(&json_private_view::<Rps>(&st, "c").unwrap()).unwrap();
        assert_eq!(me["me"], "c");
    }
}
