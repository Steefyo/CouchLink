//! The Clue bot. It rebuilds a deduction table on every call from what its
//! seat may know, and nothing else: its own hand, the cards shown to it, the
//! cards it has shown, the public record of suggestions (who could not
//! disprove, who showed a card) and accusations, and each hand's size.
//!
//! The table has one row per card and one column per player plus the
//! envelope; each cell is yes, no or unknown. It is propagated to a fixed
//! point with: every card has exactly one owner; each hand has a known size;
//! the envelope holds exactly one card per category; a player who showed a
//! card for a suggestion holds at least one of its three cards; a wrong
//! accusation is not the envelope.
//!
//! The bot accuses only when the table pins down all three envelope cards.
//! Otherwise it heads for rooms whose card is still open, suggests open cards
//! (or "anchors": cards it holds or knows are in the envelope, which force
//! answers about the other two), and when it must disprove it shows a card it
//! has already shown that player, then one it has shown anyone, so it gives
//! away as little as possible.

use super::*;

const YES: i8 = 1;
const NO: i8 = -1;

/// The information one seat may use.
pub(crate) struct View<'a> {
    pub me: usize,
    pub order: &'a [String],
    pub hand: &'a [u8],
    pub seen: &'a [Seen],
    pub hand_sizes: Vec<usize>,
    pub history: &'a [Event],
}

impl<'a> View<'a> {
    pub fn of(s: &'a State, pid: &str) -> Option<View<'a>> {
        let me = s.order.iter().position(|p| p == pid)?;
        let seat = &s.seats[pid];
        Some(View {
            me,
            order: &s.order,
            hand: &seat.hand,
            seen: &seat.seen,
            hand_sizes: s.order.iter().map(|p| s.seats[p].hand.len()).collect(),
            history: &s.history,
        })
    }
}

/// The deduction table. Owner `n` (one past the players) is the envelope.
pub(crate) struct Know {
    pub n: usize,
    pub cell: Vec<Vec<i8>>,
}

impl Know {
    pub fn env(&self) -> usize {
        self.n
    }

    pub fn build(v: &View) -> Know {
        let n = v.order.len();
        let mut k = Know { n, cell: vec![vec![0; n + 1]; N_CARDS as usize] };
        let idx = |pid: &str| v.order.iter().position(|p| p == pid);
        let mut clauses: Vec<(usize, Vec<u8>)> = vec![];
        let mut not_env: Vec<[u8; 3]> = vec![];
        for c in 0..N_CARDS {
            k.set(c, v.me, if v.hand.contains(&c) { YES } else { NO });
        }
        for s in v.seen {
            if let Some(o) = idx(&s.from) {
                k.set(s.card, o, YES);
            }
        }
        for e in v.history {
            match e {
                Event::Suggestion { by, suspect, weapon, room, passed, shown_by, .. } => {
                    let triple = [*suspect, *weapon, *room];
                    for p in passed {
                        if let Some(o) = idx(p) {
                            for c in triple {
                                k.set(c, o, NO);
                            }
                        }
                    }
                    if let Some(o) = shown_by.as_deref().and_then(idx) {
                        if idx(by) != Some(v.me) && o != v.me {
                            clauses.push((o, triple.to_vec()));
                        }
                    }
                }
                Event::Accusation { suspect, weapon, room, correct: false, .. } => not_env.push([*suspect, *weapon, *room]),
                _ => {}
            }
        }
        k.propagate(&v.hand_sizes, &clauses, &not_env);
        k
    }

    fn get(&self, c: u8, o: usize) -> i8 {
        self.cell[c as usize][o]
    }

    /// Sets an unknown cell; returns whether anything changed.
    fn set(&mut self, c: u8, o: usize, val: i8) -> bool {
        let x = &mut self.cell[c as usize][o];
        if *x == 0 {
            *x = val;
            true
        } else {
            false
        }
    }

    fn propagate(&mut self, sizes: &[usize], clauses: &[(usize, Vec<u8>)], not_env: &[[u8; 3]]) {
        let owners = self.n + 1;
        let env = self.env();
        for _ in 0..64 {
            let mut changed = false;
            // One owner per card.
            for c in 0..N_CARDS {
                if (0..owners).any(|o| self.get(c, o) == YES) {
                    for o in 0..owners {
                        changed |= self.set(c, o, NO);
                    }
                } else {
                    let open: Vec<usize> = (0..owners).filter(|&o| self.get(c, o) != NO).collect();
                    if open.len() == 1 {
                        changed |= self.set(c, open[0], YES);
                    }
                }
            }
            // Hand sizes.
            for (o, &size) in sizes.iter().enumerate() {
                let yes = (0..N_CARDS).filter(|&c| self.get(c, o) == YES).count();
                let unk = (0..N_CARDS).filter(|&c| self.get(c, o) == 0).count();
                if yes >= size {
                    for c in 0..N_CARDS {
                        changed |= self.set(c, o, NO);
                    }
                } else if yes + unk == size {
                    for c in 0..N_CARDS {
                        changed |= self.set(c, o, YES);
                    }
                }
            }
            // One envelope card per category.
            for cat in 0..3 {
                let cards = category_cards(cat);
                if cards.clone().any(|c| self.get(c, env) == YES) {
                    for c in cards {
                        changed |= self.set(c, env, NO);
                    }
                } else {
                    let open: Vec<u8> = cards.filter(|&c| self.get(c, env) != NO).collect();
                    if open.len() == 1 {
                        changed |= self.set(open[0], env, YES);
                    }
                }
            }
            // "Showed one of these three."
            for (o, cards) in clauses {
                if cards.iter().any(|&c| self.get(c, *o) == YES) {
                    continue;
                }
                let open: Vec<u8> = cards.iter().copied().filter(|&c| self.get(c, *o) != NO).collect();
                if open.len() == 1 {
                    changed |= self.set(open[0], *o, YES);
                }
            }
            // A wrong accusation: not all three are in the envelope.
            for t in not_env {
                let yes = t.iter().filter(|&&c| self.get(c, env) == YES).count();
                if yes == 2 {
                    for &c in t {
                        changed |= self.set(c, env, NO);
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }

    /// Whether some owner is known for this card.
    pub fn known(&self, c: u8) -> bool {
        (0..=self.n).any(|o| self.get(c, o) == YES)
    }

    pub fn in_envelope(&self, c: u8) -> bool {
        self.get(c, self.env()) == YES
    }

    pub fn held_by_me(&self, c: u8, me: usize) -> bool {
        self.get(c, me) == YES
    }

    /// The envelope, if every category is pinned down.
    pub fn solution(&self) -> Option<[u8; 3]> {
        let one = |cat: u8| category_cards(cat).find(|&c| self.in_envelope(c));
        Some([one(0)?, one(1)?, one(2)?])
    }

    /// How useful naming this card in a suggestion is.
    fn card_value(&self, c: u8, me: usize) -> f64 {
        if !self.known(c) {
            3.0
        } else if self.in_envelope(c) || self.held_by_me(c, me) {
            1.0 // an anchor: forces answers about the other two cards
        } else {
            0.2 // someone else holds it and may just show it again
        }
    }
}

// ---------------------------------------------------------------- distances

/// Rough number of turns from `pos` to every node (rooms stop a walk, so
/// each corridor costs at least a turn; long ones may take two).
fn turns_from(pos: Pos) -> [f64; 10] {
    let mut best = [f64::INFINITY; 10];
    let cost = |len: u8| if len <= 7 { 1.0 } else { 1.6 };
    let mut queue: Vec<(u8, f64)> = match pos {
        Pos::Node { node } => vec![(node, 0.0)],
        Pos::Hall { .. } => exits(pos).into_iter().map(|(n, d, _)| (n, cost(d))).collect(),
    };
    while let Some((n, d)) = queue.pop() {
        if d >= best[n as usize] {
            continue;
        }
        best[n as usize] = d;
        for (m, len, _) in exits(Pos::Node { node: n }) {
            queue.push((m, d + cost(len)));
        }
        if let Some(m) = passage_from(n) {
            queue.push((m, d + 1.0));
        }
    }
    best
}

fn room_value(k: &Know, me: usize, room: u8) -> f64 {
    let open_other = (0..12).any(|c| !k.known(c));
    let c = room_card(room);
    if !k.known(c) {
        4.0
    } else if (k.in_envelope(c) || k.held_by_me(c, me)) && open_other {
        2.0
    } else if open_other {
        0.8
    } else {
        0.1
    }
}

/// How good it is to stand at `pos`: the best room, discounted by distance.
fn pos_value(k: &Know, me: usize, pos: Pos) -> f64 {
    let t = turns_from(pos);
    (0..9u8).map(|r| room_value(k, me, r) / (1.0 + t[r as usize])).fold(0.0, f64::max)
}

// -------------------------------------------------------------------- acting

pub(crate) fn act(s: &mut State, pid: &str) -> Option<Action> {
    let seat = s.seats.get(pid)?;
    match s.phase {
        Phase::Over => None,
        Phase::Disprove => {
            let p = s.pending.as_ref()?;
            if p.asking.as_deref() != Some(pid) {
                return None;
            }
            let triple = [p.suspect, p.weapon, p.room];
            let mine: Vec<u8> = seat.hand.iter().copied().filter(|c| triple.contains(c)).collect();
            let to_them = mine.iter().copied().find(|&c| seat.showed.iter().any(|x| x.card == c && x.to == p.by));
            let to_anyone = mine.iter().copied().find(|&c| seat.showed.iter().any(|x| x.card == c));
            let card = match to_them.or(to_anyone) {
                Some(c) => c,
                None => *s.rng.pick(&mine)?,
            };
            Some(Action::Show { card })
        }
        Phase::Play => {
            if s.current() != pid || seat.out {
                return None;
            }
            let view = View::of(s, pid)?;
            let me = view.me;
            let k = Know::build(&view);
            if let Some([a, b, c]) = k.solution() {
                return Some(Action::Accuse { suspect: a, weapon: b, room: c });
            }
            let pos = s.pos_of(pid);
            match s.step {
                Step::Roll => {
                    if seat.summoned && pos.room().is_some() {
                        return Some(suggestion(s, &k, me, pos.room()?));
                    }
                    if let Some(to) = pos.room().and_then(passage_from) {
                        let here = turns_from(pos);
                        let roll_best = (0..9u8)
                            .filter(|&r| Some(r) != pos.room())
                            .map(|r| room_value(&k, me, r) / (1.0 + here[r as usize].max(1.0)))
                            .fold(0.0, f64::max);
                        if room_value(&k, me, to) / 1.5 >= roll_best {
                            return Some(Action::Passage);
                        }
                    }
                    Some(Action::Roll)
                }
                Step::Move => {
                    let roll = s.roll?.sum;
                    let opts = move_options(pos, roll);
                    let mut best: Option<(f64, u8)> = None;
                    for o in &opts {
                        let next = walk(pos, o.to, roll)?;
                        let mut v = match next.room() {
                            Some(r) => room_value(&k, me, r) * 1.2,
                            None => 0.0,
                        };
                        v = v.max(pos_value(&k, me, next)) + s.rng.f64() * 0.05;
                        if best.is_none_or(|(bv, _)| v > bv) {
                            best = Some((v, o.to));
                        }
                    }
                    Some(Action::Move { to: best?.1 })
                }
                Step::Room => Some(suggestion(s, &k, me, pos.room()?)),
                Step::End => Some(Action::EndTurn),
            }
        }
    }
}

fn suggestion(s: &mut State, k: &Know, me: usize, _room: u8) -> Action {
    let mut pick = |cat: u8| {
        let mut best = (f64::MIN, category_cards(cat).start);
        for c in category_cards(cat) {
            let v = k.card_value(c, me) + s.rng.f64() * 0.5;
            if v > best.0 {
                best = (v, c);
            }
        }
        best.1
    };
    let suspect = pick(0);
    let weapon = pick(1);
    Action::Suggest { suspect, weapon }
}
