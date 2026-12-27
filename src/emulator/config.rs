//! Configuração operacional do emulador.

use std::num::NonZeroU16;

/// Opções de uma sessão.
///
/// ```
/// use rats_terminal::emulator::{TerminalConfig, TerminalSize};
///
/// let mut config = TerminalConfig::new(TerminalSize::new(80, 24).unwrap());
/// config.history_lines = 50_000;
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TerminalConfig {
    /// Tamanho inicial.
    pub size: TerminalSize,
    /// Linhas guardadas depois de saírem da tela. Zero desliga o histórico. A
    /// memória também tem limite, em
    /// [`Screen::HISTORY_CELL_LIMIT`](super::grid::Screen::HISTORY_CELL_LIMIT).
    pub history_lines: usize,
    /// Guardar cada comando concluído como um [`Block`](super::Block), quando o
    /// shell marca onde eles começam e terminam. Desligado, as marcas são
    /// ignoradas.
    pub capture_blocks: bool,
}

impl TerminalConfig {
    /// Opções padrão, com 10 mil linhas de histórico e captura de blocos.
    pub const fn new(size: TerminalSize) -> Self {
        Self {
            size,
            history_lines: 10_000,
            capture_blocks: true,
        }
    }
}

/// Dimensões do terminal emulado.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TerminalSize {
    pub columns: NonZeroU16,
    pub rows: NonZeroU16,
    /// Largura total em pixels. Zero quando não se conhece.
    pub pixel_width: u16,
    /// Altura total em pixels. Zero quando não se conhece.
    pub pixel_height: u16,
}

impl TerminalSize {
    /// Tamanho em células, sem informação de pixels. `None` se um lado for zero.
    pub fn new(columns: u16, rows: u16) -> Option<Self> {
        Some(Self {
            columns: NonZeroU16::new(columns)?,
            rows: NonZeroU16::new(rows)?,
            pixel_width: 0,
            pixel_height: 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_sizes() {
        assert!(TerminalSize::new(80, 24).is_some());
        assert_eq!(TerminalSize::new(0, 24), None);
        assert_eq!(TerminalSize::new(80, 0), None);
    }
}
