//! Keeps the buttons present: the desktop button in Steam's main windows and the Big Picture
//! button in Steam's background context.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use crate::devtools::DevTools;
use crate::targets::{Kind, of_kind};

/// How often to look again while Steam is running. Short, so a newly opened Steam window
/// (Steam starting, or leaving Big Picture) gets the button before its Downloads page shows.
/// Each look is one small local request.
pub const POLL_STEAM_UP: Duration = Duration::from_secs(1);
/// How often to look again while Steam is closed (so a freshly started Steam is noticed fast).
pub const POLL_STEAM_DOWN: Duration = Duration::from_secs(2);
/// How often to re-check a window that already has the button.
pub const RECHECK: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The button was put into window `id`.
    Injected(Kind, String),
    /// Window `id` doesn't offer the needed parts (Steam changed?).
    NoApi(Kind, String),
    /// Window `id` couldn't be reached or the script failed.
    Failed(Kind, String, String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tick {
    pub steam_up: bool,
    pub events: Vec<Event>,
}

impl Tick {
    /// How long to wait before the next tick.
    pub fn next_poll(&self) -> Duration {
        if self.steam_up {
            POLL_STEAM_UP
        } else {
            POLL_STEAM_DOWN
        }
    }
}

pub struct Injector {
    jobs: Vec<(Kind, String)>,
    recheck: Duration,
    checked: HashMap<String, Instant>,
}

impl Injector {
    /// `jobs`: which expression goes into which kind of window.
    pub fn new(jobs: Vec<(Kind, String)>, recheck: Duration) -> Self {
        Injector {
            jobs,
            recheck,
            checked: HashMap::new(),
        }
    }

    /// Windows currently remembered as checked (for tests and status).
    pub fn checked_windows(&self) -> usize {
        self.checked.len()
    }

    /// One pass: find Steam's main windows and add the button where needed.
    pub fn tick(&mut self, devtools: &impl DevTools, now: Instant) -> Tick {
        let targets = match devtools.list_targets() {
            Ok(t) => t,
            Err(_) => {
                self.checked.clear();
                return Tick {
                    steam_up: false,
                    events: Vec::new(),
                };
            }
        };
        let mut events = Vec::new();
        let mut live = HashSet::new();
        for (kind, expression) in &self.jobs {
            for target in of_kind(&targets, *kind) {
                live.insert(target.id.clone());
                if let Some(last) = self.checked.get(&target.id)
                    && now.duration_since(*last) < self.recheck
                {
                    continue;
                }
                let Some(ws_url) = target.ws_url.as_deref() else {
                    continue;
                };
                match devtools.evaluate(ws_url, expression) {
                    Ok(answer) => {
                        match answer.as_str() {
                            "injected" => events.push(Event::Injected(*kind, target.id.clone())),
                            "no-api" => events.push(Event::NoApi(*kind, target.id.clone())),
                            _ => {}
                        }
                        self.checked.insert(target.id.clone(), now);
                    }
                    Err(e) => {
                        events.push(Event::Failed(*kind, target.id.clone(), e.to_string()));
                    }
                }
            }
        }
        self.checked.retain(|id, _| live.contains(id));
        Tick {
            steam_up: true,
            events,
        }
    }
}

/// Human-readable log line for an event.
pub fn describe(event: &Event) -> String {
    match event {
        Event::Injected(Kind::MainWindow, id) => format!("button added to Steam window {id}"),
        Event::Injected(Kind::Background, id) => {
            format!("Big Picture button loaded into Steam's background context {id}")
        }
        Event::NoApi(Kind::MainWindow, id) => format!(
            "Steam window {id} has no download controls; a Steam update may have changed them"
        ),
        Event::NoApi(Kind::Background, id) => format!(
            "Steam's background context {id} lacks the parts for the Big Picture button; a Steam update may have changed them"
        ),
        Event::Failed(Kind::MainWindow, id, why) => {
            format!("could not update Steam window {id}: {why}")
        }
        Event::Failed(Kind::Background, id, why) => {
            format!("could not update Steam's background context {id}: {why}")
        }
    }
}

/// The service loop. `upkeep` runs each pass (see [`crate::upkeep`]); `keep_going` lets
/// tests stop the loop, the real service never stops.
pub fn run(
    devtools: &impl DevTools,
    injector: &mut Injector,
    mut upkeep: impl FnMut(Instant) -> Option<String>,
    mut sleep: impl FnMut(Duration),
    mut keep_going: impl FnMut() -> bool,
    mut log: impl FnMut(&str),
) {
    while keep_going() {
        let now = Instant::now();
        if let Some(line) = upkeep(now) {
            log(&line);
        }
        let tick = injector.tick(devtools, now);
        for event in &tick.events {
            log(&describe(event));
        }
        sleep(tick.next_poll());
    }
}
