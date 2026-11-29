//! Monopoly, on the classic Atlantic City board.
//!
//! The main screen shows the board, tokens, dice, cards and everyone's cash. Each
//! phone holds its owner's decisions: rolling, buying, sealed auction bids,
//! building, mortgaging, trades and debts. Sealed bids, the contents of a
//! trade offer and the order of the card decks never reach the main screen.

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

// ------------------------------------------------------------------ board

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Go,
    Prop,
    Rail,
    Util,
    Chest,
    Chance,
    Tax,
    Jail,
    Parking,
    GoToJail,
}

pub struct Square {
    pub name: &'static str,
    pub kind: Kind,
    /// 0..=7 colour groups, 8 railroads, 9 utilities, 255 none.
    pub group: u8,
    pub price: i64,
    pub house: i64,
    pub rent: [i64; 6],
}

const fn sq(name: &'static str, kind: Kind) -> Square {
    Square { name, kind, group: 255, price: 0, house: 0, rent: [0; 6] }
}
const fn prop(name: &'static str, group: u8, price: i64, house: i64, rent: [i64; 6]) -> Square {
    Square { name, kind: Kind::Prop, group, price, house, rent }
}
const fn rail(name: &'static str) -> Square {
    Square { name, kind: Kind::Rail, group: 8, price: 200, house: 0, rent: [0; 6] }
}
const fn util(name: &'static str) -> Square {
    Square { name, kind: Kind::Util, group: 9, price: 150, house: 0, rent: [0; 6] }
}
const fn tax(name: &'static str, amount: i64) -> Square {
    Square { name, kind: Kind::Tax, group: 255, price: amount, house: 0, rent: [0; 6] }
}

pub const BOARD: [Square; 40] = [
    sq("GO", Kind::Go),
    prop("Mediterranean Ave", 0, 60, 50, [2, 10, 30, 90, 160, 250]),
    sq("Community Chest", Kind::Chest),
    prop("Baltic Ave", 0, 60, 50, [4, 20, 60, 180, 320, 450]),
    tax("Income Tax", 200),
    rail("Reading Railroad"),
    prop("Oriental Ave", 1, 100, 50, [6, 30, 90, 270, 400, 550]),
    sq("Chance", Kind::Chance),
    prop("Vermont Ave", 1, 100, 50, [6, 30, 90, 270, 400, 550]),
    prop("Connecticut Ave", 1, 120, 50, [8, 40, 100, 300, 450, 600]),
    sq("Jail", Kind::Jail),
    prop("St. Charles Place", 2, 140, 100, [10, 50, 150, 450, 625, 750]),
    util("Electric Company"),
    prop("States Ave", 2, 140, 100, [10, 50, 150, 450, 625, 750]),
    prop("Virginia Ave", 2, 160, 100, [12, 60, 180, 500, 700, 900]),
    rail("Pennsylvania Railroad"),
    prop("St. James Place", 3, 180, 100, [14, 70, 200, 550, 750, 950]),
    sq("Community Chest", Kind::Chest),
    prop("Tennessee Ave", 3, 180, 100, [14, 70, 200, 550, 750, 950]),
    prop("New York Ave", 3, 200, 100, [16, 80, 220, 600, 800, 1000]),
    sq("Free Parking", Kind::Parking),
    prop("Kentucky Ave", 4, 220, 150, [18, 90, 250, 700, 875, 1050]),
    sq("Chance", Kind::Chance),
    prop("Indiana Ave", 4, 220, 150, [18, 90, 250, 700, 875, 1050]),
    prop("Illinois Ave", 4, 240, 150, [20, 100, 300, 750, 925, 1100]),
    rail("B&O Railroad"),
    prop("Atlantic Ave", 5, 260, 150, [22, 110, 330, 800, 975, 1150]),
    prop("Ventnor Ave", 5, 260, 150, [22, 110, 330, 800, 975, 1150]),
    util("Water Works"),
    prop("Marvin Gardens", 5, 280, 150, [24, 120, 360, 850, 1025, 1200]),
    sq("Go To Jail", Kind::GoToJail),
    prop("Pacific Ave", 6, 300, 200, [26, 130, 390, 900, 1100, 1275]),
    prop("North Carolina Ave", 6, 300, 200, [26, 130, 390, 900, 1100, 1275]),
    sq("Community Chest", Kind::Chest),
    prop("Pennsylvania Ave", 6, 320, 200, [28, 150, 450, 1000, 1200, 1400]),
    rail("Short Line"),
    sq("Chance", Kind::Chance),
    prop("Park Place", 7, 350, 200, [35, 175, 500, 1100, 1300, 1500]),
    tax("Luxury Tax", 100),
    prop("Boardwalk", 7, 400, 200, [50, 200, 600, 1400, 1700, 2000]),
];

pub const GROUPS: [&str; 10] =
    ["Brown", "Light Blue", "Pink", "Orange", "Red", "Yellow", "Green", "Dark Blue", "Railroads", "Utilities"];

pub const START_CASH: i64 = 1500;
pub const GO_SALARY: i64 = 200;
pub const BAIL: i64 = 50;
pub const JAIL: u8 = 10;
pub const HOUSES: u8 = 32;
pub const HOTELS: u8 = 12;
/// Rent at or above this makes the payer's phone buzz.
pub const BIG_RENT: i64 = 100;

pub fn members(group: u8) -> impl Iterator<Item = usize> {
    (0..40).filter(move |&i| BOARD[i].group == group)
}

fn ownable(i: usize) -> bool {
    matches!(BOARD[i].kind, Kind::Prop | Kind::Rail | Kind::Util)
}

pub fn mortgage_value(i: usize) -> i64 {
    BOARD[i].price / 2
}

/// Lifting a mortgage costs its value plus 10% interest, rounded up.
pub fn unmortgage_cost(i: usize) -> i64 {
    (BOARD[i].price * 55 + 99) / 100
}

// ------------------------------------------------------------------ cards

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Deck {
    Chance,
    Chest,
}

const CHANCE: [&str; 16] = [
    "Advance to Boardwalk.",
    "Advance to GO. Collect $200.",
    "Advance to Illinois Ave. If you pass GO, collect $200.",
    "Advance to St. Charles Place. If you pass GO, collect $200.",
    "Advance to the nearest Railroad. If owned, pay the owner twice the rent.",
    "Advance to the nearest Railroad. If owned, pay the owner twice the rent.",
    "Advance to the nearest Utility. If owned, roll and pay 10x the dice.",
    "Bank pays you a dividend of $50.",
    "Get Out of Jail Free. Keep this card until needed.",
    "Go back 3 spaces.",
    "Go directly to Jail. Do not pass GO.",
    "General repairs: pay $25 per house and $100 per hotel.",
    "Speeding fine: pay $15.",
    "Take a trip to Reading Railroad. If you pass GO, collect $200.",
    "You are elected Chairman of the Board. Pay each player $50.",
    "Your building loan matures. Collect $150.",
];

const CHEST: [&str; 16] = [
    "Advance to GO. Collect $200.",
    "Bank error in your favour. Collect $200.",
    "Doctor's fee. Pay $50.",
    "From sale of stock you get $50.",
    "Get Out of Jail Free. Keep this card until needed.",
    "Go directly to Jail. Do not pass GO.",
    "Holiday fund matures. Collect $100.",
    "Income tax refund. Collect $20.",
    "It is your birthday. Collect $10 from every player.",
    "Life insurance matures. Collect $100.",
    "Pay hospital fees of $100.",
    "Pay school fees of $50.",
    "Receive $25 consultancy fee.",
    "Street repairs: pay $40 per house and $115 per hotel.",
    "You won second prize in a beauty contest. Collect $10.",
    "You inherit $100.",
];

const GOOJF_CHANCE: u8 = 8;
const GOOJF_CHEST: u8 = 4;

fn card_text(deck: Deck, id: u8) -> &'static str {
    match deck {
        Deck::Chance => CHANCE[id as usize],
        Deck::Chest => CHEST[id as usize],
    }
}

// ------------------------------------------------------------------ state

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Pl {
    pub pid: String,
    pub name: String,
    pub cash: i64,
    pub pos: u8,
    pub jail: bool,
    /// Failed attempts to roll doubles in jail.
    pub jail_turns: u8,
    /// Get Out of Jail Free cards held, by the deck they came from.
    pub cards: Vec<Deck>,
    pub bankrupt: bool,
    /// Bumped on big moments (big rent, jail, bankruptcy) so the phone vibrates.
    pub buzz: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Trade {
    pub from: usize,
    pub to: usize,
    pub give: Vec<u8>,
    pub get: Vec<u8>,
    pub give_cash: i64,
    pub get_cash: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Debt {
    pub from: usize,
    /// None = the bank.
    pub to: Option<usize>,
    pub amount: i64,
    pub why: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Phase {
    /// The current player may roll (or get out of jail), manage and trade.
    Roll,
    /// The current player landed on an unowned deed.
    Buy { sq: u8 },
    /// Sealed bids, one per player (None = not yet bid).
    Auction { sq: u8, bids: Vec<Option<i64>> },
    /// `debts[0]` must be paid or its payer goes bankrupt.
    Debt,
    /// The roll is resolved; the current player may manage, trade, end the turn.
    After,
    /// A trade offer waits for its recipient.
    Offer { trade: Trade, after: bool },
    Over { winner: usize },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Ev {
    Roll { pid: String, dice: [u8; 2] },
    Move { pid: String, from: u8, to: u8, steps: i8 },
    Go { pid: String },
    Jail { pid: String },
    Free { pid: String, how: String },
    Card { pid: String, deck: Deck, text: String },
    Pay { from: String, to: Option<String>, amount: i64, why: String },
    Buy { pid: String, sq: u8, price: i64 },
    Auction { sq: u8, winner: Option<String>, price: i64, bids: Vec<(String, i64)> },
    Build { pid: String, sq: u8, houses: u8 },
    Trade { from: String, to: String, text: String },
    Bankrupt { pid: String, to: Option<String> },
    Win { pid: String },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Event {
    pub n: u32,
    #[serde(flatten)]
    pub ev: Ev,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub order: Vec<String>,
    pub players: Vec<Pl>,
    pub cur: usize,
    pub phase: Phase,
    pub owner: Vec<Option<usize>>,
    pub houses: Vec<u8>,
    pub mortgaged: Vec<bool>,
    pub house_supply: u8,
    pub hotel_supply: u8,
    pub chance: Vec<u8>,
    pub chest: Vec<u8>,
    pub dice: [u8; 2],
    pub doubles: u8,
    /// Rolled doubles: roll again once this roll is resolved.
    pub again: bool,
    /// Steps still to move once the debts are settled (after a forced bail).
    pub pending_move: Option<u8>,
    pub debts: Vec<Debt>,
    pub turn: u32,
    pub round: u32,
    pub evn: u32,
    pub events: Vec<Event>,
    pub log: Vec<String>,
    pub last_card: Option<(Deck, String)>,
    /// Who last proposed a trade, and in which turn (bots offer once a turn).
    #[serde(default)]
    pub last_offer: Option<(usize, u32)>,
    pub rng: Rng,
}

// ------------------------------------------------------------------ rules

fn fresh_decks(rng: &mut Rng) -> (Vec<u8>, Vec<u8>) {
    let mut a: Vec<u8> = (0..16).collect();
    let mut b: Vec<u8> = (0..16).collect();
    rng.shuffle(&mut a);
    rng.shuffle(&mut b);
    (a, b)
}

fn new_state(players: Vec<(String, String)>, rng: Rng, round: u32) -> State {
    let mut rng = rng;
    let (chance, chest) = fresh_decks(&mut rng);
    let mut s = State {
        order: players.iter().map(|p| p.0.clone()).collect(),
        players: players
            .into_iter()
            .map(|(pid, name)| Pl {
                pid,
                name,
                cash: START_CASH,
                pos: 0,
                jail: false,
                jail_turns: 0,
                cards: vec![],
                bankrupt: false,
                buzz: 0,
            })
            .collect(),
        cur: 0,
        phase: Phase::Roll,
        owner: vec![None; 40],
        houses: vec![0; 40],
        mortgaged: vec![false; 40],
        house_supply: HOUSES,
        hotel_supply: HOTELS,
        chance,
        chest,
        dice: [0, 0],
        doubles: 0,
        again: false,
        pending_move: None,
        debts: vec![],
        turn: 1,
        round,
        evn: 0,
        events: vec![],
        log: vec![],
        last_card: None,
        last_offer: None,
        rng,
    };
    let first = s.players[0].name.clone();
    s.say(format!("{first} goes first."));
    s
}

impl State {
    fn idx(&self, pid: &str) -> Option<usize> {
        self.order.iter().position(|p| p == pid)
    }
    fn nm(&self, p: usize) -> String {
        self.players[p].name.clone()
    }
    fn pid(&self, p: usize) -> String {
        self.players[p].pid.clone()
    }
    fn alive(&self) -> Vec<usize> {
        (0..self.players.len()).filter(|&p| !self.players[p].bankrupt).collect()
    }
    fn say(&mut self, line: String) {
        self.log.push(line);
        let n = self.log.len();
        if n > 14 {
            self.log.drain(0..n - 14);
        }
    }
    fn ev(&mut self, ev: Ev) {
        self.evn += 1;
        self.events.push(Event { n: self.evn, ev });
        let n = self.events.len();
        if n > 40 {
            self.events.drain(0..n - 40);
        }
    }
    fn over(&self) -> bool {
        matches!(self.phase, Phase::Over { .. })
    }

    // ------------------------------------------------------------ queries

    fn owns_group(&self, p: usize, group: u8) -> bool {
        members(group).all(|i| self.owner[i] == Some(p))
    }
    fn group_has_buildings(&self, group: u8) -> bool {
        group < 8 && members(group).any(|i| self.houses[i] > 0)
    }
    fn count_owned(&self, p: usize, group: u8) -> usize {
        members(group).filter(|&i| self.owner[i] == Some(p)).count()
    }

    /// Rent for landing on `i` with `dice` showing (no card multipliers).
    pub fn rent(&self, i: usize, dice: i64) -> i64 {
        let Some(o) = self.owner[i] else { return 0 };
        if self.mortgaged[i] {
            return 0;
        }
        let q = &BOARD[i];
        match q.kind {
            Kind::Prop => {
                let h = self.houses[i] as usize;
                if h == 0 && self.owns_group(o, q.group) {
                    q.rent[0] * 2
                } else {
                    q.rent[h]
                }
            }
            Kind::Rail => 25 << (self.count_owned(o, 8).max(1) - 1),
            Kind::Util => dice * if self.count_owned(o, 9) == 2 { 10 } else { 4 },
            _ => 0,
        }
    }

    pub fn worth(&self, p: usize) -> i64 {
        let mut w = self.players[p].cash;
        for i in 0..40 {
            if self.owner[i] == Some(p) {
                w += if self.mortgaged[i] { mortgage_value(i) } else { BOARD[i].price };
                w += self.houses[i] as i64 * BOARD[i].house;
            }
        }
        w
    }

    fn manager(&self) -> Option<usize> {
        match self.phase {
            Phase::Roll | Phase::After | Phase::Buy { .. } => Some(self.cur),
            Phase::Debt => self.debts.first().map(|d| d.from),
            _ => None,
        }
    }
    fn calm(&self) -> bool {
        matches!(self.phase, Phase::Roll | Phase::After)
    }

    pub fn can_build(&self, p: usize, i: usize) -> bool {
        let q = &BOARD[i];
        if !self.calm() || self.manager() != Some(p) || q.kind != Kind::Prop || !self.owns_group(p, q.group) {
            return false;
        }
        if members(q.group).any(|j| self.mortgaged[j]) {
            return false;
        }
        let h = self.houses[i];
        let min = members(q.group).map(|j| self.houses[j]).min().unwrap_or(0);
        if h >= 5 || h != min || self.players[p].cash < q.house {
            return false;
        }
        if h == 4 { self.hotel_supply > 0 } else { self.house_supply > 0 }
    }

    pub fn can_sell(&self, p: usize, i: usize) -> bool {
        let q = &BOARD[i];
        if self.manager() != Some(p) || self.owner[i] != Some(p) || q.kind != Kind::Prop || self.houses[i] == 0 {
            return false;
        }
        let max = members(q.group).map(|j| self.houses[j]).max().unwrap_or(0);
        self.houses[i] == max
    }

    pub fn can_mortgage(&self, p: usize, i: usize) -> bool {
        self.manager() == Some(p)
            && ownable(i)
            && self.owner[i] == Some(p)
            && !self.mortgaged[i]
            && !self.group_has_buildings(BOARD[i].group)
    }

    pub fn can_unmortgage(&self, p: usize, i: usize) -> bool {
        self.calm()
            && self.manager() == Some(p)
            && self.owner[i] == Some(p)
            && self.mortgaged[i]
            && self.players[p].cash >= unmortgage_cost(i)
    }

    pub fn tradeable(&self, i: usize) -> bool {
        ownable(i) && self.owner[i].is_some() && !self.group_has_buildings(BOARD[i].group)
    }

    pub fn trade_valid(&self, t: &Trade) -> bool {
        let n = self.players.len();
        if t.from >= n || t.to >= n || t.from == t.to || self.players[t.from].bankrupt || self.players[t.to].bankrupt {
            return false;
        }
        if t.give_cash < 0 || t.get_cash < 0 || t.give_cash > self.players[t.from].cash || t.get_cash > self.players[t.to].cash {
            return false;
        }
        if t.give.is_empty() && t.get.is_empty() {
            return false; // cash for cash is no deal
        }
        let mut seen = [false; 40];
        for (list, who) in [(&t.give, t.from), (&t.get, t.to)] {
            for &i in list.iter() {
                let i = i as usize;
                if i >= 40 || seen[i] || self.owner[i] != Some(who) || !self.tradeable(i) {
                    return false;
                }
                seen[i] = true;
            }
        }
        true
    }

    // ------------------------------------------------------------ money

    fn give_cash(&mut self, p: usize, amount: i64) {
        self.players[p].cash += amount;
    }

    /// Payer pays now if they can, otherwise the debt is queued.
    fn charge(&mut self, from: usize, amount: i64, to: Option<usize>, why: &str) {
        if amount <= 0 {
            return;
        }
        if self.players[from].cash >= amount {
            self.transfer(from, amount, to, why);
        } else {
            let who = self.nm(from);
            self.say(format!("{who} is short of ${amount} for {why}."));
            self.debts.push(Debt { from, to, amount, why: why.into() });
        }
    }

    fn transfer(&mut self, from: usize, amount: i64, to: Option<usize>, why: &str) {
        self.players[from].cash -= amount;
        if let Some(t) = to {
            self.players[t].cash += amount;
        }
        let (a, b) = (self.nm(from), to.map(|t| self.nm(t)).unwrap_or_else(|| "the bank".into()));
        self.say(format!("{a} pays ${amount} to {b} ({why})."));
        if to.is_some() && amount >= BIG_RENT {
            self.players[from].buzz += 1;
        }
        let (fp, tp) = (self.pid(from), to.map(|t| self.pid(t)));
        self.ev(Ev::Pay { from: fp, to: tp, amount, why: why.into() });
    }

    // ------------------------------------------------------------ moving

    fn advance(&mut self, p: usize, steps: i64) {
        let from = self.players[p].pos;
        let to = (from as i64 + steps).rem_euclid(40) as u8;
        self.players[p].pos = to;
        let pid = self.pid(p);
        self.ev(Ev::Move { pid: pid.clone(), from, to, steps: steps as i8 });
        if steps > 0 && (from as i64 + steps) >= 40 {
            self.players[p].cash += GO_SALARY;
            let n = self.nm(p);
            self.say(format!("{n} passes GO and collects $200."));
            self.ev(Ev::Go { pid });
        }
    }

    fn advance_to(&mut self, p: usize, target: u8) {
        let from = self.players[p].pos;
        let steps = (target as i64 - from as i64).rem_euclid(40);
        let steps = if steps == 0 { 40 } else { steps };
        self.advance(p, steps);
    }

    fn send_to_jail(&mut self, p: usize) {
        let pl = &mut self.players[p];
        pl.pos = JAIL;
        pl.jail = true;
        pl.jail_turns = 0;
        pl.buzz += 1;
        if p == self.cur {
            self.again = false;
            self.doubles = 0;
        }
        let n = self.nm(p);
        self.say(format!("{n} goes to Jail!"));
        let pid = self.pid(p);
        self.ev(Ev::Jail { pid });
    }

    fn land(&mut self, p: usize, special: Special) {
        let i = self.players[p].pos as usize;
        let q = &BOARD[i];
        let who = self.nm(p);
        match q.kind {
            Kind::Prop | Kind::Rail | Kind::Util => match self.owner[i] {
                None => {
                    self.say(format!("{who} lands on {}, for sale at ${}.", q.name, q.price));
                    self.phase = Phase::Buy { sq: i as u8 };
                }
                Some(o) if o == p => {}
                Some(o) => {
                    if self.mortgaged[i] {
                        self.say(format!("{} is mortgaged: no rent.", q.name));
                        return;
                    }
                    let sum = (self.dice[0] + self.dice[1]) as i64;
                    let rent = match special {
                        Special::RailDouble => self.rent(i, sum) * 2,
                        Special::UtilTen => {
                            let d = [self.rng.d6(), self.rng.d6()];
                            self.dice = d;
                            let pid = self.pid(p);
                            self.ev(Ev::Roll { pid, dice: d });
                            self.say(format!("{who} rolls {}+{} for the utility.", d[0], d[1]));
                            (d[0] + d[1]) as i64 * 10
                        }
                        Special::None => self.rent(i, sum),
                    };
                    self.charge(p, rent, Some(o), &format!("rent on {}", q.name));
                }
            },
            Kind::Tax => self.charge(p, q.price, None, q.name),
            Kind::Chance => self.draw(p, Deck::Chance),
            Kind::Chest => self.draw(p, Deck::Chest),
            Kind::GoToJail => self.send_to_jail(p),
            Kind::Go | Kind::Jail | Kind::Parking => {}
        }
    }

    fn draw(&mut self, p: usize, deck: Deck) {
        let pile = match deck {
            Deck::Chance => &mut self.chance,
            Deck::Chest => &mut self.chest,
        };
        if pile.is_empty() {
            return;
        }
        let id = pile.remove(0);
        let keep = (deck == Deck::Chance && id == GOOJF_CHANCE) || (deck == Deck::Chest && id == GOOJF_CHEST);
        if !keep {
            pile.push(id);
        }
        let text = card_text(deck, id);
        let who = self.nm(p);
        let label = if deck == Deck::Chance { "Chance" } else { "Community Chest" };
        self.say(format!("{who} draws {label}: {text}"));
        self.last_card = Some((deck, text.into()));
        let pid = self.pid(p);
        self.ev(Ev::Card { pid, deck, text: text.into() });
        if keep {
            self.players[p].cards.push(deck);
            return;
        }
        match (deck, id) {
            (Deck::Chance, 0) => self.move_and_land(p, 39, Special::None),
            (Deck::Chance, 1) | (Deck::Chest, 0) => self.move_and_land(p, 0, Special::None),
            (Deck::Chance, 2) => self.move_and_land(p, 24, Special::None),
            (Deck::Chance, 3) => self.move_and_land(p, 11, Special::None),
            (Deck::Chance, 4) | (Deck::Chance, 5) => {
                let pos = self.players[p].pos;
                let t = [5u8, 15, 25, 35].into_iter().find(|&r| r > pos).unwrap_or(5);
                self.move_and_land(p, t, Special::RailDouble);
            }
            (Deck::Chance, 6) => {
                let pos = self.players[p].pos;
                let t = if pos < 12 || pos >= 28 { 12 } else { 28 };
                self.move_and_land(p, t, Special::UtilTen);
            }
            (Deck::Chance, 7) => self.give_cash(p, 50),
            (Deck::Chance, 9) => {
                self.advance(p, -3);
                self.land(p, Special::None);
            }
            (Deck::Chance, 10) | (Deck::Chest, 5) => self.send_to_jail(p),
            (Deck::Chance, 11) => self.repairs(p, 25, 100),
            (Deck::Chance, 12) => self.charge(p, 15, None, "a speeding fine"),
            (Deck::Chance, 13) => self.move_and_land(p, 5, Special::None),
            (Deck::Chance, 14) => {
                for o in self.alive() {
                    if o != p {
                        self.charge(p, 50, Some(o), "the chairman's fee");
                    }
                }
            }
            (Deck::Chance, 15) => self.give_cash(p, 150),
            (Deck::Chest, 1) => self.give_cash(p, 200),
            (Deck::Chest, 2) => self.charge(p, 50, None, "the doctor's fee"),
            (Deck::Chest, 3) => self.give_cash(p, 50),
            (Deck::Chest, 6) => self.give_cash(p, 100),
            (Deck::Chest, 7) => self.give_cash(p, 20),
            (Deck::Chest, 8) => {
                for o in self.alive() {
                    if o != p {
                        self.charge(o, 10, Some(p), "a birthday present");
                    }
                }
            }
            (Deck::Chest, 9) => self.give_cash(p, 100),
            (Deck::Chest, 10) => self.charge(p, 100, None, "hospital fees"),
            (Deck::Chest, 11) => self.charge(p, 50, None, "school fees"),
            (Deck::Chest, 12) => self.give_cash(p, 25),
            (Deck::Chest, 13) => self.repairs(p, 40, 115),
            (Deck::Chest, 14) => self.give_cash(p, 10),
            (Deck::Chest, 15) => self.give_cash(p, 100),
            _ => {}
        }
    }

    fn repairs(&mut self, p: usize, per_house: i64, per_hotel: i64) {
        let mut total = 0;
        for i in 0..40 {
            if self.owner[i] == Some(p) {
                total += match self.houses[i] {
                    5 => per_hotel,
                    h => h as i64 * per_house,
                };
            }
        }
        self.charge(p, total, None, "repairs");
    }

    fn move_and_land(&mut self, p: usize, target: u8, special: Special) {
        self.advance_to(p, target);
        self.land(p, special);
    }

    /// Carries the turn on until someone has to decide something.
    fn settle(&mut self) {
        loop {
            if self.over() {
                return;
            }
            self.debts.retain(|d| !self.players[d.from].bankrupt);
            if !self.debts.is_empty() {
                self.phase = Phase::Debt;
                return;
            }
            if matches!(self.phase, Phase::Buy { .. } | Phase::Auction { .. }) {
                return;
            }
            if let Some(n) = self.pending_move.take() {
                let p = self.cur;
                if !self.players[p].bankrupt {
                    self.advance(p, n as i64);
                    self.land(p, Special::None);
                }
                continue;
            }
            break;
        }
        let p = self.cur;
        if self.players[p].bankrupt {
            self.next_turn();
        } else if self.again && !self.players[p].jail {
            self.again = false;
            let n = self.nm(p);
            self.say(format!("Doubles! {n} rolls again."));
            self.phase = Phase::Roll;
        } else {
            self.again = false;
            self.phase = Phase::After;
        }
    }

    fn next_turn(&mut self) {
        let alive = self.alive();
        if alive.len() <= 1 {
            let w = alive.first().copied().unwrap_or(self.cur);
            self.win(w);
            return;
        }
        let n = self.players.len();
        let mut c = self.cur;
        loop {
            c = (c + 1) % n;
            if !self.players[c].bankrupt {
                break;
            }
        }
        if c <= self.cur {
            self.turn += 1;
        }
        self.cur = c;
        self.doubles = 0;
        self.again = false;
        self.pending_move = None;
        self.phase = Phase::Roll;
        let name = self.nm(c);
        self.say(format!("{name}'s turn."));
    }

    fn win(&mut self, w: usize) {
        self.phase = Phase::Over { winner: w };
        let n = self.nm(w);
        self.say(format!("{n} wins the game!"));
        let pid = self.pid(w);
        self.ev(Ev::Win { pid });
    }

    // ------------------------------------------------------------ bankruptcy

    fn go_bankrupt(&mut self, p: usize) {
        let to = self.debts.first().filter(|d| d.from == p).and_then(|d| d.to);
        let who = self.nm(p);
        // Buildings go back to the bank at half price.
        let mut cash = self.players[p].cash;
        for i in 0..40 {
            if self.owner[i] == Some(p) && self.houses[i] > 0 {
                let h = self.houses[i];
                cash += h as i64 * BOARD[i].house / 2;
                if h == 5 {
                    self.hotel_supply += 1;
                } else {
                    self.house_supply += h;
                }
                self.houses[i] = 0;
            }
        }
        self.players[p].cash = 0;
        let cards = std::mem::take(&mut self.players[p].cards);
        match to {
            Some(c) => {
                self.players[c].cash += cash;
                for i in 0..40 {
                    if self.owner[i] == Some(p) {
                        self.owner[i] = Some(c);
                    }
                }
                self.players[c].cards.extend(cards);
                let cn = self.nm(c);
                self.say(format!("{who} is bankrupt! Everything goes to {cn}."));
            }
            None => {
                for i in 0..40 {
                    if self.owner[i] == Some(p) {
                        self.owner[i] = None;
                        self.mortgaged[i] = false;
                    }
                }
                for d in cards {
                    match d {
                        Deck::Chance => self.chance.push(GOOJF_CHANCE),
                        Deck::Chest => self.chest.push(GOOJF_CHEST),
                    }
                }
                self.say(format!("{who} is bankrupt! Everything goes back to the bank."));
            }
        }
        self.players[p].bankrupt = true;
        self.players[p].jail = false;
        self.players[p].buzz += 1;
        // Debts owed *to* the bankrupt player are cancelled.
        self.debts.retain(|d| d.from != p && d.to != Some(p));
        let (pid, tp) = (self.pid(p), to.map(|c| self.pid(c)));
        self.ev(Ev::Bankrupt { pid, to: tp });
        if self.alive().len() == 1 {
            let w = self.alive()[0];
            self.win(w);
        }
    }

    // ------------------------------------------------------------ building

    fn build(&mut self, p: usize, i: usize) {
        let cost = BOARD[i].house;
        self.players[p].cash -= cost;
        if self.houses[i] == 4 {
            self.hotel_supply -= 1;
            self.house_supply += 4;
        } else {
            self.house_supply -= 1;
        }
        self.houses[i] += 1;
        let (who, h) = (self.nm(p), self.houses[i]);
        let what = if h == 5 { "a hotel".to_string() } else { "a house".to_string() };
        self.say(format!("{who} builds {what} on {} for ${cost}.", BOARD[i].name));
        let pid = self.pid(p);
        self.ev(Ev::Build { pid, sq: i as u8, houses: h });
    }

    fn sell(&mut self, p: usize, i: usize) {
        let half = BOARD[i].house / 2;
        let h = self.houses[i];
        let (levels, to) = if h == 5 {
            // A hotel trades back for four houses, if the bank has them.
            let keep = self.house_supply.min(4);
            self.hotel_supply += 1;
            self.house_supply -= keep;
            (5 - keep, keep)
        } else {
            self.house_supply += 1;
            (1, h - 1)
        };
        self.houses[i] = to;
        let refund = levels as i64 * half;
        self.players[p].cash += refund;
        let who = self.nm(p);
        self.say(format!("{who} sells a building on {} for ${refund}.", BOARD[i].name));
        let pid = self.pid(p);
        self.ev(Ev::Build { pid, sq: i as u8, houses: to });
    }

    fn mortgage(&mut self, p: usize, i: usize) {
        self.mortgaged[i] = true;
        self.players[p].cash += mortgage_value(i);
        let who = self.nm(p);
        self.say(format!("{who} mortgages {} for ${}.", BOARD[i].name, mortgage_value(i)));
    }

    fn unmortgage(&mut self, p: usize, i: usize) {
        self.mortgaged[i] = false;
        self.players[p].cash -= unmortgage_cost(i);
        let who = self.nm(p);
        self.say(format!("{who} lifts the mortgage on {} for ${}.", BOARD[i].name, unmortgage_cost(i)));
    }

    /// Sells buildings, then mortgages deeds, until `target` cash is reached.
    fn raise_cash(&mut self, p: usize, target: i64) {
        while self.players[p].cash < target {
            if let Some(i) = (0..40).filter(|&i| self.can_sell(p, i)).max_by_key(|&i| BOARD[i].house) {
                self.sell(p, i);
                continue;
            }
            // Mortgage loose deeds before ones in a full set, cheapest first.
            let pick = (0..40)
                .filter(|&i| self.can_mortgage(p, i))
                .min_by_key(|&i| (self.owns_group(p, BOARD[i].group) as u8, BOARD[i].price));
            match pick {
                Some(i) => self.mortgage(p, i),
                None => break,
            }
        }
    }

    pub fn liquid(&self, p: usize) -> i64 {
        let mut c = self.players[p].cash;
        for i in 0..40 {
            if self.owner[i] == Some(p) {
                c += self.houses[i] as i64 * BOARD[i].house / 2;
                if !self.mortgaged[i] {
                    c += mortgage_value(i);
                }
            }
        }
        c
    }

    // ------------------------------------------------------------ auction

    fn start_auction(&mut self, sq: u8) {
        let bids = self.players.iter().map(|p| if p.bankrupt { Some(0) } else { None }).collect();
        self.say(format!("{} goes to auction.", BOARD[sq as usize].name));
        self.phase = Phase::Auction { sq, bids };
    }

    fn close_auction(&mut self) {
        let Phase::Auction { sq, bids } = self.phase.clone() else { return };
        let n = self.players.len();
        let bids: Vec<i64> = bids.into_iter().map(|b| b.unwrap_or(0)).collect();
        let best = *bids.iter().max().unwrap_or(&0);
        let i = sq as usize;
        let mut winner = None;
        if best > 0 {
            // Ties go to the first bidder from the current player onwards.
            let w = (0..n).map(|k| (self.cur + k) % n).find(|&p| bids[p] == best).unwrap();
            self.players[w].cash -= best;
            self.owner[i] = Some(w);
            let wn = self.nm(w);
            self.say(format!("{wn} wins {} at auction for ${best}.", BOARD[i].name));
            winner = Some(w);
        } else {
            self.say(format!("No bids: {} stays with the bank.", BOARD[i].name));
        }
        let shown = (0..n).filter(|&p| !self.players[p].bankrupt).map(|p| (self.pid(p), bids[p])).collect();
        let wp = winner.map(|w| self.pid(w));
        self.ev(Ev::Auction { sq, winner: wp, price: best, bids: shown });
        self.phase = Phase::After; // placeholder, settle decides
        self.settle();
    }

    fn apply_trade(&mut self, t: &Trade) {
        for &i in &t.give {
            self.owner[i as usize] = Some(t.to);
        }
        for &i in &t.get {
            self.owner[i as usize] = Some(t.from);
        }
        self.players[t.from].cash += t.get_cash - t.give_cash;
        self.players[t.to].cash += t.give_cash - t.get_cash;
        let text = describe_trade(self, t);
        self.say(format!("Deal: {text}"));
        let (f, to) = (self.pid(t.from), self.pid(t.to));
        self.ev(Ev::Trade { from: f, to, text });
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Special {
    None,
    RailDouble,
    UtilTen,
}

pub fn describe_trade(s: &State, t: &Trade) -> String {
    let side = |props: &[u8], cash: i64| {
        let mut parts: Vec<String> = props.iter().map(|&i| BOARD[i as usize].name.to_string()).collect();
        if cash > 0 {
            parts.push(format!("${cash}"));
        }
        if parts.is_empty() { "nothing".to_string() } else { parts.join(", ") }
    };
    format!(
        "{} gives {} to {} for {}",
        s.nm(t.from),
        side(&t.give, t.give_cash),
        s.nm(t.to),
        side(&t.get, t.get_cash)
    )
}

// ------------------------------------------------------------------ actions

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    Roll,
    /// Pay $50 to leave jail before rolling.
    Bail,
    /// Use a Get Out of Jail Free card.
    Card,
    Buy,
    /// Decline to buy: the deed goes to auction.
    Decline,
    Bid { amount: i64 },
    Build { sq: u8 },
    Sell { sq: u8 },
    Mortgage { sq: u8 },
    Unmortgage { sq: u8 },
    /// Pay the debt in front of you.
    Pay,
    /// Sell and mortgage automatically until the debt is covered, then pay.
    Raise,
    Bankrupt,
    End,
    Propose {
        to: String,
        #[serde(default)]
        give: Vec<u8>,
        #[serde(default)]
        get: Vec<u8>,
        #[serde(default)]
        give_cash: i64,
        #[serde(default)]
        get_cash: i64,
    },
    Accept,
    Reject,
    Rematch,
}

fn act(s: &mut State, p: usize, a: Action) {
    let pl_bankrupt = s.players[p].bankrupt;
    if pl_bankrupt && !matches!(a, Action::Rematch) {
        return;
    }
    let is_cur = p == s.cur;
    match a {
        Action::Roll => {
            if !is_cur || s.phase != Phase::Roll {
                return;
            }
            let d = [s.rng.d6(), s.rng.d6()];
            s.dice = d;
            s.last_card = None;
            let sum = (d[0] + d[1]) as i64;
            let dbl = d[0] == d[1];
            let (pid, who) = (s.pid(p), s.nm(p));
            s.ev(Ev::Roll { pid: pid.clone(), dice: d });
            if s.players[p].jail {
                if dbl {
                    s.players[p].jail = false;
                    s.players[p].jail_turns = 0;
                    s.say(format!("{who} rolls {}+{}: doubles, out of Jail!", d[0], d[1]));
                    s.ev(Ev::Free { pid, how: "doubles".into() });
                    s.again = false; // leaving jail on doubles does not roll again
                    s.advance(p, sum);
                    s.land(p, Special::None);
                } else {
                    s.players[p].jail_turns += 1;
                    if s.players[p].jail_turns >= 3 {
                        s.players[p].jail = false;
                        s.players[p].jail_turns = 0;
                        s.say(format!("{who} rolls {}+{}. Third try failed: pays $50 bail.", d[0], d[1]));
                        s.ev(Ev::Free { pid, how: "bail".into() });
                        s.pending_move = Some(sum as u8);
                        s.charge(p, BAIL, None, "bail");
                    } else {
                        s.say(format!("{who} rolls {}+{} and stays in Jail.", d[0], d[1]));
                    }
                }
            } else {
                s.say(format!("{who} rolls {}+{} = {sum}.", d[0], d[1]));
                if dbl {
                    s.doubles += 1;
                    if s.doubles == 3 {
                        s.say(format!("Three doubles in a row: {who} is caught speeding!"));
                        s.send_to_jail(p);
                        s.settle();
                        return;
                    }
                }
                s.again = dbl;
                s.advance(p, sum);
                s.land(p, Special::None);
            }
            s.settle();
        }
        Action::Bail => {
            if !is_cur || s.phase != Phase::Roll || !s.players[p].jail || s.players[p].cash < BAIL {
                return;
            }
            s.players[p].jail = false;
            s.players[p].jail_turns = 0;
            s.transfer(p, BAIL, None, "bail");
            let pid = s.pid(p);
            s.ev(Ev::Free { pid, how: "bail".into() });
        }
        Action::Card => {
            if !is_cur || s.phase != Phase::Roll || !s.players[p].jail || s.players[p].cards.is_empty() {
                return;
            }
            let d = s.players[p].cards.remove(0);
            match d {
                Deck::Chance => s.chance.push(GOOJF_CHANCE),
                Deck::Chest => s.chest.push(GOOJF_CHEST),
            }
            s.players[p].jail = false;
            s.players[p].jail_turns = 0;
            let who = s.nm(p);
            s.say(format!("{who} uses a Get Out of Jail Free card."));
            let pid = s.pid(p);
            s.ev(Ev::Free { pid, how: "card".into() });
        }
        Action::Buy => {
            let Phase::Buy { sq } = s.phase else { return };
            let i = sq as usize;
            if !is_cur || s.players[p].cash < BOARD[i].price {
                return;
            }
            s.players[p].cash -= BOARD[i].price;
            s.owner[i] = Some(p);
            let who = s.nm(p);
            s.say(format!("{who} buys {} for ${}.", BOARD[i].name, BOARD[i].price));
            let pid = s.pid(p);
            s.ev(Ev::Buy { pid, sq, price: BOARD[i].price });
            s.phase = Phase::After;
            s.settle();
        }
        Action::Decline => {
            let Phase::Buy { sq } = s.phase else { return };
            if !is_cur {
                return;
            }
            let who = s.nm(p);
            s.say(format!("{who} declines to buy."));
            s.start_auction(sq);
        }
        Action::Bid { amount } => {
            let cash = s.players[p].cash;
            let Phase::Auction { bids, .. } = &mut s.phase else { return };
            if bids[p].is_some() || amount < 0 || amount > cash {
                return;
            }
            bids[p] = Some(amount);
            if bids.iter().all(|b| b.is_some()) {
                s.close_auction();
            }
        }
        Action::Build { sq } => {
            let i = sq as usize;
            if i < 40 && s.can_build(p, i) {
                s.build(p, i);
            }
        }
        Action::Sell { sq } => {
            let i = sq as usize;
            if i < 40 && s.can_sell(p, i) {
                s.sell(p, i);
            }
        }
        Action::Mortgage { sq } => {
            let i = sq as usize;
            if i < 40 && s.can_mortgage(p, i) {
                s.mortgage(p, i);
            }
        }
        Action::Unmortgage { sq } => {
            let i = sq as usize;
            if i < 40 && s.can_unmortgage(p, i) {
                s.unmortgage(p, i);
            }
        }
        Action::Pay | Action::Raise => {
            if s.phase != Phase::Debt {
                return;
            }
            let d = s.debts[0].clone();
            if d.from != p {
                return;
            }
            if matches!(a, Action::Raise) {
                s.raise_cash(p, d.amount);
            }
            if s.players[p].cash < d.amount {
                return;
            }
            s.debts.remove(0);
            s.transfer(p, d.amount, d.to, &d.why);
            s.settle();
        }
        Action::Bankrupt => {
            if s.phase != Phase::Debt || s.debts[0].from != p {
                return;
            }
            s.go_bankrupt(p);
            s.settle();
        }
        Action::End => {
            if !is_cur || s.phase != Phase::After {
                return;
            }
            s.next_turn();
        }
        Action::Propose { to, give, get, give_cash, get_cash } => {
            if !is_cur || !s.calm() {
                return;
            }
            let Some(t) = s.idx(&to) else { return };
            let trade = Trade { from: p, to: t, give, get, give_cash, get_cash };
            if !s.trade_valid(&trade) {
                return;
            }
            let (a, b) = (s.nm(p), s.nm(t));
            s.say(format!("{a} is negotiating with {b}…"));
            let after = s.phase == Phase::After;
            s.last_offer = Some((p, s.turn));
            s.phase = Phase::Offer { trade, after };
        }
        Action::Accept | Action::Reject => {
            let Phase::Offer { trade, after } = s.phase.clone() else { return };
            let accept = matches!(a, Action::Accept);
            if accept && p != trade.to {
                return;
            }
            if !accept && p != trade.to && p != trade.from {
                return;
            }
            if accept && s.trade_valid(&trade) {
                s.apply_trade(&trade);
            } else {
                let who = s.nm(p);
                s.say(format!("{who} turns the deal down."));
            }
            s.phase = if after { Phase::After } else { Phase::Roll };
        }
        Action::Rematch => {
            if !s.over() {
                return;
            }
            // Same table, the next seat starts.
            let n = s.players.len();
            let mut seats: Vec<(String, String)> = s.players.iter().map(|x| (x.pid.clone(), x.name.clone())).collect();
            seats.rotate_left(1 % n);
            let rng = s.rng.clone();
            let round = s.round + 1;
            let evn = s.evn;
            *s = new_state(seats, rng, round);
            s.evn = evn;
        }
    }
}

pub struct Monopoly;

impl Game for Monopoly {
    type State = State;
    type Action = Action;
    type Public = Public;
    type Private = Private;

    const BOTS: bool = true;

    fn bot(state: &mut State, pid: &str) -> Option<Action> {
        bot::step(state, pid)
    }

    fn setup(players: &[Player], seed: u64) -> State {
        let seats = players
            .iter()
            .map(|p| (p.pid.clone(), if p.name.is_empty() { p.pid.clone() } else { p.name.clone() }))
            .collect();
        new_state(seats, Rng::new(seed), 1)
    }

    fn action(state: &mut State, pid: &str, a: Action) {
        let Some(p) = state.idx(pid) else { return };
        act(state, p, a);
    }

    fn public_view(s: &State) -> Public {
        let squares = (0..40)
            .map(|i| {
                let q = &BOARD[i];
                SquareView {
                    i: i as u8,
                    name: q.name,
                    kind: q.kind,
                    group: q.group,
                    price: q.price,
                    house: q.house,
                    rent: q.rent,
                    owner: s.owner[i].map(|o| s.pid(o)),
                    houses: s.houses[i],
                    mortgaged: s.mortgaged[i],
                    tradeable: s.tradeable(i),
                    now: s.rent(i, 7),
                }
            })
            .collect();
        let players = (0..s.players.len())
            .map(|p| {
                let x = &s.players[p];
                PlayerView {
                    pid: x.pid.clone(),
                    name: x.name.clone(),
                    cash: x.cash,
                    pos: x.pos,
                    jail: x.jail,
                    jail_turns: x.jail_turns,
                    cards: x.cards.len(),
                    bankrupt: x.bankrupt,
                    worth: s.worth(p),
                    deeds: (0..40).filter(|&i| s.owner[i] == Some(p)).count(),
                }
            })
            .collect();
        let phase = match &s.phase {
            Phase::Roll => PubPhase::Roll { jail: s.players[s.cur].jail },
            Phase::Buy { sq } => PubPhase::Buy { sq: *sq },
            Phase::Auction { sq, bids } => PubPhase::Auction {
                sq: *sq,
                done: (0..bids.len()).filter(|&p| bids[p].is_some() && !s.players[p].bankrupt).map(|p| s.pid(p)).collect(),
            },
            Phase::Debt => {
                let d = &s.debts[0];
                PubPhase::Debt { from: s.pid(d.from), to: d.to.map(|t| s.pid(t)), amount: d.amount, why: d.why.clone() }
            }
            Phase::After => PubPhase::After,
            Phase::Offer { trade, .. } => PubPhase::Offer { from: s.pid(trade.from), to: s.pid(trade.to) },
            Phase::Over { winner } => PubPhase::Over { winner: s.pid(*winner) },
        };
        let waiting = match &s.phase {
            Phase::Auction { bids, .. } => (0..bids.len()).filter(|&p| bids[p].is_none()).map(|p| s.pid(p)).collect(),
            Phase::Debt => vec![s.pid(s.debts[0].from)],
            Phase::Offer { trade, .. } => vec![s.pid(trade.to)],
            Phase::Over { .. } => vec![],
            _ => vec![s.pid(s.cur)],
        };
        Public {
            order: s.order.clone(),
            players,
            cur: s.pid(s.cur),
            phase,
            waiting,
            squares,
            groups: GROUPS,
            house_supply: s.house_supply,
            hotel_supply: s.hotel_supply,
            dice: s.dice,
            again: s.again,
            turn: s.turn,
            round: s.round,
            events: s.events.clone(),
            log: s.log.clone(),
            last_card: s.last_card.clone(),
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(p) = s.idx(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let me = &s.players[p];
        let deeds = (0..40)
            .filter(|&i| s.owner[i] == Some(p))
            .map(|i| Deed {
                sq: i as u8,
                build: s.can_build(p, i).then_some(BOARD[i].house),
                sell: s.can_sell(p, i).then_some(BOARD[i].house / 2),
                mortgage: s.can_mortgage(p, i).then_some(mortgage_value(i)),
                unmortgage: (s.mortgaged[i] && s.calm() && s.manager() == Some(p)).then_some(unmortgage_cost(i)),
                full_set: s.owns_group(p, BOARD[i].group),
            })
            .collect();
        let is_cur = p == s.cur && !me.bankrupt;
        let roll = is_cur && s.phase == Phase::Roll;
        let mut opts = Opts {
            roll,
            bail: roll && me.jail && me.cash >= BAIL,
            card: roll && me.jail && !me.cards.is_empty(),
            buy: None,
            decline: false,
            bid: None,
            my_bid: None,
            pay: None,
            end: is_cur && s.phase == Phase::After,
            propose: is_cur && s.calm(),
            accept: false,
            reject: false,
            rematch: s.over(),
        };
        match &s.phase {
            Phase::Buy { sq } if is_cur => {
                let price = BOARD[*sq as usize].price;
                opts.buy = Some(BuyOpt { sq: *sq, price, afford: me.cash >= price });
                opts.decline = true;
            }
            Phase::Auction { bids, .. } if !me.bankrupt => match bids[p] {
                None => opts.bid = Some(me.cash),
                Some(b) => opts.my_bid = Some(b),
            },
            Phase::Debt if s.debts[0].from == p => {
                let d = &s.debts[0];
                opts.pay = Some(DebtOpt {
                    amount: d.amount,
                    to: d.to.map(|t| s.pid(t)),
                    why: d.why.clone(),
                    can_pay: me.cash >= d.amount,
                    can_raise: s.liquid(p) >= d.amount,
                });
            }
            _ => {}
        }
        let offer = match &s.phase {
            Phase::Offer { trade, .. } if trade.from == p || trade.to == p => {
                opts.accept = trade.to == p;
                opts.reject = true;
                Some(OfferView {
                    from: s.pid(trade.from),
                    to: s.pid(trade.to),
                    give: trade.give.clone(),
                    get: trade.get.clone(),
                    give_cash: trade.give_cash,
                    get_cash: trade.get_cash,
                    text: describe_trade(s, trade),
                })
            }
            _ => None,
        };
        Private {
            public,
            spectator: false,
            mine: Some(Mine {
                me: pid.into(),
                cash: me.cash,
                cards: me.cards.len(),
                bankrupt: me.bankrupt,
                buzz: me.buzz,
                deeds,
                opts,
                offer,
            }),
        }
    }
}

// ------------------------------------------------------------------ views

#[derive(Clone, Debug, Serialize)]
pub struct SquareView {
    pub i: u8,
    pub name: &'static str,
    pub kind: Kind,
    pub group: u8,
    pub price: i64,
    pub house: i64,
    pub rent: [i64; 6],
    pub owner: Option<String>,
    pub houses: u8,
    pub mortgaged: bool,
    pub tradeable: bool,
    /// Rent due now (utilities assume a roll of 7).
    pub now: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct PlayerView {
    pub pid: String,
    pub name: String,
    pub cash: i64,
    pub pos: u8,
    pub jail: bool,
    pub jail_turns: u8,
    pub cards: usize,
    pub bankrupt: bool,
    pub worth: i64,
    pub deeds: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum PubPhase {
    Roll { jail: bool },
    Buy { sq: u8 },
    /// `done` lists who has bid, never how much.
    Auction { sq: u8, done: Vec<String> },
    Debt { from: String, to: Option<String>, amount: i64, why: String },
    After,
    /// The terms stay on the two phones.
    Offer { from: String, to: String },
    Over { winner: String },
}

#[derive(Clone, Debug, Serialize)]
pub struct Public {
    pub order: Vec<String>,
    pub players: Vec<PlayerView>,
    pub cur: String,
    pub phase: PubPhase,
    pub waiting: Vec<String>,
    pub squares: Vec<SquareView>,
    pub groups: [&'static str; 10],
    pub house_supply: u8,
    pub hotel_supply: u8,
    pub dice: [u8; 2],
    pub again: bool,
    pub turn: u32,
    pub round: u32,
    pub events: Vec<Event>,
    pub log: Vec<String>,
    pub last_card: Option<(Deck, String)>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Deed {
    pub sq: u8,
    pub build: Option<i64>,
    pub sell: Option<i64>,
    pub mortgage: Option<i64>,
    pub unmortgage: Option<i64>,
    pub full_set: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct BuyOpt {
    pub sq: u8,
    pub price: i64,
    pub afford: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct DebtOpt {
    pub amount: i64,
    pub to: Option<String>,
    pub why: String,
    pub can_pay: bool,
    /// Selling and mortgaging everything would cover it.
    pub can_raise: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Opts {
    pub roll: bool,
    pub bail: bool,
    pub card: bool,
    pub buy: Option<BuyOpt>,
    pub decline: bool,
    /// Your maximum bid, while you still have to bid.
    pub bid: Option<i64>,
    /// Your sealed bid, once placed.
    pub my_bid: Option<i64>,
    pub pay: Option<DebtOpt>,
    pub end: bool,
    pub propose: bool,
    pub accept: bool,
    pub reject: bool,
    pub rematch: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct OfferView {
    pub from: String,
    pub to: String,
    pub give: Vec<u8>,
    pub get: Vec<u8>,
    pub give_cash: i64,
    pub get_cash: i64,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mine {
    pub me: String,
    pub cash: i64,
    pub cards: usize,
    pub bankrupt: bool,
    pub buzz: u32,
    pub deeds: Vec<Deed>,
    pub opts: Opts,
    pub offer: Option<OfferView>,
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

export_game!(Monopoly);

mod bot;

#[cfg(test)]
mod tests;
