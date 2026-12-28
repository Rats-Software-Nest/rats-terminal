//! Busca de texto em linhas da grade.

use std::{collections::VecDeque, fmt};

use super::{Cell, CellWidth, Position, Row, Screen, TextRange, Wrap};

/// Texto procurado. Não é uma expressão regular.
///
/// Encontra também o que a margem dividiu em duas linhas, mas não atravessa as
/// quebras de linha do programa.
#[derive(Clone, PartialEq, Eq)]
pub struct Query {
    text: Vec<char>,
    case_sensitive: bool,
}

impl Query {
    /// Trechos devolvidos por busca.
    pub const MATCH_LIMIT: usize = 10_000;

    /// Ignora a diferença entre maiúsculas e minúsculas. Um texto vazio não
    /// encontra nada.
    pub fn new(text: &str) -> Self {
        let mut query = Self {
            text: Vec::new(),
            case_sensitive: false,
        };
        query.text = text.chars().flat_map(|ch| query.fold(ch)).collect();
        query
    }

    /// Diferencia maiúsculas de minúsculas.
    pub fn case_sensitive(text: &str) -> Self {
        Self {
            text: text.chars().collect(),
            case_sensitive: true,
        }
    }

    fn fold(&self, character: char) -> impl Iterator<Item = char> + use<> {
        let (first, rest) = if self.case_sensitive {
            (character, None)
        } else if character.is_ascii() {
            (character.to_ascii_lowercase(), None)
        } else {
            let mut lower = character.to_lowercase();
            (lower.next().unwrap_or(character), Some(lower))
        };
        std::iter::once(first).chain(rest.into_iter().flatten())
    }

    /// Trechos encontrados, do mais antigo para o mais recente. Ao passar do
    /// limite, os mais antigos ficam de fora.
    pub(in crate::emulator) fn find<'a>(
        &self,
        rows: impl Iterator<Item = (i64, &'a Row)>,
    ) -> Vec<TextRange> {
        let mut found = VecDeque::new();
        let mut line = Line::default();
        if self.text.is_empty() {
            return Vec::new();
        }
        for (number, row) in rows {
            line.push(self, number, row);
            if !row.is_wrapped() {
                line.search(&self.text, &mut found);
            }
        }
        line.search(&self.text, &mut found);
        found.into()
    }
}

impl fmt::Debug for Query {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // O texto procurado fica de fora.
        f.debug_struct("Query")
            .field("case_sensitive", &self.case_sensitive)
            .finish_non_exhaustive()
    }
}

/// Texto entre duas quebras feitas pelo programa, com a célula de cada caractere.
#[derive(Default)]
struct Line {
    text: Vec<char>,
    cells: Vec<TextRange>,
}

impl Line {
    fn push(&mut self, query: &Query, line: i64, row: &Row) {
        let cells = row.cells();
        let len = match row.wrap() {
            Wrap::None => cells
                .iter()
                .rposition(|cell| !cell.is_blank())
                .map_or(0, |last| last + 1),
            Wrap::Full => cells.len(),
            Wrap::Gap => cells.len().saturating_sub(1),
        };
        for (column, cell) in cells[..len].iter().enumerate() {
            let last = match cell.width() {
                CellWidth::Spacer => continue,
                CellWidth::Narrow => column,
                CellWidth::Wide => column + 1,
            };
            let place = TextRange {
                start: Position { line, column },
                end: Position { line, column: last },
            };
            for character in characters(cell) {
                self.text.extend(query.fold(character));
            }
            self.cells.resize(self.text.len(), place);
        }
    }

    /// Procura e esvazia a linha.
    fn search(&mut self, wanted: &[char], found: &mut VecDeque<TextRange>) {
        let mut at = 0;
        while let Some(window) = self.text.get(at..at + wanted.len()) {
            if window != wanted {
                at += 1;
                continue;
            }
            if found.len() == Query::MATCH_LIMIT {
                found.pop_front();
            }
            found.push_back(TextRange {
                start: self.cells[at].start,
                end: self.cells[at + wanted.len() - 1].end,
            });
            at += wanted.len();
        }
        self.text.clear();
        self.cells.clear();
    }
}

fn characters(cell: &Cell) -> impl Iterator<Item = char> {
    std::iter::once(cell.character()).chain(cell.combining().chars())
}

impl Screen {
    pub(in crate::emulator) fn find(&self, query: &Query) -> Vec<TextRange> {
        query.find(self.lines_from(i64::MIN))
    }
}
