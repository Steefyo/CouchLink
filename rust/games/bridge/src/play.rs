//! The bots' card play. A bot sees its own hand, dummy once it is down
//! (declarer sees both), the cards played and the auction; nothing else.
//!
//! - Declarer: ruffs losers in the short trump hand, draws trumps while the
//!   opponents have some and we hold more, cashes sure winners once that is
//!   safe (in notrump when the winners make the contract, otherwise it sets
//!   up the longest suit first), then leads low from long suits.
//! - Defenders: lead partner's suit, else the top of a sequence, a
//!   singleton against a suit contract, or fourth best of the longest suit;
//!   later they cash winners and return partner's suit.
//! - Following: second hand low, but cover an honour with an honour; third
//!   hand high (the cheaper of touching cards), unless partner is already
//!   winning; fourth hand wins as cheaply as possible or plays low. Ruff
//!   when an opponent is winning and overruff when possible; discard from
//!   the weakest suit.

use crate::{beats, legal_cards, rank, suit, trick_winner, Card, Played, State};

struct View<'a> {
    st: &'a State,
    seat: usize,
    trump: Option<usize>,
    /// Cards this seat cannot see: the hands of the other two players.
    unseen: Vec<Card>,
    hand: Vec<Card>,
    /// The other hand of our side when visible (declarer ↔ dummy, or dummy
    /// for a defender is not ours), else empty.
    partner_hand: Option<Vec<Card>>,
    /// Dummy's hand when visible and it isn't ours.
    dummy_hand: Option<(usize, Vec<Card>)>,
    declaring: bool,
}

impl<'a> View<'a> {
    fn new(st: &'a State, seat: usize) -> View<'a> {
        let c = st.contract.expect("contract");
        let declaring = seat % 2 == c.declarer % 2;
        let dummy = c.dummy();
        let visible_dummy = st.dummy_visible() || seat == dummy;
        let mut known: Vec<Card> = st.hands[seat].clone();
        let mut partner_hand = None;
        let mut dummy_hand = None;
        if declaring {
            let other = (seat + 2) % 4;
            if visible_dummy || seat == dummy {
                known.extend(&st.hands[other]);
                partner_hand = Some(st.hands[other].clone());
            }
        } else if visible_dummy {
            known.extend(&st.hands[dummy]);
            dummy_hand = Some((dummy, st.hands[dummy].clone()));
        }
        let mut played: Vec<Card> = st.tricks.iter().flat_map(|t| t.cards.iter().map(|p| p.card)).collect();
        played.extend(st.open_trick().iter().map(|p| p.card));
        let unseen = (0..52).filter(|c| !known.contains(c) && !played.contains(c)).collect();
        View { st, seat, trump: c.strain.trump(), unseen, hand: st.hands[seat].clone(), partner_hand, dummy_hand, declaring }
    }

    fn unseen_in(&self, s: usize) -> Vec<Card> {
        self.unseen.iter().copied().filter(|c| suit(*c) == s).collect()
    }

    /// No card the opponents (or partner, for a defender) could hold beats it.
    fn master(&self, c: Card) -> bool {
        self.unseen.iter().all(|u| suit(*u) != suit(c) || rank(*u) < rank(c))
    }

    fn ours(&self) -> Vec<Card> {
        let mut v = self.hand.clone();
        if let Some(p) = &self.partner_hand {
            v.extend(p);
        }
        v
    }
}

fn of_suit(cards: &[Card], s: usize) -> Vec<Card> {
    let mut v: Vec<Card> = cards.iter().copied().filter(|c| suit(*c) == s).collect();
    v.sort_by_key(|c| std::cmp::Reverse(rank(*c)));
    v
}
fn lowest(cards: &[Card]) -> Card {
    *cards.iter().min_by_key(|c| (rank(**c), suit(**c))).unwrap()
}

/// The card the bot plays for `seat` (dummy's seat when declarer plays it).
pub fn choose(st: &State, seat: usize) -> Card {
    let legal = legal_cards(&st.hands[seat], st.open_trick());
    if legal.len() == 1 {
        return legal[0];
    }
    let v = View::new(st, seat);
    let cur = st.open_trick();
    let c = if cur.is_empty() {
        if v.declaring { declarer_lead(&v) } else { defender_lead(&v) }
    } else {
        follow(&v, cur, &legal)
    };
    if legal.contains(&c) { c } else { lowest(&legal) }
}

// ----------------------------------------------------------------- leads

fn declarer_lead(v: &View) -> Card {
    let hand = &v.hand;
    let other = v.partner_hand.clone().unwrap_or_default();
    let c = v.st.contract.unwrap();
    let need = (6 + c.level) as i32 - v.st.won[c.declarer % 2] as i32;
    if let Some(t) = v.trump {
        let out = v.unseen_in(t).len();
        let my_t = of_suit(hand, t);
        let other_t = of_suit(&other, t);
        // Ruff a loser in the short trump hand.
        if !other_t.is_empty() && other_t.len() <= my_t.len() {
            for s in (0..4).filter(|s| *s != t) {
                let mine = of_suit(hand, s);
                if !mine.is_empty() && of_suit(&other, s).is_empty() && !v.master(mine[0]) {
                    return lowest(&mine);
                }
            }
        }
        // Draw trumps.
        if out > 0 && !my_t.is_empty() && my_t.len() + other_t.len() > out {
            if let Some(m) = my_t.iter().rev().find(|c| v.master(**c)) {
                return *m;
            }
            if other_t.iter().any(|c| v.master(*c)) {
                return lowest(&my_t);
            }
            return my_t[0];
        }
        if out == 0 {
            if let Some(m) = cash(v, hand, &other) {
                return m;
            }
        }
    } else {
        // Notrump: cash when the sure winners make the contract.
        if sure_winners(v) as i32 >= need {
            if let Some(m) = cash(v, hand, &other) {
                return m;
            }
        }
    }
    // Set up the longest side suit: the top of a sequence, or low toward
    // the other hand's honours.
    let ours = v.ours();
    let side: Vec<usize> = (0..4).filter(|s| Some(*s) != v.trump && !of_suit(hand, *s).is_empty()).collect();
    if let Some(s) = side.iter().copied().max_by_key(|s| (of_suit(&ours, *s).len(), *s)) {
        let mine = of_suit(hand, s);
        let theirs = of_suit(&other, s);
        if v.master(mine[0]) {
            return mine[0];
        }
        let toward = theirs.first().map_or(false, |t| rank(*t) > rank(mine[0]) && rank(*t) >= 11);
        if !toward && mine.len() >= 2 && rank(mine[0]) >= 10 && rank(mine[0]) == rank(mine[1]) + 1 {
            return mine[0];
        }
        return lowest(&mine);
    }
    lowest(hand)
}

/// A sure winner to cash, from the shorter hand first, or a low card
/// toward the other hand's winners.
fn cash(v: &View, hand: &[Card], other: &[Card]) -> Option<Card> {
    let mut best: Option<(usize, Card)> = None;
    let side = |s: usize| Some(s) != v.trump;
    for s in 0..4 {
        let mine = of_suit(hand, s);
        if let Some(top) = mine.first() {
            if v.master(*top) {
                let key = of_suit(other, s).len() + 20 - mine.len();
                if best.map_or(true, |(k, _)| key > k) {
                    best = Some((key, *top));
                }
            }
        }
    }
    if best.is_none() {
        for s in (0..4).filter(|s| side(*s)) {
            let mine = of_suit(hand, s);
            if !mine.is_empty() && of_suit(other, s).first().map_or(false, |t| v.master(*t)) {
                return Some(lowest(&mine));
            }
        }
    }
    best.map(|(_, c)| c)
}

/// Tricks declarer can take on top in notrump.
fn sure_winners(v: &View) -> usize {
    let other = v.partner_hand.clone().unwrap_or_default();
    (0..4)
        .map(|s| {
            let a = of_suit(&v.hand, s);
            let b = of_suit(&other, s);
            let top_unseen = v.unseen_in(s).iter().map(|c| rank(*c)).max().unwrap_or(0);
            let winners = a.iter().chain(&b).filter(|c| rank(**c) > top_unseen).count();
            winners.min(a.len().max(b.len()))
        })
        .sum()
}

/// From a run of cards in one suit (high to low): the top of a sequence of
/// two touching honours, fourth best from four or more, else low (or top of
/// a doubleton).
fn lead_from(cards: &[Card]) -> Card {
    if cards.len() >= 2 && rank(cards[0]) >= 11 && rank(cards[0]) == rank(cards[1]) + 1 {
        return cards[0];
    }
    if cards.len() == 2 {
        return cards[0];
    }
    if cards.len() >= 4 {
        return cards[3];
    }
    if cards.len() == 3 && rank(cards[0]) < 11 {
        return cards[0];
    }
    *cards.last().unwrap()
}

fn partner_suits(v: &View) -> Vec<usize> {
    let partner = (v.seat + 2) % 4;
    let st = v.st;
    st.auction
        .iter()
        .enumerate()
        .filter(|(i, _)| crate::caller(st.dealer, *i) == partner)
        .filter_map(|(_, c)| match c { crate::Call::Bid { strain, .. } => strain.trump(), _ => None })
        .collect()
}

fn defender_lead(v: &View) -> Card {
    let hand = &v.hand;
    let opening = v.st.tricks.is_empty();
    let pref: Vec<usize> = partner_suits(v).into_iter().filter(|s| Some(*s) != v.trump).collect();
    if opening {
        for s in pref.iter().rev() {
            let mine = of_suit(hand, *s);
            if !mine.is_empty() {
                return if mine.len() >= 3 && rank(mine[0]) >= 12 && rank(mine[0]) != rank(mine[1]) + 1 {
                    *mine.last().unwrap()
                } else {
                    lead_from(&mine)
                };
            }
        }
        let side: Vec<usize> = (0..4).filter(|s| Some(*s) != v.trump && !of_suit(hand, *s).is_empty()).collect();
        // Top of the strongest sequence.
        let seq = side
            .iter()
            .map(|s| of_suit(hand, *s))
            .filter(|m| m.len() >= 2 && rank(m[0]) >= 11 && rank(m[0]) == rank(m[1]) + 1)
            .max_by_key(|m| rank(m[0]));
        if let Some(m) = seq {
            return m[0];
        }
        if let Some(t) = v.trump {
            if !of_suit(hand, t).is_empty() {
                if let Some(s) = side.iter().find(|s| of_suit(hand, **s).len() == 1) {
                    let m = of_suit(hand, *s);
                    if rank(m[0]) < 13 {
                        return m[0];
                    }
                }
            }
            // Don't lead away from an ace against a suit contract.
            let safe: Vec<usize> = side.iter().copied().filter(|s| rank(of_suit(hand, *s)[0]) != 14).collect();
            let pool = if safe.is_empty() { side.clone() } else { safe };
            if let Some(s) = pool.iter().copied().max_by_key(|s| (of_suit(hand, *s).len(), *s)) {
                return lead_from(&of_suit(hand, s));
            }
            return lowest(hand);
        }
        if let Some(s) = side.iter().copied().max_by_key(|s| (of_suit(hand, *s).len(), *s)) {
            return lead_from(&of_suit(hand, s));
        }
        return lowest(hand);
    }
    let dummy_cards = v.dummy_hand.as_ref().map(|(_, h)| h.clone()).unwrap_or_default();
    let dummy_ruffs = |s: usize| match v.trump {
        Some(t) => s != t && of_suit(&dummy_cards, s).is_empty() && !of_suit(&dummy_cards, t).is_empty(),
        None => false,
    };
    // Cash a winner (not into a ruff by dummy). Against a suit contract
    // side-suit winners are cashed early, before declarer can discard.
    let early = v.trump.map_or(true, |t| v.st.tricks.len() < 4 || v.unseen_in(t).is_empty());
    for s in 0..4 {
        if let Some(top) = of_suit(hand, s).first() {
            if v.master(*top) && !dummy_ruffs(s) && (early || Some(s) == v.trump) {
                return *top;
            }
        }
    }
    // Return the suit partner led.
    let partner = (v.seat + 2) % 4;
    let led_by_partner: Vec<usize> = v.st.tricks.iter().filter(|t| t.leader == partner).map(|t| suit(t.cards[0].card)).collect();
    for s in led_by_partner.iter().chain(pref.iter()) {
        let m = of_suit(hand, *s);
        if !m.is_empty() && !dummy_ruffs(*s) {
            return if m.len() <= 2 { m[0] } else { *m.last().unwrap() };
        }
    }
    // Lead where dummy is weak and won't ruff.
    let options: Vec<usize> = (0..4).filter(|s| !of_suit(hand, *s).is_empty() && Some(*s) != v.trump && !dummy_ruffs(*s)).collect();
    let pool = if options.is_empty() { (0..4).filter(|s| !of_suit(hand, *s).is_empty()).collect() } else { options };
    let s = pool
        .into_iter()
        .min_by_key(|s| (of_suit(&dummy_cards, *s).first().map_or(0, |c| rank(*c)), std::cmp::Reverse(of_suit(hand, *s).len())))
        .unwrap();
    lead_from(&of_suit(hand, s))
}

// ---------------------------------------------------------------- follow

fn follow(v: &View, cur: &[Played], legal: &[Card]) -> Card {
    let led = suit(cur[0].card);
    let w = trick_winner(cur, v.trump).unwrap();
    let pos = cur.len() + 1;
    let partner_winning = w.seat % 2 == v.seat % 2;
    let following = legal.iter().all(|c| suit(*c) == led);
    let winners: Vec<Card> = legal.iter().copied().filter(|c| beats(*c, w.card, led, v.trump)).collect();
    let cheapest_winner = winners.iter().copied().min_by_key(|c| (Some(suit(*c)) == v.trump, rank(*c)));

    // The hand still to play after us, when we can see it.
    let next_seat = (v.seat + 1) % 4;
    let next_visible: Option<Vec<Card>> = if pos == 4 {
        None
    } else if let Some((d, h)) = &v.dummy_hand {
        (*d == next_seat).then(|| h.clone())
    } else if v.declaring && next_seat % 2 == v.seat % 2 {
        None
    } else if v.declaring && (v.seat + 2) % 4 == next_seat {
        v.partner_hand.clone()
    } else {
        None
    };
    // Can the visible next hand beat card `c`?
    let next_beats = |c: Card| -> bool {
        match &next_visible {
            Some(h) => {
                let f = legal_cards(h, cur);
                f.iter().any(|x| beats(*x, c, led, v.trump))
            }
            None => !v.master(c),
        }
    };

    if following {
        if pos == 4 {
            return if partner_winning { lowest(legal) } else { cheapest_winner.unwrap_or_else(|| lowest(legal)) };
        }
        if pos == 2 {
            // Cover an honour with an honour.
            let lc = cur[0].card;
            if !partner_winning && rank(lc) >= 11 && suit(w.card) == led {
                if let Some(c) = winners.iter().copied().filter(|c| rank(*c) >= 12).min_by_key(|c| rank(*c)) {
                    return c;
                }
            }
            // Win if the last hand (visible, partner's side) cannot do better and it's a sure winner.
            if let Some(c) = cheapest_winner {
                if v.master(c) && next_visible.as_ref().map_or(false, |_| !next_beats(c)) && v.st.tricks.len() >= 6 {
                    return c;
                }
            }
            return lowest(legal);
        }
        // Third hand.
        if partner_winning {
            let safe = match &next_visible {
                Some(_) => !next_beats(w.card),
                None => v.master(w.card),
            };
            if safe {
                return lowest(legal);
            }
        }
        if winners.is_empty() {
            return lowest(legal);
        }
        // When the fourth hand is visible, play the cheapest card that holds.
        if next_visible.is_some() {
            if let Some(c) = winners.iter().copied().filter(|c| !next_beats(*c)).min_by_key(|c| rank(*c)) {
                return c;
            }
            // Nothing holds: partner's card stands, or force out the high card.
            return if partner_winning { lowest(legal) } else { cheapest_winner.unwrap() };
        }
        // Third hand high: the cheapest of our touching top cards.
        let mine = of_suit(legal, led);
        let mut pick = mine[0];
        for c in &mine[1..] {
            let between = v.unseen.iter().any(|u| suit(*u) == led && rank(*u) < rank(pick) && rank(*u) > rank(*c));
            if between {
                break;
            }
            pick = *c;
        }
        return if beats(pick, w.card, led, v.trump) { pick } else { cheapest_winner.unwrap() };
    }

    // Void in the suit led.
    let partner_safe = partner_winning && (pos == 4 || match &next_visible {
        Some(_) => !next_beats(w.card),
        None => v.master(w.card) && suit(w.card) == led && pos == 3,
    });
    if !partner_safe {
        if let Some(t) = v.trump {
            let ruffs: Vec<Card> = winners.iter().copied().filter(|c| suit(*c) == t).collect();
            if !ruffs.is_empty() && !(partner_winning && pos == 2) {
                // Overruff the next hand when we can see it.
                let pick = ruffs.iter().copied().filter(|c| !next_beats(*c) || next_visible.is_none()).min_by_key(|c| rank(*c));
                return pick.unwrap_or_else(|| lowest(&ruffs));
            }
        }
    }
    discard(v, legal)
}

/// The lowest card of our weakest side suit.
fn discard(v: &View, legal: &[Card]) -> Card {
    let side: Vec<Card> = legal.iter().copied().filter(|c| Some(suit(*c)) != v.trump).collect();
    let pool = if side.is_empty() { legal.to_vec() } else { side };
    let ours = v.ours();
    let worth = |s: usize| -> i32 {
        let cards = of_suit(&ours, s);
        let mine = of_suit(&v.hand, s);
        let masters = mine.iter().filter(|c| v.master(**c)).count() as i32;
        let honours = mine.iter().filter(|c| rank(**c) >= 11).count() as i32;
        // Guarded honours and long suits are worth keeping.
        masters * 10 + honours * 4 + cards.len() as i32
    };
    let s = pool.iter().map(|c| suit(*c)).min_by_key(|s| (worth(*s), *s)).unwrap();
    lowest(&of_suit(&pool, s))
}

