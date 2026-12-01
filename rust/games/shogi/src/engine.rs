//! Shogi positions and move generation.
//!
//! Board: 81 squares, `sq = row * 9 + col`, seen from Sente (Black, who
//! moves first): row 0 is the far side (Gote's back rank), col 0 is the
//! left edge. In shogi notation that square is file `9 - col`, rank
//! `a + row` (so Sente's first pawn push 7g-7f is col 2, row 6 to row 5).
//!
//! Board strings hold one letter per square, row 0 first, upper case for
//! Sente and lower case for Gote, `.` for empty:
//! `K` king, `R` rook, `B` bishop, `G` gold, `S` silver, `N` knight,
//! `L` lance, `P` pawn, and the promoted pieces `D` dragon (rook),
//! `H` horse (bishop), `A` promoted silver, `M` promoted knight,
//! `U` promoted lance, `T` tokin (pawn).

pub const PAWN: u8 = 1;
pub const LANCE: u8 = 2;
pub const KNIGHT: u8 = 3;
pub const SILVER: u8 = 4;
pub const GOLD: u8 = 5;
pub const BISHOP: u8 = 6;
pub const ROOK: u8 = 7;
pub const KING: u8 = 8;
pub const PROMO: u8 = 16;
pub const GOTE: u8 = 32;
/// `Move::from` for a drop from the hand.
pub const DROP: u8 = 81;
/// No king on the board (only in hand-made test positions).
const NONE: u8 = 255;

pub const START: &str = concat!(
    "lnsgkgsnl", ".r.....b.", "ppppppppp", ".........", ".........",
    ".........", "PPPPPPPPP", ".B.....R.", "LNSGKGSNL",
);

/// Steps in Sente's orientation (row -1 is forward).
const KING8: [(i8, i8); 8] = [(-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1)];
const GOLD6: [(i8, i8); 6] = [(-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, 0)];
const SILVER5: [(i8, i8); 5] = [(-1, -1), (-1, 0), (-1, 1), (1, -1), (1, 1)];
const KNIGHT2: [(i8, i8); 2] = [(-2, -1), (-2, 1)];
const PAWN1: [(i8, i8); 1] = [(-1, 0)];
const ORTH: [(i8, i8); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
const DIAG: [(i8, i8); 4] = [(-1, -1), (-1, 1), (1, -1), (1, 1)];
const FORWARD: [(i8, i8); 1] = [(-1, 0)];

pub const fn base(p: u8) -> u8 { p & 15 }
pub const fn promoted(p: u8) -> bool { p & PROMO != 0 }
/// 0 = Sente, 1 = Gote.
pub const fn owner(p: u8) -> usize { ((p & GOTE) >> 5) as usize }
pub const fn piece(kind: u8, side: usize) -> u8 { kind | if side == 1 { GOTE } else { 0 } }
const fn on_board(r: i32, c: i32) -> bool { r >= 0 && r < 9 && c >= 0 && c < 9 }
/// Rows counted from `side`'s far edge: 0 is the last rank for that side.
pub const fn depth(sq: u8, side: usize) -> u8 { if side == 0 { sq / 9 } else { 8 - sq / 9 } }
pub const fn in_zone(sq: u8, side: usize) -> bool { depth(sq, side) <= 2 }
pub const fn can_promote_kind(k: u8) -> bool { matches!(k, PAWN | LANCE | KNIGHT | SILVER | BISHOP | ROOK) }

/// A piece of this kind on `sq` could never move again unpromoted.
pub const fn dead_end(kind: u8, sq: u8, side: usize) -> bool {
    match kind {
        PAWN | LANCE => depth(sq, side) == 0,
        KNIGHT => depth(sq, side) <= 1,
        _ => false,
    }
}

fn steps(p: u8) -> &'static [(i8, i8)] {
    if promoted(p) {
        return match base(p) {
            ROOK => &DIAG,
            BISHOP => &ORTH,
            _ => &GOLD6,
        };
    }
    match base(p) {
        KING => &KING8,
        GOLD => &GOLD6,
        SILVER => &SILVER5,
        KNIGHT => &KNIGHT2,
        PAWN => &PAWN1,
        _ => &[],
    }
}

fn slides(p: u8) -> &'static [(i8, i8)] {
    match base(p) {
        ROOK => &ORTH,
        BISHOP => &DIAG,
        LANCE if !promoted(p) => &FORWARD,
        _ => &[],
    }
}

/// Orients a Sente step for `side`.
const fn orient((dr, dc): (i8, i8), side: usize) -> (i32, i32) {
    if side == 0 { (dr as i32, dc as i32) } else { (-dr as i32, -dc as i32) }
}

pub fn letter(p: u8) -> char {
    if p == 0 {
        return '.';
    }
    let c = if promoted(p) {
        match base(p) { PAWN => 'T', LANCE => 'U', KNIGHT => 'M', SILVER => 'A', BISHOP => 'H', ROOK => 'D', _ => '?' }
    } else {
        match base(p) { PAWN => 'P', LANCE => 'L', KNIGHT => 'N', SILVER => 'S', GOLD => 'G', BISHOP => 'B', ROOK => 'R', KING => 'K', _ => '?' }
    };
    if owner(p) == 1 { c.to_ascii_lowercase() } else { c }
}

pub fn from_letter(c: char) -> u8 {
    let p = match c.to_ascii_uppercase() {
        'P' => PAWN, 'L' => LANCE, 'N' => KNIGHT, 'S' => SILVER, 'G' => GOLD, 'B' => BISHOP, 'R' => ROOK, 'K' => KING,
        'T' => PAWN | PROMO, 'U' => LANCE | PROMO, 'M' => KNIGHT | PROMO, 'A' => SILVER | PROMO,
        'H' => BISHOP | PROMO, 'D' => ROOK | PROMO,
        _ => return 0,
    };
    if c.is_ascii_lowercase() { p | GOTE } else { p }
}

/// The hand letter of a droppable kind (upper case).
pub fn kind_letter(k: u8) -> char { letter(k) }

/// Square name in shogi notation, e.g. `7g`.
pub fn square_name(s: u8) -> String {
    format!("{}{}", 9 - s % 9, (b'a' + s / 9) as char)
}

/// One move: a board move (`from` < 81) or a drop (`from == DROP`, `drop` = kind).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: u8,
    pub to: u8,
    pub promo: bool,
    pub drop: u8,
}

impl Move {
    pub const fn step(from: u8, to: u8, promo: bool) -> Self { Move { from, to, promo, drop: 0 } }
    pub const fn put(kind: u8, to: u8) -> Self { Move { from: DROP, to, promo: false, drop: kind } }
    pub const fn is_drop(&self) -> bool { self.from == DROP }
}

/// Hands: counts per kind, index `kind - 1` (pawn, lance, knight, silver, gold, bishop, rook).
pub type Hand = [u8; 7];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pos {
    pub b: [u8; 81],
    pub hands: [Hand; 2],
    /// 0 = Sente to move, 1 = Gote.
    pub side: usize,
    pub kings: [u8; 2],
}

impl Pos {
    pub fn start() -> Self { Pos::parse(START, [[0; 7]; 2], 0) }

    pub fn parse(s: &str, hands: [Hand; 2], side: usize) -> Self {
        let mut b = [0u8; 81];
        for (i, c) in s.chars().take(81).enumerate() {
            b[i] = from_letter(c);
        }
        let mut p = Pos { b, hands, side, kings: [NONE; 2] };
        for s in 0..81 {
            if base(b[s]) == KING {
                p.kings[owner(b[s])] = s as u8;
            }
        }
        p
    }

    pub fn board_string(&self) -> String { self.b.iter().map(|&p| letter(p)).collect() }

    /// A 53-bit key of the board, both hands and the side to move (fits a JS number).
    pub fn key(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |x: u8| {
            h ^= x as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        };
        for &x in &self.b {
            eat(x);
        }
        for hand in &self.hands {
            for &n in hand {
                eat(n);
            }
        }
        eat(self.side as u8);
        (h ^ (h >> 29)) & ((1u64 << 53) - 1)
    }

    /// Is `s` attacked by `by`'s pieces?
    pub fn attacked(&self, s: u8, by: usize) -> bool {
        if s >= 81 {
            return false;
        }
        let (r, c) = ((s / 9) as i32, (s % 9) as i32);
        let b = &self.b;
        let enemy = |q: u8| q != 0 && owner(q) == by;
        // Pieces that step: look at each neighbour (and the knight squares).
        for &(dr, dc) in KING8.iter() {
            let (r2, c2) = (r + dr as i32, c + dc as i32);
            if !on_board(r2, c2) {
                continue;
            }
            let q = b[(r2 * 9 + c2) as usize];
            if enemy(q) && steps(q).iter().any(|&st| orient(st, by) == (-dr as i32, -dc as i32)) {
                return true;
            }
        }
        for &st in KNIGHT2.iter() {
            let (dr, dc) = orient(st, by);
            let (r2, c2) = (r - dr, c - dc);
            if on_board(r2, c2) {
                let q = b[(r2 * 9 + c2) as usize];
                if enemy(q) && q & !GOTE == KNIGHT {
                    return true;
                }
            }
        }
        // Sliders.
        let fwd = if by == 0 { -1 } else { 1 };
        for (dirs, diag) in [(&ORTH, false), (&DIAG, true)] {
            for &(dr, dc) in dirs.iter() {
                let (mut r2, mut c2) = (r + dr as i32, c + dc as i32);
                while on_board(r2, c2) {
                    let q = b[(r2 * 9 + c2) as usize];
                    if q != 0 {
                        if enemy(q) {
                            let k = base(q);
                            if diag && k == BISHOP {
                                return true;
                            }
                            if !diag && (k == ROOK || (q & !GOTE == LANCE && dc == 0 && -(dr as i32) == fwd)) {
                                return true;
                            }
                        }
                        break;
                    }
                    r2 += dr as i32;
                    c2 += dc as i32;
                }
            }
        }
        false
    }

    pub fn in_check(&self, side: usize) -> bool { self.attacked(self.kings[side], 1 - side) }

    /// The side to move is in check.
    pub fn checked(&self) -> bool { self.in_check(self.side) }

    fn push_step(&self, from: u8, to: u8, p: u8, out: &mut Vec<Move>) {
        let side = owner(p);
        let k = base(p);
        if !promoted(p) && can_promote_kind(k) && (in_zone(from, side) || in_zone(to, side)) {
            out.push(Move::step(from, to, true));
            if !dead_end(k, to, side) {
                out.push(Move::step(from, to, false));
            }
        } else {
            out.push(Move::step(from, to, false));
        }
    }

    /// Board moves for the side to move, ignoring checks. `caps_only` keeps captures.
    pub fn board_moves(&self, out: &mut Vec<Move>, caps_only: bool) {
        let side = self.side;
        for s in 0..81u8 {
            let p = self.b[s as usize];
            if p == 0 || owner(p) != side {
                continue;
            }
            let (r, c) = ((s / 9) as i32, (s % 9) as i32);
            for &st in steps(p) {
                let (dr, dc) = orient(st, side);
                let (r2, c2) = (r + dr, c + dc);
                if !on_board(r2, c2) {
                    continue;
                }
                let to = (r2 * 9 + c2) as u8;
                let t = self.b[to as usize];
                if t == 0 { if !caps_only { self.push_step(s, to, p, out) } } else if owner(t) != side { self.push_step(s, to, p, out) }
            }
            for &st in slides(p) {
                let (dr, dc) = orient(st, side);
                let (mut r2, mut c2) = (r + dr, c + dc);
                while on_board(r2, c2) {
                    let to = (r2 * 9 + c2) as u8;
                    let t = self.b[to as usize];
                    if t == 0 {
                        if !caps_only {
                            self.push_step(s, to, p, out);
                        }
                    } else {
                        if owner(t) != side {
                            self.push_step(s, to, p, out);
                        }
                        break;
                    }
                    r2 += dr;
                    c2 += dc;
                }
            }
        }
    }

    /// Drops for the side to move: empty squares where the piece can still
    /// move, and no second unpromoted pawn on a file (nifu). Pawn drops that
    /// mate are filtered later, in `legal`.
    pub fn drops(&self, out: &mut Vec<Move>) {
        let side = self.side;
        let hand = self.hands[side];
        if hand.iter().all(|&n| n == 0) {
            return;
        }
        let mut pawn_files = [false; 9];
        let my_pawn = piece(PAWN, side);
        for s in 0..81 {
            if self.b[s] == my_pawn {
                pawn_files[s % 9] = true;
            }
        }
        for k in (PAWN..=ROOK).rev() {
            if hand[k as usize - 1] == 0 {
                continue;
            }
            for to in 0..81u8 {
                if self.b[to as usize] != 0 || dead_end(k, to, side) {
                    continue;
                }
                if k == PAWN && pawn_files[(to % 9) as usize] {
                    continue;
                }
                out.push(Move::put(k, to));
            }
        }
    }

    pub fn make(&mut self, m: Move) -> u8 {
        let side = self.side;
        let to = m.to as usize;
        let cap;
        if m.is_drop() {
            self.b[to] = piece(m.drop, side);
            self.hands[side][m.drop as usize - 1] -= 1;
            cap = 0;
        } else {
            let p = self.b[m.from as usize];
            cap = self.b[to];
            if cap != 0 {
                let k = base(cap);
                if k == KING {
                    self.kings[1 - side] = NONE;
                } else {
                    self.hands[side][k as usize - 1] += 1;
                }
            }
            self.b[to] = if m.promo { p | PROMO } else { p };
            self.b[m.from as usize] = 0;
            if base(p) == KING {
                self.kings[side] = m.to;
            }
        }
        self.side = 1 - side;
        cap
    }

    pub fn unmake(&mut self, m: Move, cap: u8) {
        self.side = 1 - self.side;
        let side = self.side;
        let to = m.to as usize;
        if m.is_drop() {
            self.b[to] = 0;
            self.hands[side][m.drop as usize - 1] += 1;
        } else {
            let p = self.b[to];
            self.b[m.from as usize] = if m.promo { p & !PROMO } else { p };
            self.b[to] = cap;
            if cap != 0 {
                let k = base(cap);
                if k == KING {
                    self.kings[1 - side] = m.to;
                } else {
                    self.hands[side][k as usize - 1] -= 1;
                }
            }
            if base(p) == KING {
                self.kings[side] = m.from;
            }
        }
    }

    /// After `m` (already made), is the mover's king safe?
    fn mover_safe(&self) -> bool {
        let me = 1 - self.side;
        self.kings[me] == NONE || !self.attacked(self.kings[me], self.side)
    }

    /// Does dropping a pawn on `to` check the enemy king?
    fn pawn_checks(&self, to: u8, side: usize) -> bool {
        let r = (to / 9) as i32 + if side == 0 { -1 } else { 1 };
        r >= 0 && r < 9 && self.kings[1 - side] == (r * 9 + (to % 9) as i32) as u8
    }

    /// Is `m` legal, given it is pseudo-legal? `in_check` is the mover's check state.
    pub fn is_legal(&mut self, m: Move, in_check: bool) -> bool {
        let side = self.side;
        if !(m.is_drop() && !in_check) {
            let cap = self.make(m);
            let ok = self.mover_safe();
            self.unmake(m, cap);
            if !ok {
                return false;
            }
        }
        if m.is_drop() && m.drop == PAWN && self.pawn_checks(m.to, side) {
            // Uchifuzume: a pawn drop may not give checkmate.
            self.make(m);
            let mate = !self.any_legal();
            self.unmake(m, 0);
            if mate {
                return false;
            }
        }
        true
    }

    /// Does the side to move have any legal move? (Pawn drops count as
    /// legal here without the uchifuzume test; that only matters when a
    /// pawn drop is the sole answer to a pawn-drop check, which is ignored.)
    pub fn any_legal(&mut self) -> bool {
        let check = self.checked();
        let mut v = Vec::with_capacity(64);
        self.board_moves(&mut v, false);
        for m in v.drain(..) {
            let cap = self.make(m);
            let ok = self.mover_safe();
            self.unmake(m, cap);
            if ok {
                return true;
            }
        }
        self.drops(&mut v);
        for m in v {
            if !check {
                return true;
            }
            self.make(m);
            let ok = self.mover_safe();
            self.unmake(m, 0);
            if ok {
                return true;
            }
        }
        false
    }

    /// All legal moves for the side to move.
    pub fn legal(&self) -> Vec<Move> {
        let mut v = Vec::with_capacity(128);
        self.board_moves(&mut v, false);
        self.drops(&mut v);
        let check = self.checked();
        let mut p = self.clone();
        v.retain(|&m| p.is_legal(m, check));
        v
    }

    pub fn perft(&mut self, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        let moves = self.legal();
        if depth == 1 {
            return moves.len() as u64;
        }
        let mut n = 0;
        for m in moves {
            let cap = self.make(m);
            n += self.perft(depth - 1);
            self.unmake(m, cap);
        }
        n
    }

    /// Impasse points: rook and bishop (promoted or not) 5, other pieces 1,
    /// kings 0; on the board and in hand.
    pub fn points(&self, side: usize) -> u32 {
        let val = |k: u8| match k { ROOK | BISHOP => 5, KING => 0, _ => 1 };
        let mut n = 0;
        for &p in &self.b {
            if p != 0 && owner(p) == side {
                n += val(base(p));
            }
        }
        for (i, &c) in self.hands[side].iter().enumerate() {
            n += val(i as u8 + 1) * c as u32;
        }
        n
    }

    /// Has `side`'s king entered the enemy camp?
    pub fn king_in_camp(&self, side: usize) -> bool {
        self.kings[side] != NONE && in_zone(self.kings[side], side)
    }
}

/// A hand as letters, most valuable first, e.g. "RGPP" (upper case).
pub fn hand_string(h: &Hand) -> String {
    let mut s = String::new();
    for k in (PAWN..=ROOK).rev() {
        for _ in 0..h[k as usize - 1] {
            s.push(kind_letter(k));
        }
    }
    s
}
