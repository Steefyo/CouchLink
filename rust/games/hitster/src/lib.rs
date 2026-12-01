//! Hitster without the music: a timeline game of song facts. Every card is
//! a well-known song (title, artist and the year it first came out). The
//! main screen shows the card with its year hidden; the player whose turn
//! it is slots it into their own timeline on their phone, between the cards
//! they already have, ordered by year. Right keeps the card, wrong loses it.
//! The first to collect the target number of cards (10 by default, the
//! starting card included) wins.
//!
//! Tokens: everyone starts with [`START_TOKENS`]. After a placement, every
//! other player with a token may challenge by spending one and picking a
//! different gap in the same timeline. When the active player is wrong and
//! a challenger is right, the challenger takes the card into their own
//! timeline. Naming the exact year (optional, with the placement) earns a
//! token when the placement is right; a token also buys a fresh card
//! instead of the one drawn.
//!
//! Hard modes hide the title or the artist of the card until the reveal.
//!
//! The host seat (`order[0]`) sets the target and the clue mode, picks the
//! song packs (one per decade, content/hitster) and starts the game. Before that, anyone may bring the room's own cards (see
//! [`custom`]). The rules never read a clock: challenges end when every
//! player who could challenge has challenged or passed, or when the active
//! player or the host reveals.

pub mod custom;
pub mod packs;

use std::collections::BTreeMap;

pub use custom::{parse_cards, ListMode, OwnCard, Skip, MAX_ENTRIES, MAX_TEXT, MIN_MINE, YEAR_MAX, YEAR_MIN};
pub use couchlink_content::PackInfo;
pub use packs::{packs, songs, Song};
use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

/// Cards to win, the host's choices.
pub const TARGETS: [usize; 4] = [5, 8, 10, 12];
pub const DEFAULT_TARGET: usize = 10;
pub const START_TOKENS: u32 = 2;
pub const MAX_TOKENS: u32 = 5;

/// What the card shows before the reveal.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Clue {
    /// Title and artist.
    #[default]
    Both,
    /// Hard: only the artist.
    Artist,
    /// Hard: only the title.
    Title,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The host picks the target and the clue mode.
    Setup,
    /// The active player slots the card into their timeline.
    Place,
    /// The others may challenge the placement with a token.
    Challenge,
    /// The year is shown and the card has gone where it belongs.
    Reveal,
    Over,
}

/// A card: a built-in song or one of the room's own.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Card {
    #[serde(default)]
    pub own: bool,
    pub id: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Challenge {
    pub pid: String,
    /// A gap in the active player's timeline.
    pub slot: usize,
}

/// How the last placement turned out.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Outcome {
    pub card: Card,
    /// The gap the active player picked.
    pub slot: usize,
    pub right: bool,
    /// Who got the card: the active player, a challenger, or nobody.
    pub taker: Option<String>,
    /// Where it went in the taker's timeline.
    pub at: usize,
    pub guess: Option<u16>,
    /// The exact year was named: a token earned.
    pub exact: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub target: usize,
    pub clue: Clue,
    /// Every player's timeline, sorted by year.
    pub lines: BTreeMap<String, Vec<Card>>,
    pub tokens: BTreeMap<String, u32>,
    /// Index into `order` of the player whose turn it is.
    pub active: usize,
    /// The card being placed. Its year is never in a view before the reveal.
    pub cur: Option<Card>,
    pub slot: Option<usize>,
    pub guess: Option<u16>,
    pub challenges: Vec<Challenge>,
    pub passed: Vec<String>,
    pub outcome: Option<Outcome>,
    /// The draw pile (drawn from the end). Hidden.
    pub deck: Vec<Card>,
    /// Lost and skipped cards, out of the game.
    pub discard: Vec<Card>,
    pub winners: Vec<String>,
    /// The room's own cards, kept across rematches. Never shown before one
    /// is drawn.
    #[serde(default)]
    pub own: Vec<OwnCard>,
    #[serde(default)]
    pub mode: ListMode,
    #[serde(default)]
    pub list_by: Option<String>,
    #[serde(default)]
    pub skipped: u32,
    /// Ids of the song packs switched on, in display order (at least one).
    #[serde(default = "packs::default_packs")]
    pub packs: Vec<String>,
    /// Cards drawn this game: numbers each turn, so late taps for an older
    /// card change nothing.
    pub draws: u32,
    /// Bumped by every start.
    pub game: u32,
    /// Bumped by every change.
    pub seq: u32,
    pub rng: Rng,
}

/// A card's facts.
pub struct Facts<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub year: u16,
}

impl State {
    pub fn host(&self) -> &str {
        self.order.first().map(String::as_str).unwrap_or("")
    }

    fn seated(&self, pid: &str) -> bool {
        self.order.iter().any(|p| p == pid)
    }

    pub fn active_pid(&self) -> &str {
        self.order.get(self.active).map(String::as_str).unwrap_or("")
    }

    pub fn facts(&self, c: Card) -> Facts<'_> {
        if c.own {
            let o = &self.own[c.id as usize];
            Facts { title: &o.title, artist: &o.artist, year: o.year }
        } else {
            let s = &songs()[c.id as usize];
            Facts { title: &s.title, artist: &s.artist, year: s.year }
        }
    }

    pub fn year(&self, c: Card) -> u16 {
        self.facts(c).year
    }

    fn line(&self, pid: &str) -> &[Card] {
        self.lines.get(pid).map(Vec::as_slice).unwrap_or(&[])
    }

    fn years(&self, pid: &str) -> Vec<u16> {
        self.line(pid).iter().map(|&c| self.year(c)).collect()
    }

    fn tok(&self, pid: &str) -> u32 {
        self.tokens.get(pid).copied().unwrap_or(0)
    }

    fn responded(&self, pid: &str) -> bool {
        self.passed.iter().any(|p| p == pid) || self.challenges.iter().any(|c| c.pid == pid)
    }

    /// Players who may still challenge the current placement.
    pub fn waiting(&self) -> Vec<String> {
        if self.phase != Phase::Challenge {
            return vec![];
        }
        let active = self.active_pid();
        self.order.iter().filter(|p| *p != active && self.tok(p) > 0 && !self.responded(p)).cloned().collect()
    }
}

/// The years a gap allows: from the card before it to the card after it.
pub fn slot_range(years: &[u16], slot: usize) -> (u16, u16) {
    let lo = if slot == 0 { YEAR_MIN } else { years[slot - 1] };
    let hi = if slot >= years.len() { YEAR_MAX } else { years[slot] };
    (lo, hi)
}

/// Whether `year` belongs in gap `slot` of a sorted timeline.
pub fn fits(years: &[u16], slot: usize, year: u16) -> bool {
    if slot > years.len() {
        return false;
    }
    let (lo, hi) = slot_range(years, slot);
    lo <= year && year <= hi
}

// ------------------------------------------------------------------ rules

/// Shuffles a fresh deck for the room's list: built-in songs, the room's
/// own, or every other card one of the room's own.
fn build_deck(state: &mut State) {
    let mut built: Vec<Card> = packs::pool(&state.packs).into_iter().map(|id| Card { own: false, id }).collect();
    let mut own: Vec<Card> = (0..state.own.len() as u16).map(|id| Card { own: true, id }).collect();
    state.rng.shuffle(&mut built);
    state.rng.shuffle(&mut own);
    let draw_order: Vec<Card> = match state.mode {
        ListMode::Builtin => built,
        ListMode::Mine => own,
        ListMode::Mix => {
            let mut v = Vec::with_capacity(built.len() + own.len());
            let mut b = built.into_iter();
            let mut o = own.into_iter();
            loop {
                match (b.next(), o.next()) {
                    (None, None) => break,
                    (x, y) => v.extend(x.into_iter().chain(y)),
                }
            }
            v
        }
    };
    // Drawn from the end.
    state.deck = draw_order.into_iter().rev().collect();
    state.discard.clear();
}

/// The next card. Lost and skipped cards are out of the game, so a short
/// list of the room's own cards runs out and ends the game.
fn draw(state: &mut State) -> Option<Card> {
    state.deck.pop()
}

/// Inserts a card where its year belongs (after any equal years); the index.
fn insert_sorted(state: &mut State, pid: &str, c: Card) -> usize {
    let y = state.year(c);
    let at = state.years(pid).iter().position(|&x| x > y).unwrap_or(state.line(pid).len());
    state.lines.entry(pid.to_string()).or_default().insert(at, c);
    at
}

fn start(state: &mut State) {
    state.game += 1;
    state.draws = 0;
    state.winners.clear();
    state.outcome = None;
    state.lines = state.order.iter().map(|p| (p.clone(), vec![])).collect();
    state.tokens = state.order.iter().map(|p| (p.clone(), START_TOKENS)).collect();
    build_deck(state);
    for p in state.order.clone() {
        if let Some(c) = draw(state) {
            state.lines.get_mut(&p).unwrap().push(c);
        }
    }
    state.active = (state.game as usize - 1) % state.order.len();
    begin_turn(state);
}

/// Ends the game when the cards run out: the longest timeline wins.
fn out_of_cards(state: &mut State) {
    let best = state.order.iter().map(|p| state.line(p).len()).max().unwrap_or(0);
    state.winners = state.order.iter().filter(|p| state.line(p).len() == best).cloned().collect();
    state.cur = None;
    state.phase = Phase::Over;
}

fn begin_turn(state: &mut State) {
    state.slot = None;
    state.guess = None;
    state.challenges.clear();
    state.passed.clear();
    state.outcome = None;
    state.cur = draw(state);
    state.draws += 1;
    if state.cur.is_none() {
        return out_of_cards(state);
    }
    state.phase = Phase::Place;
}

fn resolve(state: &mut State) {
    let Some(card) = state.cur.take() else { return };
    let active = state.active_pid().to_string();
    let slot = state.slot.unwrap_or(0);
    let y = state.year(card);
    let years = state.years(&active);
    let right = fits(&years, slot, y);
    let mut exact = false;
    let (taker, at) = if right {
        state.lines.get_mut(&active).unwrap().insert(slot, card);
        exact = state.guess == Some(y);
        if exact {
            let t = state.tokens.entry(active.clone()).or_default();
            *t = (*t + 1).min(MAX_TOKENS);
        }
        (Some(active.clone()), slot)
    } else if let Some(ch) = state.challenges.iter().find(|c| fits(&years, c.slot, y)).cloned() {
        let at = insert_sorted(state, &ch.pid, card);
        (Some(ch.pid), at)
    } else {
        state.discard.push(card);
        (None, 0)
    };
    state.outcome = Some(Outcome { card, slot, right, taker, at, guess: state.guess, exact });
    state.winners = state.order.iter().filter(|p| state.line(p).len() >= state.target).cloned().collect();
    state.phase = Phase::Reveal;
}

/// Switches song packs on: at least one, and enough songs for a game.
fn set_packs(state: &mut State, ids: &[String]) {
    let on = couchlink_content::select(packs(), ids);
    if on.is_empty() || packs::pool(&on).len() < MIN_MINE {
        return;
    }
    state.packs = on;
    state.seq += 1;
}

/// Sets the room's list, or changes nothing if it is too short for `mode`.
fn set_list(state: &mut State, pid: &str, mode: ListMode, text: &str) {
    let (own, bad) = if mode == ListMode::Builtin { (vec![], vec![]) } else { parse_cards(text) };
    let enough = match mode {
        ListMode::Builtin => true,
        ListMode::Mine => own.len() >= MIN_MINE,
        ListMode::Mix => !own.is_empty(),
    };
    if !enough {
        return;
    }
    state.list_by = (mode != ListMode::Builtin).then(|| pid.to_string());
    state.skipped = bad.len() as u32;
    state.own = own;
    state.mode = mode;
    state.seq += 1;
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Host, during setup.
    Config {
        #[serde(default)]
        target: Option<usize>,
        #[serde(default)]
        clue: Option<Clue>,
    },
    /// Host, during setup: the song packs switched on (at least one).
    Packs { ids: Vec<String> },
    /// Host, during setup.
    Start,
    /// Anyone, during setup: the room's own cards. Mine needs
    /// [`MIN_MINE`] good cards, Mix at least one.
    Custom {
        mode: ListMode,
        #[serde(default)]
        text: String,
    },
    /// The active player: the gap in their timeline, and optionally the
    /// exact year (which must fit that gap).
    Place {
        slot: usize,
        #[serde(default)]
        year: Option<u16>,
        #[serde(default)]
        turn: Option<u32>,
    },
    /// The active player spends a token on a fresh card.
    Skip {
        #[serde(default)]
        turn: Option<u32>,
    },
    /// Another player spends a token on a different gap.
    Challenge {
        slot: usize,
        #[serde(default)]
        turn: Option<u32>,
    },
    /// Another player lets the placement stand.
    Pass {
        #[serde(default)]
        turn: Option<u32>,
    },
    /// The active player or the host: reveal without waiting.
    Reveal {
        #[serde(default)]
        turn: Option<u32>,
    },
    /// The active player or the host: on to the next turn.
    Next {
        #[serde(default)]
        turn: Option<u32>,
    },
    /// After the end: back to the setup.
    Rematch,
}

pub struct Hitster;

impl Game for Hitster {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        State {
            phase: Phase::Setup,
            lines: order.iter().map(|p| (p.clone(), vec![])).collect(),
            tokens: order.iter().map(|p| (p.clone(), START_TOKENS)).collect(),
            order,
            target: DEFAULT_TARGET,
            clue: Clue::Both,
            active: 0,
            cur: None,
            slot: None,
            guess: None,
            challenges: vec![],
            passed: vec![],
            outcome: None,
            deck: vec![],
            discard: vec![],
            winners: vec![],
            own: vec![],
            mode: ListMode::Builtin,
            list_by: None,
            skipped: 0,
            packs: packs::default_packs(),
            draws: 0,
            game: 0,
            seq: 0,
            rng: Rng::new(seed),
        }
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.seated(pid) {
            return;
        }
        let host = state.host() == pid;
        let active = state.active_pid() == pid;
        let now = |t: Option<u32>, draws: u32| t.map_or(true, |t| t == draws);
        match (state.phase, a) {
            (Phase::Setup, Action::Config { target, clue }) if host => {
                if let Some(t) = target {
                    if !TARGETS.contains(&t) {
                        return;
                    }
                    state.target = t;
                }
                if let Some(c) = clue {
                    state.clue = c;
                }
            }
            (Phase::Setup, Action::Packs { ids }) if host => return set_packs(state, &ids),
            (Phase::Setup, Action::Start) if host => start(state),
            (Phase::Setup, Action::Custom { mode, text }) => return set_list(state, pid, mode, &text),
            (Phase::Place, Action::Place { slot, year, turn }) if active && now(turn, state.draws) => {
                let years = state.years(pid);
                if slot > years.len() {
                    return;
                }
                if let Some(y) = year {
                    if !fits(&years, slot, y) {
                        return;
                    }
                }
                state.slot = Some(slot);
                state.guess = year;
                state.phase = Phase::Challenge;
                if state.waiting().is_empty() {
                    resolve(state);
                }
            }
            (Phase::Place, Action::Skip { turn }) if active && now(turn, state.draws) && state.tok(pid) > 0 => {
                *state.tokens.get_mut(pid).unwrap() -= 1;
                if let Some(c) = state.cur.take() {
                    state.discard.push(c);
                }
                state.cur = draw(state);
                state.draws += 1;
                if state.cur.is_none() {
                    out_of_cards(state);
                }
            }
            (Phase::Challenge, Action::Challenge { slot, turn }) if now(turn, state.draws) => {
                let n = state.line(state.active_pid()).len();
                let taken = state.slot == Some(slot) || state.challenges.iter().any(|c| c.slot == slot);
                if !state.waiting().iter().any(|p| p == pid) || slot > n || taken {
                    return;
                }
                *state.tokens.get_mut(pid).unwrap() -= 1;
                state.challenges.push(Challenge { pid: pid.into(), slot });
                if state.waiting().is_empty() {
                    resolve(state);
                }
            }
            (Phase::Challenge, Action::Pass { turn }) if now(turn, state.draws) => {
                if !state.waiting().iter().any(|p| p == pid) {
                    return;
                }
                state.passed.push(pid.into());
                if state.waiting().is_empty() {
                    resolve(state);
                }
            }
            (Phase::Challenge, Action::Reveal { turn }) if (active || host) && now(turn, state.draws) => resolve(state),
            (Phase::Reveal, Action::Next { turn }) if (active || host) && now(turn, state.draws) => {
                if !state.winners.is_empty() {
                    state.phase = Phase::Over;
                } else {
                    state.active = (state.active + 1) % state.order.len();
                    begin_turn(state);
                }
            }
            (Phase::Over, Action::Rematch) => {
                state.phase = Phase::Setup;
                state.outcome = None;
                state.cur = None;
                state.winners.clear();
                state.lines = state.order.iter().map(|p| (p.clone(), vec![])).collect();
                state.tokens = state.order.iter().map(|p| (p.clone(), START_TOKENS)).collect();
            }
            _ => return,
        }
        state.seq += 1;
    }

    const BOTS: bool = true;

    /// A bot in the host seat starts the game. On its turn a bot slots the
    /// card where its own fuzzy memory of the year says (the true year give
    /// or take a few years; how many depends on the bot) and names that
    /// year. On others' turns it challenges when it is fairly sure the
    /// placement is wrong and fairly sure of a better gap, and passes
    /// otherwise. With the room's own cards it can't know the year and
    /// guesses from the years of the room's cards it has seen. It moves on
    /// after its own reveal. Bots never skip and never bring a list.
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        if !state.seated(pid) {
            return None;
        }
        let turn = Some(state.draws);
        match state.phase {
            Phase::Setup => (state.host() == pid).then_some(Action::Start),
            Phase::Place => {
                if state.active_pid() != pid {
                    return None;
                }
                let card = state.cur?;
                let (m, sd) = belief(state, pid, card);
                let years = state.years(pid);
                let slot = best_slot(&years, m, sd, &[]).0;
                let (lo, hi) = slot_range(&years, slot);
                let year = (m.round() as i64).clamp(lo as i64, hi as i64) as u16;
                Some(Action::Place { slot, year: Some(year), turn })
            }
            Phase::Challenge => {
                if !state.waiting().iter().any(|p| p == pid) {
                    return None;
                }
                let card = state.cur?;
                let (m, sd) = belief(state, pid, card);
                let years = state.years(state.active_pid());
                let placed = state.slot.unwrap_or(0);
                let p_placed = chance_in(&years, placed, m, sd);
                let mut taken: Vec<usize> = state.challenges.iter().map(|c| c.slot).collect();
                taken.push(placed);
                let (slot, p) = best_slot(&years, m, sd, &taken);
                if p_placed < 0.3 && p >= 0.5 {
                    Some(Action::Challenge { slot, turn })
                } else {
                    Some(Action::Pass { turn })
                }
            }
            Phase::Reveal => (state.active_pid() == pid).then_some(Action::Next { turn }),
            Phase::Over => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let pub_card = |c: Card| {
            let f = state.facts(c);
            PubCard { title: f.title.to_string(), artist: f.artist.to_string(), year: f.year, own: c.own }
        };
        let lines = state.order.iter().map(|p| (p.clone(), state.line(p).iter().map(|&c| pub_card(c)).collect())).collect();
        let card = state.cur.filter(|_| matches!(state.phase, Phase::Place | Phase::Challenge)).map(|c| {
            let f = state.facts(c);
            PubClue {
                title: (state.clue != Clue::Artist).then(|| f.title.to_string()),
                artist: (state.clue != Clue::Title).then(|| f.artist.to_string()),
                own: c.own,
            }
        });
        let reveal = state.outcome.as_ref().filter(|_| matches!(state.phase, Phase::Reveal | Phase::Over)).map(|o| PubReveal {
            card: pub_card(o.card),
            slot: o.slot,
            right: o.right,
            taker: o.taker.clone(),
            at: o.at,
            guess: o.guess,
            exact: o.exact,
        });
        let playing = !matches!(state.phase, Phase::Setup);
        let built = packs::pool(&state.packs).len();
        Public {
            phase: state.phase,
            order: state.order.clone(),
            host: state.host().to_string(),
            game: state.game,
            seq: state.seq,
            turn: state.draws,
            target: state.target,
            targets: TARGETS.to_vec(),
            clue: state.clue,
            active: playing.then(|| state.active_pid().to_string()),
            lines,
            tokens: state.tokens.clone(),
            card,
            slot: state.slot.filter(|_| matches!(state.phase, Phase::Challenge | Phase::Reveal)),
            challenges: if matches!(state.phase, Phase::Challenge | Phase::Reveal) { state.challenges.clone() } else { vec![] },
            passed: state.passed.clone(),
            waiting: state.waiting(),
            reveal,
            winners: if state.phase == Phase::Over || state.phase == Phase::Reveal { state.winners.clone() } else { vec![] },
            deck: state.deck.len(),
            start_tokens: START_TOKENS,
            max_tokens: MAX_TOKENS,
            packs: couchlink_content::infos(packs(), &state.packs, |p| p.songs.len()),
            list: ListInfo {
                mode: state.mode,
                size: match state.mode {
                    ListMode::Builtin => built,
                    ListMode::Mine => state.own.len(),
                    ListMode::Mix => built + state.own.len(),
                },
                custom: state.own.len(),
                by: state.list_by.clone(),
                skipped: state.skipped,
            },
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        if !state.seated(pid) {
            return Private { public, spectator: true, mine: None };
        }
        let host = state.host() == pid;
        let active = state.active_pid() == pid;
        let phase = state.phase;
        let waiting = state.waiting().iter().any(|p| p == pid);
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                is_host: host,
                my_turn: active && matches!(phase, Phase::Place | Phase::Challenge | Phase::Reveal),
                can_config: phase == Phase::Setup && host,
                can_start: phase == Phase::Setup && host,
                can_list: phase == Phase::Setup,
                can_place: phase == Phase::Place && active,
                can_skip: phase == Phase::Place && active && state.tok(pid) > 0,
                can_challenge: phase == Phase::Challenge && waiting,
                can_reveal: phase == Phase::Challenge && (active || host),
                can_next: phase == Phase::Reveal && (active || host),
            }),
        }
    }
}

// ------------------------------------------------------------------- bots

fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

fn unit(h: u64) -> f64 {
    ((h >> 11) as f64 + 0.5) / (1u64 << 53) as f64
}

/// A steady pseudo-random normal value for one bot and one card.
fn gauss(key: &str) -> f64 {
    let (u1, u2) = (unit(hash(key)), unit(hash(&format!("{key}#"))));
    ((-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()).clamp(-2.5, 2.5)
}

/// How far off a bot's memory of a song's year is, in years (one standard
/// deviation): its own, between 1.5 and 6.5.
pub fn bot_spread(pid: &str) -> f64 {
    1.5 + unit(hash(&format!("hitster/{pid}"))) * 5.0
}

/// What a bot believes a card's year is: a mean and a spread.
fn belief(state: &State, pid: &str, c: Card) -> (f64, f64) {
    let key = format!("{pid}/{}/{}/{}", state.game, c.own, c.id);
    if !c.own {
        let sd = bot_spread(pid);
        return (state.year(c) as f64 + gauss(&key) * sd, sd);
    }
    // The room's own cards: it can't know them, so it guesses from the
    // years of the room's cards it has seen, its own first.
    let mine: Vec<u16> = state.line(pid).iter().filter(|x| x.own).map(|&x| state.year(x)).collect();
    let table: Vec<u16> = state.lines.values().flatten().filter(|x| x.own).map(|&x| state.year(x)).collect();
    let all: Vec<u16> = state.years(pid);
    let pool = [mine, table, all].into_iter().find(|v| !v.is_empty()).unwrap_or_else(|| vec![1990]);
    let mean = pool.iter().map(|&y| y as f64).sum::<f64>() / pool.len() as f64;
    (mean + gauss(&key) * 5.0, 10.0)
}

fn phi(x: f64) -> f64 {
    // Abramowitz & Stegun 7.1.26, through erf.
    let z = x / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * z.abs());
    let y = 1.0 - (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736) * t + 0.254_829_592) * t * (-z * z).exp();
    let erf = if z >= 0.0 { y } else { -y };
    0.5 * (1.0 + erf)
}

/// The chance the year is in a gap, for a belief `(m, sd)`.
fn chance_in(years: &[u16], slot: usize, m: f64, sd: f64) -> f64 {
    let (lo, hi) = slot_range(years, slot);
    phi((hi as f64 + 0.5 - m) / sd) - phi((lo as f64 - 0.5 - m) / sd)
}

/// The likeliest gap that is not in `skip`, and its chance.
fn best_slot(years: &[u16], m: f64, sd: f64, skip: &[usize]) -> (usize, f64) {
    (0..=years.len())
        .filter(|s| !skip.contains(s))
        .map(|s| (s, chance_in(years, s, m, sd)))
        .fold((0, -1.0), |best, x| if x.1 > best.1 { x } else { best })
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubCard {
    pub title: String,
    pub artist: String,
    pub year: u16,
    pub own: bool,
}

/// The card being placed, without its year (and without the title or the
/// artist in the hard modes).
#[derive(Clone, Debug, Serialize)]
pub struct PubClue {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub own: bool,
}

/// Only present after the reveal.
#[derive(Clone, Debug, Serialize)]
pub struct PubReveal {
    pub card: PubCard,
    pub slot: usize,
    pub right: bool,
    pub taker: Option<String>,
    pub at: usize,
    pub guess: Option<u16>,
    pub exact: bool,
}

/// Which cards the game deals, without the cards.
#[derive(Clone, Debug, Serialize)]
pub struct ListInfo {
    pub mode: ListMode,
    pub size: usize,
    pub custom: usize,
    pub by: Option<String>,
    pub skipped: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    pub game: u32,
    pub seq: u32,
    /// Cards drawn this game; send it back with turn actions.
    pub turn: u32,
    pub target: usize,
    pub targets: Vec<usize>,
    pub clue: Clue,
    pub active: Option<String>,
    pub lines: BTreeMap<String, Vec<PubCard>>,
    pub tokens: BTreeMap<String, u32>,
    pub card: Option<PubClue>,
    /// The gap the active player picked, once picked.
    pub slot: Option<usize>,
    pub challenges: Vec<Challenge>,
    pub passed: Vec<String>,
    /// Who may still challenge.
    pub waiting: Vec<String>,
    pub reveal: Option<PubReveal>,
    pub winners: Vec<String>,
    /// Cards left to draw.
    pub deck: usize,
    pub start_tokens: u32,
    pub max_tokens: u32,
    /// The song packs (names and counts only), and which are on.
    pub packs: Vec<PackInfo>,
    pub list: ListInfo,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub is_host: bool,
    pub my_turn: bool,
    pub can_config: bool,
    pub can_start: bool,
    pub can_list: bool,
    pub can_place: bool,
    pub can_skip: bool,
    pub can_challenge: bool,
    pub can_reveal: bool,
    pub can_next: bool,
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

export_game!(Hitster);

#[cfg(test)]
mod tests;
