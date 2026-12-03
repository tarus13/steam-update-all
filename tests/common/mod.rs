//! Fakes shared by the Rust tests. Nothing here touches the real Steam client.
#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io;

use steam_update_all::autostart::Runner;
use steam_update_all::devtools::{DevTools, Error};
use steam_update_all::targets::Target;

pub fn window(id: &str, title: &str) -> Target {
    Target {
        id: id.to_owned(),
        title: title.to_owned(),
        kind: "page".to_owned(),
        ws_url: Some(format!("ws://127.0.0.1:8080/devtools/page/{id}")),
    }
}

/// A scripted Steam debug port.
pub struct FakeSteam {
    pub targets: RefCell<Result<Vec<Target>, Error>>,
    /// Answers for successive evaluate calls; when empty, answers "injected".
    pub answers: RefCell<VecDeque<Result<String, Error>>>,
    pub evaluated: RefCell<Vec<(String, String)>>,
}

impl FakeSteam {
    fn new(targets: Result<Vec<Target>, Error>) -> Self {
        FakeSteam {
            targets: RefCell::new(targets),
            answers: RefCell::default(),
            evaluated: RefCell::default(),
        }
    }

    pub fn with_targets(targets: Vec<Target>) -> Self {
        Self::new(Ok(targets))
    }

    pub fn down() -> Self {
        Self::new(Err(Error::Unreachable("closed".into())))
    }

    pub fn answer(&self, a: Result<&str, Error>) {
        self.answers.borrow_mut().push_back(a.map(str::to_owned));
    }

    pub fn eval_count(&self) -> usize {
        self.evaluated.borrow().len()
    }
}

impl DevTools for FakeSteam {
    fn list_targets(&self) -> Result<Vec<Target>, Error> {
        self.targets.borrow().clone()
    }

    fn evaluate(&self, ws_url: &str, expression: &str) -> Result<String, Error> {
        self.evaluated
            .borrow_mut()
            .push((ws_url.to_owned(), expression.to_owned()));
        self.answers
            .borrow_mut()
            .pop_front()
            .unwrap_or_else(|| Ok("injected".to_owned()))
    }
}

/// Records commands instead of running them; can be told to fail some.
#[derive(Default)]
pub struct FakeRunner {
    pub calls: Vec<String>,
    pub fail_on: Vec<String>,
}

impl Runner for FakeRunner {
    fn run(&mut self, program: &str, args: &[&str]) -> io::Result<()> {
        let line = format!("{program} {}", args.join(" "));
        self.calls.push(line.clone());
        if self.fail_on.iter().any(|f| line.contains(f.as_str())) {
            Err(io::Error::other(format!("{line} failed")))
        } else {
            Ok(())
        }
    }
}
