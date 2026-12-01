//! Embeds the word packs listed in content/thirty-seconds/packs.json, so a new
//! pack only needs its JSON file and a line in packs.json.

use std::{env, fs, path::PathBuf};

fn main() {
    let dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../../content/thirty-seconds");
    let list = dir.join("packs.json");
    println!("cargo:rerun-if-changed={}", list.display());
    let text = fs::read_to_string(&list).expect("content/thirty-seconds/packs.json");
    let json: serde_json::Value = serde_json::from_str(&text).expect("packs.json is JSON");
    let files = json["packs"].as_array().expect("packs.json has a \"packs\" list");
    let mut out = String::from("/// (file name, contents) of every pack in packs.json, in display order.\npub const PACK_FILES: &[(&str, &str)] = &[\n");
    for f in files {
        let name = f.as_str().expect("pack file names are strings");
        let path = dir.join(name);
        assert!(path.is_file(), "packs.json lists {name}, which is not in content/thirty-seconds");
        println!("cargo:rerun-if-changed={}", path.display());
        let abs = fs::canonicalize(&path).unwrap();
        out += &format!("    ({name:?}, include_str!({:?})),\n", abs.to_string_lossy().trim_start_matches(r"\?\"));
    }
    out += "];\n";
    out += &format!("/// packs.json itself.\npub const PACKS_JSON: &str = include_str!({:?});\n", fs::canonicalize(&list).unwrap().to_string_lossy().trim_start_matches(r"\?\"));
    fs::write(PathBuf::from(env::var("OUT_DIR").unwrap()).join("packs.rs"), out).unwrap();
}
