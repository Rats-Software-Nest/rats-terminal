use std::{
    io::{self, Stdout},
    time::Duration,
};

use ratatui::{Terminal, backend::CrosstermBackend};
use rats_runtime::{Runtime, View};
use rats_terminal::{Session, normalize, poll, run, truecolor};

#[test]
fn legacy_exports_keep_their_signatures_and_runtime_bounds() {
    let _: fn() -> io::Result<Session> = Session::open;
    let _: fn(&mut Session) -> &mut Terminal<CrosstermBackend<Stdout>> = Session::terminal;
    let _: fn(Session) -> io::Result<()> = Session::close;
    let _: fn() -> bool = truecolor;
    let _: fn(crossterm::event::Event) -> Option<rats_input::Event> = normalize;
    let _: fn(Duration) -> io::Result<Option<rats_input::Event>> = poll;

    // Compiles with only the original bound, including for borrowed or non-Send state.
    fn legacy_run<A: View<M>, M>() -> fn(Runtime<A, M>) -> io::Result<()> {
        run::<A, M>
    }
    let _ = legacy_run::<Consumer, ()>();
}

struct Consumer;

impl rats_core::Application for Consumer {
    type Event = rats_runtime::Event<()>;

    fn info(&self) -> rats_core::AppInfo {
        rats_core::AppInfo {
            id: "consumer",
            name: "Consumer",
            version: "0",
        }
    }

    fn update(&mut self, _: Self::Event) -> rats_core::Update {
        rats_core::Update::Idle
    }
}

impl View<()> for Consumer {
    fn draw(&self, _: &mut ratatui::Frame<'_>) {}
}

#[test]
fn root_exports_are_the_host_items() {
    // Só compila se os caminhos da raiz e de `host` nomearem o mesmo tipo.
    fn same(session: rats_terminal::host::Session) -> Session {
        session
    }
    let _ = same;
    let _: fn() -> bool = rats_terminal::host::truecolor;
    let _: fn(crossterm::event::Event) -> Option<rats_input::Event> =
        rats_terminal::host::normalize;
    let _: fn(Duration) -> io::Result<Option<rats_input::Event>> = rats_terminal::host::poll;
    let _: fn(Runtime<Consumer, ()>) -> io::Result<()> = rats_terminal::host::run;
}
