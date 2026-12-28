//! Bytes a caminho do programa: a entrada do usuário e as respostas do terminal,
//! na ordem em que surgiram.

use std::sync::{Condvar, Mutex, PoisonError};

use super::lock::lock;
use crate::emulator::TerminalError;

#[derive(Debug, Default)]
pub(super) struct InputQueue {
    state: Mutex<State>,
    ready: Condvar,
}

#[derive(Debug, Default)]
struct State {
    bytes: Vec<u8>,
    closed: bool,
}

impl InputQueue {
    /// Acrescenta sem esperar. Falha se já houver `limit` bytes na fila, então
    /// uma colagem grande cabe inteira ou não entra.
    pub fn push(&self, bytes: &[u8], limit: usize) -> Result<(), TerminalError> {
        let mut state = lock(&self.state);
        if state.closed {
            return Err(TerminalError::Closed);
        }
        if state.bytes.len() >= limit {
            return Err(TerminalError::InputFull);
        }
        state.bytes.extend_from_slice(bytes);
        drop(state);
        self.ready.notify_all();
        Ok(())
    }

    /// Espera por bytes e leva todos. `None` depois de fechada.
    pub fn wait(&self) -> Option<Vec<u8>> {
        let state = lock(&self.state);
        let mut state = self
            .ready
            .wait_while(state, |state| state.bytes.is_empty() && !state.closed)
            .unwrap_or_else(PoisonError::into_inner);
        (!state.closed).then(|| std::mem::take(&mut state.bytes))
    }

    pub fn take(&self) -> Vec<u8> {
        std::mem::take(&mut lock(&self.state).bytes)
    }

    /// Recusa novos bytes e descarta os que ninguém mais vai ler.
    pub fn close(&self) {
        *lock(&self.state) = State {
            bytes: Vec::new(),
            closed: true,
        };
        self.ready.notify_all();
    }
}
