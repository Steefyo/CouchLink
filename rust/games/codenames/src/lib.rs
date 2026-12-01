//! Codenames, a team word game. Two teams, each with a spymaster who sees
//! the secret key on their phone. The main screen shows the 25 words, the clue and
//! the guessers' votes; a card flips once every guesser on the team agrees.
//! Before a round, players may paste their own word list.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

pub use couchlink_content::PackInfo;
use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub const CARDS: usize = 25;
/// The vote target that means "end our turn".
pub const PASS: u8 = 25;
pub const MAX_NUMBER: u32 = 9;
pub const TEAM_NAMES: [&str; 2] = ["Blue", "Orange"];

// ------------------------------------------------------------------ words

// The word packs in content/codenames: each word with 2–4 association
// tags. The tags are how the bots "understand" words: a bot spymaster clues
// with a tag, and bot guessers look for words carrying the clue as a tag.
couchlink_content::include_packs!();

/// One word of a pack, as written in the JSON.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct PackWord {
    pub word: String,
    pub tags: Vec<String>,
}

/// A pack's records.
#[derive(Clone, Debug, Deserialize)]
pub struct Words {
    pub words: Vec<PackWord>,
}

pub type Pack = couchlink_content::Pack<Words>;

/// Every pack, in display order.
pub fn packs() -> &'static [Pack] {
    static PACKS: OnceLock<Vec<Pack>> = OnceLock::new();
    PACKS.get_or_init(|| couchlink_content::load(PACK_FILES))
}

pub fn default_packs() -> Vec<String> {
    couchlink_content::default_ids(packs())
}

pub struct Entry {
    pub word: &'static str,
    pub tags: Vec<&'static str>,
}

/// Every built-in word of every pack (pack after pack, each word once):
/// what the bots know.
pub fn words() -> &'static [Entry] {
    static LIST: OnceLock<Vec<Entry>> = OnceLock::new();
    LIST.get_or_init(|| {
        let mut seen = HashSet::new();
        packs()
            .iter()
            .flat_map(|p| p.words.iter())
            .filter(|w| seen.insert(w.word.as_str()))
            .map(|w| Entry { word: &w.word, tags: w.tags.iter().map(String::as_str).collect() })
            .collect()
    })
}

/// The built-in words of the packs in `on`, in order, each once.
pub fn pool(on: &[String]) -> Vec<&'static str> {
    let mut seen = HashSet::new();
    couchlink_content::enabled(packs(), on)
        .flat_map(|i| packs()[i].words.iter())
        .map(|w| w.word.as_str())
        .filter(|w| seen.insert(*w))
        .collect()
}

fn index() -> &'static HashMap<&'static str, &'static Entry> {
    static INDEX: OnceLock<HashMap<&'static str, &'static Entry>> = OnceLock::new();
    INDEX.get_or_init(|| words().iter().map(|e| (e.word, e)).collect())
}

fn entry(word: &str) -> Option<&'static Entry> {
    index().get(word).copied()
}

/// Every word the bots know: the built-in words and all their tags. Bot
/// spymasters pick clues from this when a word has no tags of its own.
fn vocabulary() -> &'static [&'static str] {
    static VOCAB: OnceLock<Vec<&'static str>> = OnceLock::new();
    VOCAB.get_or_init(|| {
        let mut v: Vec<&str> = words().iter().flat_map(|e| std::iter::once(e.word).chain(e.tags.iter().copied())).collect();
        v.sort();
        v.dedup();
        v
    })
}

fn tags_of(word: &str) -> &'static [&'static str] {
    entry(word).map(|e| e.tags.as_slice()).unwrap_or(&[])
}

// ------------------------------------------------------------- word lists

/// At most this many custom words are kept, from at most this much text.
pub const MAX_CUSTOM: usize = 400;
pub const MAX_TEXT: usize = 12_000;
/// In Mix, this many cards (at most) come from the custom list.
pub const MIX_CUSTOM: usize = 13;

/// Where the 25 words are dealt from.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ListMode {
    /// The built-in list.
    #[default]
    Builtin,
    /// Only the pasted words (needs at least 25).
    Mine,
    /// Up to 13 pasted words, the rest built-in.
    Mix,
}

/// A pasted word list: the words kept (lower case, in order) and the
/// entries that were dropped as not allowed. Entries are separated by
/// commas, semicolons or new lines; text without any of those is split on
/// spaces instead. So "ice cream, hot dog" gives two phrases and
/// "ice cream hot dog" four words.
pub fn parse_word_list(text: &str) -> (Vec<String>, Vec<String>) {
    let text: String = text.chars().take(MAX_TEXT).collect();
    const SEPS: [char; 4] = [',', ';', '\n', '\r'];
    let pieces: Vec<&str> = if text.contains(SEPS) { text.split(SEPS).collect() } else { text.split_whitespace().collect() };
    let (mut ok, mut bad) = (Vec::new(), Vec::new());
    let mut seen = HashSet::new();
    for p in pieces {
        let w = p.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        if w.is_empty() {
            continue;
        }
        if !word_ok(&w) {
            bad.push(w);
        } else if seen.insert(w.clone()) && ok.len() < MAX_CUSTOM {
            ok.push(w);
        }
    }
    (ok, bad)
}

/// A custom word: 2 to 20 characters, letters with single spaces or
/// hyphens between them ("ice cream", "t-rex").
pub fn word_ok(w: &str) -> bool {
    let chars: Vec<char> = w.chars().collect();
    let sep = |c: char| c == ' ' || c == '-';
    (2..=20).contains(&chars.len())
        && chars.iter().all(|&c| c.is_alphabetic() || sep(c))
        && chars.first().is_some_and(|c| c.is_alphabetic())
        && chars.last().is_some_and(|c| c.is_alphabetic())
        && !chars.windows(2).any(|p| sep(p[0]) && sep(p[1]))
}

/// The pieces of a word or phrase: "t-rex" -> ["t", "rex"].
fn parts(w: &str) -> impl Iterator<Item = &str> {
    w.split([' ', '-']).filter(|p| !p.is_empty())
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
    /// The room's own words, kept across rematches. Never shown to anyone
    /// until they are dealt.
    #[serde(default)]
    pub custom: Vec<String>,
    #[serde(default)]
    pub mode: ListMode,
    /// Who set the list.
    #[serde(default)]
    pub list_by: Option<String>,
    /// Entries dropped from the last pasted list.
    #[serde(default)]
    pub skipped: u32,
    /// Ids of the word packs switched on, in display order (at least one).
    #[serde(default = "default_packs")]
    pub packs: Vec<String>,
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
    /// How many different words the current list can deal from.
    pub fn list_size(&self) -> usize {
        match self.mode {
            ListMode::Builtin => pool(&self.packs).len(),
            ListMode::Mine => self.custom.len(),
            ListMode::Mix => {
                let built = pool(&self.packs);
                built.len() + self.custom.iter().filter(|w| !built.contains(&w.as_str())).count()
            }
        }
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
    let plural = |a: &str, b: &str| a == format!("{b}s") || a == format!("{b}es") || (b.ends_with('y') && a == format!("{}ies", &b[..b.len() - 1]));
    let close = |w: &str| w.contains(&c) || c.contains(w) || plural(&c, w) || plural(w, &c);
    for w in board {
        let w = w.to_lowercase();
        if c == w {
            return Some("That word is on the board");
        }
        // A phrase counts written together ("icecream") and by its parts
        // ("cream"); parts of one or two letters only when they match exactly.
        let joined: String = parts(&w).collect();
        if close(&w) || close(&joined) {
            return Some("Too close to a word on the board");
        }
        if parts(&w).count() > 1 && parts(&w).any(|p| c == p || (p.chars().count() >= 3 && close(p))) {
            return Some("Too close to a word on the board");
        }
    }
    None
}

/// `n` words from `pool` in random order, preferring ones not in `old`
/// (a short custom list may have to repeat some after a rematch).
fn draw(rng: &mut Rng, mut pool: Vec<String>, old: &[String], n: usize) -> Vec<String> {
    rng.shuffle(&mut pool);
    pool.sort_by_key(|w| old.contains(w));
    pool.truncate(n);
    pool
}

/// The 25 words for a round, from the room's list.
pub fn deal_words(state: &mut State) -> Vec<String> {
    let old = state.words.clone();
    let built = pool(&state.packs);
    let builtin = |skip: &[String]| -> Vec<String> { built.iter().map(|w| w.to_string()).filter(|w| !skip.contains(w)).collect() };
    let mut out = match state.mode {
        ListMode::Mine if state.custom.len() >= CARDS => draw(&mut state.rng, state.custom.clone(), &old, CARDS),
        ListMode::Mix if !state.custom.is_empty() => {
            let mine = draw(&mut state.rng, state.custom.clone(), &old, MIX_CUSTOM.min(state.custom.len()));
            let rest = draw(&mut state.rng, builtin(&mine), &old, CARDS - mine.len());
            [mine, rest].concat()
        }
        _ => draw(&mut state.rng, builtin(&[]), &old, CARDS),
    };
    state.rng.shuffle(&mut out);
    out
}

fn deal(state: &mut State) {
    state.words = deal_words(state);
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
    /// Teams phase: the room's word list. `text` is the pasted list
    /// (ignored for Builtin, which forgets it). Mine needs 25 good words,
    /// Mix at least one.
    Words {
        mode: ListMode,
        #[serde(default)]
        text: String,
    },
    /// Teams phase: the word packs switched on. Ignored when none is
    /// known or they hold fewer than 25 words.
    Packs { ids: Vec<String> },
    Start,
    Clue { word: String, number: u32 },
    /// Vote for a card, or PASS to end the turn.
    Vote { card: u8 },
    Unvote,
    Rematch,
    /// After a round: back to picking teams.
    Regroup,
}

pub struct Codenames;

impl Game for Codenames {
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
            custom: vec![],
            mode: ListMode::Builtin,
            list_by: None,
            skipped: 0,
            packs: default_packs(),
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
            (Phase::Teams, Action::Words { mode, text }) => {
                let (custom, bad) = if mode == ListMode::Builtin { (vec![], vec![]) } else { parse_word_list(&text) };
                let enough = match mode {
                    ListMode::Builtin => true,
                    ListMode::Mine => custom.len() >= CARDS,
                    ListMode::Mix => !custom.is_empty(),
                };
                if !enough {
                    return;
                }
                state.list_by = (mode != ListMode::Builtin).then(|| pid.to_string());
                state.skipped = bad.len() as u32;
                state.custom = custom;
                state.mode = mode;
            }
            (Phase::Teams, Action::Packs { ids }) => {
                let on = couchlink_content::select(packs(), &ids);
                if on.is_empty() || pool(&on).len() < CARDS {
                    return;
                }
                state.packs = on;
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
            packs: couchlink_content::infos(packs(), &state.packs, |p| p.words.len()),
            list: ListInfo {
                mode: state.mode,
                size: state.list_size(),
                custom: state.custom.len(),
                by: state.list_by.clone(),
                skipped: state.skipped,
            },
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
    // Words without tags (a custom list), or no safe tag: try every word the
    // bot knows and keep one its guessers would read right.
    if let Some(c) = known_word_clue(state, team, &board, &open) {
        return c;
    }
    // Still nothing: a made-up word sharing the start of one of its words
    // ("pikach" + "y" for pikachu), for one guess.
    if let Some(c) = stem_clue(state, team, &board, &open) {
        return (c, 1);
    }
    // Nothing safe: any valid word from the list, for one cautious guess.
    let spare: Vec<&str> = words().iter().map(|e| e.word).filter(|w| clue_problem(w, &board).is_none()).collect();
    let w = state.rng.pick(&spare).copied().unwrap_or("hint");
    (w.to_string(), 1)
}

/// How bot guessers would rank the open cards for `clue`: (fit, kind) of
/// each card that fits at all.
fn fits(state: &State, open: &[usize], clue: &str) -> Vec<(u32, Kind)> {
    open.iter().map(|&i| (fit(&state.words[i], clue), state.key[i])).filter(|x| x.0 > 0).collect()
}

/// How many own cards a guesser would take before any other card, and the
/// weakest of their fits; None when that is no card or the assassin fits at all.
fn reads_right(fs: &[(u32, Kind)], own: Kind) -> Option<(u32, u32, bool)> {
    let rival = fs.iter().filter(|x| x.1 != own).map(|x| x.0).max().unwrap_or(0);
    let mine: Vec<u32> = fs.iter().filter(|x| x.1 == own && x.0 > rival).map(|x| x.0).collect();
    let weakest = *mine.iter().min()?;
    let assassin = fs.iter().find(|x| x.1 == Kind::Assassin).map_or(0, |x| x.0);
    if assassin > 0 {
        return None;
    }
    Some((mine.len() as u32, weakest, rival > 0))
}

/// A clue from the bot's vocabulary (built-in words and tags), checked by
/// playing the guessers' reasoning over the board.
fn known_word_clue(state: &mut State, team: u8, board: &[String], open: &[usize]) -> Option<(String, u32)> {
    let own = Kind::team(team);
    let mut best: Option<(f64, &str, u32)> = None;
    for &c in vocabulary() {
        let Some((n, weakest, rival)) = reads_right(&fits(state, open, c), own) else { continue };
        // A second guess needs a clear fit; a lone weak one is still worth one.
        let n = if weakest < 4 { 1 } else { n };
        if clue_problem(c, board).is_some() {
            continue;
        }
        let score = n as f64 - if rival { 0.4 } else { 0.0 } + 0.1 * state.rng.f64();
        if best.map_or(true, |(s, _, _)| score > s) {
            best = Some((score, c, n));
        }
    }
    best.map(|(_, c, n)| (c.to_string(), n.min(MAX_NUMBER)))
}

/// A made-up clue that starts like one of the team's words and like no
/// other card, so string-matching guessers pick that word.
fn stem_clue(state: &mut State, team: u8, board: &[String], open: &[usize]) -> Option<String> {
    const ENDINGS: [&str; 8] = ["y", "ish", "ful", "ness", "ling", "ster", "oid", "ism"];
    let own = Kind::team(team);
    let mut mine: Vec<usize> = open.iter().copied().filter(|&i| state.key[i] == own).collect();
    state.rng.shuffle(&mut mine);
    for i in mine {
        let word = state.words[i].clone();
        let mut pieces: Vec<Vec<char>> = parts(&word).map(|p| p.chars().collect()).filter(|p: &Vec<char>| p.len() >= 4).collect();
        pieces.sort_by_key(|p| std::cmp::Reverse(p.len()));
        for piece in pieces {
            for cut in (3..piece.len()).rev() {
                let stem: String = piece[..cut].iter().collect();
                for end in ENDINGS {
                    let clue = format!("{stem}{end}");
                    if clue_problem(&clue, board).is_some() {
                        continue;
                    }
                    let fs = fits(state, open, &clue);
                    let target = fit(&word, &clue);
                    let others = open.iter().filter(|&&j| j != i).map(|&j| fit(&state.words[j], &clue)).max().unwrap_or(0);
                    if target > others && fs.iter().all(|x| x.1 != Kind::Assassin) {
                        return Some(clue);
                    }
                }
            }
        }
    }
    None
}

/// How much a clue and a board word look alike: the longest shared start
/// with any part of the word, when it is long enough to mean something
/// (4 letters, or all but the last letter of a short word).
pub fn spelling(word: &str, clue: &str) -> u32 {
    parts(word)
        .map(|p| {
            let n = p.chars().zip(clue.chars()).take_while(|(a, b)| a == b).count();
            let len = p.chars().count();
            if n >= 4 || (n >= 3 && n + 1 >= len) { n as u32 } else { 0 }
        })
        .max()
        .unwrap_or(0)
}

/// How strongly a board word fits a clue, as a bot guesser understands it.
/// Custom words carry no tags, so for them only the clue's own tags and
/// spelling count.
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
    // Plain spelling likeness, for clues and words it does not know.
    s + spelling(word, clue)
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
    /// The word packs (names and counts only), and which are on.
    pub packs: Vec<PackInfo>,
    pub list: ListInfo,
}

/// Which word list is in use, without the words.
#[derive(Clone, Debug, Serialize)]
pub struct ListInfo {
    pub mode: ListMode,
    /// How many different words it can deal.
    pub size: usize,
    /// How many of those are the room's own.
    pub custom: usize,
    pub by: Option<String>,
    pub skipped: u32,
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

export_game!(Codenames);

#[cfg(test)]
mod tests;
