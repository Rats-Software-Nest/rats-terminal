//! Cores e atributos de uma célula.

/// Cor pedida pelo programa. Os valores concretos cabem ao tema da aplicação.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Color {
    /// Cor padrão do texto ou do fundo.
    #[default]
    Default,
    /// Cor da paleta. De 0 a 15 são as cores básicas e suas versões claras.
    Indexed(u8),
    Rgb(u8, u8, u8),
}

/// Forma do sublinhado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Underline {
    #[default]
    None,
    Single,
    Double,
    Curly,
    Dotted,
    Dashed,
}

/// Aparência de uma célula, como o programa a pediu. Inversão, texto oculto e
/// texto esmaecido não alteram as cores daqui: quem desenha os aplica.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Style {
    pub foreground: Color,
    pub background: Color,
    /// Com [`Color::Default`], o sublinhado usa a cor do texto.
    pub underline_color: Color,
    pub underline: Underline,
    pub bold: bool,
    pub faint: bool,
    pub italic: bool,
    pub blink: bool,
    pub inverse: bool,
    pub hidden: bool,
    pub strikethrough: bool,
    pub overline: bool,
}

impl Style {
    /// Estilo das células apagadas: só o fundo atual é mantido, como no xterm.
    pub(super) fn erased(self) -> Self {
        Self {
            background: self.background,
            ..Self::default()
        }
    }
}
