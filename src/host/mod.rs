//! Controle do terminal hospedeiro para aplicações Ratatui.
//!
//! Reúne sessão, restauração, capacidades, eventos e o ciclo do rats-runtime.
//! Os mesmos itens são reexportados na raiz do crate.

mod capabilities;
mod clipboard;
mod diagnostics;
mod events;
mod restoration;
mod runtime;
mod session;

pub use capabilities::truecolor;
pub use events::{normalize, poll};
pub use runtime::run;
pub use session::Session;
