//! Flags that answer without starting the game.

use std::process::Command;

fn run(args: &[&str]) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_tetris-io"))
        .args(args)
        .output()
        .expect("run tetris-io");
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    (
        output.status.success(),
        String::from_utf8(output.stdout).expect("utf-8"),
    )
}

#[test]
fn version_flag_prints_the_cargo_version_and_exits() {
    let want = format!("tetris-io {}\n", env!("CARGO_PKG_VERSION"));
    for args in [
        &["--version"][..],
        &["-V"],
        &["--trace", "x.log", "--version"],
    ] {
        assert_eq!(run(args), (true, want.clone()), "{args:?}");
    }
    assert!(
        !std::path::Path::new("x.log").exists(),
        "no trace file is created"
    );
}

#[test]
fn help_flag_lists_the_options_and_exits() {
    for flag in ["--help", "-h"] {
        let (ok, text) = run(&[flag]);
        assert!(ok);
        for needle in ["Usage: tetris-io", "--version", "--help", "--trace"] {
            assert!(text.contains(needle), "{needle} missing from:\n{text}");
        }
    }
}
