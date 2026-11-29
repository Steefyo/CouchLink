//! The Game of Life: race along a winding life path from your first day to
//! retirement. Spin 1–10, pick college or a career, get married, buy houses,
//! raise a carful of kids, insure, invest, and retire as the richest player.
//!
//! The main screen shows the board, the cars, the spinner and everyone's money. Each
//! phone is its owner's spinner and holds their decisions. The only hidden
//! information is each player's face-down action cards (and the deck order).

use couchlink_core::{export_game, Game, Player, Rng};
use serde::{Deserialize, Serialize};

pub mod board;
mod bot;
#[cfg(test)]
mod tests;

pub use board::{board, Card, Cover, Kind, CAREERS, DECK, HOUSES, LANES, START};

pub const START_CASH: i64 = 20_000;
pub const TUITION: i64 = 40_000;
pub const LOAN: i64 = 10_000;
/// Charged on every payday for every loan still open.
pub const INTEREST: i64 = 1_000;
pub const CAR_COVER: i64 = 8_000;
pub const HOME_COVER: i64 = 15_000;
pub const INVEST_PRICE: i64 = 30_000;
/// Paid to a number's owner whenever anyone spins it.
pub const DIVIDEND: i64 = 8_000;
pub const KID_GIFT: i64 = 25_000;
pub const CARD_BONUS: i64 = 10_000;
pub const PLACE_BONUS: [i64; 6] = [80_000, 50_000, 30_000, 20_000, 10_000, 10_000];
pub const MAX_KIDS: u8 = 5;
/// Each other player gives this much per spinner point at a wedding.
pub const GIFT_PER_POINT: i64 = 1_000;

// ------------------------------------------------------------------ state

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Pl {
    pub pid: String,
    pub name: String,
    pub pos: u16,
    pub cash: i64,
    pub loans: u32,
    /// Index into CAREERS.
    pub career: Option<u8>,
    pub salary: i64,
    pub college: bool,
    pub married: bool,
    pub kids: u8,
    /// Indices into HOUSES.
    pub houses: Vec<u8>,
    pub car: bool,
    pub home: bool,
    /// Face-down action cards: only this player's phone sees them.
    pub hand: Vec<Card>,
    /// Extra steps on the next spin (Tailwind).
    pub boost: u8,
    /// The branch picked at the fork the car stands on.
    pub choice: Option<u8>,
    pub retired: bool,
    /// Retirement place, 1 = first.
    pub place: u8,
    /// Bumped on big moments so the phone vibrates.
    pub buzz: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Why {
    Gamble { sq: u16 },
    Wedding,
    Sell { house: u8 },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Phase {
    /// The current player may play cards, repay loans, then spin.
    Spin,
    /// The current player picks a branch at a fork, then moves on.
    Route { remaining: u8 },
    /// Pick a career card.
    Career { options: Vec<u8> },
    /// Pick a house card (or skip, when optional).
    House { options: Vec<u8>, optional: bool },
    Insure,
    Invest,
    /// A spin that decides something other than movement.
    Spinfor { why: Why },
    Over { winners: Vec<usize> },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Ev {
    Spin { pid: String, value: u8 },
    Move { pid: String, path: Vec<u16> },
    Route { pid: String, lane: u8 },
    Payday { pid: String, salary: i64, interest: i64 },
    Money { pid: String, amount: i64, text: String },
    Covered { pid: String, text: String, cover: Cover },
    Loan { pid: String, count: u32 },
    Repay { pid: String },
    Baby { pid: String, kids: u8, text: String },
    Wedding { pid: String, gift: i64, total: i64 },
    Career { pid: String, career: u8 },
    House { pid: String, house: u8 },
    Sell { pid: String, house: u8, price: i64 },
    Insure { pid: String, cover: Cover },
    Invest { pid: String, number: u8 },
    Dividend { pid: String, number: u8 },
    Draw { pid: String },
    Play { pid: String, card: Card },
    Gamble { pid: String, win: bool, amount: i64, text: String },
    Raise { pid: String, amount: i64, text: String },
    Retire { pid: String, place: u8, bonus: i64, repaid: i64, kids: i64, cards: i64 },
    Over { winners: Vec<String> },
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
    /// Owner of each investment number 1..=10 (index 0 = number 1).
    pub invest: Vec<Option<usize>>,
    pub deck: Vec<Card>,
    pub spin: u8,
    pub turn: u32,
    pub round: u32,
    pub retired: u8,
    pub evn: u32,
    pub events: Vec<Event>,
    pub log: Vec<String>,
    pub rng: Rng,
}

// ------------------------------------------------------------------ rules

fn new_state(players: Vec<(String, String)>, mut rng: Rng, round: u32) -> State {
    let mut deck = DECK.to_vec();
    rng.shuffle(&mut deck);
    let mut s = State {
        order: players.iter().map(|p| p.0.clone()).collect(),
        players: players
            .into_iter()
            .map(|(pid, name)| Pl {
                pid,
                name,
                pos: START,
                cash: START_CASH,
                loans: 0,
                career: None,
                salary: 0,
                college: false,
                married: false,
                kids: 0,
                houses: vec![],
                car: false,
                home: false,
                hand: vec![],
                boost: 0,
                choice: None,
                retired: false,
                place: 0,
                buzz: 0,
            })
            .collect(),
        cur: 0,
        phase: Phase::Spin,
        invest: vec![None; 10],
        deck,
        spin: 0,
        turn: 1,
        round,
        retired: 0,
        evn: 0,
        events: vec![],
        log: vec![],
        rng,
    };
    let first = s.players[0].name.clone();
    s.say(format!("{first} goes first."));
    s.begin_turn();
    s
}

pub fn money(n: i64) -> String {
    let neg = n < 0;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (k, ch) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    format!("{}${out}", if neg { "-" } else { "" })
}

impl State {
    pub fn idx(&self, pid: &str) -> Option<usize> {
        self.order.iter().position(|p| p == pid)
    }
    fn nm(&self, p: usize) -> String {
        self.players[p].name.clone()
    }
    fn pid(&self, p: usize) -> String {
        self.players[p].pid.clone()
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
    pub fn over(&self) -> bool {
        matches!(self.phase, Phase::Over { .. })
    }
    fn buzz(&mut self, p: usize) {
        self.players[p].buzz += 1;
    }

    /// Net worth so far: cash, houses at their price, minus loans.
    pub fn worth(&self, p: usize) -> i64 {
        let x = &self.players[p];
        x.cash - x.loans as i64 * LOAN + x.houses.iter().map(|&h| HOUSES[h as usize].price).sum::<i64>()
    }

    /// Covers a negative balance with $10,000 loans.
    fn borrow(&mut self, p: usize) {
        let mut n = 0;
        while self.players[p].cash < 0 {
            self.players[p].cash += LOAN;
            self.players[p].loans += 1;
            n += 1;
        }
        if n > 0 {
            let who = self.nm(p);
            self.say(format!("{who} takes {} loan{} from the bank.", n, if n == 1 { "" } else { "s" }));
            self.ev(Ev::Loan { pid: self.pid(p), count: n });
            self.buzz(p);
        }
    }

    fn change(&mut self, p: usize, amount: i64, text: &str) {
        self.players[p].cash += amount;
        let who = self.nm(p);
        if amount >= 0 {
            self.say(format!("{who}: {text}. +{}", money(amount)));
        } else {
            self.say(format!("{who}: {text}. {}", money(amount)));
        }
        self.ev(Ev::Money { pid: self.pid(p), amount, text: text.to_string() });
        if amount <= -20_000 || amount >= 30_000 {
            self.buzz(p);
        }
        self.borrow(p);
    }

    fn payday(&mut self, p: usize) {
        let salary = self.players[p].salary;
        let interest = self.players[p].loans as i64 * INTEREST;
        if salary == 0 && interest == 0 {
            return;
        }
        self.players[p].cash += salary - interest;
        let who = self.nm(p);
        let extra = if interest > 0 { format!(" (minus {} interest)", money(interest)) } else { String::new() };
        self.say(format!("Payday! {who} collects {}{extra}.", money(salary)));
        self.ev(Ev::Payday { pid: self.pid(p), salary, interest });
        self.borrow(p);
    }

    fn begin_turn(&mut self) {
        let p = self.cur;
        let at = &board()[self.players[p].pos as usize];
        self.phase = if at.next.len() > 1 && self.players[p].choice.is_none() {
            Phase::Route { remaining: 0 }
        } else {
            Phase::Spin
        };
    }

    fn next_turn(&mut self) {
        if self.players.iter().all(|x| x.retired) {
            self.finish();
            return;
        }
        let n = self.players.len();
        let mut c = self.cur;
        loop {
            c = (c + 1) % n;
            if !self.players[c].retired {
                break;
            }
        }
        self.cur = c;
        self.turn += 1;
        self.begin_turn();
    }

    fn finish(&mut self) {
        let best = self.players.iter().map(|x| x.cash).max().unwrap_or(0);
        let winners: Vec<usize> = (0..self.players.len()).filter(|&p| self.players[p].cash == best).collect();
        let names: Vec<String> = winners.iter().map(|&w| self.nm(w)).collect();
        self.say(format!("{} wins with {}!", names.join(" and "), money(best)));
        self.ev(Ev::Over { winners: winners.iter().map(|&w| self.pid(w)).collect() });
        for &w in &winners {
            self.buzz(w);
        }
        self.phase = Phase::Over { winners };
    }

    /// A spin of the wheel: pays the owner of that investment number.
    fn spin_wheel(&mut self, p: usize) -> u8 {
        let v = self.rng.range(1, 10) as u8;
        self.spin = v;
        self.ev(Ev::Spin { pid: self.pid(p), value: v });
        if let Some(o) = self.invest[v as usize - 1] {
            self.players[o].cash += DIVIDEND;
            let who = self.nm(o);
            self.say(format!("{v} comes up: {who}'s investment pays {}.", money(DIVIDEND)));
            self.ev(Ev::Dividend { pid: self.pid(o), number: v });
        }
        v
    }

    /// Moves the current player, stopping at forks (to choose) and stops.
    fn advance(&mut self, p: usize, steps: u8) {
        let mut left = steps;
        let mut path: Vec<u16> = vec![];
        let flush = |s: &mut State, path: &mut Vec<u16>| {
            if !path.is_empty() {
                s.ev(Ev::Move { pid: s.pid(p), path: std::mem::take(path) });
            }
        };
        while left > 0 {
            let at = &board()[self.players[p].pos as usize];
            if at.next.is_empty() {
                break;
            }
            let to = if at.next.len() == 1 {
                at.next[0]
            } else {
                match self.players[p].choice.take() {
                    Some(c) => at.next[c as usize],
                    None => {
                        flush(self, &mut path);
                        self.phase = Phase::Route { remaining: left };
                        return;
                    }
                }
            };
            self.players[p].pos = to;
            path.push(to);
            left -= 1;
            let kind = &board()[to as usize].kind;
            if *kind == Kind::Payday {
                flush(self, &mut path);
                self.payday(p);
            }
            if kind.is_stop() {
                break;
            }
        }
        flush(self, &mut path);
        self.land(p);
    }

    fn land(&mut self, p: usize) {
        let pos = self.players[p].pos as usize;
        let who = self.nm(p);
        match board()[pos].kind.clone() {
            Kind::Start | Kind::Fork | Kind::Payday => self.next_turn(),
            Kind::Event { text, amount } => {
                self.change(p, amount, text);
                self.next_turn();
            }
            Kind::Kids { text, amount } => {
                let kids = self.players[p].kids as i64;
                if kids > 0 {
                    self.change(p, amount * kids, text);
                } else {
                    self.say(format!("{who}: {text}, but there are no kids in the car."));
                    self.ev(Ev::Money { pid: self.pid(p), amount: 0, text: text.to_string() });
                }
                self.next_turn();
            }
            Kind::Baby { text, n } => {
                let room = MAX_KIDS - self.players[p].kids;
                let n = n.min(room);
                if n > 0 {
                    self.players[p].kids += n;
                    self.say(format!("{who}: {text}."));
                    self.ev(Ev::Baby { pid: self.pid(p), kids: n, text: text.to_string() });
                    self.buzz(p);
                } else {
                    self.change(p, 5_000, "The car is full, so a godchild sends a thank-you gift");
                }
                self.next_turn();
            }
            Kind::Action => {
                self.draw(p);
                self.next_turn();
            }
            Kind::Insure => {
                if self.can_cover(p, Cover::Car) || self.can_cover(p, Cover::Home) {
                    self.phase = Phase::Insure;
                } else {
                    self.next_turn();
                }
            }
            Kind::Invest => {
                if self.invest.iter().any(|o| o.is_none()) {
                    self.phase = Phase::Invest;
                } else {
                    self.next_turn();
                }
            }
            Kind::Open => {
                let options = self.draw_houses(2);
                self.phase = Phase::House { options, optional: true };
            }
            Kind::Risk { text, cover, amount } => {
                let covered = match cover {
                    Cover::Car => self.players[p].car,
                    Cover::Home => self.players[p].home || self.players[p].houses.is_empty(),
                };
                if covered {
                    let why = if cover == Cover::Home && self.players[p].houses.is_empty() { "no house to damage" } else { "insured" };
                    self.say(format!("{who}: {text}, but {why}."));
                    self.ev(Ev::Covered { pid: self.pid(p), text: text.to_string(), cover });
                } else {
                    self.change(p, -amount, text);
                    self.buzz(p);
                }
                self.next_turn();
            }
            Kind::Gamble { .. } => {
                self.phase = Phase::Spinfor { why: Why::Gamble { sq: pos as u16 } };
            }
            Kind::Raise { text, amount } => {
                if self.players[p].career.is_some() {
                    self.players[p].salary += amount;
                    self.say(format!("{who}: {text} to {}.", money(self.players[p].salary)));
                    self.ev(Ev::Raise { pid: self.pid(p), amount, text: text.to_string() });
                    self.buzz(p);
                }
                self.next_turn();
            }
            Kind::JobFair | Kind::Graduation => {
                if self.players[p].career.is_some() {
                    self.next_turn();
                } else {
                    let degree = board()[pos].kind == Kind::Graduation;
                    let options = self.draw_careers(degree, if degree { 3 } else { 2 });
                    self.phase = Phase::Career { options };
                }
            }
            Kind::Wedding => {
                self.players[p].married = true;
                self.phase = Phase::Spinfor { why: Why::Wedding };
            }
            Kind::House => {
                let options = self.draw_houses(2);
                self.phase = Phase::House { options, optional: false };
            }
            Kind::Retire => self.retire_step(p),
        }
    }

    fn draw(&mut self, p: usize) {
        if self.deck.is_empty() {
            let mut fresh = DECK.to_vec();
            for x in &self.players {
                for c in &x.hand {
                    if let Some(k) = fresh.iter().position(|d| d == c) {
                        fresh.remove(k);
                    }
                }
            }
            self.rng.shuffle(&mut fresh);
            self.deck = fresh;
        }
        if let Some(c) = self.deck.pop() {
            self.players[p].hand.push(c);
            let who = self.nm(p);
            self.say(format!("{who} draws a face-down action card."));
            self.ev(Ev::Draw { pid: self.pid(p) });
        }
    }

    fn draw_careers(&mut self, degree: bool, k: usize) -> Vec<u8> {
        let taken: Vec<u8> = self.players.iter().filter_map(|x| x.career).collect();
        let mut free: Vec<u8> = (0..CAREERS.len() as u8).filter(|&c| CAREERS[c as usize].degree == degree && !taken.contains(&c)).collect();
        if free.len() < k {
            free = (0..CAREERS.len() as u8).filter(|&c| CAREERS[c as usize].degree == degree).collect();
        }
        self.rng.shuffle(&mut free);
        free.truncate(k);
        free
    }

    fn draw_houses(&mut self, k: usize) -> Vec<u8> {
        let mut all: Vec<u8> = (0..HOUSES.len() as u8).collect();
        self.rng.shuffle(&mut all);
        all.truncate(k);
        all
    }

    pub fn can_cover(&self, p: usize, c: Cover) -> bool {
        let x = &self.players[p];
        match c {
            Cover::Car => !x.car,
            Cover::Home => !x.home && !x.houses.is_empty(),
        }
    }

    pub fn can_play(&self, p: usize, c: Card) -> bool {
        let x = &self.players[p];
        match c {
            Card::Tailwind => x.boost == 0,
            Card::Raise => x.career.is_some(),
            Card::Voucher => !(x.car && x.home),
            Card::Tip => self.invest.iter().any(|o| o.is_none()),
            Card::Hustle | Card::Windfall | Card::Family => true,
        }
    }

    fn play(&mut self, p: usize, k: usize) {
        let c = self.players[p].hand.remove(k);
        let who = self.nm(p);
        self.say(format!("{who} plays {}.", c.title()));
        self.ev(Ev::Play { pid: self.pid(p), card: c });
        match c {
            Card::Tailwind => self.players[p].boost = 3,
            Card::Hustle => {
                let a = (self.players[p].salary / 2).max(10_000);
                self.change(p, a, "Side hustle");
            }
            Card::Raise => {
                self.players[p].salary += 10_000;
                self.ev(Ev::Raise { pid: self.pid(p), amount: 10_000, text: "Pay rise".into() });
            }
            Card::Windfall => self.change(p, 20_000, "Windfall"),
            Card::Family => {
                let x = &self.players[p];
                let people = 1 + x.married as i64 + x.kids as i64;
                self.change(p, 10_000 * people, "Family fund");
            }
            Card::Voucher => {
                self.players[p].car = true;
                self.players[p].home = true;
            }
            Card::Tip => {
                let free: Vec<usize> = (0..10).filter(|&k| self.invest[k].is_none()).collect();
                let k = free[self.rng.below(free.len())];
                self.invest[k] = Some(p);
                self.ev(Ev::Invest { pid: self.pid(p), number: k as u8 + 1 });
            }
        }
    }

    fn retire_step(&mut self, p: usize) {
        if let Some(&h) = self.players[p].houses.first() {
            self.phase = Phase::Spinfor { why: Why::Sell { house: h } };
            return;
        }
        let place = self.retired + 1;
        self.retired = place;
        let bonus = PLACE_BONUS[(place as usize - 1).min(PLACE_BONUS.len() - 1)];
        let x = &self.players[p];
        let repaid = x.loans as i64 * LOAN;
        let kids = x.kids as i64 * KID_GIFT;
        let cards = x.hand.len() as i64 * CARD_BONUS;
        let x = &mut self.players[p];
        x.cash += bonus + kids + cards - repaid;
        x.loans = 0;
        x.hand.clear();
        x.retired = true;
        x.place = place;
        let who = self.nm(p);
        self.say(format!("{who} retires in place {place} with {}.", money(self.players[p].cash)));
        self.ev(Ev::Retire { pid: self.pid(p), place, bonus, repaid, kids, cards });
        self.buzz(p);
        self.next_turn();
    }
}

// ---------------------------------------------------------------- actions

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    Spin,
    Route { branch: u8 },
    Career { pick: u8 },
    Buy { pick: u8 },
    Cover { cover: Cover },
    Invest { number: u8 },
    /// Skip an optional purchase, or finish at the insurance office.
    Done,
    Play { card: usize },
    Repay,
    Rematch,
}

fn act(s: &mut State, p: usize, a: Action) {
    if let Action::Rematch = a {
        if s.over() {
            let mut seats: Vec<(String, String)> = s.players.iter().map(|x| (x.pid.clone(), x.name.clone())).collect();
            seats.rotate_left(1);
            let rng = s.rng.clone();
            *s = new_state(seats, rng, s.round + 1);
        }
        return;
    }
    if s.over() || p != s.cur || s.players[p].retired {
        return;
    }
    let who = s.nm(p);
    match (s.phase.clone(), a) {
        (Phase::Spin, Action::Spin) => {
            let v = s.spin_wheel(p);
            let boost = std::mem::take(&mut s.players[p].boost);
            s.advance(p, v + boost);
        }
        (Phase::Spin, Action::Play { card }) => {
            if card < s.players[p].hand.len() && s.can_play(p, s.players[p].hand[card]) {
                s.play(p, card);
            }
        }
        (Phase::Spin, Action::Repay) => {
            if s.players[p].loans > 0 && s.players[p].cash >= LOAN {
                s.players[p].loans -= 1;
                s.players[p].cash -= LOAN;
                s.say(format!("{who} repays a loan."));
                s.ev(Ev::Repay { pid: s.pid(p) });
            }
        }
        (Phase::Route { remaining }, Action::Route { branch }) => {
            let at = &board()[s.players[p].pos as usize];
            if branch as usize >= at.next.len() || at.next.len() < 2 {
                return;
            }
            let lane = board()[at.next[branch as usize] as usize].lane;
            s.players[p].choice = Some(branch);
            s.say(format!("{who} takes the {} route.", LANES[lane as usize]));
            s.ev(Ev::Route { pid: s.pid(p), lane });
            if s.players[p].pos == START && branch == 0 {
                s.players[p].college = true;
                s.change(p, -TUITION, "College tuition");
            }
            if remaining > 0 {
                s.advance(p, remaining);
            } else {
                s.phase = Phase::Spin;
            }
        }
        (Phase::Career { options }, Action::Career { pick }) => {
            let Some(&c) = options.get(pick as usize) else { return };
            s.players[p].career = Some(c);
            s.players[p].salary = CAREERS[c as usize].salary;
            let job = CAREERS[c as usize].name;
            let a = if job.starts_with(['A', 'E', 'I', 'O', 'U']) { "an" } else { "a" };
            s.say(format!("{who} becomes {a} {job} earning {}.", money(CAREERS[c as usize].salary)));
            s.ev(Ev::Career { pid: s.pid(p), career: c });
            s.buzz(p);
            s.next_turn();
        }
        (Phase::House { options, .. }, Action::Buy { pick }) => {
            let Some(&h) = options.get(pick as usize) else { return };
            s.players[p].houses.push(h);
            s.players[p].cash -= HOUSES[h as usize].price;
            s.say(format!("{who} buys the {} for {}.", HOUSES[h as usize].name, money(HOUSES[h as usize].price)));
            s.ev(Ev::House { pid: s.pid(p), house: h });
            s.buzz(p);
            s.borrow(p);
            s.next_turn();
        }
        (Phase::House { optional: true, .. }, Action::Done) | (Phase::Insure, Action::Done) | (Phase::Invest, Action::Done) => {
            s.next_turn();
        }
        (Phase::Insure, Action::Cover { cover }) => {
            if !s.can_cover(p, cover) {
                return;
            }
            let price = if cover == Cover::Car { CAR_COVER } else { HOME_COVER };
            match cover {
                Cover::Car => s.players[p].car = true,
                Cover::Home => s.players[p].home = true,
            }
            s.players[p].cash -= price;
            s.say(format!("{who} buys {} cover for {}.", if cover == Cover::Car { "car" } else { "home" }, money(price)));
            s.ev(Ev::Insure { pid: s.pid(p), cover });
            s.borrow(p);
            if !s.can_cover(p, Cover::Car) && !s.can_cover(p, Cover::Home) {
                s.next_turn();
            }
        }
        (Phase::Invest, Action::Invest { number }) => {
            if !(1..=10).contains(&number) || s.invest[number as usize - 1].is_some() {
                return;
            }
            s.invest[number as usize - 1] = Some(p);
            s.players[p].cash -= INVEST_PRICE;
            s.say(format!("{who} invests in number {number}."));
            s.ev(Ev::Invest { pid: s.pid(p), number });
            s.borrow(p);
            s.next_turn();
        }
        (Phase::Spinfor { why }, Action::Spin) => {
            let v = s.spin_wheel(p);
            match why {
                Why::Gamble { sq } => {
                    let Kind::Gamble { text, win, lose } = board()[sq as usize].kind.clone() else { return };
                    let won = v >= 6;
                    let amount = if won { win } else { -lose };
                    s.ev(Ev::Gamble { pid: s.pid(p), win: won, amount, text: text.to_string() });
                    s.players[p].cash += amount;
                    s.say(format!("{who} spins {v}: {} {}.", if won { "wins" } else { "loses" }, money(amount.abs())));
                    s.buzz(p);
                    s.borrow(p);
                    s.next_turn();
                }
                Why::Wedding => {
                    let gift = v as i64 * GIFT_PER_POINT;
                    let mut total = 0;
                    for o in 0..s.players.len() {
                        if o != p && !s.players[o].retired {
                            s.players[o].cash -= gift;
                            total += gift;
                        }
                    }
                    s.players[p].cash += total;
                    s.say(format!("{who} gets married! Gifts of {} each.", money(gift)));
                    s.ev(Ev::Wedding { pid: s.pid(p), gift, total });
                    s.buzz(p);
                    for o in 0..s.players.len() {
                        if o != p {
                            s.borrow(o);
                        }
                    }
                    s.next_turn();
                }
                Why::Sell { house } => {
                    let h = &HOUSES[house as usize];
                    let price = if v >= 6 { h.high } else { h.low };
                    if let Some(k) = s.players[p].houses.iter().position(|&x| x == house) {
                        s.players[p].houses.remove(k);
                    }
                    s.players[p].cash += price;
                    s.say(format!("{who} sells the {} for {}.", h.name, money(price)));
                    s.ev(Ev::Sell { pid: s.pid(p), house, price });
                    s.retire_step(p);
                }
            }
        }
        _ => {}
    }
}

// ------------------------------------------------------------------ views

#[derive(Serialize)]
pub struct PlayerView {
    pub pid: String,
    pub name: String,
    pub pos: u16,
    pub cash: i64,
    pub loans: u32,
    pub salary: i64,
    pub career: Option<u8>,
    pub college: bool,
    pub married: bool,
    pub kids: u8,
    pub houses: Vec<u8>,
    pub car: bool,
    pub home: bool,
    /// How many face-down action cards (never which).
    pub cards: usize,
    pub boost: u8,
    pub retired: bool,
    pub place: u8,
    pub worth: i64,
}

#[derive(Serialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum PubPhase {
    Spin,
    Route { remaining: u8, lanes: Vec<u8> },
    Career { options: Vec<u8> },
    House { options: Vec<u8>, optional: bool },
    Insure,
    Invest,
    Spinfor { why: Why },
    Over { winners: Vec<String> },
}

#[derive(Serialize)]
pub struct Public {
    pub order: Vec<String>,
    pub players: Vec<PlayerView>,
    pub cur: String,
    pub phase: PubPhase,
    pub board: &'static [board::Space],
    pub lanes: [&'static str; 7],
    pub careers: &'static [board::Career],
    pub houses: &'static [board::HouseCard],
    /// Owner pid of each investment number 1..=10.
    pub invest: Vec<Option<String>>,
    pub spin: u8,
    pub turn: u32,
    pub round: u32,
    pub events: Vec<Event>,
    pub log: Vec<String>,
    pub rules: Rules,
}

#[derive(Serialize)]
pub struct Rules {
    pub loan: i64,
    pub interest: i64,
    pub car_cover: i64,
    pub home_cover: i64,
    pub invest_price: i64,
    pub dividend: i64,
    pub tuition: i64,
    pub kid_gift: i64,
    pub card_bonus: i64,
}

#[derive(Serialize)]
pub struct HandCard {
    pub card: Card,
    pub title: &'static str,
    pub text: &'static str,
    pub playable: bool,
}

#[derive(Serialize, Default)]
pub struct Opts {
    pub spin: bool,
    /// Lanes of the two branches when picking a route.
    pub route: Vec<u8>,
    pub careers: Vec<u8>,
    pub houses: Vec<u8>,
    pub optional: bool,
    pub car: Option<i64>,
    pub home: Option<i64>,
    pub invest: Vec<u8>,
    pub done: bool,
    pub repay: bool,
    pub play: bool,
    pub rematch: bool,
}

#[derive(Serialize)]
pub struct Mine {
    pub me: String,
    pub hand: Vec<HandCard>,
    pub opts: Opts,
    pub buzz: u32,
}

#[derive(Serialize)]
pub struct Private {
    #[serde(flatten)]
    pub public: Public,
    pub spectator: bool,
    #[serde(flatten)]
    pub mine: Option<Mine>,
}

pub struct GameOfLife;

impl Game for GameOfLife {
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
        let players = (0..s.players.len())
            .map(|p| {
                let x = &s.players[p];
                PlayerView {
                    pid: x.pid.clone(),
                    name: x.name.clone(),
                    pos: x.pos,
                    cash: x.cash,
                    loans: x.loans,
                    salary: x.salary,
                    career: x.career,
                    college: x.college,
                    married: x.married,
                    kids: x.kids,
                    houses: x.houses.clone(),
                    car: x.car,
                    home: x.home,
                    cards: x.hand.len(),
                    boost: x.boost,
                    retired: x.retired,
                    place: x.place,
                    worth: s.worth(p),
                }
            })
            .collect();
        let phase = match &s.phase {
            Phase::Spin => PubPhase::Spin,
            Phase::Route { remaining } => PubPhase::Route {
                remaining: *remaining,
                lanes: board()[s.players[s.cur].pos as usize].next.iter().map(|&n| board()[n as usize].lane).collect(),
            },
            Phase::Career { options } => PubPhase::Career { options: options.clone() },
            Phase::House { options, optional } => PubPhase::House { options: options.clone(), optional: *optional },
            Phase::Insure => PubPhase::Insure,
            Phase::Invest => PubPhase::Invest,
            Phase::Spinfor { why } => PubPhase::Spinfor { why: why.clone() },
            Phase::Over { winners } => PubPhase::Over { winners: winners.iter().map(|&w| s.pid(w)).collect() },
        };
        Public {
            order: s.order.clone(),
            players,
            cur: s.pid(s.cur),
            phase,
            board: board(),
            lanes: LANES,
            careers: &CAREERS,
            houses: &HOUSES,
            invest: s.invest.iter().map(|o| o.map(|p| s.pid(p))).collect(),
            spin: s.spin,
            turn: s.turn,
            round: s.round,
            events: s.events.clone(),
            log: s.log.clone(),
            rules: Rules {
                loan: LOAN,
                interest: INTEREST,
                car_cover: CAR_COVER,
                home_cover: HOME_COVER,
                invest_price: INVEST_PRICE,
                dividend: DIVIDEND,
                tuition: TUITION,
                kid_gift: KID_GIFT,
                card_bonus: CARD_BONUS,
            },
        }
    }

    fn private_view(s: &State, pid: &str) -> Private {
        let public = Self::public_view(s);
        let Some(p) = s.idx(pid) else {
            return Private { public, spectator: true, mine: None };
        };
        let me = &s.players[p];
        let mine_turn = p == s.cur && !me.retired && !s.over();
        let mut opts = Opts { rematch: s.over(), ..Default::default() };
        if mine_turn {
            match &s.phase {
                Phase::Spin => {
                    opts.spin = true;
                    opts.play = true;
                    opts.repay = me.loans > 0 && me.cash >= LOAN;
                }
                Phase::Spinfor { .. } => opts.spin = true,
                Phase::Route { .. } => {
                    opts.route = board()[me.pos as usize].next.iter().map(|&n| board()[n as usize].lane).collect();
                }
                Phase::Career { options } => opts.careers = options.clone(),
                Phase::House { options, optional } => {
                    opts.houses = options.clone();
                    opts.optional = *optional;
                    opts.done = *optional;
                }
                Phase::Insure => {
                    opts.car = s.can_cover(p, Cover::Car).then_some(CAR_COVER);
                    opts.home = s.can_cover(p, Cover::Home).then_some(HOME_COVER);
                    opts.done = true;
                }
                Phase::Invest => {
                    opts.invest = (1..=10u8).filter(|&k| s.invest[k as usize - 1].is_none()).collect();
                    opts.done = true;
                }
                Phase::Over { .. } => {}
            }
        }
        let hand = me
            .hand
            .iter()
            .map(|&c| HandCard { card: c, title: c.title(), text: c.text(), playable: opts.play && s.can_play(p, c) })
            .collect();
        Private { public, spectator: false, mine: Some(Mine { me: pid.into(), hand, opts, buzz: me.buzz }) }
    }
}

export_game!(GameOfLife);
