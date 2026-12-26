//! Modos que o programa liga e que a aplicação precisa conhecer.

/// Movimentos do mouse que o programa quer receber.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MouseTracking {
    #[default]
    Off,
    /// Botões e roda.
    Buttons,
    /// Também o movimento com um botão pressionado.
    Drag,
    /// Também o movimento sem botão.
    Motion,
}

/// Estado dos modos. [`input::encode`](crate::emulator::input::encode) o usa
/// para traduzir a entrada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Modes {
    /// A tela alternativa está em uso.
    pub alternate_screen: bool,
    /// Texto e fundo padrão trocados na tela inteira.
    pub reverse_video: bool,
    /// As setas usam o prefixo SS3.
    pub application_cursor: bool,
    /// Enter envia também uma mudança de linha.
    pub newline: bool,
    pub bracketed_paste: bool,
    /// O programa quer saber quando a janela ganha ou perde o foco.
    pub focus: bool,
    pub mouse: MouseTracking,
    /// O mouse usa o formato SGR, sem limite de coordenadas.
    pub mouse_sgr: bool,
    /// Na tela alternativa, a roda vira setas se o programa não usa o mouse.
    pub alternate_scroll: bool,
}

impl Default for Modes {
    fn default() -> Self {
        Self {
            alternate_screen: false,
            reverse_video: false,
            application_cursor: false,
            newline: false,
            bracketed_paste: false,
            focus: false,
            mouse: MouseTracking::Off,
            mouse_sgr: false,
            alternate_scroll: true,
        }
    }
}
