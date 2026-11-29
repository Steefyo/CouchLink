//! Generous matching of a typed answer against a survey answer's accepted
//! wordings: case, spacing, punctuation, leading articles, plurals and small
//! typos don't matter, and a longer answer that contains an accepted wording
//! ("a big beach umbrella") counts too.

/// Words dropped from the front of an answer.
const LEADING: &[&str] = &["a", "an", "the", "some", "my", "your", "his", "her", "their", "our", "lots", "of"];

/// A crude singular: both sides go through it, so it only has to be consistent.
fn singular(w: &str) -> String {
    let n = w.len();
    if n > 4 && w.ends_with("ies") {
        return format!("{}y", &w[..n - 3]);
    }
    for suf in ["ches", "shes", "sses", "xes", "zes", "ses"] {
        if n > suf.len() + 1 && w.ends_with(suf) {
            return w[..n - 2].to_string();
        }
    }
    if n > 3 && w.ends_with('s') && !w.ends_with("ss") && !w.ends_with("us") && !w.ends_with("is") {
        return w[..n - 1].to_string();
    }
    w.to_string()
}

/// Lower case, letters and digits only, leading filler words dropped,
/// every word made singular.
pub fn words(s: &str) -> Vec<String> {
    let mut clean = String::with_capacity(s.len());
    for c in s.chars() {
        let c = match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' | 'À' | 'Á' | 'Â' | 'Ä' => 'a',
            'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'Ö' | 'Ó' => 'o',
            'ù' | 'ú' | 'û' | 'ü' | 'Ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        };
        if c == '&' {
            clean.push_str(" and ");
        } else if c == '\'' || c == '\u{2019}' {
            // "kid's" → "kids"
        } else if c.is_ascii_alphanumeric() {
            clean.push(c.to_ascii_lowercase());
        } else {
            clean.push(' ');
        }
    }
    let mut ws: Vec<&str> = clean.split_whitespace().collect();
    while ws.len() > 1 && LEADING.contains(&ws[0]) {
        ws.remove(0);
    }
    ws.into_iter().map(singular).collect()
}

/// Optimal string alignment distance (Levenshtein plus swapped neighbours).
pub fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (n, m) = (a.len(), b.len());
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=m {
        d[0][j] = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
        }
    }
    d[n][m]
}

/// How many typos a wording of this length forgives.
fn allowed(len: usize) -> usize {
    match len {
        0..=3 => 0,
        4..=7 => 1,
        _ => 2,
    }
}

/// How well `input` (already split into words) matches one accepted
/// wording: `None` for no match, lower is better.
pub fn score(input: &[String], wording: &[String]) -> Option<u32> {
    if input.is_empty() || wording.is_empty() {
        return None;
    }
    let a = input.concat();
    let b = wording.concat();
    if a == b {
        return Some(0);
    }
    let d = distance(&a, &b);
    if d <= allowed(b.chars().count()) {
        return Some(1 + d as u32);
    }
    // The wording appears in the answer as whole words: "a big umbrella".
    if b.len() >= 3 && input.len() > wording.len() {
        for w in input.windows(wording.len()) {
            let c = w.concat();
            if c == b || (b.len() >= 5 && distance(&c, &b) <= 1) {
                return Some(5);
            }
        }
    }
    // One word that is the head of a longer wording: "chair" for "beach chair".
    if input.len() == 1 && wording.len() > 1 && a.len() >= 4 {
        let last = wording.last().unwrap();
        if *last == a || (a.len() >= 5 && distance(last, &a) <= 1) {
            return Some(6);
        }
    }
    None
}

/// Character bigram similarity in 0..=1, for "the closest answer".
pub fn similarity(a: &str, b: &str) -> f64 {
    let grams = |s: &str| -> Vec<(char, char)> {
        let c: Vec<char> = s.chars().collect();
        c.windows(2).map(|w| (w[0], w[1])).collect()
    };
    let (ga, mut gb) = (grams(a), grams(b));
    if ga.is_empty() || gb.is_empty() {
        return if a == b && !a.is_empty() { 1.0 } else { 0.0 };
    }
    let total = ga.len() + gb.len();
    let mut common = 0;
    for g in ga {
        if let Some(i) = gb.iter().position(|x| *x == g) {
            gb.swap_remove(i);
            common += 1;
        }
    }
    2.0 * common as f64 / total as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(a: &str, b: &str) -> Option<u32> {
        score(&words(a), &words(b))
    }

    #[test]
    fn normalising() {
        assert_eq!(words("  The Beach-Towels! "), vec!["beach", "towel"]);
        assert_eq!(words("Kid's toys"), vec!["kid", "toy"]);
        assert_eq!(words("Fish & Chips"), vec!["fish", "and", "chip"]);
        assert_eq!(words("berries"), vec!["berry"]);
        assert_eq!(words("glasses"), words("glass"));
        assert_eq!(words("boxes"), words("box"));
        assert_eq!(words("shoes"), words("shoe"));
        assert_eq!(words("a"), vec!["a"]);
        assert_eq!(words("Café"), vec!["cafe"]);
    }

    #[test]
    fn matching_is_generous() {
        assert_eq!(m("towel", "Towel"), Some(0));
        assert_eq!(m("TOWELS", "towel"), Some(0));
        assert_eq!(m("sun screen", "sunscreen"), Some(0));
        assert!(m("sunscren", "sunscreen").is_some());
        assert!(m("umbrela", "umbrella").is_some());
        assert!(m("tooth brush", "toothbrush").is_some());
        assert!(m("a big beach umbrella", "umbrella").is_some());
        assert!(m("chair", "beach chair").is_some());
        assert!(m("bannana", "banana").is_some());
        assert!(m("recieve", "receive").is_some());
    }

    #[test]
    fn but_not_too_generous() {
        assert_eq!(m("cat", "car"), None);
        assert_eq!(m("dog", "frog"), None);
        assert_eq!(m("towel", "trowel and bucket"), None);
        assert_eq!(m("", "towel"), None);
        assert_eq!(m("sand", "sandwich"), None);
        assert_eq!(m("pen", "pencil"), None);
    }

    #[test]
    fn distances() {
        assert_eq!(distance("", "abc"), 3);
        assert_eq!(distance("abc", "abc"), 0);
        assert_eq!(distance("abcd", "abdc"), 1);
        assert_eq!(distance("kitten", "sitting"), 3);
        assert!(similarity("swimsuit", "swim trunks") > similarity("swimsuit", "bucket"));
        assert_eq!(similarity("", "x"), 0.0);
    }
}
