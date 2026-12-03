//! Tests for the debug-port client, including a real local connection to a fake Steam
//! server (an HTTP `/json` endpoint plus a WebSocket), never the real Steam.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

use serde_json::Value;
use steam_update_all::devtools::*;
use tungstenite::Message;

#[test]
fn request_is_a_runtime_evaluate_returning_values() {
    let v: Value = serde_json::from_str(&request_json(7, "1+1")).unwrap();
    assert_eq!(v["id"], 7);
    assert_eq!(v["method"], "Runtime.evaluate");
    assert_eq!(v["params"]["expression"], "1+1");
    assert_eq!(v["params"]["returnByValue"], true);
}

#[test]
fn response_parsing() {
    let ok = r#"{"id":1,"result":{"result":{"type":"string","value":"injected"}}}"#;
    assert_eq!(parse_response(ok, 1), Some(Ok("injected".into())));
    assert_eq!(parse_response(ok, 2), None);
    assert_eq!(parse_response(r#"{"method":"Runtime.event"}"#, 1), None);

    let number = r#"{"id":1,"result":{"result":{"type":"number","value":3}}}"#;
    assert_eq!(parse_response(number, 1), Some(Ok("3".into())));
    let undefined = r#"{"id":1,"result":{"result":{"type":"undefined"}}}"#;
    assert_eq!(parse_response(undefined, 1), Some(Ok(String::new())));

    let thrown = r#"{"id":1,"result":{"result":{},"exceptionDetails":{"text":"Uncaught","exception":{"description":"TypeError: x"}}}}"#;
    assert_eq!(
        parse_response(thrown, 1),
        Some(Err(Error::Script("TypeError: x".into())))
    );
    let thrown_text = r#"{"id":1,"result":{"exceptionDetails":{"text":"Uncaught"}}}"#;
    assert_eq!(
        parse_response(thrown_text, 1),
        Some(Err(Error::Script("Uncaught".into())))
    );
    let thrown_bare = r#"{"id":1,"result":{"exceptionDetails":{}}}"#;
    assert_eq!(
        parse_response(thrown_bare, 1),
        Some(Err(Error::Script("unknown error".into())))
    );

    let rpc_error = r#"{"id":1,"error":{"code":-32000,"message":"nope"}}"#;
    assert!(
        matches!(parse_response(rpc_error, 1), Some(Err(Error::Protocol(m))) if m.contains("nope"))
    );
    assert!(matches!(
        parse_response("{oops", 1),
        Some(Err(Error::Protocol(_)))
    ));
}

#[test]
fn only_local_addresses_are_accepted() {
    let a = local_socket_addr("ws://127.0.0.1:8080/devtools/page/X").unwrap();
    assert_eq!(a.to_string(), "127.0.0.1:8080");
    let b = local_socket_addr("ws://localhost:9222/x").unwrap();
    assert_eq!(b.to_string(), "127.0.0.1:9222");
    assert_eq!(local_socket_addr("ws://127.0.0.1:1").unwrap().port(), 1);
    for bad in [
        "ws://10.0.0.5:8080/x",
        "ws://example.com:8080/x",
        "ws://127.0.0.1.evil.com:8080/x",
        "wss://127.0.0.1:8080/x",
        "http://127.0.0.1:8080/x",
        "ws://127.0.0.1/x",
        "ws://127.0.0.1:notaport/x",
        "ws://127.0.0.1:99999/x",
    ] {
        assert!(
            matches!(local_socket_addr(bad), Err(Error::NotLocal(_))),
            "{bad} should be refused"
        );
    }
}

#[test]
fn errors_explain_themselves() {
    assert!(
        Error::Unreachable("x".into())
            .to_string()
            .starts_with("Steam is not reachable")
    );
    assert!(
        Error::Protocol("x".into())
            .to_string()
            .starts_with("unexpected answer")
    );
    assert!(
        Error::Script("x".into())
            .to_string()
            .starts_with("the button script failed")
    );
    assert!(
        Error::NotLocal("x".into())
            .to_string()
            .starts_with("refusing non-local")
    );
    assert!(
        Error::Script("detail".into())
            .to_string()
            .ends_with("detail")
    );
}

#[test]
fn default_port_is_steams() {
    let l = Local::default();
    assert_eq!(l.port, 8080);
    assert_eq!(DEFAULT_PORT, 8080);
    assert_eq!(l.timeout, Duration::from_secs(10));
}

// ---- fake Steam server -------------------------------------------------------------

/// What the fake WebSocket does after receiving the request.
#[derive(Clone, Copy)]
enum Reply {
    /// An unrelated event first, then the answer "injected".
    EventThenAnswer,
    /// An exception from the script.
    Throw,
    /// Close the connection without answering.
    Hangup,
}

fn serve_http_json(listener: &TcpListener, body: &str) {
    let (mut stream, _) = listener.accept().unwrap();
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    while reader.read_line(&mut line).unwrap() > 2 {
        line.clear();
    }
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
}

fn serve_websocket(listener: &TcpListener, reply: Reply) -> String {
    let (stream, _) = listener.accept().unwrap();
    let mut ws = tungstenite::accept(stream).unwrap();
    let request = ws.read().unwrap().into_text().unwrap().to_string();
    let id = serde_json::from_str::<Value>(&request).unwrap()["id"]
        .as_u64()
        .unwrap();
    match reply {
        Reply::EventThenAnswer => {
            ws.send(Message::text(r#"{"method":"Runtime.consoleAPICalled"}"#))
                .unwrap();
            ws.send(Message::binary(vec![1, 2, 3])).unwrap();
            ws.send(Message::text(format!(
                r#"{{"id":{id},"result":{{"result":{{"type":"string","value":"injected"}}}}}}"#
            )))
            .unwrap();
            let _ = ws.read();
        }
        Reply::Throw => {
            ws.send(Message::text(format!(
                r#"{{"id":{id},"result":{{"exceptionDetails":{{"text":"Uncaught boom"}}}}}}"#
            )))
            .unwrap();
            let _ = ws.read();
        }
        Reply::Hangup => drop(ws),
    }
    request
}

fn local(port: u16) -> Local {
    Local {
        port,
        timeout: Duration::from_secs(5),
    }
}

#[test]
fn lists_targets_over_http() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || {
        serve_http_json(&listener, r#"[{"id":"A","title":"Steam","type":"page"}]"#);
    });
    let t = local(port).list_targets().unwrap();
    server.join().unwrap();
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].id, "A");
}

#[test]
fn bad_target_list_is_a_protocol_error() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || serve_http_json(&listener, "<html>"));
    assert!(matches!(
        local(port).list_targets(),
        Err(Error::Protocol(_))
    ));
    server.join().unwrap();
}

#[test]
fn closed_port_is_unreachable() {
    let port = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    assert!(matches!(
        local(port).list_targets(),
        Err(Error::Unreachable(_))
    ));
    let url = format!("ws://127.0.0.1:{port}/devtools/page/A");
    assert!(matches!(
        local(port).evaluate(&url, "1"),
        Err(Error::Unreachable(_))
    ));
}

#[test]
fn evaluates_over_websocket_skipping_unrelated_messages() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || serve_websocket(&listener, Reply::EventThenAnswer));
    let url = format!("ws://127.0.0.1:{port}/devtools/page/A");
    assert_eq!(local(port).evaluate(&url, "2+2").unwrap(), "injected");
    let request = server.join().unwrap();
    assert_eq!(request, request_json(1, "2+2"));
}

#[test]
fn script_errors_come_back_as_script_errors() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || serve_websocket(&listener, Reply::Throw));
    let url = format!("ws://localhost:{port}/devtools/page/A");
    assert_eq!(
        local(port).evaluate(&url, "x"),
        Err(Error::Script("Uncaught boom".into()))
    );
    server.join().unwrap();
}

#[test]
fn hangup_is_unreachable() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || serve_websocket(&listener, Reply::Hangup));
    let url = format!("ws://127.0.0.1:{port}/devtools/page/A");
    assert!(matches!(
        local(port).evaluate(&url, "x"),
        Err(Error::Unreachable(_))
    ));
    server.join().unwrap();
}

#[test]
fn non_websocket_server_is_unreachable() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || serve_http_json(&listener, "[]"));
    let url = format!("ws://127.0.0.1:{port}/devtools/page/A");
    assert!(matches!(
        local(port).evaluate(&url, "x"),
        Err(Error::Unreachable(_))
    ));
    server.join().unwrap();
}

#[test]
fn refuses_remote_hosts_without_connecting() {
    let r = Local::default().evaluate("ws://192.0.2.1:8080/x", "1");
    assert!(matches!(r, Err(Error::NotLocal(_))));
}

#[test]
fn stalled_server_times_out() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || {
        let (s, _): (TcpStream, _) = listener.accept().unwrap();
        thread::sleep(Duration::from_millis(600));
        drop(s);
    });
    let quick = Local {
        port,
        timeout: Duration::from_millis(200),
    };
    let url = format!("ws://127.0.0.1:{port}/devtools/page/A");
    assert!(matches!(
        quick.evaluate(&url, "x"),
        Err(Error::Unreachable(_))
    ));
    server.join().unwrap();
}
