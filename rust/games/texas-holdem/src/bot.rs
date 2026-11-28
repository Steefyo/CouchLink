//! The bot: estimates its chance of winning by dealing out random boards and
//! random hands for the players still in (it only knows its own two cards and
//! the board), then weighs that against the pot odds. Strong hands bet and
//! raise, marginal ones call when the price is right, the rest check or fold.
//! A little randomness and the odd bluff keep it from being predictable.

use super::{eval, Action, Rng, State};

const SIMS: usize = 160;

/// Share of the pot this hand wins on average against `opps` random hands.
pub fn equity(hole: &[u8], board: &[u8], opps: usize, rng: &mut Rng) -> f64 {
    let mut rest: Vec<u8> = (0..52).filter(|c| !hole.contains(c) && !board.contains(c)).collect();
    let need = 5 - board.len() + 2 * opps;
    let mut total = 0.0;
    let mut mine = Vec::with_capacity(7);
    let mut theirs = Vec::with_capacity(7);
    for _ in 0..SIMS {
        // Partial shuffle: the first `need` cards are random.
        for k in 0..need {
            let j = k + rng.below(rest.len() - k);
            rest.swap(k, j);
        }
        let full: Vec<u8> = board.iter().copied().chain(rest[..5 - board.len()].iter().copied()).collect();
        mine.clear();
        mine.extend_from_slice(hole);
        mine.extend_from_slice(&full);
        let me = eval(&mine);
        let mut best = 0;
        let mut ties = 0;
        for o in 0..opps {
            let at = 5 - board.len() + 2 * o;
            theirs.clear();
            theirs.extend_from_slice(&rest[at..at + 2]);
            theirs.extend_from_slice(&full);
            let s = eval(&theirs);
            if s > best {
                best = s;
                ties = 0;
            }
            if s == me {
                ties += 1;
            }
        }
        if me > best {
            total += 1.0;
        } else if me == best {
            total += 1.0 / (ties as f64 + 1.0);
        }
    }
    total / SIMS as f64
}

pub fn decide(state: &mut State, i: usize) -> Action {
    let s = state.seats[i].clone();
    let opps = state.seats.iter().enumerate().filter(|(j, o)| *j != i && o.live()).count().max(1);
    let board = state.board.clone();
    let to_call = state.to_call(i);
    // Someone who bets or raises tends to hold more than a random hand: count
    // them as an extra opponent.
    let facing = to_call > 0 && state.current_bet > state.bb;
    let e = equity(&s.hole, &board, opps + facing as usize, &mut state.rng);
    let pot = state.pot_total();
    let odds = to_call as f64 / (pot + to_call) as f64;
    let fair = 1.0 / (opps as f64 + 1.0);
    let strong = (fair + 0.17).min(0.8);
    let monster = (fair + 0.3).min(0.8);
    let r = state.rng.f64();
    let preflop = state.street == 0;
    let can_raise = state.can_raise(i);

    let behind = (s.bet + s.stack) as f64;

    // Sizing: about 3 big blinds (or 3x the bet) preflop, half to most of the
    // pot after the flop; anything near the whole stack becomes all-in.
    let raise_to = |state: &mut State| -> u64 {
        let target = if preflop {
            if state.current_bet <= state.bb { 3 * state.bb } else { 3 * state.current_bet }
        } else {
            let frac = 0.5 + 0.4 * state.rng.f64();
            state.current_bet + ((pot + to_call) as f64 * frac) as u64
        };
        let (lo, hi) = (state.min_to(i), state.max_to(i));
        let to = target.clamp(lo, hi);
        if to as f64 > 0.6 * hi as f64 { hi } else { to }
    };
    // Putting a big part of the stack in needs a big hand: the more it costs,
    // the stronger the hand has to be.
    let commit_ok = |to: u64, e: f64| -> bool {
        let share = (to - s.bet.min(to)) as f64 / behind;
        share < 0.35 || e > monster || (e > strong && share < 0.6)
    };

    if to_call == 0 {
        let bluff = !preflop && state.street < 3 && r < 0.07;
        let value = e > monster || (e > strong && r < 0.75) || (preflop && e > fair + 0.08 && r < 0.4);
        if can_raise && (value || bluff) {
            let to = raise_to(state);
            if commit_ok(to, e) || (bluff && to as f64 <= 0.35 * behind) {
                return Action::Raise { to };
            }
        }
        return Action::Check;
    }

    let wars = state.raises >= 3;
    let reraise = e > monster || (!wars && e > strong && r < 0.4) || (!wars && !preflop && r < 0.025);
    if can_raise && reraise {
        let to = raise_to(state);
        if commit_ok(to, e) {
            return Action::Raise { to };
        }
    }
    // Big bets usually mean strong hands: ask for more than the bare pot odds.
    let pressure = (to_call as f64 / behind).min(1.0);
    let need = odds + 0.03 + 0.2 * pressure;
    let cheap = to_call <= state.bb && e > fair * 0.7;
    if e >= need || cheap {
        return Action::Call;
    }
    Action::Fold
}
