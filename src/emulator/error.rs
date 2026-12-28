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
    /// Falha ao criar uma thread da sessão.
    Thread(io::Error),
    /// O programa não está lendo e a fila de entrada chegou ao limite. Nada foi
    /// enviado, e a operação pode ser repetida.
    InputFull,
    /// Ninguém mais pode ler a entrada.
    Closed,
}

impl fmt::Display for TerminalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Pty(_) => "falha no pseudoterminal",
            Self::Process(_) => "falha no processo do terminal",
            Self::ScreenTooLarge => "tela grande demais",
            Self::Thread(_) => "falha ao criar uma thread do terminal",
            Self::InputFull => "o programa do terminal não está lendo a entrada",
            Self::Closed => "terminal encerrado",
        })
    }
}

impl Error for TerminalError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Pty(err) | Self::Process(err) | Self::Thread(err) => Some(err),
            Self::ScreenTooLarge | Self::InputFull | Self::Closed => None,
        }
    }
}
