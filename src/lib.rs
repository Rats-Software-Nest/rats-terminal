//! Terminal para o ecossistema rats, dividido em dois módulos independentes.
//!
//! - `host` (feature `host`, ativa por padrão) controla o terminal em que a
//!   aplicação roda, com restauração e eventos normalizados. Seus itens também
//!   estão disponíveis na raiz do crate.
//! - `emulator` (feature `emulator`) roda programas em sessões de terminal, com
//!   tela, histórico e entrada, sem desenhar nada.

#[cfg(feature = "emulator")]
pub mod emulator;
#[cfg(feature = "host")]
pub mod host;

#[cfg(feature = "host")]
pub use host::{Session, normalize, poll, run, truecolor};
