//! Núcleo de emulação de terminal, em desenvolvimento.
//!
//! [`TerminalSession`] é o ponto de entrada: roda um programa, mantém a tela e o
//! histórico, avisa sobre mudanças e recebe a entrada do usuário. O módulo
//! [`session`] tem um exemplo.
//!
//! As partes também podem ser usadas sozinhas: [`pty`] abre o pseudoterminal,
//! [`process`] inicia, acompanha e encerra o programa, [`vt`] interpreta os bytes
//! que ele escreve, [`grid`] guarda a tela resultante, e [`input`] traduz o que o
//! usuário digita.
//!
//! Quando o shell marca os comandos com OSC 133, a sessão também guarda cada um
//! deles como um [`Block`], sem tirar nada da tela. O módulo [`shell`] faz o Zsh
//! enviar essas marcas.
//!
//! O núcleo não depende do módulo `host`, do Ratatui, do Crossterm nem do
//! rats-runtime, e não desenha nada. `pty`, `process` e
//! [`TerminalSession::spawn`] existem só no Linux.

mod archive;
mod block;
mod config;
mod diagnostics;
mod error;
mod event;
pub mod grid;
pub mod input;
#[cfg(target_os = "linux")]
pub mod process;
#[cfg(target_os = "linux")]
pub mod pty;
pub mod session;
pub mod shell;
pub mod vt;

pub use archive::{BlockArchive, Retention};
pub use block::{Block, RunningCommand};
pub use config::{TerminalConfig, TerminalSize};
pub use error::TerminalError;
pub use event::TerminalEvent;
pub use session::{TerminalSession, TerminalSnapshot};
