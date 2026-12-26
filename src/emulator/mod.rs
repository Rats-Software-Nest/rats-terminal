//! Núcleo de emulação de terminal, em desenvolvimento.
//!
//! Hoje oferece o transporte entre a aplicação e um programa: [`pty`] abre o
//! pseudoterminal e [`process`] inicia, acompanha e encerra o programa. Parser,
//! grade, histórico e sessões entram em submódulos próprios, cada um no marco
//! que o implementa. Até as sessões existirem, esta API pode mudar.
//!
//! O núcleo não depende do módulo `host`, do Ratatui, do Crossterm nem do
//! rats-runtime, e não desenha nada. `pty` e `process` existem só no Linux.

mod config;
#[cfg(target_os = "linux")]
mod diagnostics;
mod error;
#[cfg(target_os = "linux")]
pub mod process;
#[cfg(target_os = "linux")]
pub mod pty;

pub use config::TerminalSize;
pub use error::TerminalError;
