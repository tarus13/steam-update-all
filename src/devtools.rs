//! Talking to Steam's local debug port (Chrome DevTools Protocol).
//!
//! Safety: only `127.0.0.1` / `localhost` addresses are ever contacted.

use std::fmt;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

use crate::targets::{self, Target};

/// Steam's debug port when debugging is enabled.
pub const DEFAULT_PORT: u16 = 8080;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Steam isn't running or its debug port is off.
    Unreachable(String),
    /// Steam answered with something we didn't understand.
    Protocol(String),
    /// Our script threw an error inside Steam.
    Script(String),
    /// Refused: not a local address.
    NotLocal(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unreachable(m) => write!(f, "Steam is not reachable: {m}"),
            Error::Protocol(m) => write!(f, "unexpected answer from Steam: {m}"),
            Error::Script(m) => write!(f, "the button script failed inside Steam: {m}"),
            Error::NotLocal(m) => write!(f, "refusing non-local address: {m}"),
        }
    }
}

impl std::error::Error for Error {}

/// What the helper needs from Steam's debug port. Mocked in tests.
pub trait DevTools {
    fn list_targets(&self) -> Result<Vec<Target>, Error>;
    fn evaluate(&self, ws_url: &str, expression: &str) -> Result<String, Error>;
}

/// The `Runtime.evaluate` request sent to Steam.
pub fn request_json(id: u64, expression: &str) -> String {
    json!({
        "id": id,
        "method": "Runtime.evaluate",
        "params": { "expression": expression, "returnByValue": true }
    })
    .to_string()
}

/// Reads a DevTools message. `None` if it isn't the answer to request `id`.
pub fn parse_response(text: &str, id: u64) -> Option<Result<String, Error>> {
    let msg: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => return Some(Err(Error::Protocol(e.to_string()))),
    };
    if msg.get("id").and_then(Value::as_u64) != Some(id) {
        return None;
    }
    if let Some(err) = msg.get("error") {
        return Some(Err(Error::Protocol(err.to_string())));
    }
    let result = msg.get("result");
    if let Some(details) = result.and_then(|r| r.get("exceptionDetails")) {
        let text = details
            .pointer("/exception/description")
            .or_else(|| details.get("text"))
            .and_then(Value::as_str)
            .unwrap_or("unknown error");
        return Some(Err(Error::Script(text.to_owned())));
    }
    match result.and_then(|r| r.pointer("/result/value")) {
        Some(Value::String(s)) => Some(Ok(s.clone())),
        Some(other) => Some(Ok(other.to_string())),
        None => Some(Ok(String::new())),
    }
}

/// The socket address of a `ws://` URL, only if it points at this computer.
pub fn local_socket_addr(ws_url: &str) -> Result<SocketAddr, Error> {
    let rest = ws_url
        .strip_prefix("ws://")
        .ok_or_else(|| Error::NotLocal(ws_url.to_owned()))?;
    let authority = rest.split('/').next().unwrap_or_default();
    let (host, port) = authority
        .rsplit_once(':')
        .ok_or_else(|| Error::NotLocal(ws_url.to_owned()))?;
    if host != "127.0.0.1" && host != "localhost" {
        return Err(Error::NotLocal(ws_url.to_owned()));
    }
    let port: u16 = port
        .parse()
        .map_err(|_| Error::NotLocal(ws_url.to_owned()))?;
    Ok(SocketAddr::from(([127, 0, 0, 1], port)))
}

/// Sends one request on an open WebSocket and waits for its answer.
pub fn exchange<S: Read + Write>(
    ws: &mut WebSocket<S>,
    id: u64,
    expression: &str,
) -> Result<String, Error> {
    ws.send(Message::text(request_json(id, expression)))
        .map_err(|e| Error::Unreachable(e.to_string()))?;
    loop {
        let msg = ws.read().map_err(|e| Error::Unreachable(e.to_string()))?;
        if let Message::Text(text) = msg
            && let Some(answer) = parse_response(text.as_str(), id)
        {
            return answer;
        }
    }
}

/// The real debug port on this computer.
#[derive(Debug, Clone)]
pub struct Local {
    pub port: u16,
    pub timeout: Duration,
}

impl Default for Local {
    fn default() -> Self {
        Local {
            port: DEFAULT_PORT,
            timeout: Duration::from_secs(10),
        }
    }
}

impl DevTools for Local {
    fn list_targets(&self) -> Result<Vec<Target>, Error> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(self.timeout))
            .build()
            .into();
        let url = format!("http://127.0.0.1:{}/json", self.port);
        let body = agent
            .get(&url)
            .call()
            .map_err(|e| Error::Unreachable(e.to_string()))?
            .body_mut()
            .read_to_string()
            .map_err(|e| Error::Protocol(e.to_string()))?;
        targets::parse(&body).map_err(|e| Error::Protocol(e.to_string()))
    }

    fn evaluate(&self, ws_url: &str, expression: &str) -> Result<String, Error> {
        let addr = local_socket_addr(ws_url)?;
        let stream = TcpStream::connect_timeout(&addr, self.timeout)
            .map_err(|e| Error::Unreachable(e.to_string()))?;
        stream
            .set_read_timeout(Some(self.timeout))
            .and_then(|()| stream.set_write_timeout(Some(self.timeout)))
            .map_err(|e| Error::Unreachable(e.to_string()))?;
        let (mut ws, _) =
            tungstenite::client(ws_url, stream).map_err(|e| Error::Unreachable(e.to_string()))?;
        let answer = exchange(&mut ws, 1, expression);
        let _ = ws.close(None);
        answer
    }
}
