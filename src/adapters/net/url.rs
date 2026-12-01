//! Turns what a player types on the Join screen into a WebSocket endpoint.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub tls: bool,
    pub host: String,
    pub port: u16,
    /// Path and query, always starting with `/`.
    pub path: String,
}

impl Endpoint {
    pub fn url(&self) -> String {
        let scheme = if self.tls { "wss" } else { "ws" };
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        format!("{scheme}://{host}:{}{}", self.port, self.path)
    }
}

/// Accepts `host:port`, `http(s)://…` (what tunnels such as ngrok print),
/// `ws(s)://…`, and a bare public hostname (treated as https).
pub fn parse_endpoint(input: &str) -> Result<Endpoint, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("Enter host:port or an http(s) URL".to_string());
    }
    let (scheme, rest) = match input.split_once("://") {
        Some((scheme, rest)) => (Some(scheme.to_ascii_lowercase()), rest),
        None => (None, input),
    };
    let tls = match scheme.as_deref() {
        Some("https" | "wss") => Some(true),
        Some("http" | "ws") => Some(false),
        Some(other) => return Err(format!("Unsupported scheme: {other}")),
        None => None,
    };
    let (authority, path) = match rest.find(['/', '?']) {
        Some(at) if rest.as_bytes()[at] == b'/' => (&rest[..at], rest[at..].to_string()),
        Some(at) => (&rest[..at], format!("/{}", &rest[at..])),
        None => (rest, "/".to_string()),
    };
    // user:pass@host is never needed here and only invites mistakes.
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let (host, port) = if let Some(inner) = authority.strip_prefix('[') {
        let (host, after) = inner.split_once(']').ok_or("Bad IPv6 address")?;
        (host, after.strip_prefix(':'))
    } else {
        match authority.rsplit_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        }
    };
    if host.is_empty() {
        return Err("Missing host".to_string());
    }
    let port = match port {
        Some(port) => Some(
            port.parse::<u16>()
                .map_err(|_| format!("Bad port: {port}"))?,
        ),
        None => None,
    };
    let (tls, port) = match (tls, port) {
        (Some(tls), Some(port)) => (tls, port),
        (Some(tls), None) => (tls, if tls { 443 } else { 80 }),
        (None, Some(port)) => (false, port),
        // No scheme and no port: only a public tunnel hostname makes sense.
        (None, None) if host.contains('.') && host.parse::<std::net::IpAddr>().is_err() => {
            (true, 443)
        }
        (None, None) => return Err("Add a port, e.g. 192.168.1.5:7878".to_string()),
    };
    Ok(Endpoint {
        tls,
        host: host.to_string(),
        port,
        path,
    })
}
