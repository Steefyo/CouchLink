//! The Stratego bot. It only looks at what its seat may see: its own ranks,
//! enemy ranks that have been revealed in battle, which enemy ranks have
//! fallen, and where enemy pieces stand (a piece outside its deployment zone
//! has moved, so it is neither a Bomb nor the Flag).
//!
//! Each legal move gets a score: the expected result of a battle against
//! what the target could be, plus a bonus for probing unknown pieces with
//! cheap ones, minus the danger of standing next to stronger enemies (the
//! Marshal fears an unknown piece that might be the Spy), plus a pull
//! towards targets this piece can beat and a little noise. The best move is
//! played, so the bot never stalls while it has a legal move.

use super::*;

/// Rough worth of a piece of each rank, in "points".
fn worth(rank: u8, enemy_marshal_alive: bool) -> f64 {
    match rank {
        FLAG => 1000.0,
        SPY => {
            if enemy_marshal_alive {
                7.0
            } else {
                1.0
            }
        }
        SCOUT => 1.5,
        MINER => 4.0,
        4 => 2.5,
        5 => 3.5,
        6 => 5.0,
        7 => 7.0,
        8 => 10.0,
        9 => 14.0,
        MARSHAL => 20.0,
        _ => 2.0, // Bomb
    }
}

/// What the bot knows about one enemy piece.
#[derive(Clone, Copy)]
enum Seen {
    Rank(u8),
    /// Unknown; `true` if it has moved (so it is not a Bomb or the Flag).
    Hidden(bool),
}

struct Know {
    /// Enemy pieces by square.
    enemy: Vec<Option<Seen>>,
    /// How many unrevealed enemy pieces of each rank are still alive.
    pool: [f64; 12],
    my_marshal_alive: bool,
    enemy_marshal_alive: bool,
}

impl Know {
    fn new(s: &State, me: usize) -> Know {
        let foe = 1 - me;
        let mut pool = [0f64; 12];
        for &(r, n) in ARMY.iter() {
            pool[r as usize] = n as f64;
        }
        for &r in &s.lost[foe] {
            pool[r as usize] -= 1.0;
        }
        // The enemy's last move shows that piece can move.
        let moved_to = s.last.as_ref().filter(|l| s.order.get(foe).is_some_and(|p| *p == l.by)).map(|l| l.to);
        let enemy: Vec<Option<Seen>> = (0..CELLS)
            .map(|i| {
                let p = s.board[i].as_ref().filter(|p| p.owner == foe)?;
                if p.revealed {
                    pool[p.rank as usize] -= 1.0;
                    Some(Seen::Rank(p.rank))
                } else {
                    Some(Seen::Hidden(!in_zone(foe, i) || moved_to == Some(i)))
                }
            })
            .collect();
        for x in pool.iter_mut() {
            *x = x.max(0.0);
        }
        let alive = |seat: usize| !s.lost[seat].contains(&MARSHAL);
        Know { enemy, pool, my_marshal_alive: alive(me), enemy_marshal_alive: alive(foe) }
    }

    /// Probability of each rank for an enemy piece.
    fn dist(&self, seen: Seen) -> [f64; 12] {
        let mut d = [0f64; 12];
        match seen {
            Seen::Rank(r) => d[r as usize] = 1.0,
            Seen::Hidden(moved) => {
                d = self.pool;
                if moved {
                    d[FLAG as usize] = 0.0;
                    d[BOMB as usize] = 0.0;
                }
                let total: f64 = d.iter().sum();
                if total > 0.0 {
                    d.iter_mut().for_each(|x| *x /= total);
                } else {
                    d[4] = 1.0; // only with an inconsistent board
                }
            }
        }
        d
    }

    fn worth_mine(&self, rank: u8) -> f64 {
        worth(rank, self.enemy_marshal_alive)
    }

    fn worth_theirs(&self, rank: u8, hidden: bool) -> f64 {
        // An unknown piece is rarely the Flag; don't let that dream drive every attack.
        if rank == FLAG && hidden {
            15.0
        } else {
            worth(rank, self.my_marshal_alive)
        }
    }

    /// Expected points from my `rank` attacking `seen`, and the chance it wins.
    fn attack(&self, rank: u8, seen: Seen) -> (f64, f64) {
        let hidden = matches!(seen, Seen::Hidden(_));
        let mut gain = 0.0;
        let mut win = 0.0;
        for (d, &p) in self.dist(seen).iter().enumerate() {
            if p == 0.0 {
                continue;
            }
            let d = d as u8;
            gain += p * match fight(rank, d) {
                Outcome::Attacker => {
                    win += p;
                    self.worth_theirs(d, hidden)
                }
                Outcome::Defender => -self.worth_mine(rank),
                Outcome::Both => self.worth_theirs(d, hidden) - self.worth_mine(rank),
            };
        }
        if hidden && rank <= 5 && rank != SPY {
            gain += 1.5; // a cheap piece finds out what it is
        }
        if rank >= 7 {
            gain -= 0.5; // fighting shows the enemy where our big pieces are
        }
        (gain, win)
    }

    /// Points my piece of `rank` on square `at` may lose to an enemy next to
    /// it attacking (the worst neighbour). `known`: the enemy knows its rank.
    fn danger(&self, board: &[Option<Piece>], at: usize, rank: u8, known: bool, skip: Option<usize>) -> f64 {
        let mut worst: f64 = 0.0;
        for n in neighbours(at) {
            if Some(n) == skip || board[n].is_none() {
                continue;
            }
            let Some(seen) = self.enemy[n] else { continue };
            // It has to move to attack, so it is not a Bomb or the Flag.
            let d = self.dist(match seen {
                Seen::Hidden(_) => Seen::Hidden(true),
                s => s,
            });
            if d[FLAG as usize] + d[BOMB as usize] >= 1.0 {
                continue;
            }
            let mut lose = 0.0;
            for (e, &p) in d.iter().enumerate() {
                match fight(e as u8, rank) {
                    Outcome::Attacker => lose += p * self.worth_mine(rank),
                    Outcome::Both => lose += p * (self.worth_mine(rank) - self.worth_theirs(e as u8, true)).max(0.0),
                    Outcome::Defender => {}
                }
            }
            // The Spy only has to guess right once.
            let spy = if rank == MARSHAL { d[SPY as usize] * self.worth_mine(MARSHAL) } else { 0.0 };
            let risk = if known { lose } else { lose * 0.35 + spy * 0.6 };
            worst = worst.max(risk);
        }
        worst
    }

    /// Distance to the nearest enemy this piece expects to gain from
    /// attacking (cheap pieces also go and look at unknown ones).
    fn pull(&self, rank: u8, at: usize) -> Option<i32> {
        let (r, c) = ((at / SIZE) as i32, (at % SIZE) as i32);
        (0..CELLS)
            .filter(|&i| self.enemy[i].is_some_and(|seen| self.attack(rank, seen).0 > 0.0))
            .map(|i| (r - (i / SIZE) as i32).abs() + (c - (i % SIZE) as i32).abs())
            .min()
    }
}

/// The bot's move for `seat`, which is to move.
pub fn choose(s: &mut State, seat: usize) -> Option<[usize; 2]> {
    let moves = legal_moves(&s.board, seat);
    if moves.is_empty() {
        return None;
    }
    let k = Know::new(s, seat);
    let prev = s.bot_prev.get(seat).copied().flatten();
    // The longer nothing happens, the bolder the bot gets, so games don't
    // fizzle out into the quiet-spell draw.
    let bold = s.quiet.saturating_sub(20) as f64 / 40.0;
    let forward = |i: usize| if seat == 0 { (SIZE - 1 - i / SIZE) as f64 } else { (i / SIZE) as f64 };
    // Pull distances depend only on (rank, square), so cache them.
    let mut pulls: BTreeMap<(u8, usize), Option<i32>> = BTreeMap::new();
    let mut pull = |rank: u8, at: usize| *pulls.entry((rank, at)).or_insert_with(|| k.pull(rank, at));
    let mut best = None;
    let mut best_score = f64::NEG_INFINITY;
    for m in moves {
        let [from, to] = m;
        let me = s.board[from].as_ref().unwrap();
        let (rank, known) = (me.rank, me.revealed);
        // Moving away from danger is worth what we stood to lose.
        let mut score = k.danger(&s.board, from, rank, known, None);
        match k.enemy[to].filter(|_| s.board[to].is_some()) {
            Some(seen) => {
                let (gain, win) = k.attack(rank, seen);
                score += gain + bold;
                // A winner stays on the square, revealed.
                score -= win * k.danger(&s.board, to, rank, true, Some(to));
            }
            None => {
                score -= k.danger(&s.board, to, rank, known, None);
                if let (Some(a), Some(b)) = (pull(rank, from), pull(rank, to)) {
                    score += (0.4 + bold / 4.0) * (a - b) as f64;
                }
                if rank <= 5 {
                    score += 0.08 * (forward(to) - forward(from));
                }
                if prev == Some([to, from]) {
                    score -= 1.0; // don't just shuffle back and forth
                }
                if rank >= 9 {
                    score -= 0.3; // keep the big pieces back until there is work
                }
            }
        }
        score += s.rng.f64() * 0.3;
        if score > best_score {
            best_score = score;
            best = Some(m);
        }
    }
    let m = best?;
    if s.bot_prev.len() < 2 {
        s.bot_prev = vec![None; 2];
    }
    s.bot_prev[seat] = Some(m);
    Some(m)
}
