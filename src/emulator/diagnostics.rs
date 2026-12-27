//! Targets dos diagnósticos do emulador.
//!
//! Os eventos nunca levam bytes do terminal, programa, argumentos, ambiente,
//! caminhos nem a mensagem dos erros. O catálogo está em `docs/reference/logs.md`.

#[cfg(target_os = "linux")]
use std::io;

pub(super) const SESSION: &str = "rats_terminal::emulator::session";
pub(super) const VT: &str = "rats_terminal::emulator::vt";
#[cfg(target_os = "linux")]
pub(super) const PTY: &str = "rats_terminal::emulator::pty";
#[cfg(target_os = "linux")]
pub(super) const PROCESS: &str = "rats_terminal::emulator::process";

/// Categoria do erro, sem a mensagem, que pode carregar dados privados.
#[cfg(target_os = "linux")]
pub(super) fn error_kind(error: &io::Error) -> tracing::field::DebugValue<io::ErrorKind> {
    tracing::field::debug(error.kind())
}
