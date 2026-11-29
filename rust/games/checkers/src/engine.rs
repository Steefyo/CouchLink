//! Draughts rules for both variants: board, move generation and making moves.
//!
//! Cells are numbered `r * n + c` with row 0 at the top (Black's side) and
//! White at the bottom. Only the dark squares, where `r + c` is odd, are used.
//! White men move up (towards row 0), Black men move down.

use serde::{Deserialize, Serialize};

pub const EMPTY: u8 = 0;
pub const WM: u8 = 1;
pub const WK: u8 = 2;
pub const BM: u8 = 3;
pub const BK: u8 = 4;

pub fn is_white(p: u8) -> bool {
    p == WM || p == WK
}
pub fn is_black(p: u8) -> bool {
    p == BM || p == BK
}
pub fn is_king(p: u8) -> bool {
    p == WK || p == BK
}
pub fn piece_char(p: u8) -> char {
    match p {
        WM => 'w',
        WK => 'W',
        BM => 'b',
        BK => 'B',
        _ => '.',
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Variant {
    /// 10×10, men capture backwards, flying kings, the majority-capture rule.
    International,
    /// 8×8, men move and capture forwards only, kings move one square.
    English,
}

impl Variant {
    pub fn size(self) -> usize {
        match self {
            Variant::International => 10,
            Variant::English => 8,
        }
    }
    /// Rows of men each side starts with.
    pub fn rows(self) -> usize {
        match self {
            Variant::International => 4,
            Variant::English => 3,
        }
    }
    pub fn flying_kings(self) -> bool {
        self == Variant::International
    }
    pub fn men_capture_back(self) -> bool {
        self == Variant::International
    }
    /// You must take the largest number of pieces.
    pub fn majority(self) -> bool {
        self == Variant::International
    }
    pub fn white_first(self) -> bool {
        self == Variant::International
    }
    /// Plies without a capture or a man moving before the game is drawn:
    /// 25 moves each in international draughts, 40 each in English.
    pub fn quiet_limit(self) -> u32 {
        match self {
            Variant::International => 50,
            Variant::English => 80,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Variant::International => "International draughts",
            Variant::English => "English draughts",
        }
    }
}

/// The most pieces one move can take (a side has at most 20).
pub const MAX_CAPS: usize = 20;

/// One move: the squares the piece visits (start first), the pieces it
/// takes in the order it jumps them, and whether it is crowned at the end.
/// Fixed-size so the search never allocates for a move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mv {
    hops: [u8; MAX_CAPS + 1],
    nhops: u8,
    caps: [u8; MAX_CAPS],
    ncaps: u8,
    pub promote: bool,
}

impl Mv {
    fn new(from: u8) -> Mv {
        let mut hops = [0; MAX_CAPS + 1];
        hops[0] = from;
        Mv { hops, nhops: 1, caps: [0; MAX_CAPS], ncaps: 0, promote: false }
    }
    fn step(from: u8, to: u8, promote: bool) -> Mv {
        let mut m = Mv::new(from);
        m.hops[1] = to;
        m.nhops = 2;
        m.promote = promote;
        m
    }
    pub fn path(&self) -> &[u8] {
        &self.hops[..self.nhops as usize]
    }
    pub fn caps(&self) -> &[u8] {
        &self.caps[..self.ncaps as usize]
    }
    pub fn is_capture(&self) -> bool {
        self.ncaps > 0
    }
    pub fn from(&self) -> u8 {
        self.hops[0]
    }
    pub fn to(&self) -> u8 {
        self.hops[self.nhops as usize - 1]
    }
}

/// How a move looks in JSON: `{ path, caps, promote }`.
#[derive(Serialize)]
struct MvJson {
    path: Vec<u8>,
    caps: Vec<u8>,
    promote: bool,
}

impl Serialize for Mv {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        MvJson { path: self.path().to_vec(), caps: self.caps().to_vec(), promote: self.promote }.serialize(s)
    }
}

/// Board cells, `r * n + c`; an 8×8 board uses the first 64.
pub type Board = [u8; 100];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "PosJson", into = "PosJson")]
pub struct Pos {
    pub variant: Variant,
    pub b: Board,
    /// Black to move.
    pub black: bool,
}

/// How a position is stored in the state: only the cells the board has.
#[derive(Clone, Serialize, Deserialize)]
struct PosJson {
    variant: Variant,
    b: Vec<u8>,
    black: bool,
}

impl From<PosJson> for Pos {
    fn from(j: PosJson) -> Pos {
        let mut b = [EMPTY; 100];
        for (i, &x) in j.b.iter().take(100).enumerate() {
            b[i] = x;
        }
        Pos { variant: j.variant, b, black: j.black }
    }
}

impl From<Pos> for PosJson {
    fn from(p: Pos) -> PosJson {
        PosJson { variant: p.variant, b: p.cells().to_vec(), black: p.black }
    }
}

const DIRS: [(i32, i32); 4] = [(-1, -1), (-1, 1), (1, -1), (1, 1)];

impl Pos {
    pub fn start(variant: Variant) -> Pos {
        let n = variant.size();
        let mut b = [EMPTY; 100];
        for r in 0..n {
            for c in 0..n {
                if (r + c) % 2 == 1 {
                    if r < variant.rows() {
                        b[r * n + c] = BM;
                    } else if r >= n - variant.rows() {
                        b[r * n + c] = WM;
                    }
                }
            }
        }
        Pos { variant, b, black: !variant.white_first() }
    }

    pub fn n(&self) -> usize {
        self.variant.size()
    }

    /// The cells this board has.
    pub fn cells(&self) -> &[u8] {
        &self.b[..self.n() * self.n()]
    }

    fn mine(&self, p: u8) -> bool {
        if self.black { is_black(p) } else { is_white(p) }
    }
    fn theirs(&self, p: u8) -> bool {
        if self.black { is_white(p) } else { is_black(p) }
    }
    fn at(&self, r: i32, c: i32) -> Option<usize> {
        let n = self.n() as i32;
        (r >= 0 && c >= 0 && r < n && c < n).then(|| (r * n + c) as usize)
    }
    /// The row where the side to move crowns its men.
    fn crown_row(&self) -> i32 {
        if self.black { self.n() as i32 - 1 } else { 0 }
    }
    fn forward(&self) -> i32 {
        if self.black { 1 } else { -1 }
    }

    /// The repetition key: the board and who is to move.
    pub fn key(&self) -> String {
        let mut s: String = self.cells().iter().map(|&p| piece_char(p)).collect();
        s.push(if self.black { 'b' } else { 'w' });
        s
    }

    /// Whether the side to move has to capture: a quick test that stops at
    /// the first capture found.
    pub fn any_capture(&self) -> bool {
        let n = self.n() as i32;
        for s in 0..(n * n) as usize {
            let p = self.b[s];
            if !self.mine(p) {
                continue;
            }
            let (r, c) = (s as i32 / n, s as i32 % n);
            let king = is_king(p);
            let flying = king && self.variant.flying_kings();
            for (dr, dc) in DIRS {
                if !king && !self.variant.men_capture_back() && dr != self.forward() {
                    continue;
                }
                let mut k = 1;
                while let Some(t) = self.at(r + dr * k, c + dc * k) {
                    if self.b[t] != EMPTY {
                        if self.theirs(self.b[t]) && self.at(r + dr * (k + 1), c + dc * (k + 1)).is_some_and(|l| self.b[l] == EMPTY) {
                            return true;
                        }
                        break;
                    }
                    if !flying {
                        break;
                    }
                    k += 1;
                }
            }
        }
        false
    }

    /// Every legal move for the side to move. Captures are compulsory; in
    /// international draughts only those taking the most pieces count.
    pub fn legal(&self) -> Vec<Mv> {
        let mut caps = self.captures();
        if !caps.is_empty() {
            if self.variant.majority() {
                let most = caps.iter().map(|m| m.ncaps).max().unwrap_or(0);
                caps.retain(|m| m.ncaps == most);
            }
            return caps;
        }
        self.quiet_moves()
    }

    fn quiet_moves(&self) -> Vec<Mv> {
        let n = self.n() as i32;
        let mut out = Vec::new();
        for s in 0..(n * n) as usize {
            let p = self.b[s];
            if !self.mine(p) {
                continue;
            }
            let (r, c) = (s as i32 / n, s as i32 % n);
            let king = is_king(p);
            for (dr, dc) in DIRS {
                if !king && dr != self.forward() {
                    continue;
                }
                let mut k = 1;
                while let Some(t) = self.at(r + dr * k, c + dc * k) {
                    if self.b[t] != EMPTY {
                        break;
                    }
                    let promote = !king && r + dr * k == self.crown_row();
                    out.push(Mv::step(s as u8, t as u8, promote));
                    if !(king && self.variant.flying_kings()) {
                        break;
                    }
                    k += 1;
                }
            }
        }
        out
    }

    fn captures(&self) -> Vec<Mv> {
        let mut out = Vec::new();
        let mut b = self.b;
        let n = self.n();
        for s in 0..n * n {
            let p = self.b[s];
            if !self.mine(p) {
                continue;
            }
            // The piece leaves its square, so it may pass over it again.
            b[s] = EMPTY;
            let mut cur = Mv::new(s as u8);
            self.jumps(&b, p, s, &mut cur, &mut out);
            b[s] = p;
        }
        if out.len() > 1 {
            // Different routes taking the same pieces to the same square are one move.
            let key = |m: &Mv| {
                let mut c = m.caps;
                c[..m.ncaps as usize].sort_unstable();
                (m.from(), m.to(), m.ncaps, c)
            };
            let keys: Vec<_> = out.iter().map(key).collect();
            let mut i = 0;
            out.retain(|_| {
                i += 1;
                !keys[..i - 1].contains(&keys[i - 1])
            });
        }
        out
    }

    /// Extends the capture sequence `cur`, whose piece `p` stands on `s`.
    /// Taken pieces stay on the board (and block) until the move ends, and
    /// cannot be taken twice.
    fn jumps(&self, b: &Board, p: u8, s: usize, cur: &mut Mv, out: &mut Vec<Mv>) {
        let n = self.n() as i32;
        let (r, c) = (s as i32 / n, s as i32 % n);
        let king = is_king(p);
        let flying = king && self.variant.flying_kings();
        let mut extended = false;
        for (dr, dc) in DIRS {
            if !king && !self.variant.men_capture_back() && dr != self.forward() {
                continue;
            }
            // The first piece along this diagonal (the next square only, unless flying).
            let mut k = 1;
            let over = loop {
                let Some(t) = self.at(r + dr * k, c + dc * k) else { break None };
                if b[t] != EMPTY {
                    break Some((t, k));
                }
                if !flying {
                    break None;
                }
                k += 1;
            };
            let Some((o, k)) = over else { continue };
            if !self.theirs(b[o]) || cur.caps().contains(&(o as u8)) || cur.ncaps as usize >= MAX_CAPS {
                continue;
            }
            let mut j = k + 1;
            while let Some(t) = self.at(r + dr * j, c + dc * j) {
                if b[t] != EMPTY {
                    break;
                }
                extended = true;
                cur.hops[cur.nhops as usize] = t as u8;
                cur.nhops += 1;
                cur.caps[cur.ncaps as usize] = o as u8;
                cur.ncaps += 1;
                if !king && r + dr * j == self.crown_row() && self.variant == Variant::English {
                    // An English man that reaches the far row is crowned and stops.
                    let mut m = *cur;
                    m.promote = true;
                    out.push(m);
                } else {
                    self.jumps(b, p, t, cur, out);
                }
                cur.nhops -= 1;
                cur.ncaps -= 1;
                if !flying {
                    break;
                }
                j += 1;
            }
        }
        if !extended && cur.ncaps > 0 {
            let mut m = *cur;
            m.promote = !king && r == self.crown_row();
            out.push(m);
        }
    }

    pub fn make(&self, m: &Mv) -> Pos {
        let mut b = self.b;
        let from = m.from() as usize;
        let mut p = b[from];
        b[from] = EMPTY;
        for &c in m.caps() {
            b[c as usize] = EMPTY;
        }
        if m.promote {
            p = if is_white(p) { WK } else { BK };
        }
        b[m.to() as usize] = p;
        Pos { variant: self.variant, b, black: !self.black }
    }

    /// (men, kings) of White or Black.
    pub fn count(&self, black: bool) -> (u32, u32) {
        let (m, k) = if black { (BM, BK) } else { (WM, WK) };
        let men = self.cells().iter().filter(|&&p| p == m).count() as u32;
        let kings = self.cells().iter().filter(|&&p| p == k).count() as u32;
        (men, kings)
    }

    /// The standard square number (1 at Black's top-left), as in game records.
    pub fn number(&self, cell: u8) -> u32 {
        let n = self.n() as u32;
        let (r, c) = (cell as u32 / n, cell as u32 % n);
        r * (n / 2) + c / 2 + 1
    }

    pub fn cell_of(&self, number: u32) -> u8 {
        let n = self.n() as u32;
        let r = (number - 1) / (n / 2);
        let i = (number - 1) % (n / 2);
        let c = 2 * i + if r % 2 == 0 { 1 } else { 0 };
        (r * n + c) as u8
    }

    /// "32-28" for a move, "28x19" for a capture; English multi-jumps list
    /// every landing square ("15x24x31").
    pub fn notation(&self, m: &Mv) -> String {
        if !m.is_capture() {
            return format!("{}-{}", self.number(m.from()), self.number(m.to()));
        }
        if self.variant == Variant::English {
            m.path().iter().map(|&c| self.number(c).to_string()).collect::<Vec<_>>().join("x")
        } else {
            format!("{}x{}", self.number(m.from()), self.number(m.to()))
        }
    }

    /// For tests: a position from piece lists given as square numbers.
    pub fn from_numbers(variant: Variant, men_w: &[u32], kings_w: &[u32], men_b: &[u32], kings_b: &[u32], black_to_move: bool) -> Pos {
        let mut p = Pos { variant, b: [EMPTY; 100], black: black_to_move };
        for (list, piece) in [(men_w, WM), (kings_w, WK), (men_b, BM), (kings_b, BK)] {
            for &x in list {
                let c = p.cell_of(x) as usize;
                p.b[c] = piece;
            }
        }
        p
    }

    pub fn perft(&self, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        let moves = self.legal();
        if depth == 1 {
            return moves.len() as u64;
        }
        moves.iter().map(|m| self.make(m).perft(depth - 1)).sum()
    }
}
