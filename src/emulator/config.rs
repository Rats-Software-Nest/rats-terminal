//! Configuração operacional do emulador.

use std::num::NonZeroU16;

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
