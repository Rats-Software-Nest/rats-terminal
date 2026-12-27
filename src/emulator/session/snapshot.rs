//! Cópia do que a aplicação precisa para desenhar.

use std::{ops::Range, sync::Arc};

use crate::emulator::{
    RunningCommand,
    grid::{Cursor, Modes, Position, Row, TextRange},
};

/// Estado de uma sessão em um instante. Não muda depois de criado e não impede a
/// sessão de avançar.
#[derive(Clone, Debug)]
pub struct TerminalSnapshot {
    pub(super) rows: Vec<Row>,
    pub(super) columns: usize,
    pub(super) cursor: Option<Cursor>,
    pub(super) modes: Modes,
    pub(super) title: String,
    pub(super) history_len: usize,
    pub(super) scroll_offset: usize,
    pub(super) live_start: Option<usize>,
    pub(super) first_line: i64,
    pub(super) selection: Option<TextRange>,
    pub(super) running: Option<Arc<RunningCommand>>,
    pub(super) revision: u64,
}

impl TerminalSnapshot {
    /// Linhas visíveis, de cima para baixo, todas com [`Self::columns`] células.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub const fn columns(&self) -> usize {
        self.columns
    }

    /// Cursor, em relação às linhas visíveis. `None` se a visão está no histórico
    /// e não o alcança.
    pub const fn cursor(&self) -> Option<Cursor> {
        self.cursor
    }

    pub const fn modes(&self) -> &Modes {
        &self.modes
    }

    /// Último título que o programa definiu. O texto não é confiável.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Linhas acima da tela que a visão pode alcançar. Zero na tela alternativa.
    pub const fn history_len(&self) -> usize {
        self.history_len
    }

    /// Quantas linhas a visão está acima do fim. Zero é a tela atual.
    pub const fn scroll_offset(&self) -> usize {
        self.scroll_offset
    }

    /// Linha em que começa o prompt mais recente, contada do começo do histórico.
    ///
    /// Dali em diante está o que ainda não virou um [`Block`](super::super::Block):
    /// o prompt e o comando em execução, com a sua saída. A primeira linha visível
    /// é a `history_len() - scroll_offset()`. `None` se o shell não marca os
    /// comandos, se a captura está desligada ou na tela alternativa.
    pub const fn live_start(&self) -> Option<usize> {
        self.live_start
    }

    /// Posição de uma célula visível, para selecionar o texto a partir dela.
    pub const fn position(&self, row: usize, column: usize) -> Position {
        Position {
            line: self.first_line + row as i64,
            column,
        }
    }

    /// Texto selecionado, que pode ir além do que está visível.
    pub const fn selection(&self) -> Option<TextRange> {
        self.selection
    }

    /// Colunas que um trecho ocupa em uma linha visível, para destacá-lo. Vale
    /// para a seleção e para o que uma busca encontrou.
    pub fn columns_of(&self, range: &TextRange, row: usize) -> Range<usize> {
        range.columns(self.position(row, 0).line, self.columns)
    }

    /// Comando em execução, se o shell avisou que começou.
    pub fn running(&self) -> Option<&RunningCommand> {
        self.running.as_deref()
    }

    /// Cresce a cada mudança. Dois snapshots da mesma sessão com o mesmo número
    /// são iguais.
    pub const fn revision(&self) -> u64 {
        self.revision
    }
}
