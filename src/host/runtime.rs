//! Ciclo do rats-runtime sobre uma sessão do terminal hospedeiro.

use super::{events::poll, session::Session};
use rats_input::Event;
use rats_runtime::{Runtime, View};
use std::{io, time::Instant};

/// Executa a mesma aplicação Ratatui em um terminal interativo.
pub fn run<A: View<M>, M>(mut runtime: Runtime<A, M>) -> io::Result<()> {
    let mut session = Session::open()?;
    while !runtime.exiting() {
        runtime.advance(Instant::now());
        runtime.draw(session.terminal())?;
        if runtime.exiting() {
            break;
        }
        if let Some(event) = poll(runtime.wait_time())? {
            if matches!(event, Event::Resize { .. }) {
                runtime.invalidate();
            }
            runtime.dispatch(rats_runtime::Event::Input(event));
        }
    }
    session.close()
}
