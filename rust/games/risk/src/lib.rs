//! Risk. The main screen shows the world map with every territory's owner and army
//! count, the battle dice and how many cards each player holds. Each phone
//! holds that player's territory cards and is their dice: the attacker taps
//! to roll, the defender's phone rolls the defence.

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

// -------------------------------------------------------------------- map

pub const N: usize = 42;

pub const NAMES: [&str; N] = [
    "Alaska", "Northwest Territory", "Greenland", "Alberta", "Ontario", "Quebec", "Western US",
    "Eastern US", "Central America", "Venezuela", "Peru", "Brazil", "Argentina", "Iceland",
    "Scandinavia", "Great Britain", "Northern Europe", "Western Europe", "Southern Europe", "Ukraine",
    "North Africa", "Egypt", "East Africa", "Congo", "South Africa", "Madagascar", "Ural", "Siberia",
    "Yakutsk", "Kamchatka", "Irkutsk", "Mongolia", "Japan", "Afghanistan", "China", "Middle East",
    "India", "Siam", "Indonesia", "New Guinea", "Western Australia", "Eastern Australia",
];

/// Map coordinates on a 1010 × 560 board.
pub const XY: [[i32; 2]; N] = [
    [62, 92], [165, 88], [338, 52], [150, 150], [232, 156], [310, 150], [155, 222], [245, 232],
    [178, 300], [250, 345], [245, 428], [325, 398], [268, 500], [428, 98], [512, 82], [418, 168],
    [505, 170], [425, 245], [522, 238], [602, 135], [448, 330], [545, 305], [605, 380], [535, 405],
    [548, 488], [645, 478], [700, 118], [775, 82], [862, 60], [950, 78], [852, 135], [870, 195],
    [962, 205], [690, 202], [800, 255], [620, 272], [730, 300], [822, 330], [838, 410], [935, 395],
    [862, 492], [952, 478],
];

pub const CONT: [usize; N] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 4,
    4, 4, 4, 4, 4, 5, 5, 5, 5,
];

pub const CONTS: [(&str, u32); 6] = [
    ("North America", 5),
    ("South America", 2),
    ("Europe", 5),
    ("Africa", 3),
    ("Asia", 7),
    ("Australia", 2),
];

pub const EDGES: [[usize; 2]; 83] = [
    [0, 1], [0, 3], [0, 29], [1, 3], [1, 4], [1, 2], [2, 4], [2, 5], [2, 13], [3, 4], [3, 6], [4, 5],
    [4, 6], [4, 7], [5, 7], [6, 7], [6, 8], [7, 8], [8, 9], [9, 10], [9, 11], [10, 11], [10, 12],
    [11, 12], [11, 20], [13, 15], [13, 14], [14, 15], [14, 16], [14, 19], [15, 16], [15, 17],
    [16, 17], [16, 18], [16, 19], [17, 18], [17, 20], [18, 19], [18, 20], [18, 21], [18, 35],
    [19, 26], [19, 33], [19, 35], [20, 21], [20, 22], [20, 23], [21, 22], [21, 35], [22, 23],
    [22, 24], [22, 25], [22, 35], [23, 24], [24, 25], [26, 27], [26, 34], [26, 33], [27, 28],
    [27, 30], [27, 31], [27, 34], [28, 29], [28, 30], [29, 30], [29, 31], [29, 32], [30, 31],
    [31, 34], [31, 32], [33, 34], [33, 36], [33, 35], [34, 36], [34, 37], [35, 36], [36, 37],
    [37, 38], [38, 39], [38, 40], [39, 40], [39, 41], [40, 41],
];

pub fn adjacent(a: usize, b: usize) -> bool {
    EDGES.iter().any(|&[x, y]| (x == a && y == b) || (x == b && y == a))
}

pub fn neighbours(t: usize) -> Vec<usize> {
    EDGES
        .iter()
        .filter_map(|&[x, y]| if x == t { Some(y) } else if y == t { Some(x) } else { None })
        .collect()
}

/// Armies each player starts with (classic rules; 2 players get 40 each).
pub fn start_armies(players: usize) -> u32 {
    match players {
        0..=2 => 40,
        3 => 35,
        4 => 30,
        5 => 25,
        _ => 20,
    }
}

/// Armies for the k-th set traded in the whole game (0-based): 4, 6, 8, 10, 12, 15, 20, 25…
pub fn trade_value(k: u32) -> u32 {
    const FIRST: [u32; 6] = [4, 6, 8, 10, 12, 15];
    if (k as usize) < FIRST.len() { FIRST[k as usize] } else { 15 + 5 * (k - 5) }
}

pub const KINDS: [&str; 4] = ["Infantry", "Cavalry", "Artillery", "Wild"];

// ------------------------------------------------------------------ state

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Card {
    pub id: u8,
    /// The territory shown on the card; `None` for the two wild cards.
    pub terr: Option<u8>,
    /// 0 infantry, 1 cavalry, 2 artillery, 3 wild.
    pub kind: u8,
}

fn full_deck() -> Vec<Card> {
    let mut d: Vec<Card> = (0..N).map(|t| Card { id: t as u8, terr: Some(t as u8), kind: (t % 3) as u8 }).collect();
    d.push(Card { id: 42, terr: None, kind: 3 });
    d.push(Card { id: 43, terr: None, kind: 3 });
    d
}

pub fn is_set(cards: &[Card]) -> bool {
    if cards.len() != 3 {
        return false;
    }
    let wilds = cards.iter().filter(|c| c.kind == 3).count();
    if wilds > 0 {
        return true;
    }
    let (a, b, c) = (cards[0].kind, cards[1].kind, cards[2].kind);
    (a == b && b == c) || (a != b && b != c && a != c)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Setup,
    Reinforce,
    Attack,
    Occupy,
    Fortify,
    Over,
}

/// An attack waiting for the defender to roll.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Pending {
    pub seq: u32,
    pub from: usize,
    pub to: usize,
    pub dice: u32,
    pub attacker: String,
    pub defender: String,
    /// How many dice the defender may roll (1 or 2).
    pub max_def: u32,
}

/// The last dice battle, for the main screen to play out.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Battle {
    pub seq: u32,
    pub from: usize,
    pub to: usize,
    pub attacker: String,
    pub defender: String,
    /// The dice of the last round, highest first.
    pub att: Vec<u8>,
    pub def: Vec<u8>,
    /// Losses over all rounds (more than one only for a blitz).
    pub a_loss: u32,
    pub d_loss: u32,
    pub rounds: u32,
    pub blitz: bool,
    pub conquered: bool,
    pub eliminated: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Occupy {
    pub from: usize,
    pub to: usize,
    pub min: u32,
    pub max: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Focus {
    pub from: Option<usize>,
    pub to: Option<usize>,
}

/// The last set traded in, shown on the main screen (cards become public when traded).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Traded {
    pub seq: u32,
    pub by: String,
    pub cards: Vec<Card>,
    pub armies: u32,
    pub bonus_on: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub order: Vec<String>,
    pub names: Vec<String>,
    /// Index into `order` of the player whose turn it is.
    pub turn: usize,
    /// Per territory: index into `order` of the owner.
    pub owner: Vec<usize>,
    pub armies: Vec<u32>,
    pub alive: Vec<bool>,
    /// Armies each player still has to deploy during setup.
    pub setup_left: Vec<u32>,
    /// Armies the current player still has to place this turn.
    pub to_place: u32,
    pub hands: Vec<Vec<Card>>,
    pub deck: Vec<Card>,
    pub discard: Vec<Card>,
    /// Sets traded in so far (sets the value of the next one).
    pub trades: u32,
    /// The current player conquered a territory this turn (earns a card).
    pub conquered: bool,
    /// Reinforcing after an elimination forced a trade: back to attacking after.
    pub resume_attack: bool,
    pub pending: Option<Pending>,
    pub occupy: Option<Occupy>,
    pub last: Option<Battle>,
    pub traded: Option<Traded>,
    pub focus: Focus,
    /// Bumped when a player loses armies / a territory, so phones vibrate.
    pub buzz: Vec<u32>,
    pub ouch: Vec<u32>,
    pub seq: u32,
    pub turn_no: u32,
    pub round: u32,
    pub winner: Option<String>,
    pub log: Vec<String>,
    pub rng: Rng,
}

const LOG_LEN: usize = 12;

impl State {
    fn idx(&self, pid: &str) -> Option<usize> {
        self.order.iter().position(|p| p == pid)
    }
    fn say(&mut self, line: String) {
        self.log.push(line);
        if self.log.len() > LOG_LEN {
            let cut = self.log.len() - LOG_LEN;
            self.log.drain(..cut);
        }
    }
    fn owned(&self, p: usize) -> usize {
        self.owner.iter().filter(|&&o| o == p).count()
    }
    fn total(&self, p: usize) -> u32 {
        (0..N).filter(|&t| self.owner[t] == p).map(|t| self.armies[t]).sum()
    }
    /// max(3, territories / 3) plus every continent held entirely.
    pub fn income(&self, p: usize) -> u32 {
        let base = (self.owned(p) as u32 / 3).max(3);
        base + (0..CONTS.len()).filter(|&c| self.holds_continent(p, c)).map(|c| CONTS[c].1).sum::<u32>()
    }
    fn holds_continent(&self, p: usize, c: usize) -> bool {
        (0..N).filter(|&t| CONT[t] == c).all(|t| self.owner[t] == p)
    }
    /// Own territories reachable from `from` through own territories.
    pub fn reachable(&self, from: usize) -> Vec<usize> {
        let p = self.owner[from];
        let mut seen = vec![false; N];
        seen[from] = true;
        let mut stack = vec![from];
        while let Some(x) = stack.pop() {
            for n in neighbours(x) {
                if !seen[n] && self.owner[n] == p {
                    seen[n] = true;
                    stack.push(n);
                }
            }
        }
        (0..N).filter(|&t| seen[t] && t != from).collect()
    }
    fn draw(&mut self) -> Option<Card> {
        if self.deck.is_empty() {
            self.deck = std::mem::take(&mut self.discard);
            self.rng.shuffle(&mut self.deck);
        }
        self.deck.pop()
    }
    fn must_trade(&self) -> bool {
        self.hands[self.turn].len() >= 5
    }
    fn next_value(&self) -> u32 {
        trade_value(self.trades)
    }

    fn begin_turn(&mut self) {
        self.phase = Phase::Reinforce;
        self.conquered = false;
        self.resume_attack = false;
        self.pending = None;
        self.occupy = None;
        self.focus = Focus::default();
        self.turn_no += 1;
        self.to_place = self.income(self.turn);
        let line = format!("{} receives {} armies.", self.names[self.turn], self.to_place);
        self.say(line);
    }

    fn end_turn(&mut self) {
        let n = self.order.len();
        let mut t = self.turn;
        for _ in 0..n {
            t = (t + 1) % n;
            if self.alive[t] {
                break;
            }
        }
        self.turn = t;
        self.begin_turn();
    }

    fn end_attack(&mut self) {
        if self.conquered {
            if let Some(c) = self.draw() {
                self.hands[self.turn].push(c);
            }
        }
        self.pending = None;
        self.focus = Focus::default();
        self.phase = Phase::Fortify;
    }

    /// Rolls one round; returns (att dice, def dice, att losses, def losses).
    fn roll_round(&mut self, ad: u32, dd: u32) -> (Vec<u8>, Vec<u8>, u32, u32) {
        let mut a: Vec<u8> = (0..ad).map(|_| self.rng.d6()).collect();
        let mut d: Vec<u8> = (0..dd).map(|_| self.rng.d6()).collect();
        a.sort_unstable_by(|x, y| y.cmp(x));
        d.sort_unstable_by(|x, y| y.cmp(x));
        let (mut al, mut dl) = (0, 0);
        for (x, y) in a.iter().zip(d.iter()) {
            if x > y { dl += 1 } else { al += 1 }
        }
        (a, d, al, dl)
    }

    /// Plays out an attack from `from` to `to`: one round with the given dice,
    /// or a blitz (max dice both sides until one side can't go on).
    fn battle(&mut self, from: usize, to: usize, dice: u32, def_dice: u32, blitz: bool) {
        let ai = self.owner[from];
        let di = self.owner[to];
        let (mut a_loss, mut d_loss, mut rounds) = (0, 0, 0);
        let (att, def, last_dice) = loop {
            let (ad, dd) = if blitz {
                ((self.armies[from] - 1).min(3), self.armies[to].min(2))
            } else {
                (dice, def_dice)
            };
            let (a, d, al, dl) = self.roll_round(ad, dd);
            self.armies[from] -= al;
            self.armies[to] -= dl;
            a_loss += al;
            d_loss += dl;
            rounds += 1;
            if !blitz || self.armies[to] == 0 || self.armies[from] < 2 {
                break (a, d, ad);
            }
        };
        if a_loss > 0 {
            self.buzz[ai] += 1;
        }
        if d_loss > 0 {
            self.buzz[di] += 1;
        }
        let conquered = self.armies[to] == 0;
        let mut eliminated = None;
        self.seq += 1;
        let line = format!(
            "{} attacks {} from {}: loses {}, kills {}.",
            self.names[ai], NAMES[to], NAMES[from], a_loss, d_loss
        );
        self.say(line);
        if conquered {
            self.owner[to] = ai;
            self.conquered = true;
            self.ouch[di] += 1;
            let line = format!("{} conquers {}!", self.names[ai], NAMES[to]);
            self.say(line);
            if self.owned(di) == 0 {
                self.alive[di] = false;
                let taken = std::mem::take(&mut self.hands[di]);
                let line = format!("{} has been eliminated by {} ({} cards taken).", self.names[di], self.names[ai], taken.len());
                self.say(line);
                self.hands[ai].extend(taken);
                eliminated = Some(self.order[di].clone());
            }
        }
        self.last = Some(Battle {
            seq: self.seq,
            from,
            to,
            attacker: self.order[ai].clone(),
            defender: self.order[di].clone(),
            att,
            def,
            a_loss,
            d_loss,
            rounds,
            blitz,
            conquered,
            eliminated: eliminated.clone(),
        });
        self.pending = None;
        if !conquered {
            return;
        }
        let max = self.armies[from] - 1;
        let min = last_dice.min(max).max(1);
        if self.owned(ai) == N {
            self.move_in(from, to, max);
            self.phase = Phase::Over;
            self.winner = Some(self.order[ai].clone());
            self.focus = Focus::default();
            let line = format!("{} conquers the world!", self.names[ai]);
            self.say(line);
            return;
        }
        if min == max {
            self.move_in(from, to, max);
            self.after_occupy(eliminated.is_some());
        } else {
            self.occupy = Some(Occupy { from, to, min, max });
            self.resume_attack = eliminated.is_some();
            self.phase = Phase::Occupy;
        }
    }

    fn move_in(&mut self, from: usize, to: usize, n: u32) {
        self.armies[from] -= n;
        self.armies[to] += n;
    }

    fn after_occupy(&mut self, eliminated: bool) {
        self.occupy = None;
        self.focus = Focus { from: None, to: None };
        // Classic rule: eliminating a player and so holding 6+ cards forces
        // trades (down to 4 or fewer) and placing those armies at once.
        if eliminated && self.hands[self.turn].len() >= 6 {
            self.phase = Phase::Reinforce;
            self.resume_attack = true;
            self.to_place = 0;
        } else {
            self.phase = Phase::Attack;
            self.resume_attack = false;
        }
    }

    fn place(&mut self, p: usize, t: usize, n: u32) -> bool {
        if t >= N || self.owner[t] != p || n == 0 {
            return false;
        }
        self.armies[t] += n;
        true
    }

    fn trade(&mut self, ids: &[u8]) {
        let p = self.turn;
        let mut idx: Vec<usize> = Vec::new();
        for id in ids {
            match self.hands[p].iter().position(|c| c.id == *id) {
                Some(i) if !idx.contains(&i) => idx.push(i),
                _ => return,
            }
        }
        let cards: Vec<Card> = idx.iter().map(|&i| self.hands[p][i]).collect();
        if !is_set(&cards) {
            return;
        }
        idx.sort_unstable_by(|a, b| b.cmp(a));
        for i in idx {
            self.hands[p].remove(i);
        }
        let value = self.next_value();
        self.trades += 1;
        self.to_place += value;
        let bonus_on = cards.iter().filter_map(|c| c.terr).map(|t| t as usize).find(|&t| self.owner[t] == p);
        if let Some(t) = bonus_on {
            self.armies[t] += 2;
        }
        self.discard.extend(cards.iter().copied());
        self.seq += 1;
        self.traded = Some(Traded { seq: self.seq, by: self.order[p].clone(), cards, armies: value, bonus_on });
        let line = match bonus_on {
            Some(t) => format!("{} trades cards for {} armies (+2 on {}).", self.names[p], value, NAMES[t]),
            None => format!("{} trades cards for {} armies.", self.names[p], value),
        };
        self.say(line);
    }

    fn setup_done(&mut self) {
        if self.setup_left.iter().all(|&x| x == 0) {
            self.say("Deployment complete. The war begins.".into());
            self.turn = 0;
            self.turn_no = 0;
            self.begin_turn();
        }
    }

    fn deal(order: Vec<String>, names: Vec<String>, rng: Rng, round: u32) -> State {
        let n = order.len().max(1);
        let mut rng = rng;
        let mut terrs: Vec<usize> = (0..N).collect();
        rng.shuffle(&mut terrs);
        let mut owner = vec![0; N];
        for (i, t) in terrs.iter().enumerate() {
            owner[*t] = i % n;
        }
        let mut deck = full_deck();
        rng.shuffle(&mut deck);
        let start = start_armies(n);
        let setup_left = (0..n).map(|p| start - owner.iter().filter(|&&o| o == p).count() as u32).collect();
        let mut s = State {
            phase: Phase::Setup,
            names,
            turn: 0,
            owner,
            armies: vec![1; N],
            alive: vec![true; n],
            setup_left,
            to_place: 0,
            hands: vec![vec![]; n],
            deck,
            discard: vec![],
            trades: 0,
            conquered: false,
            resume_attack: false,
            pending: None,
            occupy: None,
            last: None,
            traded: None,
            focus: Focus::default(),
            buzz: vec![0; n],
            ouch: vec![0; n],
            seq: 0,
            turn_no: 0,
            round,
            winner: None,
            log: vec![],
            rng,
            order,
        };
        let line = format!("Territories dealt to {} players. Deploy your armies.", n);
        s.say(line);
        s
    }
}

// ---------------------------------------------------------------- actions

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Setup or reinforce: put `n` armies on an own territory.
    Place { t: usize, n: u32 },
    /// Setup: deploy all remaining armies at random on own territories.
    Autoplace,
    /// Reinforce: trade in three cards (by card id).
    Trade { cards: Vec<u8> },
    /// End the current phase (reinforce → attack → fortify → next player).
    Next,
    /// What the current player is looking at, highlighted on the main screen.
    Focus { from: Option<usize>, to: Option<usize> },
    /// Attack with 1–3 dice; the defender then rolls.
    Attack { from: usize, to: usize, dice: u32 },
    /// Roll again and again (both sides max dice) until won or out of armies.
    Blitz { from: usize, to: usize },
    /// The defender rolls 1 or 2 dice.
    Defend { dice: u32 },
    /// Roll the defence with the most dice (defender, or attacker after a
    /// timeout). `seq` names the attack, so a late tap can't roll a newer one.
    Autodefend {
        #[serde(default)]
        seq: Option<u32>,
    },
    /// The attacker calls off an attack the defender hasn't rolled yet.
    Retreat,
    /// Armies to move into a conquered territory.
    Occupy { n: u32 },
    /// Move armies once along own territories, ending the turn.
    Fortify { from: usize, to: usize, n: u32 },
    Rematch,
}

pub struct Risk;

impl Game for Risk {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    const BOTS: bool = true;

    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        bot::step(state, pid)
    }

    fn setup(players: &[Player], seed: u64) -> State {
        let order: Vec<String> = players.iter().map(|p| p.pid.clone()).collect();
        let names = players.iter().map(|p| if p.name.is_empty() { p.pid.clone() } else { p.name.clone() }).collect();
        State::deal(order, names, Rng::new(seed), 1)
    }

    fn action(s: &mut State, pid: &str, a: Action) {
        let Some(me) = s.idx(pid) else { return };
        if !s.alive[me] && s.phase != Phase::Over {
            return;
        }
        let mine = s.turn == me;
        match (s.phase, a) {
            (Phase::Setup, Action::Place { t, n }) => {
                let n = n.min(s.setup_left[me]);
                if s.place(me, t, n) {
                    s.setup_left[me] -= n;
                    s.setup_done();
                }
            }
            (Phase::Setup, Action::Autoplace) => {
                let own: Vec<usize> = (0..N).filter(|&t| s.owner[t] == me).collect();
                while s.setup_left[me] > 0 {
                    let t = own[s.rng.below(own.len())];
                    s.armies[t] += 1;
                    s.setup_left[me] -= 1;
                }
                s.setup_done();
            }
            (Phase::Reinforce, Action::Place { t, n }) if mine => {
                let n = n.min(s.to_place);
                if s.place(me, t, n) {
                    s.to_place -= n;
                    s.focus = Focus { from: Some(t), to: None };
                }
            }
            (Phase::Reinforce, Action::Trade { cards }) if mine => s.trade(&cards),
            (Phase::Reinforce, Action::Next) if mine => {
                if s.to_place == 0 && !s.must_trade() {
                    s.phase = Phase::Attack;
                    s.resume_attack = false;
                    s.focus = Focus::default();
                }
            }
            (Phase::Reinforce | Phase::Attack | Phase::Fortify, Action::Focus { from, to }) if mine => {
                if s.pending.is_none() && from.map_or(true, |t| t < N) && to.map_or(true, |t| t < N) {
                    s.focus = Focus { from, to };
                }
            }
            (Phase::Attack, Action::Attack { from, to, dice }) if mine && s.pending.is_none() => {
                if from >= N || to >= N || s.owner[from] != me || s.owner[to] == me || !adjacent(from, to) {
                    return;
                }
                if dice < 1 || dice > 3 || dice + 1 > s.armies[from] {
                    return;
                }
                s.seq += 1;
                s.pending = Some(Pending {
                    seq: s.seq,
                    from,
                    to,
                    dice,
                    attacker: pid.into(),
                    defender: s.order[s.owner[to]].clone(),
                    max_def: s.armies[to].min(2),
                });
                s.focus = Focus { from: Some(from), to: Some(to) };
            }
            (Phase::Attack, Action::Blitz { from, to }) if mine && s.pending.is_none() => {
                if from >= N || to >= N || s.owner[from] != me || s.owner[to] == me || !adjacent(from, to) || s.armies[from] < 2 {
                    return;
                }
                s.focus = Focus { from: Some(from), to: Some(to) };
                s.battle(from, to, 0, 0, true);
            }
            (Phase::Attack, Action::Defend { dice }) => {
                let Some(p) = s.pending.clone() else { return };
                if p.defender != pid || dice < 1 || dice > p.max_def {
                    return;
                }
                s.battle(p.from, p.to, p.dice, dice, false);
            }
            (Phase::Attack, Action::Autodefend { seq }) => {
                let Some(p) = s.pending.clone() else { return };
                if (p.defender != pid && p.attacker != pid) || seq.is_some_and(|q| q != p.seq) {
                    return;
                }
                s.battle(p.from, p.to, p.dice, p.max_def, false);
            }
            (Phase::Attack, Action::Retreat) if mine => {
                s.pending = None;
            }
            (Phase::Attack, Action::Next) if mine && s.pending.is_none() => s.end_attack(),
            (Phase::Occupy, Action::Occupy { n }) if mine => {
                let Some(o) = s.occupy.clone() else { return };
                if n < o.min || n > o.max {
                    return;
                }
                s.move_in(o.from, o.to, n);
                let elim = s.resume_attack;
                s.after_occupy(elim);
            }
            (Phase::Fortify, Action::Fortify { from, to, n }) if mine => {
                if from >= N || to >= N || s.owner[from] != me || n < 1 || n >= s.armies[from] || !s.reachable(from).contains(&to) {
                    return;
                }
                s.move_in(from, to, n);
                let line = format!("{} moves {} armies from {} to {}.", s.names[me], n, NAMES[from], NAMES[to]);
                s.say(line);
                s.end_turn();
            }
            (Phase::Fortify, Action::Next) if mine => s.end_turn(),
            (Phase::Over, Action::Rematch) => {
                let mut order = s.order.clone();
                let mut names = s.names.clone();
                order.rotate_left(1);
                names.rotate_left(1);
                let rng = s.rng.clone();
                *s = State::deal(order, names, rng, s.round + 1);
            }
            _ => {}
        }
    }

    fn public_view(s: &State) -> Public {
        let players = s
            .order
            .iter()
            .enumerate()
            .map(|(i, pid)| PlayerInfo {
                pid: pid.clone(),
                terr: s.owned(i),
                armies: s.total(i),
                cards: s.hands[i].len(),
                alive: s.alive[i],
                income: s.income(i),
                setup_left: s.setup_left[i],
                continents: (0..CONTS.len()).filter(|&c| s.holds_continent(i, c)).collect(),
            })
            .collect();
        Public {
            phase: s.phase,
            order: s.order.clone(),
            turn: s.order[s.turn].clone(),
            terr: (0..N).map(|t| Terr { owner: s.order[s.owner[t]].clone(), armies: s.armies[t] }).collect(),
            players,
            to_place: s.to_place,
            next_trade: s.next_value(),
            deck: s.deck.len(),
            pending: s.pending.clone(),
            occupy: s.occupy.clone(),
            last: s.last.clone(),
            traded: s.traded.clone(),
            focus: s.focus.clone(),
            resume_attack: s.resume_attack,
            log: s.log.clone(),
            winner: s.winner.clone(),
            round: s.round,
            turn_no: s.turn_no,
            map: map_info(),
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(me) = s.idx(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let my_turn = s.turn == me && s.alive[me];
        let hand: Vec<HandCard> = s.hands[me]
            .iter()
            .map(|c| HandCard {
                id: c.id,
                terr: c.terr,
                kind: c.kind,
                kind_name: KINDS[c.kind as usize].into(),
                name: c.terr.map(|t| NAMES[t as usize].to_string()),
                owned: c.terr.is_some_and(|t| s.owner[t as usize] == me),
            })
            .collect();
        let own: Vec<usize> = (0..N).filter(|&t| s.owner[t] == me).collect();
        let mut place = vec![];
        let mut attack = vec![];
        let mut fortify = vec![];
        let mut defend = None;
        match s.phase {
            Phase::Setup if s.setup_left[me] > 0 => place = own.clone(),
            Phase::Reinforce if my_turn && s.to_place > 0 => place = own.clone(),
            Phase::Attack if my_turn && s.pending.is_none() => {
                for &t in &own {
                    if s.armies[t] < 2 {
                        continue;
                    }
                    let targets: Vec<usize> = neighbours(t).into_iter().filter(|&n| s.owner[n] != me).collect();
                    if !targets.is_empty() {
                        attack.push(Source { t, targets, max: (s.armies[t] - 1).min(3) });
                    }
                }
            }
            Phase::Fortify if my_turn => {
                for &t in &own {
                    if s.armies[t] < 2 {
                        continue;
                    }
                    let targets = s.reachable(t);
                    if !targets.is_empty() {
                        fortify.push(Source { t, targets, max: s.armies[t] - 1 });
                    }
                }
            }
            _ => {}
        }
        if let Some(p) = &s.pending {
            if p.defender == pid {
                defend = Some(p.max_def);
            }
        }
        let best_set = best_set(&s.hands[me], |t| s.owner[t] == me);
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                my_turn,
                hand,
                best_set,
                can_trade: my_turn && s.phase == Phase::Reinforce,
                must_trade: my_turn && s.phase == Phase::Reinforce && s.must_trade(),
                place,
                attack,
                fortify,
                defend,
                buzz: s.buzz[me],
                ouch: s.ouch[me],
                setup_left: s.setup_left[me],
            }),
        }
    }
}

/// The set worth trading: prefers keeping wilds, then a +2 territory bonus.
pub fn best_set(hand: &[Card], owns: impl Fn(usize) -> bool) -> Option<Vec<u8>> {
    let mut best: Option<(i32, Vec<u8>)> = None;
    for i in 0..hand.len() {
        for j in i + 1..hand.len() {
            for k in j + 1..hand.len() {
                let set = [hand[i], hand[j], hand[k]];
                if !is_set(&set) {
                    continue;
                }
                let wilds = set.iter().filter(|c| c.kind == 3).count() as i32;
                let bonus = set.iter().any(|c| c.terr.is_some_and(|t| owns(t as usize))) as i32;
                let score = bonus - 2 * wilds;
                if best.as_ref().map_or(true, |(b, _)| score > *b) {
                    best = Some((score, set.iter().map(|c| c.id).collect()));
                }
            }
        }
    }
    best.map(|(_, ids)| ids)
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct MapInfo {
    pub names: Vec<&'static str>,
    pub xy: Vec<[i32; 2]>,
    pub cont: Vec<usize>,
    pub edges: Vec<[usize; 2]>,
    pub conts: Vec<(&'static str, u32)>,
}

pub fn map_info() -> MapInfo {
    MapInfo {
        names: NAMES.to_vec(),
        xy: XY.to_vec(),
        cont: CONT.to_vec(),
        edges: EDGES.to_vec(),
        conts: CONTS.to_vec(),
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Terr {
    pub owner: String,
    pub armies: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct PlayerInfo {
    pub pid: String,
    pub terr: usize,
    pub armies: u32,
    pub cards: usize,
    pub alive: bool,
    pub income: u32,
    pub setup_left: u32,
    pub continents: Vec<usize>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub phase: Phase,
    pub order: Vec<String>,
    pub turn: String,
    pub terr: Vec<Terr>,
    pub players: Vec<PlayerInfo>,
    pub to_place: u32,
    pub next_trade: u32,
    pub deck: usize,
    pub pending: Option<Pending>,
    pub occupy: Option<Occupy>,
    pub last: Option<Battle>,
    pub traded: Option<Traded>,
    pub focus: Focus,
    pub resume_attack: bool,
    pub log: Vec<String>,
    pub winner: Option<String>,
    pub round: u32,
    pub turn_no: u32,
    pub map: MapInfo,
}

#[derive(Clone, Debug, Serialize)]
pub struct HandCard {
    pub id: u8,
    pub terr: Option<u8>,
    pub kind: u8,
    pub kind_name: String,
    pub name: Option<String>,
    /// You own the territory on the card (+2 armies there when traded).
    pub owned: bool,
}

/// A territory you can act from and where to.
#[derive(Clone, Debug, Serialize)]
pub struct Source {
    pub t: usize,
    pub targets: Vec<usize>,
    /// Most dice (attack) or armies (fortify) you can use from here.
    pub max: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub my_turn: bool,
    pub hand: Vec<HandCard>,
    pub best_set: Option<Vec<u8>>,
    pub can_trade: bool,
    pub must_trade: bool,
    /// Territories you may place armies on now.
    pub place: Vec<usize>,
    pub attack: Vec<Source>,
    pub fortify: Vec<Source>,
    /// You are being attacked: the most dice you may defend with.
    pub defend: Option<u32>,
    pub buzz: u32,
    pub ouch: u32,
    pub setup_left: u32,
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

export_game!(Risk);

mod bot;

#[cfg(test)]
mod tests;
