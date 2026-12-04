mod common;

use std::cell::Cell;
use std::time::{Duration, Instant};

use common::{FakeSteam, window};
use steam_update_all::devtools::Error;
use steam_update_all::injector::*;
use steam_update_all::targets::Kind;

fn injector() -> Injector {
    Injector::new(vec![(Kind::MainWindow, "EXPR".into())], RECHECK)
}

#[test]
fn intervals() {
    assert_eq!(POLL_STEAM_UP, Duration::from_secs(5));
    assert_eq!(POLL_STEAM_DOWN, Duration::from_secs(15));
    assert_eq!(RECHECK, Duration::from_secs(60));
    let up = Tick {
        steam_up: true,
        events: vec![],
    };
    let down = Tick {
        steam_up: false,
        events: vec![],
    };
    assert_eq!(up.next_poll(), POLL_STEAM_UP);
    assert_eq!(down.next_poll(), POLL_STEAM_DOWN);
}

#[test]
fn steam_closed_means_nothing_to_do() {
    let steam = FakeSteam::down();
    let tick = injector().tick(&steam, Instant::now());
    assert_eq!(
        tick,
        Tick {
            steam_up: false,
            events: vec![]
        }
    );
    assert_eq!(steam.eval_count(), 0);
}

#[test]
fn injects_into_each_main_window_only() {
    let steam = FakeSteam::with_targets(vec![
        window("A", "Steam"),
        window("B", "SharedJSContext"),
        window("C", "Steam"),
    ]);
    let mut inj = injector();
    let tick = inj.tick(&steam, Instant::now());
    assert!(tick.steam_up);
    assert_eq!(
        tick.events,
        vec![
            Event::Injected(Kind::MainWindow, "A".into()),
            Event::Injected(Kind::MainWindow, "C".into())
        ]
    );
    let evaluated = steam.evaluated.borrow();
    assert_eq!(
        evaluated[0],
        ("ws://127.0.0.1:8080/devtools/page/A".into(), "EXPR".into())
    );
    assert_eq!(evaluated.len(), 2);
    assert_eq!(inj.checked_windows(), 2);
}

#[test]
fn rechecks_only_after_the_interval() {
    let steam = FakeSteam::with_targets(vec![window("A", "Steam")]);
    let mut inj = injector();
    let t0 = Instant::now();
    inj.tick(&steam, t0);
    steam.answer(Ok("already"));
    let tick = inj.tick(&steam, t0 + RECHECK - Duration::from_millis(1));
    assert_eq!(steam.eval_count(), 1);
    assert!(tick.events.is_empty());
    let tick = inj.tick(&steam, t0 + RECHECK);
    assert_eq!(steam.eval_count(), 2);
    assert!(tick.events.is_empty(), "'already' is not news");
}

#[test]
fn reports_missing_download_controls_and_waits_before_retrying() {
    let steam = FakeSteam::with_targets(vec![window("A", "Steam")]);
    steam.answer(Ok("no-api"));
    let mut inj = injector();
    let t0 = Instant::now();
    assert_eq!(
        inj.tick(&steam, t0).events,
        vec![Event::NoApi(Kind::MainWindow, "A".into())]
    );
    inj.tick(&steam, t0 + Duration::from_secs(5));
    assert_eq!(steam.eval_count(), 1);
}

#[test]
fn failures_are_reported_and_retried_next_tick() {
    let steam = FakeSteam::with_targets(vec![window("A", "Steam")]);
    steam.answer(Err(Error::Unreachable("reset".into())));
    let mut inj = injector();
    let t0 = Instant::now();
    let tick = inj.tick(&steam, t0);
    assert!(
        matches!(&tick.events[..], [Event::Failed(Kind::MainWindow, id, why)] if id == "A" && why.contains("reset"))
    );
    assert_eq!(inj.checked_windows(), 0);
    inj.tick(&steam, t0 + Duration::from_secs(5));
    assert_eq!(steam.eval_count(), 2);
}

#[test]
fn forgets_closed_windows_and_everything_when_steam_quits() {
    let steam = FakeSteam::with_targets(vec![window("A", "Steam"), window("B", "Steam")]);
    let mut inj = injector();
    let t0 = Instant::now();
    inj.tick(&steam, t0);
    assert_eq!(inj.checked_windows(), 2);
    *steam.targets.borrow_mut() = Ok(vec![window("B", "Steam")]);
    inj.tick(&steam, t0 + Duration::from_secs(5));
    assert_eq!(inj.checked_windows(), 1);
    *steam.targets.borrow_mut() = Err(Error::Unreachable("quit".into()));
    inj.tick(&steam, t0 + Duration::from_secs(10));
    assert_eq!(inj.checked_windows(), 0);
    *steam.targets.borrow_mut() = Ok(vec![window("B", "Steam")]);
    let tick = inj.tick(&steam, t0 + Duration::from_secs(15));
    assert_eq!(
        tick.events,
        vec![Event::Injected(Kind::MainWindow, "B".into())]
    );
}

#[test]
fn describes_events_for_the_log() {
    assert_eq!(
        describe(&Event::Injected(Kind::MainWindow, "A".into())),
        "button added to Steam window A"
    );
    assert!(
        describe(&Event::NoApi(Kind::MainWindow, "A".into()))
            .contains("Steam window A has no download controls")
    );
    assert_eq!(
        describe(&Event::Failed(Kind::MainWindow, "A".into(), "why".into())),
        "could not update Steam window A: why"
    );
    assert_eq!(
        describe(&Event::Injected(Kind::Background, "S".into())),
        "Big Picture button loaded into Steam's background context S"
    );
    assert!(
        describe(&Event::NoApi(Kind::Background, "S".into()))
            .starts_with("Steam's background context S lacks the parts for the Big Picture button")
    );
    assert_eq!(
        describe(&Event::Failed(Kind::Background, "S".into(), "why".into())),
        "could not update Steam's background context S: why"
    );
}

#[test]
fn run_loop_logs_events_and_paces_itself() {
    let steam = FakeSteam::with_targets(vec![window("A", "Steam")]);
    let mut inj = injector();
    let mut sleeps = Vec::new();
    let mut lines = Vec::new();
    let turns = Cell::new(0);
    let mut upkeep_calls = 0;
    run(
        &steam,
        &mut inj,
        |_| {
            upkeep_calls += 1;
            (upkeep_calls == 2).then(|| "flag restored".to_owned())
        },
        |d| sleeps.push(d),
        || {
            turns.set(turns.get() + 1);
            turns.get() <= 2
        },
        |l| lines.push(l.to_owned()),
    );
    assert_eq!(sleeps, vec![POLL_STEAM_UP, POLL_STEAM_UP]);
    assert_eq!(
        lines,
        vec![
            "button added to Steam window A".to_owned(),
            "flag restored".to_owned()
        ]
    );
    assert_eq!(upkeep_calls, 2);
    assert_eq!(steam.eval_count(), 1);
}

#[test]
fn run_loop_waits_longer_while_steam_is_closed() {
    let steam = FakeSteam::down();
    let mut inj = injector();
    let mut sleeps = Vec::new();
    let mut first = true;
    run(
        &steam,
        &mut inj,
        |_| None,
        |d| sleeps.push(d),
        || std::mem::replace(&mut first, false),
        |_| panic!("nothing to log"),
    );
    assert_eq!(sleeps, vec![POLL_STEAM_DOWN]);
}

#[test]
fn each_kind_of_window_gets_its_own_script() {
    let steam = FakeSteam::with_targets(vec![
        window("A", "Steam"),
        window("S", "SharedJSContext"),
        window("X", "Something else"),
    ]);
    let mut inj = Injector::new(
        vec![
            (Kind::MainWindow, "DESKTOP".into()),
            (Kind::Background, "BIGPICTURE".into()),
        ],
        RECHECK,
    );
    let tick = inj.tick(&steam, Instant::now());
    assert_eq!(
        tick.events,
        vec![
            Event::Injected(Kind::MainWindow, "A".into()),
            Event::Injected(Kind::Background, "S".into())
        ]
    );
    let evaluated = steam.evaluated.borrow();
    assert_eq!(evaluated.len(), 2);
    assert!(evaluated[0].0.ends_with("/A") && evaluated[0].1 == "DESKTOP");
    assert!(evaluated[1].0.ends_with("/S") && evaluated[1].1 == "BIGPICTURE");
    assert_eq!(inj.checked_windows(), 2);
}

#[test]
fn background_problems_are_reported_as_such() {
    let steam = FakeSteam::with_targets(vec![window("S", "SharedJSContext")]);
    steam.answer(Ok("no-api"));
    let mut inj = Injector::new(vec![(Kind::Background, "B".into())], RECHECK);
    assert_eq!(
        inj.tick(&steam, Instant::now()).events,
        vec![Event::NoApi(Kind::Background, "S".into())]
    );
    steam.answer(Err(steam_update_all::devtools::Error::Unreachable(
        "x".into(),
    )));
    let tick = inj.tick(&steam, Instant::now() + RECHECK);
    assert!(matches!(&tick.events[..], [Event::Failed(Kind::Background, id, _)] if id == "S"));
}
