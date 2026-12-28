//! Posição de escrita e o que é salvo com ela.

use super::{Style, charset::Charset};

/// Desenho do cursor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CursorShape {
    /// O preferido pela aplicação. O programa não escolheu.
    #[default]
    Default,
    Block,
    Underline,
    Bar,
}

/// Posição do cursor, contada a partir de zero, e aparência.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub row: usize,
    pub column: usize,
    /// Falso quando o programa pediu para escondê-lo.
    pub visible: bool,
    pub shape: CursorShape,
    /// `None` quando o programa não escolheu.
    pub blinking: Option<bool>,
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
    /// Conjuntos G0 e G1.
    pub charsets: [Charset; 2],
    /// Qual dos dois está em uso.
    pub shift: usize,
}
