//! Posição de escrita e o que é salvo com ela.

use super::Style;

/// Posição do cursor, contada a partir de zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub row: usize,
    pub column: usize,
    /// Falso quando o programa pediu para escondê-lo.
    pub visible: bool,
}

/// Estado interno. Uma cópia dele é o que `ESC 7` salva.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pen {
    pub row: usize,
    pub column: usize,
    /// A última coluna foi escrita. O próximo caractere quebra a linha antes.
    pub wrap_pending: bool,
    /// Linhas contadas a partir da região de rolagem.
    pub origin: bool,
    pub style: Style,
}
