//! Erros tipados do emulador.

use std::{error::Error, fmt, io};

/// Falha do emulador, com a causa original em [`Error::source`].
#[derive(Debug)]
#[non_exhaustive]
pub enum TerminalError {
    /// Falha ao abrir ou configurar o pseudoterminal.
    Pty(io::Error),
    /// Falha ao iniciar, acompanhar ou encerrar o programa.
    Process(io::Error),
    /// O tamanho pedido passa de [`Screen::CELL_LIMIT`](super::grid::Screen::CELL_LIMIT).
    ScreenTooLarge,
}

impl fmt::Display for TerminalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Pty(_) => "falha no pseudoterminal",
            Self::Process(_) => "falha no processo do terminal",
            Self::ScreenTooLarge => "tela grande demais",
        })
    }
}

impl Error for TerminalError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Pty(err) | Self::Process(err) => Some(err),
            Self::ScreenTooLarge => None,
        }
    }
}
