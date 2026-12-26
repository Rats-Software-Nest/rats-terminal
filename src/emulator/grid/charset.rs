//! Conjuntos de caracteres que os programas ainda usam para desenhar linhas.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::emulator) enum Charset {
    #[default]
    Ascii,
    /// Caracteres de desenho do VT100.
    Drawing,
    /// ASCII com a libra no lugar do `#`.
    British,
}

/// De `_` a `~`, na ordem da tabela ASCII.
const DRAWING: [char; 32] = [
    ' ', '◆', '▒', '␉', '␌', '␍', '␊', '°', '±', '␤', '␋', '┘', '┐', '┌', '└', '┼', '⎺', '⎻', '─',
    '⎼', '⎽', '├', '┤', '┴', '┬', '│', '≤', '≥', 'π', '≠', '£', '·',
];

impl Charset {
    pub(super) fn map(self, character: char) -> char {
        match (self, character) {
            (Self::Drawing, '_'..='~') => DRAWING[character as usize - '_' as usize],
            (Self::British, '#') => '£',
            _ => character,
        }
    }
}
