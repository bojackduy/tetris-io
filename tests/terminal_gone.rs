//! A terminal that vanishes without a hang-up signal must end the game.
//!
//! Before `terminal_watch`, the game stayed alive at 100% of a core for ever:
//! reading keys from the dead terminal never fails and never waits.
#![cfg(unix)]

use std::fs::File;
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Opens a pseudo-terminal: (the terminal's side, the program's side).
fn open_pty() -> (File, OwnedFd) {
    let (mut master, mut slave) = (0, 0);
    let mut size = libc::winsize {
        ws_row: 30,
        ws_col: 100,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: both out-pointers are valid for the call; name and termios may be null.
    let rc = unsafe {
        libc::openpty(
            &raw mut master,
            &raw mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut size,
        )
    };
    assert_eq!(rc, 0, "openpty");
    // The game must not inherit the terminal's side: while any copy of it is
    // open the terminal has not gone away.
    // SAFETY: fcntl on the descriptor openpty just returned.
    unsafe {
        libc::fcntl(master, libc::F_SETFD, libc::FD_CLOEXEC);
    }
    // SAFETY: openpty returned two fresh descriptors that nothing else owns.
    unsafe { (File::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) }
}

#[test]
fn the_game_exits_when_its_terminal_vanishes_without_a_signal() {
    let (mut master, slave) = open_pty();
    let dir = std::env::temp_dir().join(format!("tetris-io-gone-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    // The terminal is plain stdin/stdout, not the controlling terminal, as
    // when a script or a multiplexer starts the game: no SIGHUP will come.
    let mut game = Command::new(env!("CARGO_BIN_EXE_tetris-io"))
        .current_dir(&dir)
        .stdin(Stdio::from(slave.try_clone().expect("dup")))
        .stdout(Stdio::from(slave.try_clone().expect("dup")))
        .stderr(Stdio::null())
        .spawn()
        .expect("start the game");
    drop(slave);

    // Be a terminal for a while: read what the game draws, until it has
    // been idle on its menu for a moment.
    // SAFETY: fcntl on a descriptor this test owns.
    unsafe {
        let flags = libc::fcntl(master.as_raw_fd(), libc::F_GETFL);
        libc::fcntl(master.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK);
    }
    let started = Instant::now();
    let mut seen = 0usize;
    let mut buffer = [0u8; 65536];
    while started.elapsed() < Duration::from_secs(4) {
        match master.read(&mut buffer) {
            Ok(n) => seen += n,
            Err(_) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    assert!(seen > 500, "the game drew its menu ({seen} bytes)");
    assert!(game.try_wait().expect("wait").is_none(), "still running");

    drop(master); // the terminal vanishes

    let gone_at = Instant::now();
    let status = loop {
        if let Some(status) = game.try_wait().expect("wait") {
            break status;
        }
        if gone_at.elapsed() > Duration::from_secs(5) {
            let _ = game.kill();
            let _ = game.wait();
            let _ = std::fs::remove_dir_all(&dir);
            panic!("the game was still running 5 s after its terminal vanished");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        !status.success(),
        "it ends with an error, not as a normal quit"
    );
}
