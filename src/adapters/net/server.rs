use std::collections::{HashMap, HashSet};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use tungstenite::handshake::server::{Request, Response};
use tungstenite::protocol::WebSocketConfig;

use super::io::{HANDSHAKE_TIMEOUT, POLL, pump};
use super::room::{Out, Room, To};
use super::wire::{ClientMsg, Frame, RoomConf, ServerMsg};

/// Tried first so the port to tunnel (`ngrok http 7878`) stays the same between runs.
pub const DEFAULT_PORT: u16 = 7878;
const MAX_FRAME_BYTES: usize = 4096;

struct Hub {
    room: Room,
    peers: HashMap<u32, Sender<Frame>>,
    /// Connections the room turned away (another version): they hear only
    /// what is addressed to them, until they hang up.
    refused: HashSet<u32>,
    epoch: Instant,
}

impl Hub {
    fn now_ms(&self) -> u64 {
        self.epoch.elapsed().as_millis() as u64
    }

    fn dispatch(&self, outs: Vec<Out>) {
        for out in outs {
            let frame = out.msg.encode();
            for (cid, peer) in &self.peers {
                let wanted = match out.to {
                    To::One(target) => target == *cid,
                    _ if self.refused.contains(cid) => false,
                    To::All => true,
                    To::AllExcept(skip) => skip != *cid,
                };
                if wanted {
                    let _ = peer.send(frame.clone());
                }
            }
        }
    }
}

fn lock(hub: &Mutex<Hub>) -> MutexGuard<'_, Hub> {
    // The room holds no invariant a panicking thread could break half-way.
    hub.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A room listening on a local port. Dropping it closes the room.
#[derive(Debug)]
pub struct RoomServer {
    pub port: u16,
    host_key: String,
    stop: Arc<AtomicBool>,
}

impl RoomServer {
    pub fn start(conf: RoomConf, seed: u64) -> io::Result<Self> {
        Self::start_on(DEFAULT_PORT, conf, seed)
    }

    /// Binds `port` on all interfaces, or any free port when it is taken (or 0).
    pub fn start_on(port: u16, conf: RoomConf, seed: u64) -> io::Result<Self> {
        let listener =
            TcpListener::bind(("0.0.0.0", port)).or_else(|_| TcpListener::bind(("0.0.0.0", 0)))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let hub = Arc::new(Mutex::new(Hub {
            room: Room::with_reserved_host(conf, seed),
            peers: HashMap::new(),
            refused: HashSet::new(),
            epoch: Instant::now(),
        }));
        let host_key = format!("{:032x}", rand::random::<u128>());
        let flag = Arc::clone(&stop);
        let key = host_key.clone();
        thread::spawn(move || accept_loop(&listener, &hub, &flag, &key));
        Ok(Self {
            port,
            host_key,
            stop,
        })
    }

    /// Request path that makes a connection the room's host. It never leaves
    /// this process, so nobody joining from outside can take the room over.
    pub fn host_path(&self) -> String {
        format!("/?host={}", self.host_key)
    }
}

impl Drop for RoomServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn accept_loop(
    listener: &TcpListener,
    hub: &Arc<Mutex<Hub>>,
    stop: &Arc<AtomicBool>,
    host_key: &str,
) {
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                let hub = Arc::clone(hub);
                let stop = Arc::clone(stop);
                let host_key = host_key.to_string();
                thread::spawn(move || serve(stream, &hub, &stop, &host_key));
            }
            Err(err) if err.kind() == ErrorKind::WouldBlock => {
                {
                    let mut hub = lock(hub);
                    let now = hub.now_ms();
                    let outs = hub.room.tick(now);
                    hub.dispatch(outs);
                }
                thread::sleep(Duration::from_millis(10));
            }
            // A failed accept (aborted connection, fd pressure) must not end the room.
            Err(_) => thread::sleep(Duration::from_millis(10)),
        }
    }
}

/// Waits for the request head and reports whether it asks for a WebSocket.
fn wants_websocket(stream: &TcpStream) -> bool {
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut buf = [0u8; 4096];
    loop {
        let seen = match stream.peek(&mut buf) {
            Ok(0) => return false,
            Ok(n) => n,
            Err(err) if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => 0,
            Err(_) => return false,
        };
        let head = String::from_utf8_lossy(&buf[..seen]).to_ascii_lowercase();
        if head.contains("\r\n\r\n") || seen == buf.len() || Instant::now() >= deadline {
            return head
                .lines()
                .any(|line| line.starts_with("upgrade:") && line.contains("websocket"));
        }
        thread::sleep(Duration::from_millis(5));
    }
}

fn serve(stream: TcpStream, hub: &Mutex<Hub>, stop: &AtomicBool, host_key: &str) {
    // On macOS/BSD an accepted socket inherits the listener's non-blocking mode.
    if stream.set_nonblocking(false).is_err()
        || stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT)).is_err()
        || stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT)).is_err()
    {
        return;
    }
    let _ = stream.set_nodelay(true);
    if !wants_websocket(&stream) {
        // Someone opened the tunnel URL in a browser.
        let body = "tetris-io multiplayer room.\nJoin from the game: Join Multiplayer, then enter this address.\n";
        let mut stream = stream;
        // Consume the request first: closing with unread data resets the connection
        // and the browser would never see the answer.
        let _ = stream.read(&mut [0u8; 4096]);
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.shutdown(Shutdown::Write);
        return;
    }
    // The largest legitimate frame is a 103-byte snapshot; a public tunnel must
    // not be able to make the host buffer megabytes.
    let limits = WebSocketConfig::default()
        .max_message_size(Some(MAX_FRAME_BYTES))
        .max_frame_size(Some(MAX_FRAME_BYTES));
    let mut owner = false;
    // The error type is fixed by tungstenite's handshake callback.
    #[allow(clippy::result_large_err)]
    let read_query = |request: &Request, response: Response| {
        let wanted = format!("host={host_key}");
        owner = request
            .uri()
            .query()
            .is_some_and(|query| query.split('&').any(|pair| pair == wanted));
        Ok(response)
    };
    let Ok(mut ws) = tungstenite::accept_hdr_with_config(stream, read_query, Some(limits)) else {
        return;
    };
    if ws.get_ref().set_read_timeout(Some(POLL)).is_err() {
        return;
    }
    let (tx, rx) = mpsc::channel();
    let joined = {
        let mut hub = lock(hub);
        let admitted = if owner {
            hub.room.join_as_owner()
        } else {
            hub.room.join()
        };
        match admitted {
            Ok((cid, outs)) => {
                hub.peers.insert(cid, tx);
                hub.dispatch(outs);
                Ok(cid)
            }
            Err(text) => Err(text),
        }
    };
    let cid = match joined {
        Ok(cid) => cid,
        Err(text) => {
            if let Frame::Text(text) = (ServerMsg::Notice { text }).encode() {
                let _ = ws.send(tungstenite::Message::text(text));
            }
            let _ = ws.close(None);
            let _ = ws.flush();
            return;
        }
    };
    pump(&mut ws, &rx, stop, |frame| {
        if let Some(msg) = ClientMsg::decode(&frame) {
            let mut hub = lock(hub);
            let now = hub.now_ms();
            let outs = hub.room.handle(cid, msg, now);
            if !hub.room.has_member(cid) {
                hub.refused.insert(cid);
            }
            hub.dispatch(outs);
        }
    });
    let mut hub = lock(hub);
    hub.peers.remove(&cid);
    hub.refused.remove(&cid);
    let now = hub.now_ms();
    let outs = hub.room.leave(cid, now);
    hub.dispatch(outs);
}
