use std::io::{ErrorKind, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use tungstenite::{Error, Message, WebSocket};

use super::wire::Frame;

/// Socket read timeout while pumping: the upper bound on how long an outgoing
/// frame waits behind a read.
pub const POLL: Duration = Duration::from_millis(4);
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(6);
/// HTTP tunnels drop idle connections; a lobby can sit quiet for minutes.
const KEEPALIVE: Duration = Duration::from_secs(20);

fn to_message(frame: Frame) -> Message {
    match frame {
        Frame::Text(text) => Message::text(text),
        Frame::Binary(bytes) => Message::binary(bytes),
    }
}

fn is_timeout(err: &Error) -> bool {
    matches!(err, Error::Io(io) if matches!(io.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut))
}

/// Runs one connection until either side closes it: writes queued frames, reads
/// incoming ones. The stream must have a short read timeout ([`POLL`]).
pub fn pump<S: Read + Write>(
    ws: &mut WebSocket<S>,
    outbound: &Receiver<Frame>,
    stop: &AtomicBool,
    mut on_frame: impl FnMut(Frame),
) {
    let mut last_ping = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        loop {
            match outbound.try_recv() {
                Ok(frame) => {
                    if ws.write(to_message(frame)).is_err() {
                        return;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    let _ = ws.close(None);
                    let _ = ws.flush();
                    return;
                }
            }
        }
        if last_ping.elapsed() >= KEEPALIVE {
            last_ping = Instant::now();
            if ws.write(Message::Ping(Vec::new().into())).is_err() {
                return;
            }
        }
        // Also pushes out pongs that tungstenite queued while reading.
        match ws.flush() {
            Ok(()) => {}
            Err(err) if is_timeout(&err) => {}
            Err(_) => return,
        }
        match ws.read() {
            Ok(Message::Text(text)) => on_frame(Frame::Text(text.as_str().to_string())),
            Ok(Message::Binary(bytes)) => on_frame(Frame::Binary(bytes.to_vec())),
            Ok(Message::Close(_)) => {
                let _ = ws.flush();
                return;
            }
            Ok(_) => {}
            Err(err) if is_timeout(&err) => {}
            Err(_) => return,
        }
    }
    let _ = ws.close(None);
    let _ = ws.flush();
}
