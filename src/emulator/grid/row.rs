//! Linha da grade. Mantém inteiros os pares de células dos caracteres largos.

use std::ops::Range;

use super::{Cell, CellWidth, Style};

/// Uma linha da tela.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    cells: Vec<Cell>,
    wrapped: bool,
}

impl Row {
    pub(super) fn new(columns: usize, style: Style) -> Self {
        Self {
            cells: vec![Cell::blank(style); columns],
            wrapped: false,
        }
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// O texto continua na linha seguinte porque chegou à margem, e não porque o
    /// programa mudou de linha.
    pub const fn is_wrapped(&self) -> bool {
        self.wrapped
    }

    /// Texto da linha, sem os espaços do fim.
    pub fn text(&self) -> String {
        let mut text = String::with_capacity(self.cells.len());
        for cell in &self.cells {
            if cell.width() != CellWidth::Spacer {
                text.push(cell.character());
                text.push_str(cell.combining());
            }
        }
        text.truncate(text.trim_end_matches(' ').len());
        text
    }

    pub(super) fn set_wrapped(&mut self, wrapped: bool) {
        self.wrapped = wrapped;
    }

    /// Escreve um caractere de uma ou duas colunas, que precisa caber.
    pub(super) fn write(&mut self, column: usize, character: char, wide: bool, style: Style) {
        let end = column + 1 + usize::from(wide);
        self.touch(column, end);
        let width = if wide {
            self.cells[column + 1] = Cell::new(' ', CellWidth::Spacer, style);
            CellWidth::Wide
        } else {
            CellWidth::Narrow
        };
        self.cells[column] = Cell::new(character, width, style);
    }

    /// Junta uma marca de largura zero ao caractere que ocupa a coluna.
    pub(super) fn combine(&mut self, column: usize, mark: char) {
        let spacer = self.cells[column].width() == CellWidth::Spacer;
        self.cells[column - usize::from(spacer)].combine(mark);
    }

    pub(super) fn erase(&mut self, range: Range<usize>, style: Style) {
        self.touch(range.start, range.end);
        self.cells[range].fill(Cell::blank(style));
    }

    /// Abre espaço na coluna. O que passa da margem é perdido.
    pub(super) fn insert(&mut self, column: usize, count: usize, style: Style) {
        let len = self.cells.len();
        let count = count.min(len - column);
        self.touch(column, len);
        self.split(len - count);
        self.cells[column..].rotate_right(count);
        self.cells[column..column + count].fill(Cell::blank(style));
    }

    /// Remove células e puxa o resto da linha.
    pub(super) fn delete(&mut self, column: usize, count: usize, style: Style) {
        let len = self.cells.len();
        let count = count.min(len - column);
        self.touch(column, len);
        self.split(column + count);
        self.cells[column..].rotate_left(count);
        self.cells[len - count..].fill(Cell::blank(style));
    }

    pub(super) fn resize(&mut self, columns: usize) {
        self.split(columns);
        self.cells.resize(columns, Cell::blank(Style::default()));
    }

    /// Prepara a alteração de um intervalo: nenhum caractere largo pode ficar
    /// pela metade, e mexer na última coluna desfaz a continuação da linha.
    fn touch(&mut self, start: usize, end: usize) {
        self.split(start);
        self.split(end);
        if end == self.cells.len() {
            self.wrapped = false;
        }
    }

    /// Apaga o caractere largo que atravessa a divisa antes de `column`.
    fn split(&mut self, column: usize) {
        if self
            .cells
            .get(column)
            .is_some_and(|cell| cell.width() == CellWidth::Spacer)
        {
            self.cells[column - 1].clear();
            self.cells[column].clear();
        }
    }
}
