//! Sessão Crossterm com restauração e eventos normalizados.
//!
//! O módulo [`host`] controla o terminal em que a aplicação roda. Seus itens
//! também estão disponíveis na raiz do crate.

pub mod host;

pub use host::{Session, normalize, poll, run, truecolor};
