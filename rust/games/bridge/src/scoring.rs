//! Contract bridge scoring, Chicago style.
//!
//! The per-deal score follows the standard tables (trick points, overtricks,
//! doubled and redoubled undertricks, the insult bonus, slam bonuses). The
//! Chicago layer on top: part scores carry over within the four deals and
//! add up to a game (100 trick points), which earns 300 not vulnerable or
//! 500 vulnerable and wipes both sides' part scores; a part score made on
//! the fourth deal that does not complete a game earns 100.

use serde::{Deserialize, Serialize};

use crate::Strain;

/// Points for each contracted trick, before doubling (NT: the first trick).
pub fn first_trick(strain: Strain) -> u32 {
    match strain {
        Strain::C | Strain::D => 20,
        Strain::H | Strain::S => 30,
        Strain::N => 40,
    }
}

/// Points for each later trick (and undoubled overtricks).
pub fn later_trick(strain: Strain) -> u32 {
    match strain {
        Strain::C | Strain::D => 20,
        _ => 30,
    }
}

fn mult(dbl: u8) -> u32 {
    match dbl {
        0 => 1,
        1 => 2,
        _ => 4,
    }
}

/// Trick points of a made contract ("below the line").
pub fn contract_points(level: u8, strain: Strain, dbl: u8) -> u32 {
    (first_trick(strain) + later_trick(strain) * (level as u32 - 1)) * mult(dbl)
}

/// What the defenders score when the contract goes `down` tricks.
pub fn undertricks(down: u32, vul: bool, dbl: u8) -> u32 {
    if down == 0 {
        return 0;
    }
    if dbl == 0 {
        return down * if vul { 100 } else { 50 };
    }
    let doubled = if vul {
        200 + 300 * (down - 1)
    } else {
        match down {
            1 => 100,
            2 => 300,
            3 => 500,
            n => 500 + 300 * (n - 3),
        }
    };
    if dbl >= 2 { doubled * 2 } else { doubled }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Line {
    pub label: String,
    pub pts: u32,
}

/// The score of one deal for the declaring side (positive) or the
/// defenders (`penalty`), with a breakdown for the screens.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct DealScore {
    pub made: bool,
    /// Overtricks (positive) or undertricks (negative).
    pub diff: i32,
    /// Contract trick points (counts toward game).
    pub below: u32,
    /// Everything else the declaring side scores.
    pub above: u32,
    /// What the defenders score.
    pub penalty: u32,
    pub game: bool,
    pub lines: Vec<Line>,
}

impl DealScore {
    pub fn declarer_total(&self) -> u32 {
        self.below + self.above
    }
}

/// Scores one played deal. `part` is the declaring side's part score
/// carried from earlier deals of this Chicago round; `last` is the fourth
/// deal. Returns the score and the side's part score afterwards (game
/// resets both sides, which the caller handles).
pub fn score(level: u8, strain: Strain, dbl: u8, vul: bool, tricks: u8, part: u32, last: bool) -> (DealScore, u32) {
    let need = 6 + level as i32;
    let diff = tricks as i32 - need;
    let mut lines = Vec::new();
    if diff < 0 {
        let down = (-diff) as u32;
        let p = undertricks(down, vul, dbl);
        let what = match dbl { 0 => "", 1 => " doubled", _ => " redoubled" };
        lines.push(Line { label: format!("{down} down{what}"), pts: p });
        return (DealScore { made: false, diff, below: 0, above: 0, penalty: p, game: false, lines }, part);
    }
    let below = contract_points(level, strain, dbl);
    lines.push(Line { label: "Contract".into(), pts: below });
    let mut above = 0;
    let over = diff as u32;
    if over > 0 {
        let each = match dbl {
            0 => later_trick(strain),
            1 => if vul { 200 } else { 100 },
            _ => if vul { 400 } else { 200 },
        };
        lines.push(Line { label: format!("{over} overtrick{}", if over == 1 { "" } else { "s" }), pts: each * over });
        above += each * over;
    }
    if dbl > 0 {
        let p = if dbl == 1 { 50 } else { 100 };
        lines.push(Line { label: if dbl == 1 { "Doubled, made".into() } else { "Redoubled, made".into() }, pts: p });
        above += p;
    }
    if level == 6 {
        let p = if vul { 750 } else { 500 };
        lines.push(Line { label: "Small slam".into(), pts: p });
        above += p;
    } else if level == 7 {
        let p = if vul { 1500 } else { 1000 };
        lines.push(Line { label: "Grand slam".into(), pts: p });
        above += p;
    }
    let total = part + below;
    let game = total >= 100;
    let after = if game { 0 } else { total };
    if game {
        let p = if vul { 500 } else { 300 };
        lines.push(Line { label: if vul { "Game, vulnerable".into() } else { "Game".into() }, pts: p });
        above += p;
    } else if last {
        lines.push(Line { label: "Part score on deal 4".into(), pts: 100 });
        above += 100;
    }
    (DealScore { made: true, diff, below, above, penalty: 0, game, lines }, after)
}
