//! Notificações pendentes. Cada tipo ocupa um lugar só, então a memória tem
//! limite e quem produz nunca espera pela aplicação.

use std::{
    process::ExitStatus,
    sync::{
        Condvar, Mutex, MutexGuard, PoisonError,
        mpsc::{RecvTimeoutError, TryRecvError},
    },
    time::{Duration, Instant},
};

use super::lock::lock;
use crate::emulator::{TerminalError, TerminalEvent};

#[derive(Debug, Default)]
pub(super) struct Signals {
    state: Mutex<State>,
    ready: Condvar,
}

#[derive(Debug, Default)]
struct State {
    changed: bool,
    title: Option<String>,
    bell: bool,
    blocks: bool,
    failed: Option<TerminalError>,
    exited: Option<ExitStatus>,
    /// A saída do programa chegou ao fim.
    output_ended: bool,
    /// Há um programa cujo fim ainda não foi avisado.
    running: bool,
    closed: bool,
}

impl State {
    fn next(&mut self) -> Option<TerminalEvent> {
        if let Some(title) = self.title.take() {
            Some(TerminalEvent::Title(title))
        } else if std::mem::take(&mut self.bell) {
            Some(TerminalEvent::Bell)
        } else if std::mem::take(&mut self.blocks) {
            Some(TerminalEvent::Blocks)
        } else if std::mem::take(&mut self.changed) {
            Some(TerminalEvent::Changed)
        } else if let Some(err) = self.failed.take() {
            Some(TerminalEvent::Failed(err))
        } else {
            self.exited.take().map(TerminalEvent::Exited)
        }
    }

    const fn ended(&self) -> bool {
        self.closed || (self.output_ended && !self.running)
    }
}

impl Signals {
    fn update(&self, change: impl FnOnce(&mut State)) {
        change(&mut lock(&self.state));
        self.ready.notify_all();
    }

    pub fn changed(&self, title: Option<String>, bell: bool) {
        self.update(|state| {
            state.changed = true;
            state.bell |= bell;
            if title.is_some() {
                state.title = title;
            }
        });
    }

    pub fn blocks_changed(&self) {
        self.update(|state| state.blocks = true);
    }

    pub fn output_ended(&self) {
        self.update(|state| state.output_ended = true);
    }

    pub fn close(&self) {
        self.update(|state| state.closed = true);
    }

    pub fn try_next(&self) -> Result<TerminalEvent, TryRecvError> {
        Self::take(&mut lock(&self.state))
    }

    fn take(state: &mut State) -> Result<TerminalEvent, TryRecvError> {
        match state.next() {
            Some(event) => Ok(event),
            None if state.ended() => Err(TryRecvError::Disconnected),
            None => Err(TryRecvError::Empty),
        }
    }

    /// Espera um evento até o prazo, ou sem limite.
    pub fn next(&self, timeout: Option<Duration>) -> Result<TerminalEvent, RecvTimeoutError> {
        // Um prazo que não cabe no relógio equivale a esperar sem limite.
        let deadline = timeout.and_then(|timeout| Instant::now().checked_add(timeout));
        let mut state = lock(&self.state);
        loop {
            match Self::take(&mut state) {
                Ok(event) => return Ok(event),
                Err(TryRecvError::Disconnected) => return Err(RecvTimeoutError::Disconnected),
                Err(TryRecvError::Empty) => {}
            }
            state = match deadline {
                None => self
                    .ready
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner),
                Some(deadline) => self.wait_until(state, deadline)?,
            };
        }
    }

    fn wait_until<'a>(
        &self,
        state: MutexGuard<'a, State>,
        deadline: Instant,
    ) -> Result<MutexGuard<'a, State>, RecvTimeoutError> {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(RecvTimeoutError::Timeout);
        }
        let result = self.ready.wait_timeout(state, left);
        Ok(result.unwrap_or_else(PoisonError::into_inner).0)
    }
}

/// Avisos sobre o programa.
#[cfg(target_os = "linux")]
impl Signals {
    /// Só a primeira falha é avisada: as outras são consequência dela.
    pub fn failed(&self, err: TerminalError) {
        self.update(|state| {
            state.failed.get_or_insert(err);
        });
    }

    pub fn started(&self) {
        self.update(|state| state.running = true);
    }

    /// `None` se não foi possível saber o resultado.
    pub fn exited(&self, status: Option<ExitStatus>) {
        self.update(|state| {
            state.running = false;
            state.exited = status;
        });
    }

    /// Espera a saída terminar, até o prazo ou o fechamento da sessão.
    pub fn wait_output(&self, timeout: Duration) {
        let state = lock(&self.state);
        let waiting = |state: &mut State| !state.output_ended && !state.closed;
        drop(self.ready.wait_timeout_while(state, timeout, waiting));
    }
}
