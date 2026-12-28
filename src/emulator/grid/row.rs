//! Linha da grade. Mantém inteiros os pares de células dos caracteres largos.

use std::ops::Range;

use super::{Cell, CellWidth, Style};

/// Se o texto continua na linha seguinte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Wrap {
    #[default]
    None,
    /// O texto foi até a margem.
    Full,
    /// Sobrou uma coluna, porque o caractere seguinte é largo.
    Gap,
}

/// Uma linha da tela ou do histórico.
#[derive(Clone, Debug)]
pub struct Row {
    cells: Vec<Cell>,
    wrap: Wrap,
    /// Daqui em diante, só há espaços sem estilo. Antes também pode haver. Evita
    /// percorrer o resto da linha ao limpar e ao guardar no histórico.
    used: usize,
}

impl PartialEq for Row {
    fn eq(&self, other: &Self) -> bool {
        self.wrap == other.wrap && self.cells == other.cells
    }
}

impl Eq for Row {}

impl Row {
    pub(super) fn new(columns: usize, style: Style) -> Self {
        Self {
            cells: vec![Cell::blank(style); columns],
            wrap: Wrap::None,
            used: if style == Style::default() {
                0
            } else {
                columns
            },
        }
    }

    pub(super) fn from_cells(cells: Vec<Cell>, wrap: Wrap) -> Self {
        let used = cells.len();
        Self { cells, wrap, used }
    }

    pub(super) fn into_cells(self) -> Vec<Cell> {
        self.cells
    }

    /// Células da linha. No histórico, os espaços sem estilo do fim não são
    /// guardados, e a linha pode ter menos células que a tela.
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// O texto continua na linha seguinte porque chegou à margem, e não porque o
    /// programa mudou de linha.
    pub const fn is_wrapped(&self) -> bool {
        !matches!(self.wrap, Wrap::None)
    }

    /// Texto da linha, sem os espaços do fim.
    pub fn text(&self) -> String {
        let mut text = String::with_capacity(self.cells.len());
        for cell in &self.cells {
            cell.push_to(&mut text);
        }
        text.truncate(text.trim_end_matches(' ').len());
        text
    }

    pub(super) const fn wrap(&self) -> Wrap {
        self.wrap
    }

    pub(super) fn set_wrap(&mut self, wrap: Wrap) {
        self.wrap = wrap;
    }

    /// Sem texto nem estilo.
    pub(super) fn is_empty(&self) -> bool {
        self.content() == 0
    }

    /// Células até a última que não é um espaço sem estilo.
    fn content(&self) -> usize {
        let blank = Cell::default();
        debug_assert!(self.cells[self.used..].iter().all(|cell| *cell == blank));
        let last = self.cells[..self.used]
            .iter()
            .rposition(|cell| *cell != blank);
        last.map_or(0, |last| last + 1)
    }

    /// Tira o conteúdo da linha e a deixa vazia.
    pub(super) fn archive(&mut self) -> Self {
        let wrap = std::mem::take(&mut self.wrap);
        let len = match wrap {
            Wrap::None => self.content(),
            Wrap::Full | Wrap::Gap => self.cells.len(),
        };
        self.used = 0;
        let cells = self.cells[..len].iter_mut().map(std::mem::take).collect();
        Self::from_cells(cells, wrap)
    }

    /// Descarta os espaços sem estilo do fim, se a linha não continua.
    pub(super) fn trim(&mut self) {
        if self.wrap == Wrap::None {
            let content = self.content();
            if content < self.cells.len() {
                self.cells.truncate(content);
                self.cells.shrink_to_fit();
                self.used = content;
            }
        }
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
        self.used = self.used.max(end);
    }

    /// Escreve caracteres ASCII visíveis, que precisam caber.
    pub(super) fn write_ascii(&mut self, column: usize, text: &[u8], style: Style) {
        let end = column + text.len();
        self.touch(column, end);
        for (cell, &byte) in self.cells[column..end].iter_mut().zip(text) {
            *cell = Cell::new(byte.into(), CellWidth::Narrow, style);
        }
        self.used = self.used.max(end);
    }

    /// Junta uma marca de largura zero ao caractere que ocupa a coluna.
    pub(super) fn combine(&mut self, column: usize, mark: char) {
        let spacer = self.cells[column].width() == CellWidth::Spacer;
        self.cells[column - usize::from(spacer)].combine(mark);
        self.used = self.used.max(column + 1);
    }

    pub(super) fn erase(&mut self, range: Range<usize>, style: Style) {
        self.touch(range.start, range.end);
        if style != Style::default() {
            self.used = self.used.max(range.end);
            self.cells[range].fill(Cell::blank(style));
            return;
        }
        let end = range.end.min(self.used);
        if range.start < end {
            self.cells[range.start..end].fill(Cell::default());
            if end == self.used {
                self.used = range.start;
            }
        }
    }

    /// Abre espaço na coluna. O que passa da margem é perdido.
    pub(super) fn insert(&mut self, column: usize, count: usize, style: Style) {
        let len = self.cells.len();
        let count = count.min(len - column);
        self.touch(column, len);
        self.split(len - count);
        self.cells[column..].rotate_right(count);
        self.cells[column..column + count].fill(Cell::blank(style));
        self.used = (self.used.max(column) + count).min(len);
    }

    /// Remove células e puxa o resto da linha.
    pub(super) fn delete(&mut self, column: usize, count: usize, style: Style) {
        let len = self.cells.len();
        let count = count.min(len - column);
        self.touch(column, len);
        self.split(column + count);
        self.cells[column..].rotate_left(count);
        self.cells[len - count..].fill(Cell::blank(style));
        self.used = if style == Style::default() {
            self.used.saturating_sub(count).max(self.used.min(column))
        } else {
            len
        };
    }

    pub(super) fn resize(&mut self, columns: usize) {
        self.split(columns);
        self.cells.resize(columns, Cell::default());
        self.used = self.used.min(columns);
    }

    /// Cópia completada com espaços até a largura da tela.
    pub(in crate::emulator) fn widened(&self, columns: usize) -> Self {
        let mut row = self.clone();
        row.resize(columns);
        row
    }

    /// Prepara a alteração de um intervalo: nenhum caractere largo pode ficar
    /// pela metade, e mexer na última coluna desfaz a continuação da linha.
    fn touch(&mut self, start: usize, end: usize) {
        self.split(start);
        self.split(end);
        if end == self.cells.len() {
            self.wrap = Wrap::None;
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
