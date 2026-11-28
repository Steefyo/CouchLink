//! The Monopoly bot. It only looks at what its seat may see: the board,
//! everyone's cash and deeds, its own sealed bid and offers made to it.

use super::*;

/// Deeds still with the bank: many of them means it is early in the game.
fn unowned(s: &State) -> usize {
    (0..40).filter(|&i| ownable(i) && s.owner[i].is_none()).count()
}

/// Cash the bot keeps back for rent: small early on, more once opponents
/// have houses.
fn reserve(s: &State, p: usize) -> i64 {
    let danger = (0..40)
        .filter(|&i| matches!(s.owner[i], Some(o) if o != p && !s.players[o].bankrupt))
        .map(|i| s.rent(i, 7))
        .max()
        .unwrap_or(0);
    let base = if unowned(s) > 12 { 60 } else { 150 };
    (base + danger / 3).min(500)
}

fn group_size(g: u8) -> usize {
    members(g).count()
}

/// Would owning `i` complete `p`'s set?
fn completes(s: &State, p: usize, i: usize) -> bool {
    let g = BOARD[i].group;
    g < 9 && members(g).all(|j| j == i || s.owner[j] == Some(p))
}

/// Does some other player own every other deed of `i`'s group?
fn blocks(s: &State, p: usize, i: usize) -> bool {
    let g = BOARD[i].group;
    if g >= 9 {
        return false;
    }
    let others: Vec<Option<usize>> = members(g).filter(|&j| j != i).map(|j| s.owner[j]).collect();
    matches!(others.first(), Some(Some(o)) if *o != p) && others.iter().all(|x| *x == others[0])
}

/// What getting deed `i` is worth to `p`.
pub(crate) fn value_to(s: &State, p: usize, i: usize) -> i64 {
    let q = &BOARD[i];
    let mine = members(q.group).filter(|&j| j != i && s.owner[j] == Some(p)).count() as i64;
    let mut v = q.price;
    if completes(s, p, i) {
        v = v * 2 + 100;
    } else if q.group < 8 {
        v += q.price * mine / 2;
    } else {
        v += 25 * mine;
    }
    if blocks(s, p, i) {
        v += q.price / 2;
    }
    v
}

/// What losing deed `i` costs `p` (before any harm of handing it over).
fn keep_value(s: &State, p: usize, i: usize) -> i64 {
    let q = &BOARD[i];
    let base = if s.mortgaged[i] { q.price - unmortgage_cost(i) / 2 } else { q.price };
    if s.owns_group(p, q.group) {
        return base * 2 + 100;
    }
    let others = members(q.group).filter(|&j| j != i && s.owner[j] == Some(p)).count() as i64;
    base + q.price * others / 2
}

/// How good a trade looks to `p`, one of its two sides (positive = good).
fn trade_gain(s: &State, p: usize, t: &Trade) -> i64 {
    let (inn, out, cash_in, cash_out, other) =
        if t.to == p { (&t.give, &t.get, t.give_cash, t.get_cash, t.from) } else { (&t.get, &t.give, t.get_cash, t.give_cash, t.to) };
    let mut gain = cash_in - cash_out;
    for &i in inn {
        gain += value_to(s, p, i as usize);
    }
    for &i in out {
        let i = i as usize;
        gain -= keep_value(s, p, i);
        // Handing over the last deed of a set is worth a lot more to them.
        let g = BOARD[i].group;
        let theirs = members(g).all(|j| j == i || s.owner[j] == Some(other));
        if g < 9 && theirs {
            gain -= BOARD[i].price;
        }
    }
    gain
}

/// The bot accepts only clearly favourable deals.
fn accepts(s: &State, p: usize, t: &Trade) -> bool {
    let given: i64 = (if t.to == p { &t.get } else { &t.give }).iter().map(|&i| BOARD[i as usize].price).sum();
    let cash_out = if t.to == p { t.get_cash } else { t.give_cash };
    s.trade_valid(t) && s.players[p].cash - cash_out >= 50 && trade_gain(s, p, t) >= 50 + given / 5
}

/// A cash offer for the one deed missing from a set, priced so that the
/// owner (if it reasons like this bot) takes it.
fn set_offer(s: &State, p: usize) -> Option<Trade> {
    let budget = s.players[p].cash - reserve(s, p);
    let mut best: Option<(i64, Trade)> = None;
    for g in 0..8u8 {
        let mine = s.count_owned(p, g);
        if mine + 1 != group_size(g) {
            continue;
        }
        let Some(j) = members(g).find(|&j| s.owner[j] != Some(p)) else { continue };
        let Some(o) = s.owner[j] else { continue };
        if s.players[o].bankrupt || !s.tradeable(j) || members(g).any(|k| s.owner[k] == Some(p) && !s.tradeable(k)) {
            continue;
        }
        let mut cash = BOARD[j].price;
        while cash <= budget {
            let t = Trade { from: p, to: o, give: vec![], get: vec![j as u8], give_cash: cash, get_cash: 0 };
            if accepts(s, o, &t) {
                let worth = value_to(s, p, j) - cash;
                if best.as_ref().map_or(true, |(w, _)| worth > *w) {
                    best = Some((worth, t));
                }
                break;
            }
            cash += 10;
        }
    }
    best.map(|(_, t)| t)
}

fn sq_action(i: usize, f: fn(u8) -> Action) -> Action {
    f(i as u8)
}

/// One step towards paying a debt: loose deeds are mortgaged first, then
/// buildings sold from the cheapest set, then the sets themselves.
fn raise_step(s: &State, p: usize) -> Option<Action> {
    let loose = (0..40)
        .filter(|&i| s.can_mortgage(p, i) && !s.owns_group(p, BOARD[i].group))
        .min_by_key(|&i| BOARD[i].price);
    if let Some(i) = loose {
        return Some(sq_action(i, |sq| Action::Mortgage { sq }));
    }
    let sell = (0..40).filter(|&i| s.can_sell(p, i)).min_by_key(|&i| (BOARD[i].rent[s.houses[i] as usize], i));
    if let Some(i) = sell {
        return Some(sq_action(i, |sq| Action::Sell { sq }));
    }
    let set = (0..40).filter(|&i| s.can_mortgage(p, i)).min_by_key(|&i| BOARD[i].price);
    set.map(|i| sq_action(i, |sq| Action::Mortgage { sq }))
}

pub fn step(s: &mut State, pid: &str) -> Option<Action> {
    let p = s.idx(pid)?;
    if s.players[p].bankrupt || s.over() {
        return None;
    }
    let me = &s.players[p];
    let cash = me.cash;
    let is_cur = s.cur == p;
    match s.phase.clone() {
        Phase::Over { .. } => None,
        Phase::Offer { trade, .. } => {
            if trade.to != p {
                return None;
            }
            Some(if accepts(s, p, &trade) { Action::Accept } else { Action::Reject })
        }
        Phase::Auction { sq, bids } => {
            if bids[p].is_some() {
                return None;
            }
            let i = sq as usize;
            let must = completes(s, p, i) || blocks(s, p, i);
            let budget = if must { cash - 20 } else { cash - reserve(s, p) / 2 };
            let jitter = 85 + s.rng.below(16) as i64; // 85..=100 %
            let limit = value_to(s, p, i) * jitter / 100;
            Some(Action::Bid { amount: limit.min(budget).clamp(0, cash) })
        }
        Phase::Debt => {
            let d = s.debts.first()?;
            if d.from != p {
                return None;
            }
            if cash >= d.amount {
                return Some(Action::Pay);
            }
            if s.liquid(p) >= d.amount {
                if let Some(a) = raise_step(s, p) {
                    return Some(a);
                }
            }
            Some(Action::Bankrupt)
        }
        Phase::Buy { sq } => {
            if !is_cur {
                return None;
            }
            let i = sq as usize;
            let price = BOARD[i].price;
            let must = completes(s, p, i) || blocks(s, p, i);
            let keep = if must { 0 } else { reserve(s, p) };
            Some(if cash - price >= keep { Action::Buy } else { Action::Decline })
        }
        Phase::Roll => {
            if !is_cur {
                return None;
            }
            if me.jail && me.jail_turns < 2 {
                // Early on, get out and buy; later, jail is a safe place to sit.
                let early = unowned(s) > 8;
                if early && !me.cards.is_empty() {
                    return Some(Action::Card);
                }
                if early && cash >= BAIL + reserve(s, p) {
                    return Some(Action::Bail);
                }
            }
            Some(Action::Roll)
        }
        Phase::After => {
            if !is_cur {
                return None;
            }
            let res = reserve(s, p);
            // Lift mortgages on sets first, so they can be built on.
            let lift = (0..40)
                .filter(|&i| s.can_unmortgage(p, i) && cash - unmortgage_cost(i) >= res + 100)
                .max_by_key(|&i| (s.owns_group(p, BOARD[i].group), BOARD[i].price));
            if let Some(i) = lift {
                return Some(sq_action(i, |sq| Action::Unmortgage { sq }));
            }
            // Build evenly (the rules force it) on the set where a house adds most rent.
            let build = (0..40)
                .filter(|&i| s.can_build(p, i) && cash - BOARD[i].house >= res)
                .max_by_key(|&i| {
                    let h = s.houses[i] as usize;
                    (BOARD[i].rent[h + 1] - BOARD[i].rent[h]) * 100 / BOARD[i].house
                });
            if let Some(i) = build {
                return Some(sq_action(i, |sq| Action::Build { sq }));
            }
            if s.last_offer != Some((p, s.turn)) {
                if let Some(t) = set_offer(s, p) {
                    return Some(Action::Propose {
                        to: s.pid(t.to),
                        give: t.give,
                        get: t.get,
                        give_cash: t.give_cash,
                        get_cash: t.get_cash,
                    });
                }
            }
            Some(Action::End)
        }
    }
}
