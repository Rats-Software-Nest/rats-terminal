//! Unidade da grade.

use super::Style;

/// Quantas marcas de largura zero uma célula guarda. As seguintes são ignoradas,
/// para que um programa não aumente a memória sem ocupar espaço na tela.
const COMBINING_LIMIT: usize = 16;

/// Espaço que o caractere de uma célula ocupa.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CellWidth {
    #[default]
    Narrow,
    /// O caractere ocupa esta célula e a seguinte, que é [`CellWidth::Spacer`].
    Wide,
    /// Segunda metade de um caractere largo. Não tem conteúdo próprio.
    Spacer,
}

/// Uma posição da grade. Vazia, contém um espaço.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    character: char,
    combining: Option<Box<str>>,
    width: CellWidth,
    style: Style,
}

impl Default for Cell {
    fn default() -> Self {
        Self::blank(Style::default())
    }
}

impl Cell {
    pub(super) const fn new(character: char, width: CellWidth, style: Style) -> Self {
        Self {
            character,
            combining: None,
            width,
            style,
        }
    }

    pub(super) const fn blank(style: Style) -> Self {
        Self::new(' ', CellWidth::Narrow, style)
    }

    pub const fn character(&self) -> char {
        self.character
    }

    /// Caracteres de largura zero aplicados sobre [`Self::character`], como
    /// acentos separados e seletores de variação.
    pub fn combining(&self) -> &str {
        self.combining.as_deref().unwrap_or_default()
    }

    pub const fn width(&self) -> CellWidth {
        self.width
    }

    pub const fn style(&self) -> &Style {
        &self.style
    }

    /// Sem texto. Pode ter estilo.
    pub(super) fn is_blank(&self) -> bool {
        self.character == ' ' && self.combining.is_none() && self.width == CellWidth::Narrow
    }

    /// Acrescenta o texto da célula.
    pub(super) fn push_to(&self, text: &mut String) {
        if self.width != CellWidth::Spacer {
            text.push(self.character);
            text.push_str(self.combining());
        }
    }

    pub(super) fn combine(&mut self, mark: char) {
        let marks = self.combining();
        if marks.chars().count() < COMBINING_LIMIT {
            self.combining = Some(format!("{marks}{mark}").into());
        }
    }

    /// Tira o conteúdo e mantém o estilo.
    pub(super) fn clear(&mut self) {
        *self = Self::blank(self.style);
    }
}
