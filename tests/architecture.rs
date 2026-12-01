//! The layers only depend inwards:
//!
//! - `domain` (the rules) knows nothing but itself and `rand`;
//! - `application` (flow, reducers, the bot's choice) knows `domain`;
//! - `adapters` (terminal, sound, storage, network) and `app` (wiring) sit outside.
//!
//! A rule that needs the terminal, the clock of the event loop, a thread or a
//! file is not a rule: it belongs further out.

use std::fs;
use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// Lines of `layer` that mention one of `forbidden`, comments aside.
fn violations(layer: &str, forbidden: &[&str]) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(layer);
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    assert!(!files.is_empty(), "no files in {layer}");
    let mut found = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).expect("read");
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            if let Some(word) = forbidden.iter().find(|word| code.contains(**word)) {
                found.push(format!("{}:{}: {word}", file.display(), n + 1));
            }
        }
    }
    found
}

const OUTSIDE_WORLD: [&str; 9] = [
    "ratatui",
    "crossterm",
    "rodio",
    "rusqlite",
    "tungstenite",
    "std::thread",
    "std::net",
    "std::fs",
    "std::process",
];

#[test]
fn the_domain_depends_on_nothing_outside_itself() {
    let mut forbidden = vec!["crate::adapters", "crate::application", "crate::app::"];
    forbidden.extend(OUTSIDE_WORLD);
    let found = violations("domain", &forbidden);
    assert!(
        found.is_empty(),
        "domain reaches outwards:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_application_layer_depends_only_on_the_domain() {
    let mut forbidden = vec!["crate::adapters", "crate::app::"];
    forbidden.extend(OUTSIDE_WORLD);
    let found = violations("application", &forbidden);
    assert!(
        found.is_empty(),
        "application reaches outwards:\n{}",
        found.join("\n")
    );
}

#[test]
fn adapters_do_not_reach_into_the_app_wiring() {
    let found = violations("adapters", &["crate::app::"]);
    assert!(
        found.is_empty(),
        "adapters reach into app:\n{}",
        found.join("\n")
    );
}
