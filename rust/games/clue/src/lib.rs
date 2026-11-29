//! Clue: a murder at Marrowby Hall. One suspect, one weapon and one room are
//! sealed in an envelope; the other 18 cards are dealt to the players. Roll
//! the dice on your phone, walk the corridors to a room, suggest who did it
//! there and with what, and the first player clockwise who can disprove it
//! shows you one matching card, privately. Accuse when you are sure: right
//! wins, wrong puts you out (you keep showing cards).
//!
//! Hidden information: the envelope, every hand and every card shown. The main screen
//! only learns *that* a card was shown, by whom and to whom.
//!
//! The board, simplified: nine rooms in a 3×3 house plus the Foyer where
//! everyone starts, joined by corridors of a fixed number of steps. On your
//! turn you either roll two dice and walk one corridor (entering the room at
//! its end if the roll covers the rest of the corridor, otherwise stopping
//! part way), or take the secret passage between opposite corner rooms.
//! Entering a room ends your move. A player moved into a room by someone
//! else's suggestion may suggest there at the start of their next turn
//! without moving.

use std::collections::BTreeMap;

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

mod bot;

// ------------------------------------------------------------------ content

pub const SUSPECTS: [(&str, &str, &str); 6] = [
    ("Ada Thistlewood", "the novelist", "#1F9E8E"),
    ("Major Crane", "the retired explorer", "#C98A1E"),
    ("Dr. Moreau", "the family physician", "#C23B3B"),
    ("Rex Holloway", "the chauffeur", "#3567C9"),
    ("Odette Finch", "the opera singer", "#9455C4"),
    ("Prof. Quill", "the astronomer", "#5F8B2E"),
];
pub const WEAPONS: [&str; 6] = ["Letter opener", "Poisoned teacup", "Bronze bust", "Garden shears", "Fire poker", "Croquet mallet"];
/// Laid out in a 3×3 grid, row by row.
pub const ROOMS: [&str; 9] =
    ["Observatory", "Gallery", "Greenhouse", "Music Room", "Trophy Room", "Chapel", "Wine Cellar", "Nursery", "Boathouse"];
pub const FOYER: u8 = 9;
/// Corridors: (node, node, steps). Nodes 0–8 are rooms, 9 is the Foyer.
pub const EDGES: [(u8, u8, u8); 15] = [
    (0, 1, 7), (1, 2, 5), (3, 4, 4), (4, 5, 5), (6, 7, 5), (7, 8, 6),
    (0, 3, 5), (3, 6, 9), (1, 4, 4), (4, 7, 3), (2, 5, 8), (5, 8, 5),
    (9, 6, 5), (9, 7, 3), (9, 8, 5),
];
/// Secret passages between opposite corners.
pub const PASSAGES: [(u8, u8); 2] = [(0, 8), (2, 6)];

pub const N_CARDS: u8 = 21;
pub const fn suspect_card(i: u8) -> u8 { i }
pub const fn weapon_card(i: u8) -> u8 { 6 + i }
pub const fn room_card(i: u8) -> u8 { 12 + i }
/// 0 suspect, 1 weapon, 2 room.
pub fn category(card: u8) -> u8 {
    match card {
        0..=5 => 0,
        6..=11 => 1,
        _ => 2,
    }
}
pub fn category_cards(cat: u8) -> std::ops::Range<u8> {
    match cat {
        0 => 0..6,
        1 => 6..12,
        _ => 12..21,
    }
}
pub fn card_name(card: u8) -> &'static str {
    match category(card) {
        0 => SUSPECTS[card as usize].0,
        1 => WEAPONS[card as usize - 6],
        _ => ROOMS[card as usize - 12],
    }
}

pub fn passage_from(room: u8) -> Option<u8> {
    PASSAGES.iter().find_map(|&(a, b)| if a == room { Some(b) } else if b == room { Some(a) } else { None })
}

// -------------------------------------------------------------------- state

/// Where a token stands: in a room (or the Foyer), or part way down a
/// corridor, `at` steps from the corridor's first node.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Pos {
    Node { node: u8 },
    Hall { edge: u8, at: u8 },
}

impl Pos {
    pub fn room(self) -> Option<u8> {
        match self {
            Pos::Node { node } if node < FOYER => Some(node),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Play,
    /// A suggestion waits for `pending.asking` to show a card.
    Disprove,
    Over,
}

/// Where the player whose turn it is stands in their turn.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    /// Roll, or take a secret passage (or suggest, if summoned).
    Roll,
    /// Rolled: pick a direction.
    Move,
    /// Just entered a room: suggest or end the turn.
    Room,
    /// Nothing left but ending the turn (or accusing).
    End,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Seen {
    pub card: u8,
    pub from: String,
    pub seq: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Showed {
    pub card: u8,
    pub to: String,
    pub seq: u32,
}

/// One seat. Everything here except `suspect`, `out` and the hand's size is
/// private to its player.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    pub suspect: u8,
    pub hand: Vec<u8>,
    /// Cards shown to this player.
    pub seen: Vec<Seen>,
    /// Cards this player has shown, and to whom.
    pub showed: Vec<Showed>,
    /// The player's own notebook marks per card: 0 none, 1 cleared, 2 maybe, 3 suspect.
    pub marks: Vec<u8>,
    pub out: bool,
    /// Moved into a room by someone else's suggestion since their last turn.
    pub summoned: bool,
    /// Bumped when the phone should buzz (summoned, asked to show).
    pub buzz: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Roll {
    pub dice: [u8; 2],
    pub sum: u8,
    pub seq: u32,
}

/// The suggestion being resolved (or just resolved) this turn. Public.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Pending {
    pub seq: u32,
    pub by: String,
    pub suspect: u8,
    pub weapon: u8,
    pub room: u8,
    /// Players who could not disprove, in asking order.
    pub passed: Vec<String>,
    /// Who must show a card now.
    pub asking: Option<String>,
    /// Who showed a card (not which one).
    pub shown_by: Option<String>,
    pub done: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event {
    Suggestion { seq: u32, by: String, suspect: u8, weapon: u8, room: u8, passed: Vec<String>, shown_by: Option<String> },
    Accusation { seq: u32, by: String, suspect: u8, weapon: u8, room: u8, correct: bool },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub order: Vec<String>,
    pub seats: BTreeMap<String, Seat>,
    /// Suspect, weapon and room cards. Secret until the game ends.
    pub envelope: [u8; 3],
    pub phase: Phase,
    pub turn: usize,
    pub step: Step,
    pub roll: Option<Roll>,
    /// Token of each suspect (players' tokens are their suspect's).
    pub tokens: Vec<Pos>,
    /// Room of each weapon.
    pub weapons: Vec<u8>,
    pub pending: Option<Pending>,
    pub history: Vec<Event>,
    pub seq: u32,
    /// Turns played, for "your turn" detection.
    pub turns: u32,
    pub winner: Option<String>,
    pub round: u32,
    pub rng: Rng,
}

impl State {
    pub fn current(&self) -> &str {
        &self.order[self.turn]
    }
    fn active(&self) -> usize {
        self.order.iter().filter(|p| !self.seats[*p].out).count()
    }
    pub fn pos_of(&self, pid: &str) -> Pos {
        self.tokens[self.seats[pid].suspect as usize]
    }
}

// ---------------------------------------------------------------- movement

/// Steps from `pos` to the ends of the corridors it can take: (node, steps, edge).
pub fn exits(pos: Pos) -> Vec<(u8, u8, u8)> {
    match pos {
        Pos::Node { node } => EDGES
            .iter()
            .enumerate()
            .filter_map(|(i, &(a, b, len))| {
                if a == node { Some((b, len, i as u8)) } else if b == node { Some((a, len, i as u8)) } else { None }
            })
            .collect(),
        Pos::Hall { edge, at } => {
            let (a, b, len) = EDGES[edge as usize];
            vec![(a, at, edge), (b, len - at, edge)]
        }
    }
}

/// Where walking `roll` steps from `pos` towards node `to` ends.
pub fn walk(pos: Pos, to: u8, roll: u8) -> Option<Pos> {
    let (_, dist, edge) = exits(pos).into_iter().find(|&(n, _, _)| n == to)?;
    if roll >= dist {
        return Some(Pos::Node { node: to });
    }
    let (a, _, len) = EDGES[edge as usize];
    // Distance left to `to` after walking is dist - roll.
    let left = dist - roll;
    let at = if to == a { left } else { len - left };
    Some(Pos::Hall { edge, at })
}

/// One option on the phone (and highlighted on the main screen) after a roll.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct MoveOpt {
    pub to: u8,
    /// Steps to `to` before the roll.
    pub dist: u8,
    /// Whether the roll gets you there.
    pub enters: bool,
}

pub fn move_options(pos: Pos, roll: u8) -> Vec<MoveOpt> {
    exits(pos).into_iter().map(|(to, dist, _)| MoveOpt { to, dist, enters: roll >= dist }).collect()
}

// ------------------------------------------------------------------ actions

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Roll,
    Move { to: u8 },
    Passage,
    Suggest { suspect: u8, weapon: u8 },
    Show { card: u8 },
    Accuse { suspect: u8, weapon: u8, room: u8 },
    EndTurn,
    Mark { card: u8, mark: u8 },
    Rematch,
}

fn deal(order: &[String], rng: &mut Rng) -> ([u8; 3], BTreeMap<String, Seat>) {
    let pick = |rng: &mut Rng, cat: u8| {
        let r = category_cards(cat);
        r.start + rng.below((r.end - r.start) as usize) as u8
    };
    let envelope = [pick(rng, 0), pick(rng, 1), pick(rng, 2)];
    let mut rest: Vec<u8> = (0..N_CARDS).filter(|c| !envelope.contains(c)).collect();
    rng.shuffle(&mut rest);
    let mut seats: BTreeMap<String, Seat> = order
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let seat = Seat {
                suspect: i as u8,
                hand: vec![],
                seen: vec![],
                showed: vec![],
                marks: vec![0; N_CARDS as usize],
                out: false,
                summoned: false,
                buzz: 0,
            };
            (p.clone(), seat)
        })
        .collect();
    if !order.is_empty() {
        for (i, c) in rest.into_iter().enumerate() {
            seats.get_mut(&order[i % order.len()]).unwrap().hand.push(c);
        }
    }
    for s in seats.values_mut() {
        s.hand.sort_unstable();
    }
    (envelope, seats)
}

fn new_round(order: Vec<String>, round: u32, mut rng: Rng) -> State {
    let (envelope, seats) = deal(&order, &mut rng);
    // Unplayed suspects wait in random rooms; weapons start one per room.
    let mut rooms: Vec<u8> = (0..9).collect();
    rng.shuffle(&mut rooms);
    let weapons = rooms[..6].to_vec();
    let tokens = (0..6u8)
        .map(|s| if (s as usize) < order.len() { Pos::Node { node: FOYER } } else { Pos::Node { node: rng.below(9) as u8 } })
        .collect();
    State {
        order,
        seats,
        envelope,
        phase: Phase::Play,
        turn: 0,
        step: Step::Roll,
        roll: None,
        tokens,
        weapons,
        pending: None,
        history: vec![],
        seq: 0,
        turns: 0,
        winner: None,
        round,
        rng,
    }
}

fn next_turn(s: &mut State) {
    if s.active() == 0 {
        return;
    }
    let me = s.current().to_string();
    s.seats.get_mut(&me).unwrap().summoned = false;
    loop {
        s.turn = (s.turn + 1) % s.order.len();
        if !s.seats[&s.order[s.turn]].out {
            break;
        }
    }
    s.step = Step::Roll;
    s.roll = None;
    s.pending = None;
    s.turns += 1;
}

/// Asks the players after the suggester, in order, until one can disprove.
fn ask_next(s: &mut State) {
    let Some(p) = s.pending.as_mut() else { return };
    let n = s.order.len();
    let start = s.order.iter().position(|x| *x == p.by).unwrap_or(0);
    let triple = [p.suspect, p.weapon, p.room];
    for k in 1..n {
        let q = &s.order[(start + k) % n];
        if s.seats[q].hand.iter().any(|c| triple.contains(c)) {
            p.asking = Some(q.clone());
            s.phase = Phase::Disprove;
            s.seats.get_mut(q).unwrap().buzz += 1;
            return;
        }
        p.passed.push(q.clone());
    }
    // Nobody could disprove it.
    finish_suggestion(s);
}

fn finish_suggestion(s: &mut State) {
    let Some(p) = s.pending.as_mut() else { return };
    p.asking = None;
    p.done = true;
    s.history.push(Event::Suggestion {
        seq: p.seq,
        by: p.by.clone(),
        suspect: p.suspect,
        weapon: p.weapon,
        room: p.room,
        passed: p.passed.clone(),
        shown_by: p.shown_by.clone(),
    });
    s.phase = Phase::Play;
    s.step = Step::End;
}

pub struct Clue;

impl Game for Clue {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().take(6).map(|p| p.pid.clone()).collect();
        new_round(order, 1, Rng::new(seed))
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        if !s.seats.contains_key(pid) {
            return;
        }
        if let Action::Mark { card, mark } = a {
            if card < N_CARDS && mark <= 3 {
                s.seats.get_mut(pid).unwrap().marks[card as usize] = mark;
            }
            return;
        }
        if s.phase == Phase::Over {
            if let Action::Rematch = a {
                let mut order = s.order.clone();
                order.rotate_left(1);
                let rng = s.rng.clone();
                *s = new_round(order, s.round + 1, rng);
            }
            return;
        }
        if s.phase == Phase::Disprove {
            let Action::Show { card } = a else { return };
            let Some(p) = s.pending.as_ref() else { return };
            if p.asking.as_deref() != Some(pid) || ![p.suspect, p.weapon, p.room].contains(&card) || !s.seats[pid].hand.contains(&card) {
                return;
            }
            let (by, seq) = (p.by.clone(), p.seq);
            s.seats.get_mut(&by).unwrap().seen.push(Seen { card, from: pid.into(), seq });
            s.seats.get_mut(pid).unwrap().showed.push(Showed { card, to: by, seq });
            s.pending.as_mut().unwrap().shown_by = Some(pid.into());
            finish_suggestion(s);
            return;
        }
        // Phase::Play: only the player whose turn it is.
        if s.current() != pid {
            return;
        }
        let pos = s.pos_of(pid);
        let suspect = s.seats[pid].suspect as usize;
        match (s.step, a) {
            (Step::Roll, Action::Roll) => {
                let dice = [s.rng.d6(), s.rng.d6()];
                s.seq += 1;
                s.roll = Some(Roll { dice, sum: dice[0] + dice[1], seq: s.seq });
                s.step = Step::Move;
            }
            (Step::Roll, Action::Passage) => {
                let Some(to) = pos.room().and_then(passage_from) else { return };
                s.tokens[suspect] = Pos::Node { node: to };
                s.step = Step::Room;
            }
            (Step::Move, Action::Move { to }) => {
                let Some(roll) = s.roll else { return };
                let Some(next) = walk(pos, to, roll.sum) else { return };
                s.tokens[suspect] = next;
                s.step = if next.room().is_some() { Step::Room } else { Step::End };
            }
            (step @ (Step::Room | Step::Roll), Action::Suggest { suspect: sus, weapon }) => {
                let Some(room) = pos.room() else { return };
                if step == Step::Roll && !s.seats[pid].summoned {
                    return;
                }
                if category(sus) != 0 || category(weapon) != 1 || weapon >= N_CARDS {
                    return;
                }
                // The named suspect and weapon are brought to the room.
                s.tokens[sus as usize] = Pos::Node { node: room };
                s.weapons[weapon as usize - 6] = room;
                if let Some(q) = s.order.iter().find(|q| s.seats[*q].suspect == sus && *q != pid).cloned() {
                    let seat = s.seats.get_mut(&q).unwrap();
                    seat.summoned = true;
                    seat.buzz += 1;
                }
                s.seats.get_mut(pid).unwrap().summoned = false;
                s.seq += 1;
                s.pending = Some(Pending {
                    seq: s.seq,
                    by: pid.into(),
                    suspect: sus,
                    weapon,
                    room: room_card(room),
                    passed: vec![],
                    asking: None,
                    shown_by: None,
                    done: false,
                });
                ask_next(s);
            }
            (_, Action::Accuse { suspect: sus, weapon, room }) => {
                if category(sus) != 0 || category(weapon) != 1 || category(room) != 2 || room >= N_CARDS {
                    return;
                }
                let correct = [sus, weapon, room] == s.envelope;
                s.seq += 1;
                s.history.push(Event::Accusation { seq: s.seq, by: pid.into(), suspect: sus, weapon, room, correct });
                if correct {
                    s.winner = Some(pid.into());
                    s.phase = Phase::Over;
                    return;
                }
                s.seats.get_mut(pid).unwrap().out = true;
                if s.active() <= 1 {
                    // Last detective standing.
                    s.winner = s.order.iter().find(|p| !s.seats[*p].out).cloned();
                    s.phase = Phase::Over;
                    return;
                }
                next_turn(s);
            }
            (Step::Room | Step::End, Action::EndTurn) => next_turn(s),
            _ => {}
        }
    }

    const BOTS: bool = true;

    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        bot::act(state, pid)
    }

    fn public_view(s: &State) -> Public {
        let over = s.phase == Phase::Over;
        let cur = s.current();
        let pos = s.pos_of(cur);
        Public {
            phase: s.phase,
            order: s.order.clone(),
            turn: cur.to_string(),
            step: s.step,
            turns: s.turns,
            round: s.round,
            seats: s
                .order
                .iter()
                .map(|p| {
                    let seat = &s.seats[p];
                    PubSeat { pid: p.clone(), suspect: seat.suspect, cards: seat.hand.len(), out: seat.out, summoned: seat.summoned }
                })
                .collect(),
            tokens: s.tokens.clone(),
            weapons: s.weapons.clone(),
            roll: s.roll,
            options: if s.phase == Phase::Play && s.step == Step::Move {
                s.roll.map(|r| move_options(pos, r.sum)).unwrap_or_default()
            } else {
                vec![]
            },
            passage: if s.phase == Phase::Play && s.step == Step::Roll { pos.room().and_then(passage_from) } else { None },
            pending: s.pending.clone(),
            history: s.history.clone(),
            solution: over.then_some(s.envelope),
            winner: s.winner.clone(),
            board: BOARD,
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(seat) = s.seats.get(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = s.phase == Phase::Play && s.current() == pid;
        let pos = s.pos_of(pid);
        let show = match &s.pending {
            Some(p) if s.phase == Phase::Disprove && p.asking.as_deref() == Some(pid) => {
                seat.hand.iter().copied().filter(|c| [p.suspect, p.weapon, p.room].contains(c)).collect()
            }
            _ => vec![],
        };
        let can = Can {
            roll: my_turn && s.step == Step::Roll,
            passage: if my_turn && s.step == Step::Roll { pos.room().and_then(passage_from) } else { None },
            suggest: my_turn && pos.room().is_some() && (s.step == Step::Room || (s.step == Step::Roll && seat.summoned)),
            accuse: my_turn,
            end: my_turn && matches!(s.step, Step::Room | Step::End),
            show,
        };
        let reveal = s.pending.as_ref().filter(|p| p.by == pid).and_then(|p| seat.seen.iter().find(|x| x.seq == p.seq).cloned());
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                suspect: seat.suspect,
                hand: seat.hand.clone(),
                seen: seat.seen.clone(),
                showed: seat.showed.clone(),
                marks: seat.marks.clone(),
                out: seat.out,
                summoned: seat.summoned,
                buzz: seat.buzz,
                pos,
                can,
                reveal,
            }),
        }
    }
}

// -------------------------------------------------------------------- views

#[derive(Clone, Debug, Serialize)]
pub struct Board {
    pub suspects: [(&'static str, &'static str, &'static str); 6],
    pub weapons: [&'static str; 6],
    pub rooms: [&'static str; 9],
    pub edges: [(u8, u8, u8); 15],
    pub passages: [(u8, u8); 2],
}

pub const BOARD: Board = Board { suspects: SUSPECTS, weapons: WEAPONS, rooms: ROOMS, edges: EDGES, passages: PASSAGES };

#[derive(Clone, Debug, Serialize)]
pub struct PubSeat {
    pub pid: String,
    pub suspect: u8,
    pub cards: usize,
    pub out: bool,
    pub summoned: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: String,
    pub step: Step,
    pub turns: u32,
    pub round: u32,
    pub seats: Vec<PubSeat>,
    pub tokens: Vec<Pos>,
    pub weapons: Vec<u8>,
    pub roll: Option<Roll>,
    pub options: Vec<MoveOpt>,
    pub passage: Option<u8>,
    pub pending: Option<Pending>,
    pub history: Vec<Event>,
    /// The envelope, once the game is over.
    pub solution: Option<[u8; 3]>,
    pub winner: Option<String>,
    pub board: Board,
}

#[derive(Clone, Debug, Serialize)]
pub struct Can {
    pub roll: bool,
    pub passage: Option<u8>,
    pub suggest: bool,
    pub accuse: bool,
    pub end: bool,
    /// The cards you may show for the pending suggestion.
    pub show: Vec<u8>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub suspect: u8,
    pub hand: Vec<u8>,
    pub seen: Vec<Seen>,
    pub showed: Vec<Showed>,
    pub marks: Vec<u8>,
    pub out: bool,
    pub summoned: bool,
    pub buzz: u32,
    pub pos: Pos,
    pub can: Can,
    /// The card shown to you for this turn's suggestion.
    pub reveal: Option<Seen>,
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

export_game!(Clue);

#[cfg(test)]
mod tests;
