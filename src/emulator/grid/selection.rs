//! Seleção e extração de texto, sobre a tela e o histórico.

use std::ops::Range;

use super::{
    Cell, CellWidth, Row, Screen, Wrap,
    anchor::{Anchor, Place},
};

/// Lugar de uma célula no texto de uma sessão.
///
/// As linhas são contadas desde a primeira da sessão, então a posição continua no
/// mesmo texto quando a tela rola. Mudar a largura redistribui o texto e muda a
/// contagem, e o número pode até ser negativo. Vem de
/// [`TerminalSnapshot::position`](crate::emulator::TerminalSnapshot::position).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub line: i64,
    pub column: usize,
}

/// Texto entre duas células, incluindo as duas. Segue de uma linha para a outra,
/// como a leitura.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextRange {
    pub start: Position,
    pub end: Position,
}

impl TextRange {
    /// Colunas ocupadas em uma linha de `columns` células. Vazio fora dela.
    pub(in crate::emulator) fn columns(&self, line: i64, columns: usize) -> Range<usize> {
        if !(self.start.line..=self.end.line).contains(&line) {
            return 0..0;
        }
        let start = if line == self.start.line {
            self.start.column.min(columns)
        } else {
            0
        };
        let end = if line == self.end.line {
            self.end.column.saturating_add(1).min(columns)
        } else {
            columns
        };
        start..end.max(start)
    }
}

/// O que a seleção abrange em volta dos pontos escolhidos.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SelectionMode {
    #[default]
    Character,
    /// Palavras inteiras. Caminhos, opções e endereços de e-mail contam como uma.
    Word,
    /// Linhas inteiras, até onde o programa mudou de linha.
    Line,
}

/// Seleção em andamento. Os dois pontos ficam entre os que a tela acompanha.
#[derive(Clone, Copy, Debug)]
pub(super) struct Selecting {
    mode: SelectionMode,
    /// O segundo ponto já foi escolhido. Antes disso, um clique não seleciona
    /// nenhum caractere.
    extended: bool,
}

impl Screen {
    pub(in crate::emulator) fn start_selection(&mut self, origin: Position, mode: SelectionMode) {
        let anchor = self.clamped(origin);
        self.anchors[Place::SelectionOrigin as usize] = Some(anchor);
        self.anchors[Place::SelectionHead as usize] = Some(anchor);
        self.selecting = Some(Selecting {
            mode,
            extended: false,
        });
    }

    pub(in crate::emulator) fn extend_selection(&mut self, head: Position) {
        let anchor = self.clamped(head);
        if let Some(selecting) = &mut self.selecting {
            selecting.extended = true;
            self.anchors[Place::SelectionHead as usize] = Some(anchor);
        }
    }

    pub(in crate::emulator) fn select_all(&mut self) {
        let last = self.rows.iter().rposition(|row| !row.is_empty());
        let start = Position {
            line: self.first_line(),
            column: 0,
        };
        self.start_selection(start, SelectionMode::Character);
        self.extend_selection(Position {
            line: self.history.received() as i64 + last.unwrap_or(0) as i64,
            column: self.columns - 1,
        });
    }

    /// Devolve se havia uma seleção.
    pub(in crate::emulator) fn clear_selection(&mut self) -> bool {
        self.anchors[Place::SelectionOrigin as usize] = None;
        self.anchors[Place::SelectionHead as usize] = None;
        self.selecting.take().is_some()
    }

    /// A tela inteira foi apagada, e com ela o que estava selecionado.
    pub(super) fn clear_selection_on_screen(&mut self) {
        let top = self.history.received() as i64;
        let on_screen = |anchor: &Anchor| anchor.line >= top;
        if self.anchors[Place::SelectionOrigin as usize..]
            .iter()
            .flatten()
            .any(on_screen)
        {
            self.clear_selection();
        }
    }

    /// Texto selecionado, já estendido conforme o modo.
    pub(in crate::emulator) fn selection(&self) -> Option<TextRange> {
        let Selecting { mode, extended } = self.selecting?;
        if mode == SelectionMode::Character && !extended {
            return None;
        }
        let point = |place: Place| {
            self.anchors[place as usize].map(|anchor| Position {
                line: anchor.line,
                column: anchor.column.min(self.columns - 1),
            })
        };
        let origin = point(Place::SelectionOrigin)?;
        let head = point(Place::SelectionHead)?;
        let (mut start, mut end) = (origin.min(head), origin.max(head));
        let first = self.first_line();
        if end.line < first {
            return None;
        }
        if start.line < first {
            start = Position {
                line: first,
                column: 0,
            };
        }
        match mode {
            SelectionMode::Character => {}
            SelectionMode::Word => {
                start = self.word_edge(start, Self::before);
                end = self.word_edge(end, Self::after);
            }
            SelectionMode::Line => {
                while self.continues(start.line - 1) {
                    start.line -= 1;
                }
                while self.continues(end.line) {
                    end.line += 1;
                }
                start.column = 0;
                end.column = self.columns - 1;
            }
        }
        if self.cell(start).map(Cell::width) == Some(CellWidth::Spacer) {
            start.column = start.column.saturating_sub(1);
        }
        if self.cell(end).map(Cell::width) == Some(CellWidth::Wide) {
            end.column += 1;
        }
        Some(TextRange { start, end })
    }

    /// Texto de um intervalo. As linhas que só a margem dividiu saem inteiras, e
    /// os espaços depois do fim de cada linha ficam de fora.
    pub(in crate::emulator) fn text(&self, range: TextRange) -> String {
        let mut text = String::new();
        let mut line_start = 0;
        for (line, row) in self.lines_from(range.start.line) {
            if line > range.end.line {
                break;
            }
            let cells = row.cells();
            let mut columns = range.columns(line, cells.len());
            let filled = cells.len() - usize::from(row.wrap() == Wrap::Gap);
            columns.end = columns.end.min(filled);
            columns.start = columns.start.min(columns.end);
            let rest = &cells[columns.end..];
            for cell in &cells[columns] {
                cell.push_to(&mut text);
            }
            if !row.is_wrapped() {
                if rest.iter().all(Cell::is_blank) {
                    let kept = text[line_start..].trim_end_matches(' ').len();
                    text.truncate(line_start + kept);
                }
                if line < range.end.line {
                    text.push('\n');
                    line_start = text.len();
                }
            }
        }
        text
    }

    /// Linha mais antiga que a aplicação alcança. O histórico não faz parte da
    /// tela alternativa.
    pub(in crate::emulator) fn first_line(&self) -> i64 {
        if self.main.is_some() {
            self.history.received() as i64
        } else {
            self.history.first_line()
        }
    }

    /// Linhas a partir de uma posição, com os seus números.
    pub(super) fn lines_from(&self, line: i64) -> impl Iterator<Item = (i64, &Row)> {
        let line = line.max(self.first_line());
        let stored = self.history.iter();
        let skipped = usize::try_from(line - self.history.first_line()).unwrap_or(0);
        let on_screen = skipped.saturating_sub(stored.len());
        let rows = stored.skip(skipped).chain(self.rows.iter().skip(on_screen));
        (line..).zip(rows)
    }

    fn row(&self, line: i64) -> Option<&Row> {
        if line < self.first_line() {
            return None;
        }
        match usize::try_from(line - self.history.received() as i64) {
            Ok(row) => self.rows.get(row),
            Err(_) => {
                let index = usize::try_from(line - self.history.first_line()).ok()?;
                self.history.get(index)
            }
        }
    }

    fn cell(&self, position: Position) -> Option<&Cell> {
        self.row(position.line)?.cells().get(position.column)
    }

    /// O texto de uma linha segue na próxima, que existe.
    fn continues(&self, line: i64) -> bool {
        self.row(line).is_some_and(Row::is_wrapped) && self.row(line + 1).is_some()
    }

    fn clamped(&self, position: Position) -> Anchor {
        let first = self.first_line();
        let last = self.history.received() as i64 + self.rows.len() as i64 - 1;
        Anchor {
            line: position.line.clamp(first, last),
            column: position.column.min(self.columns - 1),
        }
    }

    /// Última célula da mesma palavra em um sentido. Fora de uma palavra, a
    /// própria célula.
    fn word_edge(&self, from: Position, step: fn(&Self, Position) -> Option<Position>) -> Position {
        let mut edge = from;
        if self.in_word(from) {
            while let Some(next) = step(self, edge).filter(|next| self.in_word(*next)) {
                edge = next;
            }
        }
        edge
    }

    fn in_word(&self, position: Position) -> bool {
        let Some(cell) = self.cell(position) else {
            return false;
        };
        if cell.width() == CellWidth::Spacer {
            return position.column > 0
                && self.in_word(Position {
                    column: position.column - 1,
                    ..position
                });
        }
        let character = cell.character();
        character.is_alphanumeric() || r"-#%&+,./=?@\_~".contains(character)
    }

    fn before(&self, position: Position) -> Option<Position> {
        if position.column > 0 {
            return Some(Position {
                column: position.column - 1,
                ..position
            });
        }
        let line = position.line - 1;
        self.continues(line).then(|| Position {
            line,
            column: self.last_column(line),
        })
    }

    fn after(&self, position: Position) -> Option<Position> {
        if position.column < self.last_column(position.line) {
            return Some(Position {
                column: position.column + 1,
                ..position
            });
        }
        self.continues(position.line).then_some(Position {
            line: position.line + 1,
            column: 0,
        })
    }

    /// Última coluna com texto possível, sem a sobra antes de um caractere largo.
    fn last_column(&self, line: i64) -> usize {
        let gap = self.row(line).is_some_and(|row| row.wrap() == Wrap::Gap);
        (self.columns - 1).saturating_sub(usize::from(gap))
    }
}
