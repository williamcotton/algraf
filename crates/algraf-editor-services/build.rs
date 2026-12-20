//! Keep §26 as the authority for diagnostic titles without embedding the
//! entire language specification in every editor and WASM build.
use std::{env, fs, path::PathBuf};

fn main() {
    const SPEC: &str = "../../docs/ALGRAF_SPEC.md";
    println!("cargo:rerun-if-changed={SPEC}");
    let spec = fs::read_to_string(SPEC).expect("read Algraf specification");
    let (_, section) = spec
        .split_once("## 26. Diagnostics Catalog")
        .expect("diagnostic catalog");
    let (section, _) = section
        .split_once("## 27.")
        .expect("end of diagnostic catalog");
    let mut entries = String::new();
    for line in section.lines() {
        let Some((entry, suffix)) = line.strip_prefix('`').and_then(|s| s.split_once('`')) else {
            continue;
        };
        let (code, title) = entry.split_once(' ').unwrap_or((entry, suffix.trim()));
        if title.is_empty() || (!entry.contains(' ') && !title.starts_with("retired.")) {
            continue;
        }
        if code.len() == 5 && code.as_bytes()[1..].iter().all(u8::is_ascii_digit) {
            entries.push_str(&format!("{code} {title}\n"));
        }
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("diagnostics.txt"), entries).unwrap();
}
