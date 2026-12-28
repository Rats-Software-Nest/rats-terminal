//! Linhas que saíram pelo começo da tela principal.

use std::collections::{VecDeque, vec_deque};

use super::Row;

/// Histórico limitado em linhas e em células. As mais antigas saem primeiro.
#[derive(Clone, Debug)]
pub(super) struct Scrollback {
    rows: VecDeque<Row>,
    cells: usize,
    line_limit: usize,
    /// Quantas linhas já entraram, inclusive as que saíram.
    received: u64,
}

impl Scrollback {
    /// Máximo de células guardadas, para que linhas muito largas não aumentem a
    /// memória. Espaços sem estilo no fim das linhas não são guardados.
    pub const CELL_LIMIT: usize = 2_000_000;

    pub fn new(line_limit: usize) -> Self {
        Self {
            rows: VecDeque::new(),
            cells: 0,
            line_limit,
            received: 0,
        }
    }

    pub const fn line_limit(&self) -> usize {
        self.line_limit
    }

    pub const fn received(&self) -> u64 {
        self.received
    }

    /// Número da linha mais antiga guardada, na contagem de
    /// [`Anchor`](super::anchor::Anchor).
    pub fn first_line(&self) -> i64 {
        self.received as i64 - self.rows.len() as i64
    }

    pub fn iter(&self) -> vec_deque::Iter<'_, Row> {
        self.rows.iter()
    }

    pub fn get(&self, index: usize) -> Option<&Row> {
        self.rows.get(index)
    }

    pub fn push(&mut self, row: Row) {
        if self.line_limit == 0 {
            return;
        }
        self.received += 1;
        self.cells += cost(&row);
        self.rows.push_back(row);
        self.discard_excess();
    }

    pub fn clear(&mut self) {
        self.rows = VecDeque::new();
        self.cells = 0;
    }

    /// A última linha não continua mais na tela.
    pub fn end_last(&mut self) {
        if let Some(row) = self.rows.back_mut() {
            row.set_wrap(super::Wrap::None);
        }
    }

    /// Entrega todas as linhas, para reorganizá-las junto com a tela.
    pub fn take(&mut self) -> VecDeque<Row> {
        self.cells = 0;
        std::mem::take(&mut self.rows)
    }

    /// Recebe de volta o que [`Self::take`] entregou.
    pub fn restore(&mut self, mut rows: VecDeque<Row>) {
        if self.line_limit == 0 {
            return;
        }
        for row in &mut rows {
            row.trim();
        }
        self.cells = rows.iter().map(cost).sum();
        self.rows = rows;
        self.discard_excess();
    }

    fn discard_excess(&mut self) {
        while self.rows.len() > self.line_limit || self.cells > Self::CELL_LIMIT {
            let Some(row) = self.rows.pop_front() else {
                return;
            };
            self.cells -= cost(&row);
        }
    }
}

/// Uma linha vazia também ocupa memória.
fn cost(row: &Row) -> usize {
    row.cells().len().max(1)
}
