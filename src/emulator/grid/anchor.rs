//! Pontos do texto que a tela acompanha enquanto ele rola e é redistribuído.

/// O que cada ponto marca.
#[derive(Clone, Copy, Debug)]
pub(in crate::emulator) enum Place {
    /// Começo do prompt mais recente.
    Prompt,
    /// Começo da saída do comando em execução.
    Output,
    /// Onde a seleção começou.
    SelectionOrigin,
    /// Até onde ela foi levada.
    SelectionHead,
}

/// Uma posição que continua válida quando a linha passa da tela para o
/// histórico.
///
/// As linhas são contadas desde a primeira que entrou no histórico. A linha `n`
/// da tela é a de número `recebidas + n`, então rolar não muda a contagem. Um
/// número menor que o da linha mais antiga aponta para texto que já foi
/// descartado. Ele pode ser negativo, porque uma largura menor cria linhas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Anchor {
    pub line: i64,
    pub column: usize,
}

/// Um ponto por [`Place`]. Os da seleção vêm por último e valem também na tela
/// alternativa.
pub(super) type Anchors = [Option<Anchor>; 4];
