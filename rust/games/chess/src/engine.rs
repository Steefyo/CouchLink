//! Chess move generation, ported from the original game's engine
//! (the original standalone game, `createChess`).
//!
//! Squares are `rank * 8 + file` (a1 = 0, h8 = 63). A piece is its kind
//! (`PAWN`..`KING`) with `BLACK` (8) added for Black. Positions are copied on
//! every move instead of made and unmade, which keeps the code short.

use serde::{Deserialize, Serialize};

pub const PAWN: u8 = 1;
pub const KNIGHT: u8 = 2;
pub const BISHOP: u8 = 3;
pub const ROOK: u8 = 4;
pub const QUEEN: u8 = 5;
pub const KING: u8 = 6;
pub const BLACK: u8 = 8;

const WK: u8 = 1;
const WQ: u8 = 2;
const BK: u8 = 4;
const BQ: u8 = 8;

pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

const KNIGHT_OFFSETS: [(i32, i32); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
const KING_OFFSETS: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
const ORTH: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const DIAG: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];

pub fn kind(p: u8) -> u8 {
    p & 7
}
pub fn is_black(p: u8) -> bool {
    p & BLACK != 0
}
fn on_board(r: i32, f: i32) -> bool {
    (0..8).contains(&r) && (0..8).contains(&f)
}
fn sq(r: i32, f: i32) -> usize {
    (r * 8 + f) as usize
}

pub fn square_name(s: u8) -> String {
    format!("{}{}", (b'a' + (s & 7)) as char, (s >> 3) + 1)
}

/// Piece letter as in FEN: uppercase White, lowercase Black, '.' for empty.
pub fn piece_char(p: u8) -> char {
    if p == 0 {
        return '.';
    }
    let c = b" pnbrqk"[kind(p) as usize] as char;
    if is_black(p) { c } else { c.to_ascii_uppercase() }
}

pub fn kind_from_letter(c: &str) -> Option<u8> {
    match c.to_ascii_lowercase().as_str() {
        "q" => Some(QUEEN),
        "r" => Some(ROOK),
        "b" => Some(BISHOP),
        "n" => Some(KNIGHT),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mv {
    pub from: u8,
    pub to: u8,
    /// Promotion piece kind, or 0.
    pub promo: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pos {
    /// 64 squares, a1 first.
    pub b: Vec<u8>,
    pub black: bool,
    pub castling: u8,
    /// En-passant target square, or -1.
    pub ep: i8,
    pub halfmove: u32,
    pub fullmove: u32,
}

impl Pos {
    pub fn start() -> Pos {
        Pos::from_fen(START_FEN).unwrap()
    }

    pub fn from_fen(fen: &str) -> Option<Pos> {
        let parts: Vec<&str> = fen.split_whitespace().collect();
        if parts.len() < 4 {
            return None;
        }
        let mut b = vec![0u8; 64];
        let (mut r, mut f) = (7i32, 0i32);
        for c in parts[0].chars() {
            if c == '/' {
                r -= 1;
                f = 0;
            } else if let Some(d) = c.to_digit(10) {
                f += d as i32;
            } else {
                let k = "pnbrqk".find(c.to_ascii_lowercase())? as u8 + 1;
                if !on_board(r, f) {
                    return None;
                }
                b[sq(r, f)] = if c.is_ascii_lowercase() { k | BLACK } else { k };
                f += 1;
            }
        }
        let mut castling = 0;
        for c in parts[2].chars() {
            castling |= match c {
                'K' => WK,
                'Q' => WQ,
                'k' => BK,
                'q' => BQ,
                _ => 0,
            };
        }
        let ep = if parts[3] == "-" {
            -1
        } else {
            let s = parts[3].as_bytes();
            ((s[1] - b'1') * 8 + (s[0] - b'a')) as i8
        };
        Some(Pos {
            b,
            black: parts[1] == "b",
            castling,
            ep,
            halfmove: parts.get(4).and_then(|x| x.parse().ok()).unwrap_or(0),
            fullmove: parts.get(5).and_then(|x| x.parse().ok()).unwrap_or(1),
        })
    }

    pub fn fen(&self) -> String {
        let mut s = String::new();
        for r in (0..8).rev() {
            let mut empty = 0;
            for f in 0..8 {
                let p = self.b[sq(r, f)];
                if p == 0 {
                    empty += 1;
                } else {
                    if empty > 0 {
                        s.push_str(&empty.to_string());
                        empty = 0;
                    }
                    s.push(piece_char(p));
                }
            }
            if empty > 0 {
                s.push_str(&empty.to_string());
            }
            if r > 0 {
                s.push('/');
            }
        }
        let mut c = String::new();
        for (bit, ch) in [(WK, 'K'), (WQ, 'Q'), (BK, 'k'), (BQ, 'q')] {
            if self.castling & bit != 0 {
                c.push(ch);
            }
        }
        if c.is_empty() {
            c.push('-');
        }
        let ep = if self.ep < 0 { "-".to_string() } else { square_name(self.ep as u8) };
        format!("{} {} {} {} {} {}", s, if self.black { 'b' } else { 'w' }, c, ep, self.halfmove, self.fullmove)
    }

    /// Moves that follow the pieces' rules but may leave the king in check.
    pub fn pseudo_moves(&self) -> Vec<Mv> {
        let mut out = Vec::with_capacity(48);
        self.pseudo(&mut out);
        out
    }

    fn pseudo(&self, out: &mut Vec<Mv>) {
        let black = self.black;
        for s in 0..64usize {
            let p = self.b[s];
            if p == 0 || is_black(p) != black {
                continue;
            }
            let (r, f) = ((s >> 3) as i32, (s & 7) as i32);
            let from = s as u8;
            let add = |r2: i32, f2: i32, out: &mut Vec<Mv>| {
                let t = self.b[sq(r2, f2)];
                if t == 0 || is_black(t) != black {
                    out.push(Mv { from, to: sq(r2, f2) as u8, promo: 0 });
                }
            };
            match kind(p) {
                PAWN => {
                    let (dir, start, last) = if black { (-1, 6, 0) } else { (1, 1, 7) };
                    let pawn_to = |to: usize, out: &mut Vec<Mv>| {
                        if (to >> 3) as i32 == last {
                            for pr in [QUEEN, ROOK, BISHOP, KNIGHT] {
                                out.push(Mv { from, to: to as u8, promo: pr });
                            }
                        } else {
                            out.push(Mv { from, to: to as u8, promo: 0 });
                        }
                    };
                    if on_board(r + dir, f) && self.b[sq(r + dir, f)] == 0 {
                        pawn_to(sq(r + dir, f), out);
                        if r == start && self.b[sq(r + 2 * dir, f)] == 0 {
                            out.push(Mv { from, to: sq(r + 2 * dir, f) as u8, promo: 0 });
                        }
                    }
                    for df in [-1, 1] {
                        let (r2, f2) = (r + dir, f + df);
                        if !on_board(r2, f2) {
                            continue;
                        }
                        let t = self.b[sq(r2, f2)];
                        if (t != 0 && is_black(t) != black) || sq(r2, f2) as i32 == self.ep as i32 {
                            pawn_to(sq(r2, f2), out);
                        }
                    }
                }
                KNIGHT => {
                    for (dr, df) in KNIGHT_OFFSETS {
                        if on_board(r + dr, f + df) {
                            add(r + dr, f + df, out);
                        }
                    }
                }
                KING => {
                    for (dr, df) in KING_OFFSETS {
                        if on_board(r + dr, f + df) {
                            add(r + dr, f + df, out);
                        }
                    }
                    self.castling_moves(s, out);
                }
                k => {
                    let dirs: &[(i32, i32)] = match k {
                        BISHOP => &DIAG,
                        ROOK => &ORTH,
                        _ => &KING_OFFSETS,
                    };
                    for &(dr, df) in dirs {
                        let (mut r2, mut f2) = (r + dr, f + df);
                        while on_board(r2, f2) {
                            add(r2, f2, out);
                            if self.b[sq(r2, f2)] != 0 {
                                break;
                            }
                            r2 += dr;
                            f2 += df;
                        }
                    }
                }
            }
        }
    }

    fn castling_moves(&self, king_sq: usize, out: &mut Vec<Mv>) {
        let black = self.black;
        let (home, ks, qs) = if black { (60usize, BK, BQ) } else { (4usize, WK, WQ) };
        if king_sq != home || self.attacked(home, !black) {
            return;
        }
        let rook = ROOK | if black { BLACK } else { 0 };
        let b = &self.b;
        if self.castling & ks != 0
            && b[home + 3] == rook
            && b[home + 1] == 0
            && b[home + 2] == 0
            && !self.attacked(home + 1, !black)
            && !self.attacked(home + 2, !black)
        {
            out.push(Mv { from: home as u8, to: (home + 2) as u8, promo: 0 });
        }
        if self.castling & qs != 0
            && b[home - 4] == rook
            && b[home - 1] == 0
            && b[home - 2] == 0
            && b[home - 3] == 0
            && !self.attacked(home - 1, !black)
            && !self.attacked(home - 2, !black)
        {
            out.push(Mv { from: home as u8, to: (home - 2) as u8, promo: 0 });
        }
    }

    /// Is square `s` attacked by the given side?
    pub fn attacked(&self, s: usize, by_black: bool) -> bool {
        let (r, f) = ((s >> 3) as i32, (s & 7) as i32);
        let enemy = |r2: i32, f2: i32, k1: u8, k2: u8| {
            let p = self.b[sq(r2, f2)];
            p != 0 && is_black(p) == by_black && (kind(p) == k1 || kind(p) == k2)
        };
        let pr = if by_black { r + 1 } else { r - 1 };
        for df in [-1, 1] {
            if on_board(pr, f + df) && enemy(pr, f + df, PAWN, PAWN) {
                return true;
            }
        }
        for (dr, df) in KNIGHT_OFFSETS {
            if on_board(r + dr, f + df) && enemy(r + dr, f + df, KNIGHT, KNIGHT) {
                return true;
            }
        }
        for (dr, df) in KING_OFFSETS {
            if on_board(r + dr, f + df) && enemy(r + dr, f + df, KING, KING) {
                return true;
            }
        }
        for (dirs, k) in [(&ORTH, ROOK), (&DIAG, BISHOP)] {
            for &(dr, df) in dirs.iter() {
                let (mut r2, mut f2) = (r + dr, f + df);
                while on_board(r2, f2) {
                    if self.b[sq(r2, f2)] != 0 {
                        if enemy(r2, f2, k, QUEEN) {
                            return true;
                        }
                        break;
                    }
                    r2 += dr;
                    f2 += df;
                }
            }
        }
        false
    }

    pub fn king_square(&self, black: bool) -> Option<usize> {
        let k = KING | if black { BLACK } else { 0 };
        self.b.iter().position(|&p| p == k)
    }

    /// Is the side to move in check?
    pub fn in_check(&self) -> bool {
        self.king_square(self.black).is_some_and(|k| self.attacked(k, !self.black))
    }

    pub fn is_en_passant(&self, m: Mv) -> bool {
        kind(self.b[m.from as usize]) == PAWN && m.to as i32 == self.ep as i32 && (m.from & 7) != (m.to & 7)
    }

    pub fn is_castle(&self, m: Mv) -> bool {
        kind(self.b[m.from as usize]) == KING && (m.from as i32 - m.to as i32).abs() == 2
    }

    /// The piece a move takes (including en passant), or 0.
    pub fn captured(&self, m: Mv) -> u8 {
        if self.is_en_passant(m) {
            self.b[if self.black { m.to + 8 } else { m.to - 8 } as usize]
        } else {
            self.b[m.to as usize]
        }
    }

    /// The position after a (pseudo-legal) move.
    pub fn make(&self, m: Mv) -> Pos {
        let mut n = self.clone();
        let (from, to) = (m.from as usize, m.to as usize);
        let piece = n.b[from];
        let black = is_black(piece);
        let mut captured = n.b[to];
        if self.is_en_passant(m) {
            let cap = if black { to + 8 } else { to - 8 };
            captured = n.b[cap];
            n.b[cap] = 0;
        }
        n.b[to] = if m.promo != 0 { m.promo | (piece & BLACK) } else { piece };
        n.b[from] = 0;
        if self.is_castle(m) {
            let (rf, rt) = if to > from { (to + 1, to - 1) } else { (to - 2, to + 1) };
            n.b[rt] = n.b[rf];
            n.b[rf] = 0;
        }
        for s in [from, to] {
            n.castling &= match s {
                0 => !WQ,
                7 => !WK,
                4 => !(WK | WQ),
                56 => !BQ,
                63 => !BK,
                60 => !(BK | BQ),
                _ => 0xFF,
            };
        }
        n.ep = if kind(piece) == PAWN && (from as i32 - to as i32).abs() == 16 { ((from + to) / 2) as i8 } else { -1 };
        n.halfmove = if kind(piece) == PAWN || captured != 0 { 0 } else { self.halfmove + 1 };
        if black {
            n.fullmove += 1;
        }
        n.black = !self.black;
        n
    }

    pub fn legal(&self) -> Vec<Mv> {
        let mut pseudo = Vec::with_capacity(48);
        self.pseudo(&mut pseudo);
        let me = self.black;
        pseudo
            .into_iter()
            .filter(|&m| {
                let n = self.make(m);
                n.king_square(me).is_none_or(|k| !n.attacked(k, !me))
            })
            .collect()
    }

    /// Key for threefold repetition: placement, side to move, castling rights
    /// and the en-passant square, the latter only when a capture there is
    /// actually possible (FIDE 9.2).
    pub fn key(&self) -> String {
        let ep = if self.ep >= 0 && self.legal().iter().any(|&m| self.is_en_passant(m)) { self.ep } else { -1 };
        let board: String = self.b.iter().map(|&p| piece_char(p)).collect();
        format!("{board}|{}|{}|{ep}", self.black as u8, self.castling)
    }

    /// Neither side can ever mate: bare kings, a lone minor piece, or only
    /// bishops that all stand on squares of one colour.
    pub fn insufficient_material(&self) -> bool {
        let mut minors = 0;
        let mut knights = 0;
        let mut bishop_colours = [false; 2];
        for (s, &p) in self.b.iter().enumerate() {
            match kind(p) {
                0 | KING => {}
                KNIGHT => {
                    minors += 1;
                    knights += 1;
                }
                BISHOP => {
                    minors += 1;
                    bishop_colours[((s >> 3) + (s & 7)) % 2] = true;
                }
                _ => return false,
            }
        }
        minors <= 1 || (knights == 0 && !(bishop_colours[0] && bishop_colours[1]))
    }

    /// Standard algebraic notation for a legal move, with + or #.
    pub fn san(&self, m: Mv) -> String {
        let piece = self.b[m.from as usize];
        let k = kind(piece);
        let mut s = String::new();
        if self.is_castle(m) {
            s.push_str(if m.to > m.from { "O-O" } else { "O-O-O" });
        } else {
            let capture = self.captured(m) != 0;
            if k == PAWN {
                if capture {
                    s.push((b'a' + (m.from & 7)) as char);
                }
            } else {
                s.push(b"  NBRQK"[k as usize] as char);
                let rivals: Vec<Mv> = self
                    .legal()
                    .into_iter()
                    .filter(|o| o.to == m.to && o.from != m.from && self.b[o.from as usize] == piece)
                    .collect();
                if !rivals.is_empty() {
                    let same_file = rivals.iter().any(|o| o.from & 7 == m.from & 7);
                    let same_rank = rivals.iter().any(|o| o.from >> 3 == m.from >> 3);
                    let name = square_name(m.from);
                    if !same_file {
                        s.push_str(&name[..1]);
                    } else if !same_rank {
                        s.push_str(&name[1..]);
                    } else {
                        s.push_str(&name);
                    }
                }
            }
            if capture {
                s.push('x');
            }
            s.push_str(&square_name(m.to));
            if m.promo != 0 {
                s.push('=');
                s.push(b"  NBRQK"[m.promo as usize] as char);
            }
        }
        let after = self.make(m);
        if after.in_check() {
            s.push(if after.legal().is_empty() { '#' } else { '+' });
        }
        s
    }

    pub fn perft(&self, depth: u32) -> u64 {
        let moves = self.legal();
        if depth <= 1 {
            return if depth == 0 { 1 } else { moves.len() as u64 };
        }
        moves.iter().map(|&m| self.make(m).perft(depth - 1)).sum()
    }
}
