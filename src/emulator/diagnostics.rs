//! Targets dos diagnósticos do emulador.
//!
//! Os eventos nunca levam bytes do terminal, programa, argumentos, ambiente,
//! caminhos nem a mensagem dos erros. O catálogo está em `docs/reference/logs.md`.

use std::io;

pub(super) const PTY: &str = "rats_terminal::emulator::pty";
pub(super) const PROCESS: &str = "rats_terminal::emulator::process";

/// Categoria do erro, sem a mensagem, que pode carregar dados privados.
pub(super) fn error_kind(error: &io::Error) -> tracing::field::DebugValue<io::ErrorKind> {
    tracing::field::debug(error.kind())
}
