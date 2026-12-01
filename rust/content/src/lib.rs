//! Content packs: a game's built-in cards, questions or words kept as JSON
//! under `content/<id>/`, one file per pack, listed in display order in
//! `content/<id>/packs.json`:
//!
//! ```json
//! { "packs": ["base.json", "family.json"] }
//! ```
//!
//! Every pack has `id`, `name`, `default` and an optional `description`;
//! the rest of the file is the game's own records (see `content/README.md`).
//!
//! A game crate uses this crate twice:
//!
//! - as a build-dependency, calling [`embed`] from its `build.rs`, which
//!   embeds packs.json and every file it lists into the crate;
//! - as a dependency, expanding [`include_packs!`] once to get `PACK_FILES`
//!   and `PACKS_JSON`, and parsing them into [`Pack`]s with [`load`] (and
//!   [`parse_all`] in its tests).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

// ------------------------------------------------------------ build time

/// For a game crate's `build.rs`: finds `content/<game>/packs.json` (in the
/// nearest ancestor of the crate that has it), and writes `packs.rs` to
/// `OUT_DIR` with
///
/// - `PACK_FILES: &[(&str, &str)]`: (file name, contents) of every listed
///   pack, in display order;
/// - `PACKS_JSON: &str`: packs.json itself.
///
/// Panics (failing the build) when the list is missing or malformed, or a
/// listed file is missing, is not JSON or has no `id` and `name`.
pub fn embed(game: &str) {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("embed() runs from a build script"));
    let dir = content_dir(&manifest, game)
        .unwrap_or_else(|| panic!("no content/{game}/packs.json above {}", manifest.display()));
    let list = dir.join("packs.json");
    println!("cargo:rerun-if-changed={}", list.display());
    let files = list_files(&list).unwrap_or_else(|e| panic!("content/{game}/packs.json: {e}"));
    let mut out = String::from("/// (file name, contents) of every pack in packs.json, in display order.\n#[allow(dead_code)]\npub const PACK_FILES: &[(&str, &str)] = &[\n");
    for name in &files {
        let path = dir.join(name);
        assert!(path.is_file(), "content/{game}/packs.json lists {name}, which is not in content/{game}");
        println!("cargo:rerun-if-changed={}", path.display());
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("content/{game}/{name}: {e}"));
        let json: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("content/{game}/{name} is not JSON: {e}"));
        for key in ["id", "name"] {
            assert!(json[key].is_string(), "content/{game}/{name} has no \"{key}\"");
        }
        out += &format!("    ({name:?}, include_str!({:?})),\n", plain(&path));
    }
    out += "];\n";
    out += &format!("/// content/{game}/packs.json itself.\n#[allow(dead_code)]\npub const PACKS_JSON: &str = include_str!({:?});\n", plain(&list));
    let dest = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("packs.rs");
    std::fs::write(dest, out).expect("write packs.rs");
}

/// `content/<game>` in the nearest ancestor of `from` that has a packs.json there.
pub fn content_dir(from: &Path, game: &str) -> Option<PathBuf> {
    from.ancestors().map(|a| a.join("content").join(game)).find(|d| d.join("packs.json").is_file())
}

/// The file names packs.json lists.
pub fn list_files(packs_json: &Path) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(packs_json).map_err(|e| e.to_string())?;
    pack_list(&text)
}

/// The file names in the text of a packs.json.
pub fn pack_list(packs_json: &str) -> Result<Vec<String>, String> {
    #[derive(Deserialize)]
    struct List {
        packs: Vec<String>,
    }
    let list: List = serde_json::from_str(packs_json).map_err(|e| format!("not a {{\"packs\": [...]}} list: {e}"))?;
    if list.packs.is_empty() {
        return Err("lists no packs".into());
    }
    Ok(list.packs)
}

/// An absolute path that `include_str!` accepts on every platform.
fn plain(path: &Path) -> String {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = abs.to_string_lossy().into_owned();
    s.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(s)
}

/// Expands to the `PACK_FILES` and `PACKS_JSON` constants [`embed`] wrote.
#[macro_export]
macro_rules! include_packs {
    () => {
        include!(concat!(env!("OUT_DIR"), "/packs.rs"));
    };
}

// -------------------------------------------------------------- run time

/// One pack: the shared header and the game's records (`T`, flattened, so
/// they sit next to the header in the JSON).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Pack<T> {
    pub id: String,
    pub name: String,
    /// Switched on when a game is set up.
    #[serde(default)]
    pub default: bool,
    #[serde(default)]
    pub description: String,
    #[serde(flatten)]
    pub body: T,
}

/// A pack reads as its records: `pack.songs` for `pack.body.songs`.
impl<T> std::ops::Deref for Pack<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.body
    }
}

/// Parses one pack file and checks its header: a short lower-case `id`
/// without spaces and a `name`.
pub fn parse_pack<T: DeserializeOwned>(json: &str) -> Result<Pack<T>, String> {
    let p: Pack<T> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let id_ok = !p.id.is_empty()
        && p.id.len() <= 24
        && p.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if !id_ok {
        return Err(format!("bad id {:?}: use a short lower-case id without spaces", p.id));
    }
    if p.name.trim().is_empty() {
        return Err(format!("pack {} has no name", p.id));
    }
    Ok(p)
}

/// Parses every embedded pack strictly: each must parse and ids must be
/// unique. For tests and tools; the game itself uses [`load`].
pub fn parse_all<T: DeserializeOwned>(files: &[(&str, &str)]) -> Result<Vec<Pack<T>>, String> {
    if files.is_empty() {
        return Err("no packs".into());
    }
    let mut ids = HashSet::new();
    let mut out = Vec::new();
    for (file, json) in files {
        let p = parse_pack::<T>(json).map_err(|e| format!("{file}: {e}"))?;
        if !ids.insert(p.id.clone()) {
            return Err(format!("{file}: duplicate pack id {}", p.id));
        }
        out.push(p);
    }
    Ok(out)
}

/// Every embedded pack that parses, in display order. A pack that does not
/// parse is a mistake the game's tests catch (with [`parse_all`]); here it
/// is left out rather than breaking the game.
pub fn load<T: DeserializeOwned>(files: &[(&str, &str)]) -> Vec<Pack<T>> {
    let mut ids = HashSet::new();
    files
        .iter()
        .filter_map(|(_, json)| parse_pack::<T>(json).ok())
        .filter(|p| ids.insert(p.id.clone()))
        .collect()
}

/// The ids of the packs switched on by default, or the first pack when no
/// pack says so.
pub fn default_ids<T>(packs: &[Pack<T>]) -> Vec<String> {
    let mut ids: Vec<String> = packs.iter().filter(|p| p.default).map(|p| p.id.clone()).collect();
    if ids.is_empty() {
        ids.extend(packs.first().map(|p| p.id.clone()));
    }
    ids
}

/// The known ids among `ids`, in display order and each once. Empty when
/// none is known: callers keep their old selection then, so at least one
/// pack always stays on.
pub fn select<T>(packs: &[Pack<T>], ids: &[String]) -> Vec<String> {
    packs.iter().filter(|p| ids.contains(&p.id)).map(|p| p.id.clone()).collect()
}

/// Indices (into `packs`) of the packs in `on`, in display order.
pub fn enabled<'a, T>(packs: &'a [Pack<T>], on: &'a [String]) -> impl Iterator<Item = usize> + 'a {
    packs.iter().enumerate().filter(move |(_, p)| on.contains(&p.id)).map(|(i, _)| i)
}

/// What the phones and the main screen see of a pack: never its content.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PackInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    /// How many entries (questions, words, songs…) it has.
    pub count: usize,
    pub on: bool,
}

/// [`PackInfo`] for every pack, with `count` entries each.
pub fn infos<T>(packs: &[Pack<T>], on: &[String], count: impl Fn(&Pack<T>) -> usize) -> Vec<PackInfo> {
    packs
        .iter()
        .map(|p| PackInfo { id: p.id.clone(), name: p.name.clone(), description: p.description.clone(), count: count(p), on: on.contains(&p.id) })
        .collect()
}

/// A key for spotting the same entry twice: lower case, single spaces.
pub fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The keys that appear more than once (compared with [`norm`]), each once.
pub fn duplicates<S: AsRef<str>>(keys: impl IntoIterator<Item = S>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut dup = Vec::new();
    for k in keys {
        let k = norm(k.as_ref());
        if !seen.insert(k.clone()) && !dup.contains(&k) {
            dup.push(k);
        }
    }
    dup
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize, PartialEq)]
    struct Words {
        words: Vec<String>,
    }

    const A: &str = r#"{"id":"base","name":"Base set","default":true,"words":["a","b"]}"#;
    const B: &str = r#"{"id":"more","name":"More","description":"Extra.","words":["c"]}"#;

    #[test]
    fn parses_header_and_body() {
        let p: Pack<Words> = parse_pack(A).unwrap();
        assert_eq!((p.id.as_str(), p.name.as_str(), p.default, p.description.as_str()), ("base", "Base set", true, ""));
        assert_eq!(p.body.words, vec!["a", "b"]);
        let q: Pack<Words> = parse_pack(B).unwrap();
        assert!(!q.default);
        assert_eq!(q.description, "Extra.");
    }

    #[test]
    fn rejects_bad_packs() {
        assert!(parse_pack::<Words>(r#"{"id":"Base Set","name":"x","words":[]}"#).is_err());
        assert!(parse_pack::<Words>(r#"{"id":"x","name":" ","words":[]}"#).is_err());
        assert!(parse_pack::<Words>(r#"{"id":"x","name":"X"}"#).is_err(), "body missing");
        assert!(parse_all::<Words>(&[("a.json", A), ("b.json", A)]).unwrap_err().contains("duplicate pack id"));
        assert!(parse_all::<Words>(&[]).is_err());
        let bad = [("a.json", A), ("b.json", "{")];
        assert!(parse_all::<Words>(&bad).unwrap_err().starts_with("b.json"));
        assert_eq!(load::<Words>(&bad).len(), 1, "load skips what does not parse");
    }

    #[test]
    fn selection() {
        let packs: Vec<Pack<Words>> = parse_all(&[("a.json", A), ("b.json", B)]).unwrap();
        assert_eq!(default_ids(&packs), vec!["base"]);
        assert_eq!(default_ids(&packs[1..]), vec!["more"], "first pack when none is a default");
        let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(select(&packs, &ids(&["more", "nope", "base", "more"])), vec!["base", "more"]);
        assert!(select(&packs, &ids(&["nope"])).is_empty());
        assert_eq!(enabled(&packs, &ids(&["more"])).collect::<Vec<_>>(), vec![1]);
        let info = infos(&packs, &ids(&["base"]), |p| p.body.words.len());
        assert_eq!((info[0].count, info[0].on, info[1].count, info[1].on), (2, true, 1, false));
    }

    #[test]
    fn lists_and_duplicates() {
        assert_eq!(pack_list(r#"{"packs":["a.json","b.json"]}"#).unwrap(), vec!["a.json", "b.json"]);
        assert!(pack_list(r#"{"packs":[]}"#).is_err());
        assert!(pack_list("[]").is_err());
        assert_eq!(duplicates(["Cat", "dog", "cat ", "DOG", "cat"]), vec!["cat", "dog"]);
        assert!(duplicates(["a", "b"]).is_empty());
    }
}
