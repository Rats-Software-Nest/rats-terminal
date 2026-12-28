//! Trava justa. A do sistema permite que uma thread que trava e destrava sem
//! parar, como a leitura de uma saída volumosa, deixe as outras esperando.

use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Debug)]
pub(super) struct FairMutex<T> {
    /// Quem espera pelo valor segura a vez, e o próximo espera por ela.
    turn: Mutex<()>,
    value: Mutex<T>,
}

impl<T> FairMutex<T> {
    pub const fn new(value: T) -> Self {
        Self {
            turn: Mutex::new(()),
            value: Mutex::new(value),
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, T> {
        let _turn = lock(&self.turn);
        lock(&self.value)
    }
}

/// Trava mesmo depois de um pânico em outra thread. Os estados protegidos nesta
/// biblioteca são válidos entre quaisquer duas operações.
pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
