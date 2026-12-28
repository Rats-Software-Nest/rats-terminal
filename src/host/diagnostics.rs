//! Targets e identificadores dos diagnósticos do host.
//!
//! Os eventos nunca levam conteúdo do terminal: nem teclas, nem texto colado,
//! nem a mensagem dos erros. O catálogo está em `docs/reference/logs.md`.

use std::{
    io,
    sync::atomic::{AtomicU64, Ordering},
};

pub(super) const HOST: &str = "rats_terminal::host";
pub(super) const SESSION: &str = "rats_terminal::host::session";
pub(super) const RESTORATION: &str = "rats_terminal::host::restoration";

/// Identifica cada tentativa de abertura dentro do processo.
pub(super) fn next_session_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Categoria do erro, sem a mensagem, que pode carregar dados privados.
pub(super) fn error_kind(error: &io::Error) -> tracing::field::DebugValue<io::ErrorKind> {
    tracing::field::debug(error.kind())
}
