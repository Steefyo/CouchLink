//! 30 Seconds, a team explaining game. Teams take turns: the team's
//! explainer (rotating within the team) rolls the die (0, 0, 1, 1, 2 or 2),
//! starts the clock and describes the five words on their phone without
//! saying them while the teammates guess out loud. The explainer taps each
//! word that was guessed. At time-up the words are revealed on the main
//! screen, the other teams may challenge a word ("said it!"), and the
//! team's pawn moves forward by the words guessed minus the die. The first
//! team to reach the finish wins.
//!
//! The rules never read a clock. Every device that shows the turn runs the
//! countdown locally from the moment the turn starts; the first seated phone
//! whose countdown runs out sends `timeup` for that turn (any later ones are
//! ignored). A bot explainer can't talk: its turn is simulated in quick
//! beats, with a guessed count drawn from its skill.

use std::collections::{BTreeMap, HashSet};

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub mod content;
pub use content::{pack, packs, parse_custom, Mode, Word};

/// Words on a card.
pub const CARD: usize = 5;
/// The faces of the die: that many words come off the score.
pub const DIE: [u8; 6] = [0, 0, 1, 1, 2, 2];
/// Track lengths (squares to the finish): short and long.
pub const TRACKS: [u32; 2] = [30, 40];
/// Seconds on the clock.
pub const TIMERS: [u32; 3] = [30, 45, 60];
pub const MIN_TEAMS: usize = 2;
pub const MAX_TEAMS: usize = 5;
pub const TEAM_NAMES: [&str; MAX_TEAMS] = ["Red", "Blue", "Green", "Yellow", "Purple"];
/// "Mine only" needs this many words: a dozen cards before any repeat.
pub const MIN_MINE: usize = 60;

/// Bot pacing, in bot steps. A bot explainer's turn is fast-forwarded: the
/// main screen runs the clock over `explain_beats` steps instead of seconds.
pub const EXPLAIN_BEATS: u32 = 9;
pub const DEMO_EXPLAIN_BEATS: u32 = 5;
/// Steps a bot explainer leaves the reveal up, so people can challenge.
pub const REVIEW_BEATS: u32 = 7;
pub const DEMO_REVIEW_BEATS: u32 = 1;

pub fn max_teams(players: usize) -> usize {
    (players / 2).clamp(MIN_TEAMS, MAX_TEAMS)
}

fn default_teams(players: usize) -> usize {
    ((players + 1) / 3).clamp(MIN_TEAMS, max_teams(players))
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Teams, packs and options; anyone may add their own words.
    Setup,
    /// The explainer rolls the die.
    Roll,
    /// The die is out; the explainer starts the clock.
    Ready,
    /// The clock runs; the explainer taps the words that were guessed.
    Explain,
    /// The words are revealed; other teams may challenge; the explainer moves the pawn.
    Review,
    Over,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Team {
    pub members: Vec<String>,
    /// Squares from the start (the finish is the track length).
    pub pos: u32,
    /// Turns this team has played; picks the next explainer.
    pub turns: u32,
}

impl Team {
    pub fn explainer(&self) -> Option<&String> {
        if self.members.is_empty() {
            None
        } else {
            Some(&self.members[self.turns as usize % self.members.len()])
        }
    }
}

/// An opponent's "said it / not fair" on a guessed word.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Flag {
    pub word: usize,
    pub by: String,
}

/// The last pawn move, for the main screen's animation.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Move {
    pub team: usize,
    pub from: u32,
    pub to: u32,
    pub guessed: u32,
    pub die: u8,
    pub score: u32,
    /// The turn it ended.
    pub turn: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    /// Seats played from a phone at the start.
    pub humans: Vec<String>,
    /// Picks the packs and options and starts: the first person, or the
    /// first seat when every seat is a bot.
    pub chooser: String,
    pub teams: Vec<Team>,
    pub packs: Vec<String>,
    pub track: u32,
    pub timer: u32,
    /// The room's own words, kept across rematches; never shown until dealt.
    pub custom: Vec<Word>,
    pub mode: Mode,
    pub custom_by: Option<String>,
    pub skipped: u32,
    /// Draw pile (the top is the end). Hidden.
    pub deck: Vec<Word>,
    pub turn_team: usize,
    pub starter: usize,
    /// Counts turns; `timeup` names the turn it is for.
    pub turn: u32,
    pub explainer: String,
    pub die: Option<u8>,
    pub rolls: u32,
    /// The card being explained. Hidden until the reveal.
    pub card: Vec<Word>,
    pub got: Vec<bool>,
    /// Guessed words taken back after a challenge.
    pub struck: Vec<bool>,
    pub flags: Vec<Flag>,
    /// Challenged words the explainer kept.
    pub kept: Vec<usize>,
    pub revealed: bool,
    pub last: Option<Move>,
    pub winner: Option<usize>,
    /// Bot pacing within a phase.
    pub beat: u32,
    /// The words a bot explainer will get across this turn. Hidden.
    pub bot_goal: Option<u8>,
    /// Each seat's skill as a bot explainer: the chance a word gets guessed.
    pub skill: BTreeMap<String, f64>,
    pub seq: u32,
    pub game: u32,
    pub rng: Rng,
}

impl State {
    pub fn n(&self) -> usize {
        self.order.len()
    }
    pub fn seated(&self, pid: &str) -> bool {
        self.order.iter().any(|p| p == pid)
    }
    pub fn team_of(&self, pid: &str) -> Option<usize> {
        self.teams.iter().position(|t| t.members.iter().any(|m| m == pid))
    }
    pub fn in_turn(&self) -> bool {
        matches!(self.phase, Phase::Roll | Phase::Ready | Phase::Explain | Phase::Review)
    }
    /// Words ticked and not taken back.
    pub fn guessed(&self) -> u32 {
        (0..self.got.len()).filter(|&i| self.got[i] && !self.struck.get(i).copied().unwrap_or(false)).count() as u32
    }
    pub fn score(&self) -> u32 {
        self.guessed().saturating_sub(self.die.unwrap_or(0) as u32)
    }
    pub fn all_bots(&self) -> bool {
        self.humans.is_empty()
    }
    pub fn explain_beats(&self) -> u32 {
        if self.all_bots() { DEMO_EXPLAIN_BEATS } else { EXPLAIN_BEATS }
    }
    pub fn review_beats(&self) -> u32 {
        if self.all_bots() { DEMO_REVIEW_BEATS } else { REVIEW_BEATS }
    }
    /// The words the current settings deal from, each once.
    pub fn pool(&self) -> Vec<Word> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut add = |words: &mut dyn Iterator<Item = Word>| {
            for w in words {
                if seen.insert(w.word.to_lowercase()) {
                    out.push(w);
                }
            }
        };
        if self.mode != Mode::Mine {
            for p in packs().iter().filter(|p| self.packs.contains(&p.id)) {
                add(&mut p.categories.iter().flat_map(|c| c.words.iter().map(|w| Word { word: w.clone(), cat: c.name.clone() })));
            }
        }
        if self.mode != Mode::Builtin {
            add(&mut self.custom.iter().cloned());
        }
        out
    }
    pub fn can_start(&self) -> bool {
        let everyone = self.order.iter().all(|p| self.team_of(p).is_some());
        self.teams.len() >= MIN_TEAMS && everyone && self.teams.iter().all(|t| t.members.len() >= 2) && self.pool().len() >= CARD
    }
}

// ------------------------------------------------------------------ rules

/// Deals everyone into `count` teams, as evenly as possible, in random order.
fn shuffle_teams(s: &mut State, count: usize) {
    let mut pids = s.order.clone();
    s.rng.shuffle(&mut pids);
    s.teams = (0..count).map(|_| Team::default()).collect();
    for (i, p) in pids.into_iter().enumerate() {
        s.teams[i % count].members.push(p);
    }
}

/// Changes the number of teams, keeping people where they are when possible:
/// members of a team that goes away join the smallest teams left.
fn set_team_count(s: &mut State, count: usize) {
    while s.teams.len() < count {
        s.teams.push(Team::default());
        // Fill the new team from the biggest ones.
        for _ in 0..2 {
            let big = (0..s.teams.len()).max_by_key(|&i| (s.teams[i].members.len(), std::cmp::Reverse(i))).unwrap();
            if s.teams[big].members.len() > 2 {
                let p = s.teams[big].members.pop().unwrap();
                s.teams.last_mut().unwrap().members.push(p);
            }
        }
    }
    while s.teams.len() > count {
        let gone = s.teams.pop().unwrap();
        for p in gone.members {
            let small = (0..s.teams.len()).min_by_key(|&i| (s.teams[i].members.len(), i)).unwrap();
            s.teams[small].members.push(p);
        }
    }
}

/// Five words from the deck. When fewer than five are left, every word not
/// still in the deck is shuffled in underneath, so no word comes back until
/// the whole pool has been dealt.
fn draw_card(s: &mut State) -> Vec<Word> {
    if s.deck.len() < CARD {
        let left: HashSet<String> = s.deck.iter().map(|w| w.word.to_lowercase()).collect();
        let mut fresh: Vec<Word> = s.pool().into_iter().filter(|w| !left.contains(&w.word.to_lowercase())).collect();
        s.rng.shuffle(&mut fresh);
        fresh.extend(std::mem::take(&mut s.deck));
        s.deck = fresh;
    }
    let n = CARD.min(s.deck.len());
    let at = s.deck.len() - n;
    s.deck.split_off(at)
}

fn begin_turn(s: &mut State) {
    let team = &s.teams[s.turn_team];
    s.explainer = team.explainer().cloned().unwrap_or_default();
    s.turn += 1;
    s.die = None;
    s.card = draw_card(s);
    s.got = vec![false; s.card.len()];
    s.struck = vec![false; s.card.len()];
    s.flags.clear();
    s.kept.clear();
    s.revealed = false;
    s.beat = 0;
    s.bot_goal = None;
    s.phase = Phase::Roll;
    s.seq += 1;
}

fn begin_game(s: &mut State, fresh_deck: bool) {
    if fresh_deck {
        s.deck = s.pool();
        s.rng.shuffle(&mut s.deck);
    }
    for t in s.teams.iter_mut() {
        t.pos = 0;
    }
    s.winner = None;
    s.last = None;
    s.turn_team = s.starter % s.teams.len().max(1);
    begin_turn(s);
}

fn end_explain(s: &mut State) {
    s.phase = Phase::Review;
    s.revealed = true;
    s.beat = 0;
    s.seq += 1;
}

fn finish_turn(s: &mut State) {
    let (guessed, score) = (s.guessed(), s.score());
    let track = s.track;
    let t = s.turn_team;
    let team = &mut s.teams[t];
    let from = team.pos;
    team.pos = (team.pos + score).min(track);
    team.turns += 1;
    let to = team.pos;
    s.last = Some(Move { team: t, from, to, guessed, die: s.die.unwrap_or(0), score, turn: s.turn });
    s.flags.clear();
    if to >= track {
        s.winner = Some(t);
        s.phase = Phase::Over;
        s.beat = 0;
        s.seq += 1;
    } else {
        s.turn_team = (t + 1) % s.teams.len();
        begin_turn(s);
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Setup, host: the number of teams.
    Teams { n: usize },
    /// Setup, host: deal everyone into random teams.
    Shuffle,
    /// Setup, anyone: move to a team.
    Join { team: usize },
    /// Setup, host: the packs switched on (at least one).
    Packs { ids: Vec<String> },
    /// Setup, host: the track length (30 or 40).
    Track { n: u32 },
    /// Setup, host: seconds on the clock.
    Timer { secs: u32 },
    /// Setup, anyone: the room's own words. Mine needs MIN_MINE, Mix one.
    Custom {
        mode: Mode,
        #[serde(default)]
        text: String,
    },
    /// Setup, host: start the game.
    Start,
    /// The explainer rolls the die.
    Roll,
    /// The explainer starts the clock.
    Go,
    /// The explainer ticks (or unticks) a guessed word.
    Got { i: usize },
    /// Any seated phone: the clock of turn `turn` ran out.
    Timeup { turn: u32 },
    /// Review, another team: "said it / not fair" on a guessed word.
    Flag { i: usize },
    /// Review, the explainer: the challenge stands, the word doesn't count.
    Accept { i: usize },
    /// Review, the explainer: the word counts.
    Dismiss { i: usize },
    /// Review, the explainer: move the pawn; the next team's turn.
    Done,
    /// A bot taking its time. Phones never send it.
    Wait,
    Rematch,
    /// After a game: back to the setup.
    Regroup,
}

pub struct ThirtySeconds;

impl Game for ThirtySeconds {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let mut rng = Rng::new(seed);
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let humans: Vec<String> = players.iter().filter(|p| !p.bot).map(|p| p.pid.clone()).collect();
        let chooser = humans.first().or(order.first()).cloned().unwrap_or_default();
        // Bots explain about three words in five.
        let skill = order.iter().map(|p| (p.clone(), 0.5 + rng.f64() * 0.22)).collect();
        let starter = rng.below(default_teams(order.len()));
        let mut s = State {
            phase: Phase::Setup,
            order,
            humans,
            chooser,
            teams: vec![],
            packs: content::default_packs(),
            track: TRACKS[0],
            timer: TIMERS[0],
            custom: vec![],
            mode: Mode::Builtin,
            custom_by: None,
            skipped: 0,
            deck: vec![],
            turn_team: 0,
            starter,
            turn: 0,
            explainer: String::new(),
            die: None,
            rolls: 0,
            card: vec![],
            got: vec![],
            struck: vec![],
            flags: vec![],
            kept: vec![],
            revealed: false,
            last: None,
            winner: None,
            beat: 0,
            bot_goal: None,
            skill,
            seq: 0,
            game: 1,
            rng,
        };
        let count = default_teams(s.n());
        shuffle_teams(&mut s, count);
        s
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        if !s.seated(pid) {
            return;
        }
        let host = s.chooser == pid;
        let explainer = s.in_turn() && s.explainer == pid;
        match (s.phase, a) {
            (Phase::Setup, Action::Teams { n }) if host => {
                if (MIN_TEAMS..=max_teams(s.n())).contains(&n) && n != s.teams.len() {
                    set_team_count(s, n);
                }
            }
            (Phase::Setup, Action::Shuffle) if host => {
                let n = s.teams.len().max(MIN_TEAMS);
                shuffle_teams(s, n);
            }
            (Phase::Setup, Action::Join { team }) => {
                if team >= s.teams.len() || s.team_of(pid) == Some(team) {
                    return;
                }
                for t in s.teams.iter_mut() {
                    t.members.retain(|m| m != pid);
                }
                s.teams[team].members.push(pid.to_string());
            }
            (Phase::Setup, Action::Packs { ids }) if host => {
                let on: Vec<String> = packs().iter().filter(|p| ids.contains(&p.id)).map(|p| p.id.clone()).collect();
                if !on.is_empty() {
                    s.packs = on;
                }
            }
            (Phase::Setup, Action::Track { n }) if host && TRACKS.contains(&n) => s.track = n,
            (Phase::Setup, Action::Timer { secs }) if host && TIMERS.contains(&secs) => s.timer = secs,
            (Phase::Setup, Action::Custom { mode, text }) => {
                let parsed = if mode == Mode::Builtin { content::Parsed::default() } else { parse_custom(&text) };
                let enough = match mode {
                    Mode::Builtin => true,
                    Mode::Mine => parsed.words.len() >= MIN_MINE,
                    Mode::Mix => !parsed.words.is_empty(),
                };
                if !enough {
                    return;
                }
                s.custom_by = (mode != Mode::Builtin).then(|| pid.to_string());
                s.skipped = parsed.skipped.len() as u32;
                s.custom = parsed.words;
                s.mode = mode;
            }
            (Phase::Setup, Action::Start) if host && s.can_start() => {
                s.starter = s.starter % s.teams.len();
                begin_game(s, true);
            }
            (Phase::Roll, Action::Roll) if explainer => {
                let face = DIE[s.rng.below(DIE.len())];
                s.die = Some(face);
                s.rolls += 1;
                s.phase = Phase::Ready;
                s.beat = 0;
                s.seq += 1;
            }
            (Phase::Ready, Action::Go) if explainer => {
                s.phase = Phase::Explain;
                s.beat = 0;
                s.seq += 1;
            }
            (Phase::Explain, Action::Got { i }) if explainer && i < s.got.len() => {
                s.got[i] = !s.got[i];
                s.beat += 1;
                if s.got.iter().all(|&g| g) {
                    end_explain(s);
                }
            }
            (Phase::Explain, Action::Timeup { turn }) if turn == s.turn => end_explain(s),
            (Phase::Review, Action::Flag { i }) => {
                let theirs = s.team_of(pid).is_some_and(|t| t != s.turn_team);
                let open = i < s.got.len() && s.got[i] && !s.struck[i] && !s.kept.contains(&i) && !s.flags.iter().any(|f| f.word == i);
                if theirs && open {
                    s.flags.push(Flag { word: i, by: pid.to_string() });
                    s.seq += 1;
                }
            }
            (Phase::Review, Action::Accept { i }) if explainer => {
                if let Some(k) = s.flags.iter().position(|f| f.word == i) {
                    s.flags.remove(k);
                    s.struck[i] = true;
                    s.seq += 1;
                }
            }
            (Phase::Review, Action::Dismiss { i }) if explainer => {
                if let Some(k) = s.flags.iter().position(|f| f.word == i) {
                    s.flags.remove(k);
                    s.kept.push(i);
                    s.seq += 1;
                }
            }
            (Phase::Review, Action::Done) if explainer => finish_turn(s),
            (Phase::Roll | Phase::Ready | Phase::Explain | Phase::Review, Action::Wait) if explainer => s.beat += 1,
            (Phase::Over, Action::Rematch) => {
                s.game += 1;
                s.starter = (s.starter + 1) % s.teams.len();
                begin_game(s, false);
            }
            (Phase::Over, Action::Regroup) => {
                s.game += 1;
                s.phase = Phase::Setup;
                s.winner = None;
                s.last = None;
                s.card.clear();
                s.got.clear();
                s.struck.clear();
                s.revealed = false;
                s.die = None;
                s.explainer.clear();
                for t in s.teams.iter_mut() {
                    t.pos = 0;
                }
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// A bot explainer rolls, starts and "explains" in quick beats: it gets
    /// a number of words across drawn from its skill (about three in five),
    /// ticking them one by one, then its clock runs out. It leaves the reveal
    /// up for a few beats, accepts any challenge, and moves on. Bots don't
    /// challenge (they can't hear), and bot teammates of a human explainer
    /// leave the ticking to that human.
    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        if !s.seated(pid) {
            return None;
        }
        match s.phase {
            Phase::Setup if pid == s.chooser => {
                if s.all_bots() && s.track != TRACKS[0] {
                    return Some(Action::Track { n: TRACKS[0] });
                }
                if s.pool().len() < CARD && s.mode != Mode::Builtin {
                    return Some(Action::Custom { mode: Mode::Builtin, text: String::new() });
                }
                if !s.can_start() {
                    // Only the bots' own table gets reshuffled: people pick their teams.
                    return s.all_bots().then_some(Action::Shuffle);
                }
                // The chooser is a bot only at a table of bots, or when its person left.
                Some(Action::Start)
            }
            _ if !s.in_turn() || s.explainer != pid => None,
            Phase::Roll => Some(Action::Roll),
            Phase::Ready => Some(if s.beat < 1 && !s.all_bots() { Action::Wait } else { Action::Go }),
            Phase::Explain => {
                let goal = match s.bot_goal {
                    Some(g) => g,
                    None => {
                        let p = s.skill.get(pid).copied().unwrap_or(0.6);
                        let g = (0..s.card.len()).filter(|_| s.rng.chance(p)).count() as u8;
                        s.bot_goal = Some(g);
                        g
                    }
                } as u32;
                let beats = s.explain_beats();
                let have = s.got.iter().filter(|&&g| g).count() as u32;
                if have < goal && s.beat >= ((have + 1) * beats) / (goal + 1) {
                    let i = s.got.iter().position(|&g| !g)?;
                    return Some(Action::Got { i });
                }
                if s.beat + 1 >= beats && have >= goal {
                    return Some(Action::Timeup { turn: s.turn });
                }
                Some(Action::Wait)
            }
            Phase::Review => {
                if let Some(f) = s.flags.first() {
                    return Some(Action::Accept { i: f.word });
                }
                Some(if s.beat < s.review_beats() { Action::Wait } else { Action::Done })
            }
            _ => None,
        }
    }

    fn public_view(s: &State) -> Public {
        let in_turn = s.in_turn();
        let show = s.revealed && (s.phase == Phase::Review || s.phase == Phase::Over);
        let card = show.then(|| {
            (0..s.card.len())
                .map(|i| Shown {
                    word: s.card[i].word.clone(),
                    cat: s.card[i].cat.clone(),
                    got: s.got[i],
                    struck: s.struck[i],
                    kept: s.kept.contains(&i),
                    flag: s.flags.iter().find(|f| f.word == i).map(|f| f.by.clone()),
                })
                .collect()
        });
        Public {
            phase: s.phase,
            order: s.order.clone(),
            chooser: s.chooser.clone(),
            seq: s.seq,
            game: s.game,
            turn: s.turn,
            teams: s
                .teams
                .iter()
                .enumerate()
                .map(|(i, t)| TeamView {
                    name: TEAM_NAMES[i % MAX_TEAMS].to_string(),
                    members: t.members.clone(),
                    pos: t.pos,
                    next: t.explainer().cloned(),
                })
                .collect(),
            max_teams: max_teams(s.n()),
            min_teams: MIN_TEAMS,
            track: s.track,
            tracks: TRACKS.to_vec(),
            timer: s.timer,
            timers: TIMERS.to_vec(),
            packs: packs()
                .iter()
                .map(|p| PackInfo { id: p.id.clone(), name: p.name.clone(), description: p.description.clone(), lang: p.lang.clone(), words: p.size(), on: s.packs.contains(&p.id) })
                .collect(),
            custom: CustomInfo { mode: s.mode, words: s.custom.len(), by: s.custom_by.clone(), skipped: s.skipped },
            pool: s.pool().len(),
            need_mine: MIN_MINE,
            can_start: s.can_start(),
            turn_team: (in_turn || s.phase == Phase::Over).then_some(s.turn_team),
            explainer: in_turn.then(|| s.explainer.clone()),
            die: s.die,
            rolls: s.rolls,
            ticked: s.got.iter().filter(|&&g| g).count() as u32,
            guessed: s.guessed(),
            score: s.score(),
            card,
            flags: s.flags.len(),
            beat: s.beat,
            explain_beats: s.explain_beats(),
            last: s.last.clone(),
            winner: s.winner,
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        if !s.seated(pid) {
            return Private { public, spectator: true, me: None };
        }
        let team = s.team_of(pid);
        let explainer = s.in_turn() && s.explainer == pid;
        let card = (explainer && s.phase == Phase::Explain)
            .then(|| (0..s.card.len()).map(|i| Mine { word: s.card[i].word.clone(), cat: s.card[i].cat.clone(), got: s.got[i] }).collect());
        let can_flag = if s.phase == Phase::Review && team.is_some_and(|t| t != s.turn_team) {
            (0..s.got.len()).filter(|&i| s.got[i] && !s.struck[i] && !s.kept.contains(&i) && !s.flags.iter().any(|f| f.word == i)).collect()
        } else {
            vec![]
        };
        Private {
            public,
            spectator: false,
            me: Some(Me {
                me: pid.to_string(),
                team,
                host: s.chooser == pid,
                explaining: explainer,
                mate: s.in_turn() && !explainer && team == Some(s.turn_team),
                my_card: card,
                can_flag,
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct TeamView {
    pub name: String,
    pub members: Vec<String>,
    pub pos: u32,
    /// Who explains on this team's next turn.
    pub next: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PackInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub lang: String,
    pub words: usize,
    pub on: bool,
}

/// The room's own words, as a count only.
#[derive(Clone, Debug, Serialize)]
pub struct CustomInfo {
    pub mode: Mode,
    pub words: usize,
    pub by: Option<String>,
    pub skipped: u32,
}

/// A word on the revealed card.
#[derive(Clone, Debug, Serialize)]
pub struct Shown {
    pub word: String,
    pub cat: String,
    pub got: bool,
    pub struck: bool,
    pub kept: bool,
    /// Who challenged it, while the challenge is open.
    pub flag: Option<String>,
}

/// A word on the explainer's own card.
#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub word: String,
    pub cat: String,
    pub got: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub chooser: String,
    pub seq: u32,
    pub game: u32,
    pub turn: u32,
    pub teams: Vec<TeamView>,
    pub max_teams: usize,
    pub min_teams: usize,
    pub track: u32,
    pub tracks: Vec<u32>,
    pub timer: u32,
    pub timers: Vec<u32>,
    pub packs: Vec<PackInfo>,
    pub custom: CustomInfo,
    /// Words the current settings deal from.
    pub pool: usize,
    pub need_mine: usize,
    pub can_start: bool,
    pub turn_team: Option<usize>,
    pub explainer: Option<String>,
    pub die: Option<u8>,
    /// Counts rolls, so screens tumble the die once per roll.
    pub rolls: u32,
    /// Words ticked so far (never which).
    pub ticked: u32,
    /// Ticked and not taken back after a challenge.
    pub guessed: u32,
    /// Guessed minus the die.
    pub score: u32,
    /// The card, once revealed.
    pub card: Option<Vec<Shown>>,
    /// Open challenges.
    pub flags: usize,
    pub beat: u32,
    /// Beats a bot explainer's fast-forwarded clock runs for.
    pub explain_beats: u32,
    pub last: Option<Move>,
    pub winner: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Me {
    pub me: String,
    pub team: Option<usize>,
    pub host: bool,
    /// Explaining this turn.
    pub explaining: bool,
    /// On the team that is guessing.
    pub mate: bool,
    /// The card, for the explainer while the clock runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub my_card: Option<Vec<Mine>>,
    /// Words this player may challenge.
    pub can_flag: Vec<usize>,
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

export_game!(ThirtySeconds);

#[cfg(test)]
mod tests;
