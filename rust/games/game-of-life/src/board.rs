//! The life path: every space, where it sits on the TV board, and where it
//! leads. All texts, careers and houses are CouchLink's own.

use serde::Serialize;
use std::sync::OnceLock;

/// What a space does when you land on it (paydays also pay when passed).
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "k", rename_all = "lowercase")]
pub enum Kind {
    /// The very first space: choose college or a career.
    Start,
    /// A crossroads: choose a route when you leave it.
    Fork,
    Payday,
    /// Gain (positive) or lose (negative) money.
    Event { text: &'static str, amount: i64 },
    /// Gain or lose money for every child in your car.
    Kids { text: &'static str, amount: i64 },
    /// Children join your car.
    Baby { text: &'static str, n: u8 },
    /// Draw a face-down action card.
    Action,
    /// Buy car or home cover.
    Insure,
    /// Buy an investment number.
    Invest,
    /// You may buy (another) house.
    Open,
    /// Lose money unless you hold the matching cover.
    Risk { text: &'static str, cover: Cover, amount: i64 },
    /// Spin again: 6 or more wins, 5 or less loses.
    Gamble { text: &'static str, win: i64, lose: i64 },
    /// Your salary goes up.
    Raise { text: &'static str, amount: i64 },
    // Mandatory stops: movement ends here.
    JobFair,
    Graduation,
    Wedding,
    House,
    Retire,
}

#[derive(Clone, Copy, Debug, Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Cover {
    Car,
    Home,
}

impl Kind {
    pub fn is_stop(&self) -> bool {
        matches!(self, Kind::JobFair | Kind::Graduation | Kind::Wedding | Kind::House | Kind::Retire)
    }
}

/// Routes, for colouring the road and naming the forks.
pub const LANES: [&str; 7] = ["Life", "College", "Career", "Family Way", "Wanderlust", "Easy Street", "High Road"];

#[derive(Clone, Debug, Serialize)]
pub struct Space {
    pub i: u16,
    #[serde(flatten)]
    pub kind: Kind,
    pub x: i16,
    pub y: i16,
    pub lane: u8,
    pub next: Vec<u16>,
}

/// Spreads `n` spaces evenly along a polyline, both ends included.
fn spread(pts: &[(f64, f64)], n: usize) -> Vec<(i16, i16)> {
    let lens: Vec<f64> = pts.windows(2).map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt()).collect();
    let total: f64 = lens.iter().sum();
    if lens.is_empty() {
        return vec![(pts[0].0.round() as i16, pts[0].1.round() as i16); n];
    }
    (0..n)
        .map(|k| {
            let mut d = if n == 1 { 0.0 } else { total * k as f64 / (n - 1) as f64 };
            for (j, &l) in lens.iter().enumerate() {
                if d <= l + 1e-9 || j == lens.len() - 1 {
                    let t = if l > 0.0 { (d / l).min(1.0) } else { 0.0 };
                    let (a, b) = (pts[j], pts[j + 1]);
                    return ((a.0 + (b.0 - a.0) * t).round() as i16, (a.1 + (b.1 - a.1) * t).round() as i16);
                }
                d -= l;
            }
            unreachable!()
        })
        .collect()
}

struct Builder {
    v: Vec<Space>,
}

impl Builder {
    /// Adds a run of spaces chained one after another; returns (first, last).
    fn run(&mut self, pts: &[(f64, f64)], lane: u8, kinds: Vec<Kind>) -> (u16, u16) {
        let at = spread(pts, kinds.len());
        let first = self.v.len() as u16;
        let n = kinds.len();
        for (k, (kind, (x, y))) in kinds.into_iter().zip(at).enumerate() {
            let i = self.v.len() as u16;
            let next = if k + 1 < n { vec![i + 1] } else { vec![] };
            self.v.push(Space { i, kind, x, y, lane, next });
        }
        (first, first + n as u16 - 1)
    }
    fn link(&mut self, from: u16, to: &[u16]) {
        self.v[from as usize].next = to.to_vec();
    }
}

use Kind::*;

fn ev(text: &'static str, amount: i64) -> Kind {
    Event { text, amount }
}

fn build() -> Vec<Space> {
    let mut b = Builder { v: vec![] };
    let (start, _) = b.run(&[(50.0, 100.0)], 0, vec![Start]);

    let (col0, col1) = b.run(
        &[(110.0, 40.0), (560.0, 40.0)],
        1,
        vec![
            ev("Freshman week: textbooks and a desk lamp", -5_000),
            Action,
            ev("Part-time job at the campus library", 5_000),
            ev("A semester abroad, eating very well", -10_000),
            ev("Your team wins the weekend hackathon", 10_000),
            Action,
            ev("Laptop dies the night before finals", -4_000),
            ev("Top marks earn a scholarship refund", 12_000),
            Graduation,
        ],
    );
    let (car0, car1) = b.run(
        &[(140.0, 160.0), (560.0, 160.0)],
        2,
        vec![ev("Summer job at the lake kiosk pays off", 6_000), Action, ev("New work boots and a toolbox", -3_000), JobFair],
    );

    let (m0, m1) = b.run(
        &[(615.0, 100.0), (945.0, 100.0), (945.0, 262.0), (60.0, 262.0), (60.0, 395.0)],
        0,
        vec![
            Payday,
            ev("Rent your first apartment with a view of the bins", -8_000),
            Action,
            ev("Adopt a scruffy rescue dog", -2_000),
            Insure,
            Payday,
            ev("Your chili wins the county cook-off", 12_000),
            Wedding,
            ev("Honeymoon on a rainy island: still lovely", -10_000),
            Payday,
            Baby { text: "A baby joins your car", n: 1 },
            Risk { text: "A hailstorm dents your car", cover: Cover::Car, amount: 12_000 },
            Invest,
            Payday,
            Raise { text: "Promotion! Your salary rises", amount: 10_000 },
            Action,
            ev("Sponsor a charity bike ride", -4_000),
            Kids { text: "Daycare bills arrive", amount: -3_000 },
            Payday,
            House,
            ev("Housewarming party: guests bring envelopes", 6_000),
            Baby { text: "Twins! Two babies join your car", n: 2 },
            Insure,
            Payday,
            Risk { text: "A storm rips tiles off your roof", cover: Cover::Home, amount: 25_000 },
            Action,
            Fork,
        ],
    );

    let (fam0, fam1) = b.run(
        &[(125.0, 345.0), (880.0, 345.0)],
        3,
        vec![
            Baby { text: "A baby joins your car", n: 1 },
            Payday,
            Kids { text: "School trip fees", amount: -2_000 },
            Open,
            Baby { text: "You adopt a child", n: 1 },
            ev("Your vegetable stall sells out", 5_000),
            Payday,
            Kids { text: "Grandparents send birthday money", amount: 4_000 },
            Action,
            ev("Host the family reunion barbecue", -3_000),
        ],
    );
    let (wan0, wan1) = b.run(
        &[(125.0, 445.0), (880.0, 445.0)],
        4,
        vec![
            Gamble { text: "Busk in a busy foreign square", win: 20_000, lose: 5_000 },
            ev("Backpack across three countries", -15_000),
            Payday,
            ev("A magazine buys your travel photos", 30_000),
            Risk { text: "Your rental car scrapes a mountain wall", cover: Cover::Car, amount: 20_000 },
            Action,
            Gamble { text: "A night at the riverboat casino", win: 50_000, lose: 20_000 },
            Payday,
            ev("Lost luggage: a whole new wardrobe", -12_000),
            ev("Your travel memoir becomes a bestseller", 40_000),
            Invest,
            Baby { text: "You come home and adopt a child", n: 1 },
        ],
    );

    let (mid0, mid1) = b.run(
        &[(945.0, 395.0), (945.0, 525.0), (200.0, 525.0), (110.0, 590.0)],
        0,
        vec![
            Payday,
            ev("Midlife moment: a shiny convertible", -25_000),
            Insure,
            Baby { text: "Surprise! A late baby joins your car", n: 1 },
            Action,
            Payday,
            Risk { text: "A burst pipe floods the basement", cover: Cover::Home, amount: 30_000 },
            Invest,
            Raise { text: "Head of department: salary rises", amount: 15_000 },
            Open,
            Payday,
            Kids { text: "Braces for the kids", amount: -5_000 },
            ev("Your podcast finds sponsors", 20_000),
            Action,
            Payday,
            ev("Remodel the kitchen at last", -15_000),
            Fork,
        ],
    );

    let (safe0, safe1) = b.run(
        &[(175.0, 628.0), (870.0, 628.0)],
        5,
        vec![
            Payday,
            ev("Your pension savings get matched", 10_000),
            Insure,
            Kids { text: "Top up the kids' college funds", amount: -5_000 },
            Payday,
            Action,
            ev("Yard sale clears out the garage", 5_000),
            Payday,
            ev("Join a community garden board", -2_000),
            ev("A grandchild visits: buy a swing set", -3_000),
        ],
    );
    let (risk0, risk1) = b.run(
        &[(175.0, 718.0), (870.0, 718.0)],
        6,
        vec![
            Gamble { text: "Back a friend's startup", win: 80_000, lose: 30_000 },
            Payday,
            Risk { text: "Your sports car spins out on a wet track", cover: Cover::Car, amount: 30_000 },
            ev("Sell your side business", 60_000),
            Gamble { text: "Bid at a vintage car auction", win: 60_000, lose: 25_000 },
            Payday,
            ev("A hot stock tip goes cold", -40_000),
            Action,
            Gamble { text: "One last poker night with old friends", win: 40_000, lose: 15_000 },
        ],
    );
    let (retire, _) = b.run(&[(948.0, 673.0)], 0, vec![Retire]);

    b.link(start, &[col0, car0]);
    b.link(col1, &[m0]);
    b.link(car1, &[m0]);
    b.link(m1, &[fam0, wan0]);
    b.link(fam1, &[mid0]);
    b.link(wan1, &[mid0]);
    b.link(mid1, &[safe0, risk0]);
    b.link(safe1, &[retire]);
    b.link(risk1, &[retire]);
    b.v
}

pub fn board() -> &'static [Space] {
    static B: OnceLock<Vec<Space>> = OnceLock::new();
    B.get_or_init(build)
}

pub const START: u16 = 0;

// ------------------------------------------------------------- careers

#[derive(Clone, Debug, Serialize)]
pub struct Career {
    pub name: &'static str,
    pub salary: i64,
    pub degree: bool,
    pub icon: &'static str,
}

const fn job(name: &'static str, salary: i64, degree: bool, icon: &'static str) -> Career {
    Career { name, salary, degree, icon }
}

pub const CAREERS: [Career; 16] = [
    job("Bike Courier", 30_000, false, "🚲"),
    job("Lifeguard", 35_000, false, "🛟"),
    job("Food Truck Cook", 40_000, false, "🌮"),
    job("Tour Guide", 35_000, false, "🗺️"),
    job("Carpenter", 45_000, false, "🪚"),
    job("Gardener", 40_000, false, "🌻"),
    job("Bus Driver", 45_000, false, "🚌"),
    job("Baker", 40_000, false, "🥐"),
    job("Architect", 85_000, true, "📐"),
    job("Marine Biologist", 70_000, true, "🐋"),
    job("Software Engineer", 100_000, true, "💻"),
    job("Pharmacist", 80_000, true, "💊"),
    job("Airline Pilot", 110_000, true, "✈️"),
    job("Journalist", 65_000, true, "📰"),
    job("Astronomer", 75_000, true, "🔭"),
    job("Dentist", 95_000, true, "🦷"),
];

// -------------------------------------------------------------- houses

#[derive(Clone, Debug, Serialize)]
pub struct HouseCard {
    pub name: &'static str,
    pub price: i64,
    /// Sale price at retirement on a spin of 1–5 / 6–10.
    pub low: i64,
    pub high: i64,
    pub icon: &'static str,
}

const fn home(name: &'static str, price: i64, low: i64, high: i64, icon: &'static str) -> HouseCard {
    HouseCard { name, price, low, high, icon }
}

pub const HOUSES: [HouseCard; 10] = [
    home("Treehouse Loft", 60_000, 45_000, 95_000, "🌳"),
    home("Canal Houseboat", 90_000, 70_000, 130_000, "⛵"),
    home("Brick Row House", 140_000, 110_000, 190_000, "🧱"),
    home("Prairie Farmhouse", 180_000, 150_000, 250_000, "🌾"),
    home("Seaside Cottage", 240_000, 190_000, 330_000, "🐚"),
    home("Desert Dome", 200_000, 140_000, 300_000, "🌵"),
    home("City Penthouse", 320_000, 260_000, 440_000, "🏙️"),
    home("Hillside Villa", 420_000, 330_000, 580_000, "🏡"),
    home("Lighthouse Retreat", 520_000, 400_000, 720_000, "🗼"),
    home("Mountain Chalet", 360_000, 280_000, 500_000, "🏔️"),
];

// -------------------------------------------------------- action cards

#[derive(Clone, Copy, Debug, Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Card {
    Tailwind,
    Hustle,
    Raise,
    Windfall,
    Family,
    Voucher,
    Tip,
}

impl Card {
    pub fn title(self) -> &'static str {
        match self {
            Card::Tailwind => "Tailwind",
            Card::Hustle => "Side Hustle",
            Card::Raise => "Pay Rise",
            Card::Windfall => "Windfall",
            Card::Family => "Family Fund",
            Card::Voucher => "Cover Voucher",
            Card::Tip => "Market Tip",
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Card::Tailwind => "Move 3 extra spaces on your next spin.",
            Card::Hustle => "Collect half your salary now (at least $10,000).",
            Card::Raise => "Your salary goes up by $10,000.",
            Card::Windfall => "Collect $20,000.",
            Card::Family => "Collect $10,000 for every person in your car.",
            Card::Voucher => "Free car and home cover.",
            Card::Tip => "Take a free investment number.",
        }
    }
}

pub const DECK: [Card; 20] = [
    Card::Tailwind,
    Card::Tailwind,
    Card::Tailwind,
    Card::Tailwind,
    Card::Hustle,
    Card::Hustle,
    Card::Hustle,
    Card::Raise,
    Card::Raise,
    Card::Raise,
    Card::Windfall,
    Card::Windfall,
    Card::Windfall,
    Card::Windfall,
    Card::Family,
    Card::Family,
    Card::Voucher,
    Card::Voucher,
    Card::Tip,
    Card::Tip,
];
