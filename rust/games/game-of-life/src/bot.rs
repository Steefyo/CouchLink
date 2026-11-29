//! The Game of Life bot. Everything on the table is public except the
//! action cards, and the bot only looks at its own hand.

use super::*;

/// Cash the bot likes to keep in hand for the bills ahead.
fn reserve(s: &State, p: usize) -> i64 {
    let x = &s.players[p];
    20_000 + 5_000 * x.kids as i64 + if x.houses.is_empty() { 0 } else { 10_000 }
}

/// Is `p` well behind the leader? Then a risky route is worth a try.
fn behind(s: &State, p: usize) -> bool {
    let best = (0..s.players.len()).filter(|&o| o != p).map(|o| s.worth(o)).max().unwrap_or(i64::MIN);
    s.worth(p) + 60_000 < best
}

pub fn step(s: &mut State, pid: &str) -> Option<Action> {
    let p = s.idx(pid)?;
    if s.over() || s.cur != p || s.players[p].retired {
        return None;
    }
    let x = s.players[p].clone();
    let a = match s.phase.clone() {
        Phase::Spin => {
            // Money cards are worth more played than kept; a Tailwind
            // helps reach retirement early.
            if let Some(k) = x.hand.iter().position(|&c| s.can_play(p, c)) {
                return Some(Action::Play { card: k });
            }
            if x.loans > 0 && x.cash >= LOAN + reserve(s, p) {
                return Some(Action::Repay);
            }
            Action::Spin
        }
        Phase::Spinfor { .. } => Action::Spin,
        Phase::Route { .. } => {
            let branch = if x.pos == START {
                // College pays off over a long career: usually worth it.
                u8::from(!s.rng.chance(0.7))
            } else {
                // The second branch is the risky one. Take it when behind,
                // or when rich enough to shrug off a loss.
                let risky = behind(s, p) || x.cash - x.loans as i64 * LOAN > 150_000;
                u8::from(risky || s.rng.chance(0.15))
            };
            Action::Route { branch }
        }
        Phase::Career { options } => {
            let best = (0..options.len()).max_by_key(|&k| CAREERS[options[k] as usize].salary).unwrap_or(0);
            Action::Career { pick: best as u8 }
        }
        Phase::House { options, optional } => {
            let price = |k: usize| HOUSES[options[k] as usize].price;
            let room = x.cash - reserve(s, p);
            let affordable = (0..options.len()).filter(|&k| price(k) <= room).max_by_key(|&k| price(k));
            match (optional, affordable) {
                (false, Some(k)) => Action::Buy { pick: k as u8 },
                (false, None) => Action::Buy { pick: (0..options.len()).min_by_key(|&k| price(k)).unwrap_or(0) as u8 },
                (true, Some(k)) if x.houses.len() < 2 && price(k) + 40_000 <= room => Action::Buy { pick: k as u8 },
                _ => Action::Done,
            }
        }
        Phase::Insure => {
            if s.can_cover(p, Cover::Home) && x.cash >= HOME_COVER * 3 {
                Action::Cover { cover: Cover::Home }
            } else if s.can_cover(p, Cover::Car) && x.cash >= CAR_COVER * 4 {
                Action::Cover { cover: Cover::Car }
            } else {
                Action::Done
            }
        }
        Phase::Invest => {
            let owned = s.invest.iter().filter(|o| **o == Some(p)).count();
            let free: Vec<u8> = (1..=10u8).filter(|&k| s.invest[k as usize - 1].is_none()).collect();
            if owned < 3 && !free.is_empty() && x.cash >= INVEST_PRICE + reserve(s, p) {
                let k = s.rng.below(free.len());
                Action::Invest { number: free[k] }
            } else {
                Action::Done
            }
        }
        Phase::Over { .. } => return None,
    };
    Some(a)
}
