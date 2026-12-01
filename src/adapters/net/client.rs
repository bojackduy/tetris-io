use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use tungstenite::client::IntoClientRequest;
use tungstenite::http::HeaderValue;
use tungstenite::stream::MaybeTlsStream;

use super::io::{HANDSHAKE_TIMEOUT, POLL, pump};
use super::url::Endpoint;
use super::wire::{ClientMsg, Frame, ServerMsg};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, PartialEq)]
pub enum NetEvent {
    Connected,
    Msg(ServerMsg),
    /// The connection could not be made or has ended; carries the reason.
    Closed(String),
}

/// One player's connection to a room. Connecting happens on a background thread
/// so the UI never blocks; dropping the client leaves the room.
#[derive(Debug)]
pub struct NetClient {
    tx: Sender<Frame>,
    rx: Receiver<NetEvent>,
    stop: Arc<AtomicBool>,
}

impl NetClient {
    pub fn connect(endpoint: Endpoint) -> Self {
        let (tx, outbound) = mpsc::channel();
        let (events, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        thread::spawn(move || {
            let reason = match open(&endpoint) {
                Ok(mut ws) => {
                    let _ = events.send(NetEvent::Connected);
                    pump(&mut ws, &outbound, &flag, |frame| {
                        if let Some(msg) = ServerMsg::decode(&frame) {
                            let _ = events.send(NetEvent::Msg(msg));
                        }
                    });
                    "Disconnected".to_string()
                }
                Err(reason) => reason,
            };
            let _ = events.send(NetEvent::Closed(reason));
        });
        Self { tx, rx, stop }
    }

    pub fn send(&self, msg: &ClientMsg) {
        let _ = self.tx.send(msg.encode());
    }

    pub fn try_recv(&self) -> Option<NetEvent> {
        self.rx.try_recv().ok()
    }
}

impl Drop for NetClient {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

type Socket = tungstenite::WebSocket<MaybeTlsStream<TcpStream>>;

fn open(endpoint: &Endpoint) -> Result<Socket, String> {
    let addrs = (endpoint.host.as_str(), endpoint.port)
        .to_socket_addrs()
        .map_err(|err| format!("Cannot resolve {}: {err}", endpoint.host))?;
    let mut last = format!("Cannot resolve {}", endpoint.host);
    let mut stream = None;
    for addr in addrs {
        // A plain `connect` can block for over a minute on an unreachable host.
        match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
            Ok(found) => {
                stream = Some(found);
                break;
            }
            Err(err) => last = format!("Connect error: {err}"),
        }
    }
    let stream = stream.ok_or(last)?;
    let timeouts = stream
        .set_read_timeout(Some(HANDSHAKE_TIMEOUT))
        .and_then(|()| stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT)));
    timeouts.map_err(|err| format!("Connect error: {err}"))?;
    let _ = stream.set_nodelay(true);

    let mut request = endpoint
        .url()
        .into_client_request()
        .map_err(|err| format!("Bad address: {err}"))?;
    // ngrok's free tier answers browser-looking requests with a warning page.
    request
        .headers_mut()
        .insert("ngrok-skip-browser-warning", HeaderValue::from_static("1"));
    if endpoint.tls {
        // rustls needs one process-wide crypto provider; a second install is harmless.
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    let (ws, _) = tungstenite::client_tls(request, stream).map_err(|err| match err {
        tungstenite::HandshakeError::Failure(err) => format!("Not a tetris-io room: {err}"),
        tungstenite::HandshakeError::Interrupted(_) => "Handshake timed out".to_string(),
    })?;
    let tcp = match ws.get_ref() {
        MaybeTlsStream::Plain(tcp) => tcp,
        MaybeTlsStream::Rustls(tls) => tls.get_ref(),
        _ => return Err("Unsupported stream".to_string()),
    };
    tcp.set_read_timeout(Some(POLL))
        .map_err(|err| format!("Connect error: {err}"))?;
    Ok(ws)
}
