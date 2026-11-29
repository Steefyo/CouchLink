//! Punchline, a fill-in-the-blank party card game. A rotating judge reveals
//! a prompt card on the main screen; everyone else answers with cards from
//! their hand, in secret on their phone; the answers are shown anonymously
//! and the judge picks the funniest. Its author wins the prompt card as a
//! point. Cards come from the packs in content/punchline and, optionally,
//! from cards the players paste in themselves.

use std::collections::{BTreeMap, HashSet};

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub mod content;
pub use content::{blanks, pack, packs, parse_custom, Mode, Prompt, BLANK};

/// Answer cards in every hand.
pub const HAND: usize = 10;
/// The target scores a game can be played to.
pub const TARGETS: [u32; 3] = [5, 7, 10];
pub const DEFAULT_TARGET: u32 = 7;
/// A deck needs at least this many prompts…
pub const MIN_PROMPTS: usize = 5;
/// …and this many answers per player: a full hand each and a round of
/// answers, so hands can always be refilled.
pub const ANSWERS_PER_PLAYER: usize = 12;
/// A bot waits this many beats on the result before starting the next round.
pub const RESULT_BEATS: u32 = 3;

pub fn need_answers(players: usize) -> usize {
    ANSWERS_PER_PLAYER * players
}

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The host's phone picks packs and options; anyone may add own cards.
    Setup,
    /// Everyone but the judge is choosing answers.
    Submit,
    /// The answers are on the main screen; the judge is choosing.
    Judge,
    /// The winning answer is revealed.
    Result,
    Over,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum End {
    /// Someone reached the target score.
    Score,
    /// The prompt cards ran out.
    Cards,
}

/// One player's answer for the round.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Entry {
    pub pid: String,
    pub cards: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Redraw {
    pub pid: String,
    /// Counts every redraw, so the main screen can show each one once.
    pub n: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    /// Seats played from a phone at the start.
    pub humans: Vec<String>,
    /// The seat that picks packs and options and starts the game: the first
    /// person, or the first seat when every seat is a bot.
    pub chooser: String,
    /// Ids of the packs switched on, in display order.
    pub packs: Vec<String>,
    pub target: u32,
    /// House rule: spend a point to swap your whole hand.
    pub swap: bool,
    /// The room's own cards, kept across rematches. Never shown to anyone
    /// until they are played.
    pub custom_prompts: Vec<Prompt>,
    pub custom_answers: Vec<String>,
    pub mode: Mode,
    pub custom_by: Option<String>,
    pub skipped: u32,

    pub hands: BTreeMap<String, Vec<String>>,
    pub scores: BTreeMap<String, u32>,
    /// The prompt cards each player has won.
    pub won: BTreeMap<String, Vec<String>>,
    /// Draw piles (the top is the end) and used answers.
    pub prompt_deck: Vec<Prompt>,
    pub answer_deck: Vec<String>,
    pub discard: Vec<String>,
    pub prompt: Option<Prompt>,
    /// Index of the judge in `order`.
    pub judge: usize,
    /// Answers handed in this round, hidden until all are in.
    pub subs: BTreeMap<String, Vec<String>>,
    /// The answers in the order the main screen shows them.
    pub shown: Vec<Entry>,
    /// The winning entry in `shown`.
    pub pick: Option<usize>,
    /// Players who swapped their hand this round.
    pub swapped: Vec<String>,
    pub redraw: Option<Redraw>,
    /// Bot pacing: steps a bot has waited in this phase.
    pub beat: u32,
    pub round: u32,
    /// Bumped on every big moment: a new prompt, the reveal, the pick.
    pub seq: u32,
    /// Games played in this room (bumped by a rematch).
    pub game: u32,
    pub end: Option<End>,
    /// Seeds each bot judge's taste.
    pub taste: u64,
    pub rng: Rng,
}

impl State {
    pub fn n(&self) -> usize {
        self.order.len()
    }
    pub fn seated(&self, pid: &str) -> bool {
        self.order.iter().any(|p| p == pid)
    }
    pub fn judge_pid(&self) -> &str {
        &self.order[self.judge % self.n().max(1)]
    }
    pub fn next_judge(&self) -> &str {
        &self.order[(self.judge + 1) % self.n().max(1)]
    }
    pub fn score(&self, pid: &str) -> u32 {
        self.scores.get(pid).copied().unwrap_or(0)
    }
    /// The prompts and answers the current settings deal from, each card once.
    pub fn pool(&self) -> (Vec<Prompt>, Vec<String>) {
        let (mut prompts, mut answers) = (Vec::new(), Vec::new());
        let (mut sp, mut sa) = (HashSet::new(), HashSet::new());
        let mut add = |ps: &[Prompt], ans: &[String]| {
            for p in ps {
                if sp.insert(p.text.to_lowercase()) {
                    prompts.push(p.clone());
                }
            }
            for a in ans {
                if sa.insert(a.to_lowercase()) {
                    answers.push(a.clone());
                }
            }
        };
        if self.mode != Mode::Mine {
            for p in packs().iter().filter(|p| self.packs.contains(&p.id)) {
                add(&p.prompts, &p.answers);
            }
        }
        if self.mode != Mode::Builtin {
            add(&self.custom_prompts, &self.custom_answers);
        }
        (prompts, answers)
    }
    pub fn deck_ok(&self, prompts: usize, answers: usize) -> bool {
        prompts >= MIN_PROMPTS && answers >= need_answers(self.n())
    }
    pub fn can_start(&self) -> bool {
        let (p, a) = self.pool();
        self.n() >= 2 && self.deck_ok(p.len(), a.len())
    }
    /// The highest scorers.
    pub fn leaders(&self) -> Vec<String> {
        let top = self.order.iter().map(|p| self.score(p)).max().unwrap_or(0);
        self.order.iter().filter(|p| self.score(p) == top).cloned().collect()
    }
}

// ------------------------------------------------------------------ rules

fn draw_answer(s: &mut State) -> Option<String> {
    if s.answer_deck.is_empty() {
        s.answer_deck = std::mem::take(&mut s.discard);
        s.rng.shuffle(&mut s.answer_deck);
    }
    s.answer_deck.pop()
}

fn refill(s: &mut State) {
    for pid in s.order.clone() {
        while s.hands.get(&pid).map_or(0, |h| h.len()) < HAND {
            let Some(c) = draw_answer(s) else { break };
            s.hands.entry(pid.clone()).or_default().push(c);
        }
    }
}

/// Shuffles the decks, deals the hands and reveals the first prompt.
fn deal_game(s: &mut State) {
    let (mut prompts, mut answers) = s.pool();
    s.rng.shuffle(&mut prompts);
    s.rng.shuffle(&mut answers);
    s.prompt_deck = prompts;
    s.answer_deck = answers;
    s.discard.clear();
    s.hands = s.order.iter().map(|p| (p.clone(), vec![])).collect();
    s.scores = s.order.iter().map(|p| (p.clone(), 0)).collect();
    s.won = s.order.iter().map(|p| (p.clone(), vec![])).collect();
    refill(s);
    s.judge = s.rng.below(s.n().max(1));
    s.round = 0;
    s.end = None;
    s.redraw = None;
    next_round(s);
}

fn next_round(s: &mut State) {
    s.subs.clear();
    s.shown.clear();
    s.pick = None;
    s.swapped.clear();
    s.beat = 0;
    s.seq += 1;
    match s.prompt_deck.pop() {
        Some(p) => {
            s.prompt = Some(p);
            s.round += 1;
            s.phase = Phase::Submit;
        }
        None => finish(s, End::Cards),
    }
}

fn finish(s: &mut State, end: End) {
    s.phase = Phase::Over;
    s.end = Some(end);
    s.beat = 0;
}

/// Once every answer is in, they go on the main screen in a random order.
fn maybe_reveal(s: &mut State) {
    let judge = s.judge_pid().to_string();
    let players: Vec<String> = s.order.iter().filter(|p| **p != judge).cloned().collect();
    if !players.iter().all(|p| s.subs.contains_key(p)) {
        return;
    }
    let mut shown: Vec<Entry> = players.iter().map(|p| Entry { pid: p.clone(), cards: s.subs[p].clone() }).collect();
    s.rng.shuffle(&mut shown);
    s.shown = shown;
    s.phase = Phase::Judge;
    s.beat = 0;
    s.seq += 1;
}

fn choose(s: &mut State, entry: usize) {
    let winner = s.shown[entry].pid.clone();
    s.pick = Some(entry);
    *s.scores.entry(winner.clone()).or_default() += 1;
    if let Some(p) = &s.prompt {
        s.won.entry(winner.clone()).or_default().push(p.text.clone());
    }
    for e in &s.shown {
        s.discard.extend(e.cards.iter().cloned());
    }
    refill(s);
    s.beat = 0;
    s.seq += 1;
    if s.score(&winner) >= s.target {
        finish(s, End::Score);
    } else {
        s.phase = Phase::Result;
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Setup, host: the packs switched on (at least one).
    Packs { ids: Vec<String> },
    /// Setup, host: play to 5, 7 or 10 points.
    Target { n: u32 },
    /// Setup, host: the house rules.
    Rules { swap: bool },
    /// Setup, anyone: the room's own cards. `text` is the pasted list
    /// (ignored for Builtin, which forgets it). Mine needs a full deck,
    /// Mix at least one card.
    Custom {
        mode: Mode,
        #[serde(default)]
        text: String,
    },
    /// Setup, host.
    Start,
    /// Hand in answers: indices into your hand, in blank order.
    Submit { cards: Vec<usize> },
    /// House rule: spend a point for a new hand, once a round, before answering.
    Redraw,
    /// The judge picks the winning entry.
    Choose { entry: usize },
    /// A bot taking its time, so people can read the main screen.
    Wait,
    /// After the reveal: the next round.
    Next,
    Rematch,
    /// After a game: back to the setup.
    Regroup,
}

pub struct Punchline;

impl Game for Punchline {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let mut rng = Rng::new(seed);
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let humans: Vec<String> = players.iter().filter(|p| !p.bot).map(|p| p.pid.clone()).collect();
        let chooser = humans.first().or(order.first()).cloned().unwrap_or_default();
        let taste = rng.next_u64();
        State {
            phase: Phase::Setup,
            order,
            humans,
            chooser,
            packs: content::default_packs(),
            target: DEFAULT_TARGET,
            swap: false,
            custom_prompts: vec![],
            custom_answers: vec![],
            mode: Mode::Builtin,
            custom_by: None,
            skipped: 0,
            hands: BTreeMap::new(),
            scores: BTreeMap::new(),
            won: BTreeMap::new(),
            prompt_deck: vec![],
            answer_deck: vec![],
            discard: vec![],
            prompt: None,
            judge: 0,
            subs: BTreeMap::new(),
            shown: vec![],
            pick: None,
            swapped: vec![],
            redraw: None,
            beat: 0,
            round: 0,
            seq: 0,
            game: 1,
            end: None,
            taste,
            rng,
        }
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        if !s.seated(pid) || s.n() == 0 {
            return;
        }
        let host = s.chooser == pid;
        match (s.phase, a) {
            (Phase::Setup, Action::Packs { ids }) if host => {
                let on: Vec<String> = packs().iter().filter(|p| ids.contains(&p.id)).map(|p| p.id.clone()).collect();
                if !on.is_empty() {
                    s.packs = on;
                }
            }
            (Phase::Setup, Action::Target { n }) if host && TARGETS.contains(&n) => s.target = n,
            (Phase::Setup, Action::Rules { swap }) if host => s.swap = swap,
            (Phase::Setup, Action::Custom { mode, text }) => {
                let parsed = if mode == Mode::Builtin { content::Parsed::default() } else { parse_custom(&text) };
                let enough = match mode {
                    Mode::Builtin => true,
                    Mode::Mine => s.deck_ok(parsed.prompts.len(), parsed.answers.len()),
                    Mode::Mix => !parsed.prompts.is_empty() || !parsed.answers.is_empty(),
                };
                if !enough {
                    return;
                }
                s.custom_by = (mode != Mode::Builtin).then(|| pid.to_string());
                s.skipped = parsed.skipped.len() as u32;
                s.custom_prompts = parsed.prompts;
                s.custom_answers = parsed.answers;
                s.mode = mode;
            }
            (Phase::Setup, Action::Start) if host => {
                if s.can_start() {
                    deal_game(s);
                }
            }
            (Phase::Submit, Action::Submit { cards }) => {
                let pick = s.prompt.as_ref().map_or(1, |p| p.pick) as usize;
                if pid == s.judge_pid() || s.subs.contains_key(pid) || cards.len() != pick {
                    return;
                }
                let hand = s.hands.get(pid).cloned().unwrap_or_default();
                let distinct: HashSet<usize> = cards.iter().copied().collect();
                if distinct.len() != cards.len() || cards.iter().any(|&i| i >= hand.len()) {
                    return;
                }
                let chosen: Vec<String> = cards.iter().map(|&i| hand[i].clone()).collect();
                let rest: Vec<String> = hand.into_iter().enumerate().filter(|(i, _)| !distinct.contains(i)).map(|(_, c)| c).collect();
                s.hands.insert(pid.to_string(), rest);
                s.subs.insert(pid.to_string(), chosen);
                maybe_reveal(s);
            }
            (Phase::Submit, Action::Redraw) => {
                if !s.swap || s.score(pid) == 0 || s.subs.contains_key(pid) || s.swapped.iter().any(|p| p == pid) {
                    return;
                }
                let old = s.hands.insert(pid.to_string(), vec![]).unwrap_or_default();
                // Draw first, so the old hand is not dealt straight back.
                let mut fresh = Vec::new();
                while fresh.len() < HAND {
                    let Some(c) = draw_answer(s) else { break };
                    fresh.push(c);
                }
                s.discard.extend(old);
                s.hands.insert(pid.to_string(), fresh);
                refill(s);
                *s.scores.entry(pid.to_string()).or_default() -= 1;
                s.swapped.push(pid.to_string());
                let n = s.redraw.as_ref().map_or(0, |r| r.n) + 1;
                s.redraw = Some(Redraw { pid: pid.to_string(), n });
            }
            (Phase::Judge, Action::Choose { entry }) => {
                if pid == s.judge_pid() && entry < s.shown.len() {
                    choose(s, entry);
                }
            }
            (Phase::Judge, Action::Wait) if pid == s.judge_pid() => s.beat += 1,
            (Phase::Result, Action::Wait) if pid == s.next_judge() => s.beat += 1,
            (Phase::Result, Action::Next) => {
                s.judge = (s.judge + 1) % s.n();
                next_round(s);
            }
            (Phase::Over, Action::Rematch) => {
                s.game += 1;
                deal_game(s);
            }
            (Phase::Over, Action::Regroup) => {
                s.game += 1;
                s.phase = Phase::Setup;
                s.prompt = None;
                s.shown.clear();
                s.pick = None;
                s.end = None;
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Bots answer with the cards they rate best for the prompt (longer,
    /// more unusual phrases and shared words, with some randomness). A bot
    /// judge waits a few beats so people can read, then picks by a taste
    /// seeded per game and judge.
    fn bot(s: &mut State, pid: &str) -> Option<Action> {
        if !s.seated(pid) {
            return None;
        }
        match s.phase {
            Phase::Setup if pid == s.chooser => {
                if s.humans.is_empty() && s.target != TARGETS[0] {
                    // A table of bots plays a short game.
                    return Some(Action::Target { n: TARGETS[0] });
                }
                if !s.can_start() && s.mode != Mode::Builtin {
                    return Some(Action::Custom { mode: Mode::Builtin, text: String::new() });
                }
                s.can_start().then_some(Action::Start)
            }
            Phase::Submit => {
                if pid == s.judge_pid() || s.subs.contains_key(pid) {
                    return None;
                }
                if s.swap && s.score(pid) >= 2 && !s.swapped.iter().any(|p| p == pid) && s.rng.chance(0.1) {
                    return Some(Action::Redraw);
                }
                bot_answer(s, pid).map(|cards| Action::Submit { cards })
            }
            Phase::Judge if pid == s.judge_pid() => {
                let beats = 1 + (s.shown.len() as u32 * 2) / 3;
                if s.beat < beats {
                    return Some(Action::Wait);
                }
                Some(Action::Choose { entry: bot_judge(s, pid) })
            }
            Phase::Result if pid == s.next_judge() => Some(if s.beat < RESULT_BEATS { Action::Wait } else { Action::Next }),
            _ => None,
        }
    }

    fn public_view(s: &State) -> Public {
        let (pool_p, pool_a) = s.pool();
        let revealed = matches!(s.phase, Phase::Judge | Phase::Result) || (s.phase == Phase::Over && s.pick.is_some());
        let judge = (s.phase != Phase::Setup && s.n() > 0).then(|| s.judge_pid().to_string());
        let submitted: Vec<String> = if s.phase == Phase::Submit { s.order.iter().filter(|p| s.subs.contains_key(*p)).cloned().collect() } else { vec![] };
        let waiting: Vec<String> = if s.phase == Phase::Submit {
            s.order.iter().filter(|p| Some(p.as_str()) != judge.as_deref() && !s.subs.contains_key(*p)).cloned().collect()
        } else {
            vec![]
        };
        Public {
            phase: s.phase,
            order: s.order.clone(),
            chooser: s.chooser.clone(),
            judge,
            round: s.round,
            seq: s.seq,
            game: s.game,
            target: s.target,
            targets: TARGETS.to_vec(),
            swap: s.swap,
            packs: packs()
                .iter()
                .map(|p| PackInfo {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    description: p.description.clone(),
                    prompts: p.prompts.len(),
                    answers: p.answers.len(),
                    on: s.packs.contains(&p.id),
                })
                .collect(),
            custom: CustomInfo {
                mode: s.mode,
                prompts: s.custom_prompts.len(),
                answers: s.custom_answers.len(),
                by: s.custom_by.clone(),
                skipped: s.skipped,
            },
            deck: DeckInfo {
                prompts: pool_p.len(),
                answers: pool_a.len(),
                need_prompts: MIN_PROMPTS,
                need_answers: need_answers(s.n()),
                ok: s.deck_ok(pool_p.len(), pool_a.len()),
            },
            can_start: s.can_start(),
            prompt: if s.phase == Phase::Setup { None } else { s.prompt.clone() },
            submitted,
            waiting,
            answers: if revealed { s.shown.iter().map(|e| e.cards.clone()).collect() } else { vec![] },
            pick: if revealed { s.pick } else { None },
            winner: if revealed { s.pick.map(|i| s.shown[i].pid.clone()) } else { None },
            scores: s.scores.clone(),
            won: s.won.clone(),
            prompts_left: s.prompt_deck.len(),
            end: s.end,
            leaders: if s.phase == Phase::Over { s.leaders() } else { vec![] },
            redraw: s.redraw.clone(),
            hand_size: HAND,
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        if !s.seated(pid) {
            return Private { public, spectator: true, me: None };
        }
        let judge = s.phase != Phase::Setup && s.judge_pid() == pid;
        let in_play = s.phase != Phase::Setup;
        Private {
            public,
            spectator: false,
            me: Some(Me {
                me: pid.to_string(),
                hand: if in_play { s.hands.get(pid).cloned().unwrap_or_default() } else { vec![] },
                is_judge: judge,
                host: s.chooser == pid,
                mine: s.subs.get(pid).cloned(),
                my_entry: s.shown.iter().position(|e| e.pid == pid).filter(|_| matches!(s.phase, Phase::Judge | Phase::Result | Phase::Over)),
                can_redraw: s.phase == Phase::Submit
                    && s.swap
                    && s.score(pid) > 0
                    && !s.subs.contains_key(pid)
                    && !s.swapped.iter().any(|p| p == pid),
                need_custom: need_answers(s.n()),
            }),
        }
    }
}

// ------------------------------------------------------------------- bots

fn fnv(bytes: &[u8], mut h: u64) -> u64 {
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// Lower-cased words of five letters or more.
fn keywords(t: &str) -> Vec<String> {
    t.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 5).map(|w| w.to_lowercase()).collect()
}

/// How much a bot likes playing `card` on `prompt`: longer, more unusual
/// phrases and shared words score higher, plus some randomness.
fn card_score(rng: &mut Rng, card: &str, prompt: &[String]) -> f64 {
    let len = card.chars().count().min(45) as f64 / 45.0 * 2.0;
    let words = keywords(card);
    let rare = words.iter().filter(|w| w.chars().count() >= 7).count() as f64 * 0.4;
    let shared = words.iter().filter(|w| prompt.contains(w)).count() as f64 * 0.8;
    len + rare + shared + rng.f64() * 1.5
}

/// The hand indices a bot hands in, in blank order.
pub fn bot_answer(s: &mut State, pid: &str) -> Option<Vec<usize>> {
    let prompt = s.prompt.clone()?;
    let hand = s.hands.get(pid)?.clone();
    let pick = prompt.pick as usize;
    if hand.len() < pick {
        return None;
    }
    let kw = keywords(&prompt.text);
    let mut scored: Vec<(f64, usize)> = hand.iter().enumerate().map(|(i, c)| (card_score(&mut s.rng, c, &kw), i)).collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<usize> = scored.iter().take(pick).map(|x| x.1).collect();
    s.rng.shuffle(&mut out);
    Some(out)
}

/// The entry a bot judge picks: its own taste for each answer (fixed for
/// this game and judge), with a slight liking for longer answers.
pub fn bot_judge(s: &State, judge: &str) -> usize {
    let seed = fnv(judge.as_bytes(), s.taste ^ 0xcbf2_9ce4_8422_2325);
    let rate = |e: &Entry| {
        let h = fnv(e.cards.join("|").to_lowercase().as_bytes(), seed);
        let len = e.cards.iter().map(|c| c.chars().count()).sum::<usize>().min(60) as f64 / 60.0;
        (h % 10_000) as f64 / 10_000.0 * 3.0 + len * 0.8
    };
    (0..s.shown.len()).max_by(|&a, &b| rate(&s.shown[a]).total_cmp(&rate(&s.shown[b]))).unwrap_or(0)
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PackInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub prompts: usize,
    pub answers: usize,
    pub on: bool,
}

/// The room's own cards, as counts only.
#[derive(Clone, Debug, Serialize)]
pub struct CustomInfo {
    pub mode: Mode,
    pub prompts: usize,
    pub answers: usize,
    pub by: Option<String>,
    pub skipped: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeckInfo {
    pub prompts: usize,
    pub answers: usize,
    pub need_prompts: usize,
    pub need_answers: usize,
    pub ok: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub chooser: String,
    pub judge: Option<String>,
    pub round: u32,
    pub seq: u32,
    pub game: u32,
    pub target: u32,
    pub targets: Vec<u32>,
    pub swap: bool,
    pub packs: Vec<PackInfo>,
    pub custom: CustomInfo,
    pub deck: DeckInfo,
    pub can_start: bool,
    pub prompt: Option<Prompt>,
    /// Who has answered (not what), while answering.
    pub submitted: Vec<String>,
    pub waiting: Vec<String>,
    /// The anonymous answers, once all are in.
    pub answers: Vec<Vec<String>>,
    pub pick: Option<usize>,
    /// Whose answer won the round.
    pub winner: Option<String>,
    pub scores: BTreeMap<String, u32>,
    pub won: BTreeMap<String, Vec<String>>,
    pub prompts_left: usize,
    pub end: Option<End>,
    pub leaders: Vec<String>,
    pub redraw: Option<Redraw>,
    pub hand_size: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Me {
    pub me: String,
    pub hand: Vec<String>,
    pub is_judge: bool,
    pub host: bool,
    /// What you handed in this round.
    pub mine: Option<Vec<String>>,
    /// Where your answer sits among the anonymous ones.
    pub my_entry: Option<usize>,
    pub can_redraw: bool,
    /// Answers a "Mine only" list needs at this table.
    pub need_custom: usize,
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

export_game!(Punchline);

#[cfg(test)]
mod tests;
