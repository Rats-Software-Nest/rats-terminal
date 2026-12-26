//! Cópia do que a aplicação precisa para desenhar.

use crate::emulator::grid::{Cursor, Modes, Row};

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

    /// Cresce a cada mudança. Dois snapshots da mesma sessão com o mesmo número
    /// são iguais.
    pub const fn revision(&self) -> u64 {
        self.revision
    }
}
