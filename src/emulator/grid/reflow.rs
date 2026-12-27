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
