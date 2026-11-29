//! The 24 people on the board and the yes/no questions about them. All
//! original: drawn by js/games/guess-who.js from these parts.

use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct Person {
    pub name: &'static str,
    /// 0 (lightest) ..= 5 (darkest). Only for drawing, never asked about.
    pub skin: u8,
    /// "oval", "round" or "square". Only for drawing.
    pub face: &'static str,
    /// "bald", "short", "spiky", "curly", "long" or "bun".
    pub hair: &'static str,
    /// "black", "brown", "blonde", "red" or "white". For bald people it is
    /// the colour of their brows and beard; hair-colour questions say no.
    pub hair_color: &'static str,
    /// "", "round" or "square".
    pub glasses: &'static str,
    /// "", "cap", "beanie" or "beret".
    pub hat: &'static str,
    pub beard: bool,
    pub moustache: bool,
    pub earrings: bool,
    pub freckles: bool,
    /// "red", "blue", "green", "yellow" or "purple".
    pub top: &'static str,
    /// A big smile showing teeth.
    pub grin: bool,
}

const fn p(
    name: &'static str, skin: u8, face: &'static str, hair: &'static str, hair_color: &'static str,
    glasses: &'static str, hat: &'static str, beard: bool, moustache: bool, earrings: bool, freckles: bool,
    top: &'static str, grin: bool,
) -> Person {
    Person { name, skin, face, hair, hair_color, glasses, hat, beard, moustache, earrings, freckles, top, grin }
}

const N: bool = false;
const Y: bool = true;

pub const CAST: [Person; 24] = [
    //  name      skin face      hair     colour    glasses   hat       beard moust ear freck top       grin
    p("Amara",  5, "oval",   "curly", "black",  "",       "",       N, N, Y, N, "yellow", Y),
    p("Bodhi",  1, "round",  "long",  "blonde", "",       "beanie", N, N, N, Y, "green",  N),
    p("Chen",   2, "oval",   "short", "black",  "square", "cap",    N, N, N, N, "blue",   N),
    p("Dario",  3, "square", "short", "brown",  "",       "",       Y, Y, N, N, "red",    Y),
    p("Esme",   0, "oval",   "bun",   "red",    "round",  "",       N, N, Y, Y, "purple", N),
    p("Femi",   4, "round",  "bald",  "black",  "",       "",       Y, N, N, N, "green",  Y),
    p("Greta",  1, "oval",   "long",  "white",  "round",  "",       N, N, N, N, "blue",   N),
    p("Hugo",   0, "square", "spiky", "red",    "",       "",       N, Y, N, Y, "yellow", Y),
    p("Ines",   3, "oval",   "long",  "brown",  "",       "beret",  N, N, Y, N, "red",    N),
    p("Jonah",  4, "square", "short", "black",  "",       "cap",    N, N, N, N, "purple", N),
    p("Kiri",   2, "round",  "curly", "red",    "",       "",       N, N, N, N, "green",  N),
    p("Leila",  3, "oval",   "bun",   "black",  "square", "",       N, N, Y, N, "yellow", N),
    p("Malik",  5, "square", "bald",  "black",  "square", "",       Y, Y, N, N, "blue",   N),
    p("Noor",   2, "oval",   "long",  "black",  "",       "",       N, N, N, N, "purple", N),
    p("Otto",   0, "round",  "short", "white",  "",       "cap",    N, Y, N, N, "green",  N),
    p("Priya",  4, "oval",   "long",  "black",  "",       "",       N, N, Y, N, "red",    Y),
    p("Quinn",  1, "round",  "spiky", "blonde", "",       "",       N, N, Y, Y, "blue",   Y),
    p("Rosa",   3, "round",  "curly", "white",  "",       "beanie", N, N, Y, N, "purple", N),
    p("Soren",  0, "square", "short", "blonde", "round",  "",       Y, N, N, Y, "red",    N),
    p("Tariq",  4, "square", "short", "white",  "",       "",       Y, Y, N, N, "yellow", Y),
    p("Uma",    1, "oval",   "bun",   "brown",  "",       "",       N, N, N, Y, "green",  Y),
    p("Viktor", 2, "round",  "bald",  "white",  "round",  "",       N, Y, N, N, "red",    N),
    p("Wen",    2, "oval",   "spiky", "brown",  "square", "",       N, N, N, N, "yellow", N),
    p("Yara",   5, "round",  "curly", "red",    "",       "",       N, N, Y, N, "blue",   Y),
];

/// (id, group, short label, the question as asked).
pub const QUESTIONS: [(&str, &str, &str, &str); 22] = [
    ("glasses", "face", "Glasses", "Do they wear glasses?"),
    ("hat", "face", "Hat", "Do they wear a hat?"),
    ("earrings", "face", "Earrings", "Do they wear earrings?"),
    ("beard", "face", "Beard", "Do they have a beard?"),
    ("moustache", "face", "Moustache", "Do they have a moustache?"),
    ("freckles", "face", "Freckles", "Do they have freckles?"),
    ("grin", "face", "Big smile", "Are they smiling with their teeth?"),
    ("bald", "hair", "Bald", "Are they bald?"),
    ("long", "hair", "Long hair", "Is their hair long?"),
    ("curly", "hair", "Curly hair", "Is their hair curly?"),
    ("bun", "hair", "Bun", "Is their hair in a bun?"),
    ("spiky", "hair", "Spiky hair", "Is their hair spiky?"),
    ("black", "colour", "Black hair", "Is their hair black?"),
    ("brown", "colour", "Brown hair", "Is their hair brown?"),
    ("blonde", "colour", "Blonde hair", "Is their hair blonde?"),
    ("red", "colour", "Red hair", "Is their hair red?"),
    ("white", "colour", "White hair", "Is their hair white?"),
    ("top-red", "top", "Red top", "Are they wearing red?"),
    ("top-blue", "top", "Blue top", "Are they wearing blue?"),
    ("top-green", "top", "Green top", "Are they wearing green?"),
    ("top-yellow", "top", "Yellow top", "Are they wearing yellow?"),
    ("top-purple", "top", "Purple top", "Are they wearing purple?"),
];

/// The truthful answer to question `q` (an index into QUESTIONS) about `who`.
pub fn has(who: &Person, q: usize) -> bool {
    let has_hair = who.hair != "bald";
    match QUESTIONS[q].0 {
        "glasses" => !who.glasses.is_empty(),
        "hat" => !who.hat.is_empty(),
        "earrings" => who.earrings,
        "beard" => who.beard,
        "moustache" => who.moustache,
        "freckles" => who.freckles,
        "grin" => who.grin,
        "bald" => !has_hair,
        "long" | "curly" | "bun" | "spiky" => who.hair == QUESTIONS[q].0,
        c @ ("black" | "brown" | "blonde" | "red" | "white") => has_hair && who.hair_color == c,
        t => t.strip_prefix("top-").is_some_and(|c| c == who.top),
    }
}

/// Bit i set when person i has the trait.
pub fn mask(q: usize) -> u32 {
    CAST.iter().enumerate().filter(|(_, c)| has(c, q)).fold(0, |m, (i, _)| m | 1 << i)
}

pub fn question_index(id: &str) -> Option<usize> {
    QUESTIONS.iter().position(|q| q.0 == id)
}
