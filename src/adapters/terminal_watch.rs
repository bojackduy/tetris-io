//! Ends the game when its terminal goes away without a hang-up signal.
//!
//! A terminal that closes normally sends SIGHUP and the game ends. One that
//! just vanishes (the script or multiplexer that owned it was killed) sends
//! nothing: reading keys then never fails and never waits, and crossterm's
//! poll spins inside itself at 100% of a core, for ever. The game loop is
//! stuck in that call, so the check runs on a thread of its own.

/// Checks in a row that must see the hang-up before the game ends.
const STRIKES: u8 = 2;

/// Counts consecutive hang-up sightings.
#[derive(Debug, Default)]
pub struct HangUp {
    seen: u8,
}

impl HangUp {
    /// Feed it each check; true once the terminal is surely gone.
    pub fn gone(&mut self, hung_up: bool) -> bool {
        self.seen = if hung_up {
            self.seen.saturating_add(1)
        } else {
            0
        };
        self.seen >= STRIKES
    }
}

/// Starts the watch. Does nothing when input is not a terminal (keys then
/// come from `/dev/tty`, which this does not watch) and nothing on Windows,
/// where a closed console ends the process itself.
pub fn exit_when_the_terminal_goes_away() {
    #[cfg(unix)]
    unix::start();
}

#[cfg(unix)]
mod unix {
    use std::io::{IsTerminal, Write};
    use std::os::fd::AsRawFd;
    use std::time::Duration;

    use super::HangUp;

    pub fn start() {
        let stdin = std::io::stdin();
        if !stdin.is_terminal() {
            return;
        }
        let fd = stdin.as_raw_fd();
        std::thread::spawn(move || {
            let mut hang_up = HangUp::default();
            loop {
                std::thread::sleep(Duration::from_millis(500));
                if hang_up.gone(hung_up(fd)) {
                    let _ = crossterm::terminal::disable_raw_mode();
                    let _ = writeln!(std::io::stderr(), "tetris-io: the terminal went away");
                    std::process::exit(1);
                }
            }
        });
    }

    /// Whether the other end of the terminal has closed. Never blocks.
    fn hung_up(fd: i32) -> bool {
        let mut probe = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: `probe` is one valid pollfd that outlives the call, and a
        // zero timeout makes poll return at once.
        let ready = unsafe { libc::poll(&raw mut probe, 1, 0) };
        ready > 0 && probe.revents & (libc::POLLHUP | libc::POLLNVAL) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_sighting_is_not_enough_and_a_clear_check_starts_over() {
        let mut hang_up = HangUp::default();
        assert!(!hang_up.gone(true));
        assert!(!hang_up.gone(false), "a live terminal resets the count");
        assert!(!hang_up.gone(true));
        assert!(hang_up.gone(true), "twice in a row: gone");
    }
}
