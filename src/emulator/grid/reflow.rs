//! Redistribuição do texto quando a largura muda.

use std::collections::VecDeque;

use super::{Cell, CellWidth, Row, Wrap};

/// Um ponto do texto, que continua no mesmo caractere depois da mudança.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Mark {
    pub row: usize,
    /// Pode ser igual à largura: logo depois do último caractere da linha.
    pub column: usize,
}

/// Junta as linhas que são continuação umas das outras e as divide de novo na
/// nova largura. As linhas devolvidas podem ter menos células que a largura.
///
/// A primeira marca é o cursor: tudo que está antes dele é mantido, mesmo em
/// branco. Outros espaços no fim só são mantidos se couberem.
pub(super) fn reflow<const N: usize>(
    rows: VecDeque<Row>,
    columns: usize,
    marks: &mut [Mark; N],
) -> VecDeque<Row> {
    let old = *marks;
    let mut output = VecDeque::with_capacity(rows.len());
    let mut line = Line::default();
    let last = rows.len().saturating_sub(1);
    for (index, row) in rows.into_iter().enumerate() {
        let wrap = row.wrap();
        for (slot, mark) in old.iter().enumerate() {
            if mark.row == index {
                line.offsets.push((slot, line.cells.len() + mark.column));
            }
        }
        if line.cells.is_empty() {
            line.cells = row.into_cells();
        } else {
            line.cells.extend(row.into_cells());
        }
        if wrap == Wrap::Gap {
            // A sobra existia só porque o caractere seguinte não cabia.
            line.cells.pop();
        }
        if wrap == Wrap::None || index == last {
            std::mem::take(&mut line).divide(columns, marks, &mut output);
            if wrap != Wrap::None
                && let Some(row) = output.back_mut()
            {
                row.set_wrap(wrap);
            }
        }
    }
    output
}

/// Reúne as linhas em outras que só terminam onde o programa mudou de linha, sem
/// os espaços do fim. A primeira começa em `column`.
pub(super) fn join<'a>(rows: impl Iterator<Item = &'a Row>, column: usize) -> Vec<Row> {
    let mut lines = Vec::new();
    let mut cells: Vec<Cell> = Vec::new();
    let mut skipped = column;
    let mut open = false;
    for row in rows {
        let row_cells = row.cells();
        // Um caractere largo escrito por cima do ponto pertence ao texto inteiro.
        if row_cells.get(skipped).map(Cell::width) == Some(CellWidth::Spacer) {
            skipped = skipped.saturating_sub(1);
        }
        cells.extend_from_slice(&row_cells[skipped.min(row_cells.len())..]);
        skipped = 0;
        if row.wrap() == Wrap::Gap {
            cells.pop();
        }
        open = row.is_wrapped();
        if !open {
            lines.push(finished(std::mem::take(&mut cells)));
        }
    }
    if open {
        lines.push(finished(cells));
    }
    lines
}

fn finished(cells: Vec<Cell>) -> Row {
    let mut row = Row::from_cells(cells, Wrap::None);
    row.trim();
    row
}

/// Divide linhas de qualquer tamanho em linhas de até `columns` células.
pub(in crate::emulator) fn rewrap(lines: &[Row], columns: usize) -> Vec<Row> {
    let lines = lines.iter().cloned().collect();
    reflow(lines, columns, &mut [Mark::default()]).into()
}

/// Texto entre duas quebras feitas pelo programa.
#[derive(Default)]
struct Line {
    cells: Vec<Cell>,
    /// Índice de cada marca e sua distância do começo da linha.
    offsets: Vec<(usize, usize)>,
}

impl Line {
    fn divide(mut self, columns: usize, marks: &mut [Mark], output: &mut VecDeque<Row>) {
        let cursor = self.offsets.iter().find(|(slot, _)| *slot == 0);
        let text = self.cells.iter().rposition(|cell| !cell.is_blank());
        let needed = text
            .map_or(0, |last| last + 1)
            .max(cursor.map_or(0, |&(_, offset)| offset));

        if self.cells.len() <= columns {
            for (slot, offset) in self.offsets {
                marks[slot] = Mark {
                    row: output.len(),
                    column: offset.min(columns),
                };
            }
            output.push_back(Row::from_cells(self.cells, Wrap::None));
            return;
        }

        if columns == 1 {
            // Um caractere largo não cabe em lugar nenhum.
            for cell in &mut self.cells {
                if cell.width() != CellWidth::Narrow {
                    cell.clear();
                }
            }
        }
        let mut row = Vec::with_capacity(columns);
        let mut done = 0;
        for (index, cell) in self.cells.into_iter().enumerate() {
            let width = if cell.width() == CellWidth::Wide {
                2
            } else {
                1
            };
            if row.len() + width > columns {
                if index >= needed {
                    break;
                }
                let wrap = if row.len() < columns {
                    Wrap::Gap
                } else {
                    Wrap::Full
                };
                row.resize(columns, Cell::default());
                let full = std::mem::replace(&mut row, Vec::with_capacity(columns));
                output.push_back(Row::from_cells(full, wrap));
            }
            for &(slot, offset) in &self.offsets {
                if offset == index {
                    marks[slot] = Mark {
                        row: output.len(),
                        column: row.len(),
                    };
                }
            }
            row.push(cell);
            done = index + 1;
        }
        for (slot, offset) in self.offsets {
            if offset >= done {
                marks[slot] = Mark {
                    row: output.len(),
                    column: (row.len() + offset - done).min(columns),
                };
            }
        }
        output.push_back(Row::from_cells(row, Wrap::None));
    }
}
