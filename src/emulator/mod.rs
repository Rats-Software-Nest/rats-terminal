//! Núcleo de emulação de terminal, em desenvolvimento.
//!
//! Hoje oferece quatro partes: [`pty`] abre o pseudoterminal, [`process`]
//! inicia, acompanha e encerra o programa, [`vt`] interpreta os bytes que ele
//! escreve, e [`grid`] guarda a tela resultante. Histórico e sessões entram em
//! submódulos próprios, cada um no marco que o implementa. Até as sessões
//! existirem, esta API pode mudar.
//!
//! O núcleo não depende do módulo `host`, do Ratatui, do Crossterm nem do
//! rats-runtime, e não desenha nada. `pty` e `process` existem só no Linux.

mod config;
mod diagnostics;
mod error;
pub mod grid;
#[cfg(target_os = "linux")]
pub mod process;
#[cfg(target_os = "linux")]
pub mod pty;
pub mod vt;

pub use config::TerminalSize;
pub use error::TerminalError;
