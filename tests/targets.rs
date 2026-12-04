mod common;
use common::window;
use steam_update_all::targets::*;

#[test]
fn parses_the_debug_port_list() {
    let json = r#"[
        {"id":"A","title":"Steam","type":"page","url":"about:blank","webSocketDebuggerUrl":"ws://127.0.0.1:8080/devtools/page/A"},
        {"id":"B","type":"service_worker"}
    ]"#;
    let t = parse(json).unwrap();
    assert_eq!(t.len(), 2);
    assert_eq!(t[0], window("A", "Steam"));
    assert_eq!(t[1].title, "");
    assert_eq!(t[1].kind, "service_worker");
    assert_eq!(t[1].ws_url, None);
    assert!(parse("not json").is_err());
    assert!(parse(r#"[{"title":"no id"}]"#).is_err());
}

#[test]
fn picks_only_connectable_steam_main_windows() {
    let mut not_page = window("C", "Steam");
    not_page.kind = "iframe".into();
    let mut no_ws = window("D", "Steam");
    no_ws.ws_url = None;
    let all = vec![
        window("A", "Steam"),
        window("B", "SharedJSContext"),
        not_page,
        no_ws,
        window("E", "Steam"),
    ];
    let ids: Vec<_> = main_windows(&all).iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["A", "E"]);
    assert_eq!(MAIN_WINDOW_TITLE, "Steam");
}

#[test]
fn background_context_and_kinds() {
    let mut no_ws = window("D", "SharedJSContext");
    no_ws.ws_url = None;
    let mut iframe = window("E", "SharedJSContext");
    iframe.kind = "iframe".into();
    let all = vec![
        window("A", "Steam"),
        window("S", "SharedJSContext"),
        no_ws,
        iframe,
    ];
    let ids = |v: Vec<&Target>| v.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(background_contexts(&all)), ["S"]);
    assert_eq!(ids(of_kind(&all, Kind::Background)), ["S"]);
    assert_eq!(ids(of_kind(&all, Kind::MainWindow)), ["A"]);
    assert_eq!(BACKGROUND_TITLE, "SharedJSContext");
}
