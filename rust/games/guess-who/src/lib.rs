//! Guess Who. Everyone secretly gets one of 24 people. On your turn you ask
//! one opponent a yes/no question about a visible trait (the game answers it
//! truthfully), flip faces down on your own board, or name their person.
//! A right guess knocks that opponent out, a wrong one knocks you out; the
//! last player left wins. With two players that is the classic game.
//!
//! Hidden: each secret person and each player's flipped faces. The main screen only
//! sees how many faces each board has left and the questions and answers.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub mod cast;
use cast::{has, mask, question_index, Person, CAST, QUESTIONS};

pub const FACES: usize = CAST.len();

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Seat {
    /// Index into CAST.
    pub secret: usize,
    pub alive: bool,
    /// Per opponent pid: which faces this player has flipped down.
    pub boards: BTreeMap<String, Vec<bool>>,
}

impl Seat {
    fn up(&self, target: &str) -> usize {
        self.boards.get(target).map_or(0, |b| b.iter().filter(|d| !**d).count())
    }
}

/// One asked question and its (always truthful) answer.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Entry {
    pub seq: u32,
    pub by: String,
    pub target: String,
    /// Index into QUESTIONS.
    pub q: usize,
    pub yes: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Guess {
    pub seq: u32,
    pub by: String,
    pub target: String,
    pub who: usize,
    pub correct: bool,
    /// The target's real person. Secret while the target is still playing.
    pub actual: usize,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The player on turn asks a question or guesses.
    Ask,
    /// Their question was answered: they flip faces, then end the turn (or guess).
    Answered,
    Over,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: usize,
    pub seats: BTreeMap<String, Seat>,
    pub log: Vec<Entry>,
    /// Every guess this round, the latest last.
    pub guesses: Vec<Guess>,
    pub seq: u32,
    pub winner: Option<String>,
    pub round: u32,
    /// Who opened this round, so rematches take turns starting.
    pub starter: usize,
    pub rng: Rng,
}

impl State {
    fn current(&self) -> &str {
        &self.order[self.turn]
    }
    fn alive(&self, pid: &str) -> bool {
        self.seats.get(pid).is_some_and(|s| s.alive)
    }
    fn alive_pids(&self) -> Vec<String> {
        self.order.iter().filter(|p| self.alive(p)).cloned().collect()
    }
    fn opponents(&self, pid: &str) -> Vec<String> {
        self.order.iter().filter(|p| *p != pid && self.alive(p)).cloned().collect()
    }
    /// The target a phone means: the one it names, or the only opponent left.
    fn target_for(&self, pid: &str, target: Option<String>) -> Option<String> {
        let opps = self.opponents(pid);
        match target {
            Some(t) => opps.contains(&t).then_some(t),
            None if opps.len() == 1 => opps.into_iter().next(),
            None => None,
        }
    }
    fn next_turn(&mut self) {
        let n = self.order.len();
        for k in 1..=n {
            let i = (self.turn + k) % n;
            if self.alive(&self.order[i]) {
                self.turn = i;
                return;
            }
        }
    }
}

/// People still possible for `target`, from every answer about them so far.
pub fn candidates(log: &[Entry], target: &str) -> Vec<usize> {
    (0..FACES)
        .filter(|&i| log.iter().filter(|e| e.target == target).all(|e| has(&CAST[i], e.q) == e.yes))
        .collect()
}

fn deal(order: &[String], rng: &mut Rng) -> BTreeMap<String, Seat> {
    order
        .iter()
        .map(|p| {
            let boards = order.iter().filter(|o| *o != p).map(|o| (o.clone(), vec![false; FACES])).collect();
            (p.clone(), Seat { secret: rng.below(FACES), alive: true, boards })
        })
        .collect()
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Ask `target` (optional with one opponent) the question with this id.
    Ask {
        #[serde(default)]
        target: Option<String>,
        q: String,
    },
    /// Flip one face on your board for `target` (down, or back up).
    Flip {
        #[serde(default)]
        target: Option<String>,
        i: usize,
    },
    /// Flip down every face that doesn't fit the answers about `target`.
    Match {
        #[serde(default)]
        target: Option<String>,
    },
    /// Stand every face on your board for `target` back up.
    Reset {
        #[serde(default)]
        target: Option<String>,
    },
    /// End your turn after your question was answered.
    Done,
    /// Name `target`'s person.
    Guess {
        #[serde(default)]
        target: Option<String>,
        who: usize,
    },
    Rematch,
}

pub struct GuessWho;

impl Game for GuessWho {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let mut rng = Rng::new(seed);
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let seats = deal(&order, &mut rng);
        let starter = if order.is_empty() { 0 } else { rng.below(order.len()) };
        State {
            phase: Phase::Ask,
            order,
            turn: starter,
            seats,
            log: vec![],
            guesses: vec![],
            seq: 0,
            winner: None,
            round: 1,
            starter,
            rng,
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.seats.contains_key(pid) || state.order.len() < 2 {
            return;
        }
        let playing = state.phase != Phase::Over;
        let on_turn = playing && state.current() == pid;
        match a {
            Action::Ask { target, q } => {
                if !on_turn || state.phase != Phase::Ask {
                    return;
                }
                let (Some(t), Some(q)) = (state.target_for(pid, target), question_index(&q)) else { return };
                let yes = has(&CAST[state.seats[&t].secret], q);
                state.seq += 1;
                state.log.push(Entry { seq: state.seq, by: pid.into(), target: t, q, yes });
                state.phase = Phase::Answered;
            }
            Action::Flip { target, i } => {
                if !playing || !state.alive(pid) || i >= FACES {
                    return;
                }
                let Some(t) = state.target_for(pid, target) else { return };
                let b = state.seats.get_mut(pid).unwrap().boards.get_mut(&t).unwrap();
                b[i] = !b[i];
            }
            Action::Match { target } => {
                if !playing || !state.alive(pid) {
                    return;
                }
                let Some(t) = state.target_for(pid, target) else { return };
                let keep = candidates(&state.log, &t);
                let b = state.seats.get_mut(pid).unwrap().boards.get_mut(&t).unwrap();
                for (i, d) in b.iter_mut().enumerate() {
                    if !keep.contains(&i) {
                        *d = true;
                    }
                }
            }
            Action::Reset { target } => {
                if !playing || !state.alive(pid) {
                    return;
                }
                let Some(t) = state.target_for(pid, target) else { return };
                state.seats.get_mut(pid).unwrap().boards.insert(t, vec![false; FACES]);
            }
            Action::Done => {
                if on_turn && state.phase == Phase::Answered {
                    state.phase = Phase::Ask;
                    state.next_turn();
                }
            }
            Action::Guess { target, who } => {
                if !on_turn || who >= FACES {
                    return;
                }
                let Some(t) = state.target_for(pid, target) else { return };
                let actual = state.seats[&t].secret;
                let correct = actual == who;
                state.seq += 1;
                state.guesses.push(Guess { seq: state.seq, by: pid.into(), target: t.clone(), who, correct, actual });
                let out = if correct { t } else { pid.to_string() };
                state.seats.get_mut(&out).unwrap().alive = false;
                let left = state.alive_pids();
                if left.len() <= 1 {
                    state.phase = Phase::Over;
                    state.winner = left.into_iter().next();
                } else {
                    state.phase = Phase::Ask;
                    state.next_turn();
                }
            }
            Action::Rematch => {
                if playing {
                    return;
                }
                let n = state.order.len();
                state.starter = (state.starter + 1) % n;
                state.turn = state.starter;
                state.seats = deal(&state.order, &mut state.rng);
                state.phase = Phase::Ask;
                state.log.clear();
                state.guesses.clear();
                state.winner = None;
                state.round += 1;
            }
        }
    }

    const BOTS: bool = true;

    /// Keeps its boards in line with every answer, guesses as soon as one
    /// person is left (or gambles on two when an opponent is one face from
    /// winning), and otherwise asks the question that splits the people
    /// still possible closest to half.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        if state.phase == Phase::Over || !state.alive(pid) {
            return None;
        }
        let me = &state.seats[pid];
        // Tidy the board for anyone an answer was given about.
        for t in state.opponents(pid) {
            let keep = candidates(&state.log, &t);
            if me.boards[&t].iter().enumerate().any(|(i, d)| !d && !keep.contains(&i)) {
                return Some(Action::Match { target: Some(t) });
            }
        }
        if state.current() != pid {
            return None;
        }
        // Each opponent and the people they could still be; the closest first.
        let mut opts: Vec<(String, Vec<usize>)> = state
            .opponents(pid)
            .into_iter()
            .map(|t| {
                let c = candidates(&state.log, &t);
                (t, c)
            })
            .collect();
        state.rng.shuffle(&mut opts);
        opts.sort_by_key(|(_, c)| c.len());
        let (target, cands) = opts.first().cloned()?;
        let threat = state.opponents(pid).iter().any(|o| state.seats[o].up(pid) <= 1);
        if cands.len() == 1 || (cands.len() == 2 && threat) {
            let who = *state.rng.pick(&cands)?;
            return Some(Action::Guess { target: Some(target), who });
        }
        if state.phase == Phase::Answered {
            return Some(Action::Done);
        }
        match best_questions(&cands).as_slice() {
            [] => Some(Action::Guess { target: Some(target), who: cands[0] }),
            best => {
                let q = *state.rng.pick(best)?;
                Some(Action::Ask { target: Some(target), q: QUESTIONS[q].0.into() })
            }
        }
    }

    fn public_view(state: &State) -> Public {
        let over = state.phase == Phase::Over;
        let players = state
            .order
            .iter()
            .map(|p| {
                let s = &state.seats[p];
                let left = state.opponents(p).into_iter().map(|t| {
                    let n = s.up(&t);
                    (t, n)
                });
                (p.clone(), PublicSeat { alive: s.alive, left: left.collect(), revealed: (over || !s.alive).then_some(s.secret) })
            })
            .collect();
        let guesses: Vec<PublicGuess> = state
            .guesses
            .iter()
            .map(|g| PublicGuess {
                seq: g.seq,
                by: g.by.clone(),
                target: g.target.clone(),
                who: g.who,
                correct: g.correct,
                actual: (g.correct || over).then_some(g.actual),
            })
            .collect();
        Public {
            phase: state.phase,
            order: state.order.clone(),
            turn: state.order.get(state.turn).cloned().unwrap_or_default(),
            round: state.round,
            players,
            log: state.log.clone(),
            guess: guesses.last().cloned(),
            guesses,
            winner: state.winner.clone(),
            cast: CAST.to_vec(),
            questions: QUESTIONS
                .iter()
                .enumerate()
                .map(|(i, q)| QuestionView { id: q.0, group: q.1, short: q.2, text: q.3, mask: mask(i) })
                .collect(),
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(seat) = state.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        Private {
            public,
            spectator: false,
            mine: Some(Mine { me: pid.into(), secret: seat.secret, alive: seat.alive, boards: seat.boards.clone() }),
        }
    }
}

/// The questions whose yes-count among `cands` is closest to half (and that
/// split them at all).
pub fn best_questions(cands: &[usize]) -> Vec<usize> {
    let n = cands.len();
    let mut best: Vec<usize> = vec![];
    let mut best_score = usize::MAX;
    for q in 0..QUESTIONS.len() {
        let yes = cands.iter().filter(|&&i| has(&CAST[i], q)).count();
        if yes == 0 || yes == n {
            continue;
        }
        let score = (2 * yes).abs_diff(n);
        if score < best_score {
            best_score = score;
            best.clear();
        }
        if score == best_score {
            best.push(q);
        }
    }
    best
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct QuestionView {
    pub id: &'static str,
    pub group: &'static str,
    pub short: &'static str,
    pub text: &'static str,
    /// Bit i set when person i has the trait.
    pub mask: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct PublicSeat {
    pub alive: bool,
    /// Faces still standing on this player's board for each opponent in play.
    pub left: BTreeMap<String, usize>,
    /// Their person, once they are out or the game is over.
    pub revealed: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PublicGuess {
    pub seq: u32,
    pub by: String,
    pub target: String,
    pub who: usize,
    pub correct: bool,
    /// The target's person: only once it is no secret any more.
    pub actual: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: String,
    pub round: u32,
    pub players: BTreeMap<String, PublicSeat>,
    pub log: Vec<Entry>,
    pub guesses: Vec<PublicGuess>,
    /// The latest guess.
    pub guess: Option<PublicGuess>,
    pub winner: Option<String>,
    pub cast: Vec<Person>,
    pub questions: Vec<QuestionView>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub secret: usize,
    pub alive: bool,
    pub boards: BTreeMap<String, Vec<bool>>,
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

export_game!(GuessWho);

#[cfg(test)]
mod tests;
