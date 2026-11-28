//! Word Spies, a team word game. Two teams, each with a spymaster who sees
//! the secret key on their phone. The TV shows the 25 words, the clue and
//! the guessers' votes; a card flips once every guesser on the team agrees.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const CARDS: usize = 25;
/// The vote target that means "end our turn".
pub const PASS: u8 = 25;
pub const MAX_NUMBER: u32 = 9;
pub const TEAM_NAMES: [&str; 2] = ["Blue", "Orange"];

// ------------------------------------------------------------------ words

/// One word per line, followed by 2–4 association tags. The tags are how
/// the bots "understand" words: a bot spymaster clues with a tag, and bot
/// guessers look for words carrying the clue as a tag.
const WORD_LIST: &str = include_str!("words.txt");

pub struct Entry {
    pub word: &'static str,
    pub tags: Vec<&'static str>,
}

pub fn words() -> &'static [Entry] {
    static LIST: OnceLock<Vec<Entry>> = OnceLock::new();
    LIST.get_or_init(|| {
        WORD_LIST
            .lines()
            .filter_map(|l| {
                let mut it = l.split_whitespace();
                let word = it.next()?;
                Some(Entry { word, tags: it.collect() })
            })
            .collect()
    })
}

fn entry(word: &str) -> Option<&'static Entry> {
    words().iter().find(|e| e.word == word)
}

fn tags_of(word: &str) -> &'static [&'static str] {
    entry(word).map(|e| e.tags.as_slice()).unwrap_or(&[])
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Blue,
    Orange,
    Bystander,
    Assassin,
}

impl Kind {
    pub fn team(t: u8) -> Kind {
        if t == 0 { Kind::Blue } else { Kind::Orange }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Picking teams and spymasters.
    Teams,
    /// The team's spymaster is thinking of a clue.
    Clue,
    /// The team is guessing.
    Guess,
    Over,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Team {
    pub members: Vec<String>,
    pub spy: Option<String>,
}

impl Team {
    pub fn guessers(&self) -> Vec<String> {
        self.members.iter().filter(|m| Some(*m) != self.spy.as_ref()).cloned().collect()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Clue {
    pub team: u8,
    pub word: String,
    pub number: u32,
    /// Own words found with this clue.
    pub found: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Flip {
    pub seq: u32,
    pub card: usize,
    pub kind: Kind,
    pub team: u8,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum End {
    /// The winner found all their words.
    Words,
    /// The loser hit the assassin.
    Assassin,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    /// Seats played from a phone at the start (bots start the game only
    /// when there are none).
    pub humans: Vec<String>,
    pub teams: [Team; 2],
    pub words: Vec<String>,
    pub key: Vec<Kind>,
    pub revealed: Vec<bool>,
    pub starter: u8,
    pub turn: u8,
    pub clue: Option<Clue>,
    /// Cards flipped this turn.
    pub guesses: u32,
    /// Guesser pid -> card index, or PASS.
    pub votes: BTreeMap<String, u8>,
    pub history: Vec<Clue>,
    pub last: Option<Flip>,
    pub seq: u32,
    /// Bumped for a team on each wrong guess, so its phones vibrate.
    pub buzz: [u32; 2],
    pub winner: Option<u8>,
    pub end: Option<End>,
    pub round: u32,
    pub rng: Rng,
}

impl State {
    pub fn team_of(&self, pid: &str) -> Option<u8> {
        (0..2u8).find(|&t| self.teams[t as usize].members.iter().any(|m| m == pid))
    }
    pub fn is_spy(&self, pid: &str) -> bool {
        self.teams.iter().any(|t| t.spy.as_deref() == Some(pid))
    }
    pub fn left(&self, t: u8) -> u32 {
        let k = Kind::team(t);
        (0..self.key.len()).filter(|&i| self.key[i] == k && !self.revealed[i]).count() as u32
    }
    pub fn can_start(&self) -> bool {
        self.teams.iter().all(|t| t.members.len() >= 2 && t.spy.is_some())
    }
    fn unrevealed(&self) -> Vec<String> {
        (0..self.words.len()).filter(|&i| !self.revealed[i]).map(|i| self.words[i].clone()).collect()
    }
}

// ------------------------------------------------------------------ rules

fn normalise(word: &str) -> String {
    word.trim().to_lowercase()
}

/// Why a clue is not allowed, or None if it is. `board` holds the words
/// still face down.
pub fn clue_problem(word: &str, board: &[String]) -> Option<&'static str> {
    let c = normalise(word);
    if c.is_empty() {
        return Some("Type a clue");
    }
    if !c.chars().all(|ch| ch.is_alphabetic()) {
        return Some("One word, letters only");
    }
    if c.chars().count() < 2 || c.chars().count() > 20 {
        return Some("2 to 20 letters");
    }
    for w in board {
        let w = w.to_lowercase();
        if c == w {
            return Some("That word is on the board");
        }
        if w.contains(&c) || c.contains(&w) {
            return Some("Too close to a word on the board");
        }
        let plural = |a: &str, b: &str| a == format!("{b}s") || a == format!("{b}es") || (b.ends_with('y') && a == format!("{}ies", &b[..b.len() - 1]));
        if plural(&c, &w) || plural(&w, &c) {
            return Some("Too close to a word on the board");
        }
    }
    None
}

fn deal(state: &mut State) {
    let old: Vec<String> = state.words.clone();
    let mut pool: Vec<&str> = words().iter().map(|e| e.word).filter(|w| !old.iter().any(|o| o == w)).collect();
    state.rng.shuffle(&mut pool);
    state.words = pool[..CARDS].iter().map(|w| w.to_string()).collect();
    let s = state.starter;
    let mut key = vec![Kind::team(s); 9];
    key.extend(vec![Kind::team(1 - s); 8]);
    key.extend(vec![Kind::Bystander; 7]);
    key.push(Kind::Assassin);
    state.rng.shuffle(&mut key);
    state.key = key;
    state.revealed = vec![false; CARDS];
    state.turn = s;
    state.phase = Phase::Clue;
    state.clue = None;
    state.guesses = 0;
    state.votes.clear();
    state.history.clear();
    state.last = None;
    state.winner = None;
    state.end = None;
}

fn end_turn(state: &mut State) {
    state.turn = 1 - state.turn;
    state.phase = Phase::Clue;
    state.clue = None;
    state.guesses = 0;
    state.votes.clear();
}

fn finish(state: &mut State, winner: u8, end: End) {
    state.phase = Phase::Over;
    state.winner = Some(winner);
    state.end = Some(end);
    state.votes.clear();
}

fn flip(state: &mut State, card: usize) {
    let team = state.turn;
    let kind = state.key[card];
    state.revealed[card] = true;
    state.seq += 1;
    state.last = Some(Flip { seq: state.seq, card, kind, team });
    state.votes.clear();
    state.guesses += 1;
    let number = state.clue.as_ref().map_or(0, |c| c.number);
    if kind == Kind::team(team) {
        if let Some(c) = state.clue.as_mut() {
            c.found += 1;
        }
        if let Some(h) = state.history.last_mut() {
            h.found += 1;
        }
        if state.left(team) == 0 {
            finish(state, team, End::Words);
        } else if state.guesses >= number + 1 {
            end_turn(state);
        }
        return;
    }
    state.buzz[team as usize] += 1;
    match kind {
        Kind::Assassin => finish(state, 1 - team, End::Assassin),
        _ if kind == Kind::team(1 - team) && state.left(1 - team) == 0 => finish(state, 1 - team, End::Words),
        _ => end_turn(state),
    }
}

/// When every guesser on the turn team votes for the same thing, it happens.
fn resolve_votes(state: &mut State) {
    let guessers = state.teams[state.turn as usize].guessers();
    let Some(first) = guessers.first().and_then(|g| state.votes.get(g)).copied() else { return };
    if !guessers.iter().all(|g| state.votes.get(g) == Some(&first)) {
        return;
    }
    if first == PASS {
        end_turn(state);
    } else {
        flip(state, first as usize);
    }
}

fn leave_team(state: &mut State, pid: &str) {
    for t in state.teams.iter_mut() {
        t.members.retain(|m| m != pid);
        if t.spy.as_deref() == Some(pid) {
            t.spy = t.members.first().cloned();
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Teams phase: move to team 0 (blue) or 1 (orange).
    Team { team: u8 },
    /// Teams phase: become your team's spymaster.
    Spymaster,
    Start,
    Clue { word: String, number: u32 },
    /// Vote for a card, or PASS to end the turn.
    Vote { card: u8 },
    Unvote,
    Rematch,
    /// After a round: back to picking teams.
    Regroup,
}

pub struct WordSpies;

impl Game for WordSpies {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let mut rng = Rng::new(seed);
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let mut teams = [Team::default(), Team::default()];
        for (i, p) in order.iter().enumerate() {
            teams[i % 2].members.push(p.clone());
        }
        for t in teams.iter_mut() {
            t.spy = t.members.first().cloned();
        }
        let starter = rng.below(2) as u8;
        State {
            phase: Phase::Teams,
            humans: players.iter().filter(|p| !p.bot).map(|p| p.pid.clone()).collect(),
            order,
            teams,
            words: vec![],
            key: vec![],
            revealed: vec![],
            starter,
            turn: starter,
            clue: None,
            guesses: 0,
            votes: BTreeMap::new(),
            history: vec![],
            last: None,
            seq: 0,
            buzz: [0, 0],
            winner: None,
            end: None,
            round: 1,
            rng,
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        let Some(my_team) = state.team_of(pid) else { return };
        match (state.phase, a) {
            (Phase::Teams, Action::Team { team }) => {
                if team > 1 || team == my_team {
                    return;
                }
                leave_team(state, pid);
                let t = &mut state.teams[team as usize];
                t.members.push(pid.into());
                if t.spy.is_none() {
                    t.spy = Some(pid.into());
                }
            }
            (Phase::Teams, Action::Spymaster) => {
                state.teams[my_team as usize].spy = Some(pid.into());
            }
            (Phase::Teams, Action::Start) => {
                if state.can_start() {
                    deal(state);
                }
            }
            (Phase::Clue, Action::Clue { word, number }) => {
                if my_team != state.turn || !state.is_spy(pid) || !(1..=MAX_NUMBER).contains(&number) {
                    return;
                }
                if clue_problem(&word, &state.unrevealed()).is_some() {
                    return;
                }
                let clue = Clue { team: my_team, word: normalise(&word), number, found: 0 };
                state.history.push(clue.clone());
                state.clue = Some(clue);
                state.phase = Phase::Guess;
                state.guesses = 0;
                state.votes.clear();
            }
            (Phase::Guess, Action::Vote { card }) => {
                if my_team != state.turn || state.is_spy(pid) {
                    return;
                }
                let ok = if card == PASS { state.guesses >= 1 } else { (card as usize) < CARDS && !state.revealed[card as usize] };
                if !ok || state.votes.get(pid) == Some(&card) {
                    return;
                }
                state.votes.insert(pid.into(), card);
                resolve_votes(state);
            }
            (Phase::Guess, Action::Unvote) => {
                state.votes.remove(pid);
            }
            (Phase::Over, Action::Rematch) => {
                // The next member of each team becomes spymaster; the other team starts.
                for t in state.teams.iter_mut() {
                    let i = t.spy.as_ref().and_then(|s| t.members.iter().position(|m| m == s)).unwrap_or(0);
                    t.spy = t.members.get((i + 1) % t.members.len().max(1)).cloned();
                }
                state.starter = 1 - state.starter;
                state.round += 1;
                deal(state);
            }
            (Phase::Over, Action::Regroup) => {
                state.starter = 1 - state.starter;
                state.round += 1;
                state.phase = Phase::Teams;
                state.winner = None;
                state.end = None;
                state.clue = None;
                state.last = None;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Spymaster bots clue with an association tag shared by as many of
    /// their words as possible, avoiding tags on the assassin and the
    /// other side's words. Guesser bots follow their teammates' votes, or
    /// vote for the words that carry the clue.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let team = state.team_of(pid)?;
        match state.phase {
            Phase::Teams => (state.humans.is_empty() && state.can_start()).then_some(Action::Start),
            Phase::Clue if team == state.turn && state.is_spy(pid) => {
                let (word, number) = bot_clue(state, team);
                Some(Action::Clue { word, number })
            }
            Phase::Guess if team == state.turn && !state.is_spy(pid) => {
                let mine = state.votes.get(pid).copied();
                // Go along with what the rest of the team wants.
                let mut tally: BTreeMap<u8, usize> = BTreeMap::new();
                for g in state.teams[team as usize].guessers() {
                    if g != pid {
                        if let Some(&v) = state.votes.get(&g) {
                            *tally.entry(v).or_default() += 1;
                        }
                    }
                }
                let target = match tally.iter().max_by_key(|(_, &n)| n) {
                    Some((&v, _)) => v,
                    None => bot_guess(state)?,
                };
                (mine != Some(target)).then_some(Action::Vote { card: target })
            }
            _ => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let over = state.phase == Phase::Over;
        let cards = (0..state.words.len())
            .map(|i| PublicCard {
                word: state.words[i].clone(),
                revealed: state.revealed[i],
                kind: (state.revealed[i] || over).then_some(state.key[i]),
            })
            .collect();
        Public {
            phase: state.phase,
            order: state.order.clone(),
            teams: state.teams.clone(),
            cards,
            starter: state.starter,
            turn: state.turn,
            clue: state.clue.clone(),
            guesses: state.guesses,
            votes: state.votes.clone(),
            left: if state.key.is_empty() { [0, 0] } else { [state.left(0), state.left(1)] },
            history: state.history.clone(),
            last: state.last.clone(),
            buzz: state.buzz,
            winner: state.winner,
            end: state.end,
            round: state.round,
            can_start: state.can_start(),
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(team) = state.team_of(pid) else {
            return Private { public, spectator: true, me: None };
        };
        let spy = state.is_spy(pid);
        Private {
            public,
            spectator: false,
            me: Some(Me {
                me: pid.into(),
                team,
                role: if spy { "spymaster" } else { "guesser" },
                key: (spy && state.phase != Phase::Teams).then(|| state.key.clone()),
                vote: state.votes.get(pid).copied(),
            }),
        }
    }
}

// ------------------------------------------------------------------- bots

/// The bot spymaster's clue: the tag shared by the most of its team's face
/// down words, avoiding the assassin's tags and those of the other words.
pub fn bot_clue(state: &mut State, team: u8) -> (String, u32) {
    let board = state.unrevealed();
    let open: Vec<usize> = (0..state.words.len()).filter(|&i| !state.revealed[i]).collect();
    let own = Kind::team(team);
    let opp = Kind::team(1 - team);
    let mut tags: Vec<&'static str> = open.iter().filter(|&&i| state.key[i] == own).flat_map(|&i| tags_of(&state.words[i]).iter().copied()).collect();
    tags.sort();
    tags.dedup();
    let mut best: Option<(f64, &str, u32)> = None;
    for tag in tags {
        if clue_problem(tag, &board).is_some() {
            continue;
        }
        let (mut o, mut p, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
        for &i in &open {
            if !tags_of(&state.words[i]).contains(&tag) {
                continue;
            }
            match state.key[i] {
                k if k == own => o += 1,
                k if k == opp => p += 1,
                Kind::Bystander => b += 1,
                _ => a += 1,
            }
        }
        if a > 0 || o == 0 {
            continue;
        }
        let score = o as f64 - 1.6 * p as f64 - 0.7 * b as f64 + 0.1 * state.rng.f64();
        if best.map_or(true, |(s, _, _)| score > s) {
            best = Some((score, tag, o));
        }
    }
    if let Some((_, tag, n)) = best {
        return (tag.to_string(), n.min(MAX_NUMBER));
    }
    // Nothing safe: any valid word from the list, for one cautious guess.
    let spare: Vec<&str> = words().iter().map(|e| e.word).filter(|w| clue_problem(w, &board).is_none()).collect();
    let w = state.rng.pick(&spare).copied().unwrap_or("hint");
    (w.to_string(), 1)
}

/// How strongly a board word fits a clue, as a bot guesser understands it.
pub fn fit(word: &str, clue: &str) -> u32 {
    let tags = tags_of(word);
    let mut s = 0;
    if tags.contains(&clue) {
        s += 10;
    }
    // The clue is a word the bot knows: shared associations.
    if let Some(e) = entry(clue) {
        s += 3 * e.tags.iter().filter(|t| tags.contains(t)).count() as u32;
        if e.tags.contains(&word) {
            s += 6;
        }
    }
    // Plain spelling likeness for clues it does not know.
    let common = word.chars().zip(clue.chars()).take_while(|(a, b)| a == b).count();
    if common >= 4 {
        s += 2;
    }
    s
}

/// The card a bot guesser votes for, or PASS.
fn bot_guess(state: &mut State) -> Option<u8> {
    let clue = state.clue.clone()?;
    let open: Vec<usize> = (0..state.words.len()).filter(|&i| !state.revealed[i]).collect();
    let scored: Vec<(u32, usize)> = open.iter().map(|&i| (fit(&state.words[i], &clue.word), i)).collect();
    let top = scored.iter().map(|x| x.0).max().unwrap_or(0);
    let need = if state.guesses == 0 { 1 } else { 4 };
    if state.guesses < clue.number && top >= need {
        let best: Vec<usize> = scored.iter().filter(|x| x.0 == top).map(|x| x.1).collect();
        return state.rng.pick(&best).map(|&i| i as u8);
    }
    if state.guesses == 0 {
        // A clue it cannot place: one careful guess anyway.
        return state.rng.pick(&open).map(|&i| i as u8);
    }
    Some(PASS)
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PublicCard {
    pub word: String,
    pub revealed: bool,
    /// Only for revealed cards (every card once the round is over).
    pub kind: Option<Kind>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub teams: [Team; 2],
    pub cards: Vec<PublicCard>,
    pub starter: u8,
    pub turn: u8,
    pub clue: Option<Clue>,
    pub guesses: u32,
    pub votes: BTreeMap<String, u8>,
    pub left: [u32; 2],
    pub history: Vec<Clue>,
    pub last: Option<Flip>,
    pub buzz: [u32; 2],
    pub winner: Option<u8>,
    pub end: Option<End>,
    pub round: u32,
    pub can_start: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Me {
    pub me: String,
    pub team: u8,
    pub role: &'static str,
    /// The colour of every card: spymasters only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<Vec<Kind>>,
    pub vote: Option<u8>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Private {
    #[serde(flatten)]
    pub public: Public,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub spectator: bool,
    #[serde(flatten)]
    pub me: Option<Me>,
}

export_game!(WordSpies);

#[cfg(test)]
mod tests;
