//! Werewolf. The main screen is the narrator: it shows the village circle, who has
//! died and their role, the narration and the vote tally. Each phone holds
//! one secret role and the night action, and casts the day vote.
//!
//! Role mix: 5–6 players get 1 werewolf, 7–8 get 2; always one Seer and one
//! Doctor; everyone else is a Villager.
//!
//! Night: every living player picks a name on their phone (villagers too, so
//! nobody can tell roles by who is tapping). Werewolves must all pick the
//! same victim and see each other's picks; the Seer learns whether the
//! player they look at is a werewolf; the Doctor protects one player, never
//! the same one two nights running. The night ends when every living player
//! has picked and the wolves agree.
//!
//! Day: the main screen reveals the victim (or that the Doctor saved someone). Every
//! living player votes to eliminate someone or skips. The vote closes when
//! all living players have voted, or when the host seat ends it. The name
//! with the most votes is eliminated; a tie, or Skip on top, eliminates
//! nobody.
//!
//! Village wins when every werewolf is dead; the werewolves win when they
//! equal or outnumber the rest.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Wolf,
    Seer,
    Doctor,
    Villager,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Team {
    Village,
    Wolves,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Everyone peeks at their role and taps "Got it".
    Roles,
    Night,
    Day,
    Over,
}

/// The roles dealt for `n` players.
pub fn role_mix(n: usize) -> Vec<Role> {
    let wolves = if n >= 7 { 2 } else { 1 };
    let mut v = vec![Role::Wolf; wolves.min(n)];
    if v.len() < n {
        v.push(Role::Seer);
    }
    if v.len() < n {
        v.push(Role::Doctor);
    }
    while v.len() < n {
        v.push(Role::Villager);
    }
    v
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    pub role: Role,
    pub alive: bool,
    /// Has tapped "Got it" on the role screen.
    pub ready: bool,
    /// Bumped when this player dies, so their phone vibrates.
    pub buzz: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct WolfPick {
    pub target: String,
    /// When it was picked, so bots can follow the newest pick.
    pub at: u32,
}

/// What the Seer learned.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Peek {
    pub night: u32,
    pub target: String,
    pub wolf: bool,
}

/// How a night ended. Public.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Dawn {
    pub seq: u32,
    pub night: u32,
    pub victim: Option<String>,
    pub role: Option<Role>,
    /// The wolves' victim was protected by the Doctor.
    pub saved: bool,
}

/// How a day vote ended. Public, including every ballot.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Verdict {
    pub seq: u32,
    pub day: u32,
    /// voter -> target (None = skip)
    pub ballots: BTreeMap<String, Option<String>>,
    pub out: Option<String>,
    pub role: Option<Role>,
    pub tie: bool,
    /// The host ended the vote before everyone had voted.
    pub forced: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    /// The first seated human: may end a stalled vote.
    pub host: String,
    pub seats: BTreeMap<String, Seat>,
    /// Night n is followed by day n.
    pub round: u32,
    pub wolf_picks: BTreeMap<String, WolfPick>,
    /// Tonight's picks of everyone who is not a werewolf.
    pub night_picks: BTreeMap<String, String>,
    /// Whom the Doctor protected last night.
    pub doctor_last: Option<String>,
    pub peeks: Vec<Peek>,
    pub votes: BTreeMap<String, Option<String>>,
    pub dawns: Vec<Dawn>,
    pub verdicts: Vec<Verdict>,
    pub seq: u32,
    pub stamp: u32,
    pub winner: Option<Team>,
    pub game: u32,
    pub rng: Rng,
}

impl State {
    fn alive(&self, pid: &str) -> bool {
        self.seats.get(pid).is_some_and(|s| s.alive)
    }
    fn role(&self, pid: &str) -> Option<Role> {
        self.seats.get(pid).map(|s| s.role)
    }
    fn living(&self) -> Vec<String> {
        self.order.iter().filter(|p| self.alive(p)).cloned().collect()
    }
    fn living_wolves(&self) -> Vec<String> {
        self.order.iter().filter(|p| self.alive(p) && self.role(p) == Some(Role::Wolf)).cloned().collect()
    }

    /// Legal night targets for `pid`.
    pub fn night_targets(&self, pid: &str) -> Vec<String> {
        if self.phase != Phase::Night || !self.alive(pid) {
            return vec![];
        }
        let role = self.role(pid).unwrap();
        self.living()
            .into_iter()
            .filter(|t| match role {
                Role::Wolf => self.role(t) != Some(Role::Wolf),
                Role::Doctor => self.doctor_last.as_deref() != Some(t.as_str()),
                Role::Seer | Role::Villager => t != pid,
            })
            .collect()
    }

    pub fn vote_targets(&self, pid: &str) -> Vec<String> {
        if self.phase != Phase::Day || !self.alive(pid) {
            return vec![];
        }
        self.living().into_iter().filter(|t| t != pid).collect()
    }

    fn has_acted(&self, pid: &str) -> bool {
        if self.role(pid) == Some(Role::Wolf) {
            self.wolf_picks.contains_key(pid)
        } else {
            self.night_picks.contains_key(pid)
        }
    }

    /// The victim all living wolves agree on, if they do.
    pub fn wolf_consensus(&self) -> Option<String> {
        let wolves = self.living_wolves();
        let first = self.wolf_picks.get(wolves.first()?)?.target.clone();
        wolves.iter().all(|w| self.wolf_picks.get(w).is_some_and(|p| p.target == first)).then_some(first)
    }

    fn winner_now(&self) -> Option<Team> {
        let wolves = self.living_wolves().len();
        let others = self.living().len() - wolves;
        if wolves == 0 {
            Some(Team::Village)
        } else if wolves >= others {
            Some(Team::Wolves)
        } else {
            None
        }
    }

    fn kill(&mut self, pid: &str) {
        if let Some(s) = self.seats.get_mut(pid) {
            s.alive = false;
            s.buzz += 1;
        }
    }

    /// Ends the game if a side has won; returns whether it did.
    fn check_win(&mut self) -> bool {
        if let Some(w) = self.winner_now() {
            self.winner = Some(w);
            self.phase = Phase::Over;
            true
        } else {
            false
        }
    }

    fn start_night(&mut self) {
        self.phase = Phase::Night;
        self.wolf_picks.clear();
        self.night_picks.clear();
    }

    fn try_resolve_night(&mut self) {
        if self.phase != Phase::Night {
            return;
        }
        let living = self.living();
        if !living.iter().all(|p| self.has_acted(p)) {
            return;
        }
        let Some(target) = self.wolf_consensus() else { return };
        let doctor = living.iter().find(|p| self.role(p) == Some(Role::Doctor)).cloned();
        let protected = doctor.and_then(|d| self.night_picks.get(&d).cloned());
        let saved = protected.as_deref() == Some(target.as_str());
        self.doctor_last = protected;
        let (victim, role) = if saved {
            (None, None)
        } else {
            self.kill(&target);
            (Some(target.clone()), self.role(&target))
        };
        self.seq += 1;
        self.dawns.push(Dawn { seq: self.seq, night: self.round, victim, role, saved });
        self.wolf_picks.clear();
        self.night_picks.clear();
        if !self.check_win() {
            self.phase = Phase::Day;
            self.votes.clear();
        }
    }

    /// Live tally: target (None = skip) -> votes.
    fn tally(&self) -> BTreeMap<Option<String>, usize> {
        let mut t = BTreeMap::new();
        for v in self.votes.values() {
            *t.entry(v.clone()).or_insert(0) += 1;
        }
        t
    }

    fn close_vote(&mut self, forced: bool) {
        let tally = self.tally();
        let max = tally.values().copied().max().unwrap_or(0);
        let leaders: Vec<&Option<String>> = tally.iter().filter(|(_, &n)| n == max && n > 0).map(|(k, _)| k).collect();
        let tie = leaders.len() > 1;
        let out = if leaders.len() == 1 { leaders[0].clone() } else { None };
        let role = out.as_deref().and_then(|p| self.role(p));
        if let Some(p) = &out {
            let p = p.clone();
            self.kill(&p);
        }
        self.seq += 1;
        self.verdicts.push(Verdict {
            seq: self.seq,
            day: self.round,
            ballots: std::mem::take(&mut self.votes),
            out,
            role,
            tie,
            forced,
        });
        if !self.check_win() {
            self.round += 1;
            self.start_night();
        }
    }

    fn deal(&mut self) {
        let mut roles = role_mix(self.order.len());
        self.rng.shuffle(&mut roles);
        self.seats = self
            .order
            .iter()
            .zip(roles)
            .map(|(p, role)| {
                let buzz = self.seats.get(p).map_or(0, |s| s.buzz);
                (p.clone(), Seat { role, alive: true, ready: false, buzz })
            })
            .collect();
        self.phase = Phase::Roles;
        self.round = 1;
        self.wolf_picks.clear();
        self.night_picks.clear();
        self.doctor_last = None;
        self.peeks.clear();
        self.votes.clear();
        self.dawns.clear();
        self.verdicts.clear();
        self.winner = None;
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Role seen, ready for the first night.
    Ready,
    /// The night tap: victim, inspection, protection or (villagers) a hunch.
    Pick { target: String },
    Vote { target: String },
    Skip,
    /// Host only: end the day vote now.
    Close,
    Rematch,
}

pub struct Werewolf;

impl Game for Werewolf {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let host = players.iter().find(|p| !p.bot).or(players.first()).map(|p| p.pid.clone()).unwrap_or_default();
        let mut s = State {
            phase: Phase::Roles,
            order,
            host,
            seats: BTreeMap::new(),
            round: 1,
            wolf_picks: BTreeMap::new(),
            night_picks: BTreeMap::new(),
            doctor_last: None,
            peeks: vec![],
            votes: BTreeMap::new(),
            dawns: vec![],
            verdicts: vec![],
            seq: 0,
            stamp: 0,
            winner: None,
            game: 1,
            rng: Rng::new(seed),
        };
        s.deal();
        s
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        if !state.seats.contains_key(pid) {
            return;
        }
        match (state.phase, a) {
            (Phase::Roles, Action::Ready) => {
                state.seats.get_mut(pid).unwrap().ready = true;
                if state.seats.values().all(|s| s.ready) {
                    state.start_night();
                }
            }
            (Phase::Night, Action::Pick { target }) => {
                if !state.night_targets(pid).contains(&target) {
                    return;
                }
                match state.role(pid).unwrap() {
                    Role::Wolf => {
                        if state.wolf_picks.get(pid).is_some_and(|p| p.target == target) {
                            return;
                        }
                        state.stamp += 1;
                        state.wolf_picks.insert(pid.into(), WolfPick { target, at: state.stamp });
                    }
                    role => {
                        if state.night_picks.contains_key(pid) {
                            return;
                        }
                        if role == Role::Seer {
                            let wolf = state.role(&target) == Some(Role::Wolf);
                            state.peeks.push(Peek { night: state.round, target: target.clone(), wolf });
                        }
                        state.night_picks.insert(pid.into(), target);
                    }
                }
                state.try_resolve_night();
            }
            (Phase::Day, Action::Vote { target }) => {
                if !state.vote_targets(pid).contains(&target) || state.votes.get(pid) == Some(&Some(target.clone())) {
                    return;
                }
                state.votes.insert(pid.into(), Some(target));
                if state.votes.len() == state.living().len() {
                    state.close_vote(false);
                }
            }
            (Phase::Day, Action::Skip) => {
                if !state.alive(pid) || state.votes.get(pid) == Some(&None) {
                    return;
                }
                state.votes.insert(pid.into(), None);
                if state.votes.len() == state.living().len() {
                    state.close_vote(false);
                }
            }
            (Phase::Day, Action::Close) => {
                if pid == state.host {
                    state.close_vote(true);
                }
            }
            (Phase::Over, Action::Rematch) => {
                state.game += 1;
                state.deal();
            }
            _ => {}
        }
    }

    const BOTS: bool = true;

    /// Plays its role with only what its seat may know (see `bot_*`).
    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        let seat = state.seats.get(pid)?;
        match state.phase {
            Phase::Roles => (!seat.ready).then_some(Action::Ready),
            Phase::Night if seat.alive => bot_night(state, pid),
            Phase::Day if seat.alive && !state.votes.contains_key(pid) => Some(bot_vote(state, pid)),
            _ => None,
        }
    }

    fn public_view(state: &State) -> Public {
        let over = state.phase == Phase::Over;
        let seats = state
            .order
            .iter()
            .map(|p| {
                let s = &state.seats[p];
                let seat = PubSeat {
                    alive: s.alive,
                    role: (!s.alive || over).then_some(s.role),
                    ready: s.ready,
                    voted: state.phase == Phase::Day && state.votes.contains_key(p),
                };
                (p.clone(), seat)
            })
            .collect();
        let mut tally = BTreeMap::new();
        let mut skips = 0;
        for (k, n) in state.tally() {
            match k {
                Some(t) => {
                    tally.insert(t, n);
                }
                None => skips = n,
            }
        }
        let living = state.living();
        let acted = if state.phase == Phase::Night { living.iter().filter(|p| state.has_acted(p)).count() } else { 0 };
        Public {
            phase: state.phase,
            order: state.order.clone(),
            host: state.host.clone(),
            round: state.round,
            seats,
            living: living.len(),
            acted_in: acted,
            votes_in: state.votes.len(),
            tally,
            skips,
            wolves: state.seats.values().filter(|s| s.role == Role::Wolf).count(),
            dawns: state.dawns.clone(),
            verdicts: state.verdicts.clone(),
            seq: state.seq,
            winner: state.winner,
            game: state.game,
        }
    }

    fn private_view(state: &State, pid: &str) -> Private {
        let public = Self::public_view(state);
        let Some(seat) = state.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let role = seat.role;
        let wolf = role == Role::Wolf;
        let pack: Vec<String> = if wolf {
            state.order.iter().filter(|p| *p != pid && state.role(p) == Some(Role::Wolf)).cloned().collect()
        } else {
            vec![]
        };
        let pack_picks = if wolf {
            state.wolf_picks.iter().map(|(k, v)| (k.clone(), v.target.clone())).collect()
        } else {
            BTreeMap::new()
        };
        let pick = if wolf { state.wolf_picks.get(pid).map(|p| p.target.clone()) } else { state.night_picks.get(pid).cloned() };
        // Ghosts (and everyone once the game ends) see every role.
        let ghost = (!seat.alive || state.phase == Phase::Over)
            .then(|| state.order.iter().map(|p| (p.clone(), state.seats[p].role)).collect());
        let acted = state.phase == Phase::Night && state.has_acted(pid);
        let vote = state.votes.get(pid);
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                role,
                alive: seat.alive,
                ready: seat.ready,
                pack,
                pack_picks,
                agreed: wolf && state.phase == Phase::Night && state.wolf_consensus().is_some(),
                pick,
                acted,
                targets: state.night_targets(pid),
                peeks: if role == Role::Seer { state.peeks.clone() } else { vec![] },
                doctor_last: if role == Role::Doctor { state.doctor_last.clone() } else { None },
                voted: vote.is_some(),
                vote: vote.cloned().flatten(),
                vote_targets: state.vote_targets(pid),
                can_close: state.phase == Phase::Day && pid == state.host,
                buzz: seat.buzz,
                ghost,
            }),
        }
    }
}

// ------------------------------------------------------------------- bots

fn pick_best(cands: &[String], rng: &mut Rng, score: impl Fn(&str) -> f64) -> Option<String> {
    let mut best: Option<(f64, &String)> = None;
    for c in cands {
        let s = score(c) + rng.f64();
        if best.map_or(true, |(b, _)| s > b) {
            best = Some((s, c));
        }
    }
    best.map(|(_, c)| c.clone())
}

/// Public suspicion of `pid`: voting for players later revealed as
/// non-wolves looks bad, voting for revealed wolves looks good.
fn suspicion(state: &State, pid: &str) -> f64 {
    let mut s = 0.0;
    for v in &state.verdicts {
        if let Some(Some(t)) = v.ballots.get(pid) {
            let revealed = state.seats.get(t).filter(|x| !x.alive).map(|x| x.role);
            match revealed {
                Some(Role::Wolf) => s -= 2.0,
                Some(_) => s += 2.0,
                None => {}
            }
        }
    }
    s
}

fn bot_night(state: &mut State, pid: &str) -> Option<Action> {
    let targets = state.night_targets(pid);
    if targets.is_empty() {
        return None;
    }
    let role = state.role(pid)?;
    if role != Role::Wolf {
        if state.night_picks.contains_key(pid) {
            return None;
        }
        let target = match role {
            Role::Seer => {
                let known: Vec<&String> = state.peeks.iter().map(|p| &p.target).collect();
                let unknown: Vec<String> = targets.iter().filter(|t| !known.contains(t)).cloned().collect();
                let pool = if unknown.is_empty() { targets.clone() } else { unknown };
                let st = state.clone();
                pick_best(&pool, &mut state.rng, |t| suspicion(&st, t) * 0.5)
            }
            Role::Doctor if targets.iter().any(|t| t == pid) && state.rng.chance(0.35) => Some(pid.to_string()),
            _ => state.rng.pick(&targets).cloned(),
        }?;
        return Some(Action::Pick { target });
    }
    // Wolves: follow the newest pick of the pack, or choose a victim.
    let mine = state.wolf_picks.get(pid).cloned();
    let newest = state
        .wolf_picks
        .iter()
        .filter(|(p, _)| p.as_str() != pid && state.alive(p))
        .max_by_key(|(_, w)| w.at)
        .map(|(_, w)| w.clone());
    match (mine, newest) {
        (None, Some(f)) => Some(Action::Pick { target: f.target }),
        (Some(m), Some(f)) if f.at > m.at && f.target != m.target => Some(Action::Pick { target: f.target }),
        (None, None) => {
            // Prefer whoever voted for a wolf: they may be the Seer.
            let wolves = state.living_wolves();
            let st = state.clone();
            let threat = |t: &str| {
                st.verdicts
                    .iter()
                    .filter(|v| v.ballots.get(t).is_some_and(|b| b.as_ref().is_some_and(|x| wolves.contains(x))))
                    .count() as f64
                    * 1.5
            };
            pick_best(&targets, &mut state.rng, threat).map(|target| Action::Pick { target })
        }
        _ => None,
    }
}

fn bot_vote(state: &mut State, pid: &str) -> Action {
    let targets = state.vote_targets(pid);
    let role = state.role(pid).unwrap_or(Role::Villager);
    let tally = state.tally();
    let on = |t: &str| *tally.get(&Some(t.to_string())).unwrap_or(&0) as f64;
    let st = state.clone();
    let choice = match role {
        Role::Wolf => {
            let pack: Vec<String> = st.living_wolves();
            let pool: Vec<String> = targets.iter().filter(|t| !pack.contains(t)).cloned().collect();
            if tally.is_empty() && state.rng.chance(0.15) {
                None
            } else {
                pick_best(&pool, &mut state.rng, |t| on(t) * 1.5)
            }
        }
        _ => {
            let found = if role == Role::Seer {
                st.peeks.iter().rev().find(|p| p.wolf && st.alive(&p.target)).map(|p| p.target.clone())
            } else {
                None
            };
            if found.is_some() {
                found
            } else {
                let cleared: Vec<String> =
                    if role == Role::Seer { st.peeks.iter().filter(|p| !p.wolf).map(|p| p.target.clone()).collect() } else { vec![] };
                let pool: Vec<String> = targets.iter().filter(|t| !cleared.contains(t)).cloned().collect();
                let score = |t: &str| suspicion(&st, t) + on(t);
                let best = pick_best(&pool, &mut state.rng, score);
                let top = best.as_deref().map_or(0.0, |b| suspicion(&st, b) + on(b));
                if best.is_none() || (top < 1.0 && state.rng.chance(0.3)) {
                    None
                } else {
                    best
                }
            }
        }
    };
    match choice {
        Some(target) => Action::Vote { target },
        None => Action::Skip,
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct PubSeat {
    pub alive: bool,
    /// Only for the dead, and for everyone once the game is over.
    pub role: Option<Role>,
    pub ready: bool,
    pub voted: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub host: String,
    pub round: u32,
    pub seats: BTreeMap<String, PubSeat>,
    pub living: usize,
    /// How many living players have made their night pick (not who).
    pub acted_in: usize,
    pub votes_in: usize,
    /// Live day tally: target -> votes (voters stay secret until it closes).
    pub tally: BTreeMap<String, usize>,
    pub skips: usize,
    /// Werewolves dealt this game (follows from the player count).
    pub wolves: usize,
    pub dawns: Vec<Dawn>,
    pub verdicts: Vec<Verdict>,
    pub seq: u32,
    pub winner: Option<Team>,
    pub game: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub role: Role,
    pub alive: bool,
    pub ready: bool,
    /// Fellow werewolves (wolves only).
    pub pack: Vec<String>,
    /// Tonight's wolf picks, own included (wolves only).
    pub pack_picks: BTreeMap<String, String>,
    pub agreed: bool,
    pub pick: Option<String>,
    pub acted: bool,
    pub targets: Vec<String>,
    /// The Seer's results (Seer only).
    pub peeks: Vec<Peek>,
    /// The Doctor's last protection (Doctor only).
    pub doctor_last: Option<String>,
    pub voted: bool,
    pub vote: Option<String>,
    pub vote_targets: Vec<String>,
    pub can_close: bool,
    pub buzz: u32,
    /// Every role: for the dead, and for everyone once the game is over.
    pub ghost: Option<BTreeMap<String, Role>>,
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

export_game!(Werewolf);

#[cfg(test)]
mod tests;
