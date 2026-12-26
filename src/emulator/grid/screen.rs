//! Tela visível e as operações que os programas pedem sobre ela.

use std::ops::RangeInclusive;

use unicode_width::UnicodeWidthChar;

use super::{Charset, Cursor, CursorShape, Modes, Row, Style, cursor::Pen};
use crate::emulator::{TerminalError, TerminalSize};

const TAB_WIDTH: usize = 8;

/// Trecho atingido por uma limpeza, em relação ao cursor.
#[derive(Clone, Copy, Debug)]
pub(in crate::emulator) enum Extent {
    ToEnd,
    /// Inclui a posição do cursor.
    ToStart,
    All,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::emulator) enum Direction {
    Up,
    Down,
}

/// Tela visível de um terminal, sem histórico.
#[derive(Clone, Debug)]
pub struct Screen {
    rows: Vec<Row>,
    columns: usize,
    pen: Pen,
    saved: Pen,
    /// Primeira e última linha da região de rolagem.
    region: (usize, usize),
    tabs: Vec<bool>,
    autowrap: bool,
    insert: bool,
    cursor_visible: bool,
    cursor_shape: CursorShape,
    cursor_blinking: Option<bool>,
    modes: Modes,
    /// Tela principal, guardada enquanto a alternativa está em uso.
    main: Option<Hidden>,
    /// Último caractere escrito, para `REP`.
    last: Option<char>,
}

#[derive(Clone, Debug)]
struct Hidden {
    rows: Vec<Row>,
    saved: Pen,
}

impl Screen {
    /// Máximo de células. Acima dele, a tela não é criada.
    pub const CELL_LIMIT: usize = 1_000_000;

    /// Tela vazia. Falha se o tamanho passar de [`Self::CELL_LIMIT`].
    pub fn new(size: TerminalSize) -> Result<Self, TerminalError> {
        let (columns, rows) = dimensions(size)?;
        Ok(Self::blank(columns, rows))
    }

    fn blank(columns: usize, rows: usize) -> Self {
        Self {
            rows: vec![Row::new(columns, Style::default()); rows],
            columns,
            pen: Pen::default(),
            saved: Pen::default(),
            region: (0, rows - 1),
            tabs: default_tabs(0..columns).collect(),
            autowrap: true,
            insert: false,
            cursor_visible: true,
            cursor_shape: CursorShape::Default,
            cursor_blinking: None,
            modes: Modes::default(),
            main: None,
            last: None,
        }
    }

    /// Linhas, de cima para baixo. Todas têm [`Self::columns`] células.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub const fn columns(&self) -> usize {
        self.columns
    }

    pub const fn cursor(&self) -> Cursor {
        Cursor {
            row: self.pen.row,
            column: self.pen.column,
            visible: self.cursor_visible,
            shape: self.cursor_shape,
            blinking: self.cursor_blinking,
        }
    }

    pub const fn modes(&self) -> &Modes {
        &self.modes
    }

    /// Muda o tamanho e desfaz a região de rolagem. O texto não é redistribuído:
    /// colunas a menos cortam as linhas. Linhas a menos saem do fim enquanto
    /// houver linhas abaixo do cursor, e depois do começo.
    ///
    /// Se o tamanho passar de [`Self::CELL_LIMIT`], falha e a tela não muda.
    pub fn resize(&mut self, size: TerminalSize) -> Result<(), TerminalError> {
        let (columns, rows) = dimensions(size)?;
        let pens = [&mut self.pen, &mut self.saved];
        resize_rows(&mut self.rows, pens, columns, rows);
        if let Some(Hidden { rows: main, saved }) = &mut self.main {
            // O cursor salvo é o que a tela principal terá ao voltar.
            resize_rows(main, [saved], columns, rows);
        }
        if columns != self.columns {
            let known = self.tabs.len();
            self.tabs.truncate(columns);
            self.tabs.extend(default_tabs(known..columns));
            self.columns = columns;
        }
        self.region = (0, rows - 1);
        Ok(())
    }

    /// Volta ao estado inicial, com o mesmo tamanho.
    pub(in crate::emulator) fn reset(&mut self) {
        *self = Self::blank(self.columns, self.rows.len());
    }

    /// Volta modos, região, estilo e cursor salvo ao padrão, sem apagar nada nem
    /// mover o cursor.
    pub(in crate::emulator) fn soft_reset(&mut self) {
        self.pen = Pen {
            row: self.pen.row,
            column: self.pen.column,
            ..Pen::default()
        };
        self.saved = Pen::default();
        self.region = (0, self.rows.len() - 1);
        self.autowrap = true;
        self.insert = false;
        self.cursor_visible = true;
        self.modes.application_cursor = false;
    }

    // Tela alternativa.

    /// Troca para uma tela alternativa vazia. Não faz nada se já está nela.
    pub(in crate::emulator) fn enter_alternate(&mut self) {
        if self.main.is_some() {
            return;
        }
        let blank = Row::new(self.columns, self.pen.style.erased());
        let blank = vec![blank; self.rows.len()];
        self.main = Some(Hidden {
            rows: std::mem::replace(&mut self.rows, blank),
            saved: std::mem::take(&mut self.saved),
        });
        self.modes.alternate_screen = true;
    }

    /// Volta à tela principal e descarta a alternativa. Devolve falso se já
    /// estava nela.
    pub(in crate::emulator) fn leave_alternate(&mut self) -> bool {
        let Some(main) = self.main.take() else {
            return false;
        };
        self.rows = main.rows;
        self.saved = main.saved;
        self.modes.alternate_screen = false;
        true
    }

    // Escrita.

    pub(in crate::emulator) fn print(&mut self, text: &str) {
        let charset = self.pen.charsets[self.pen.shift];
        for character in text.chars() {
            self.put(charset.map(character));
        }
    }

    /// Repete o último caractere. Mais que uma tela inteira não muda o resultado
    /// de forma útil e só gastaria tempo.
    pub(in crate::emulator) fn repeat(&mut self, count: usize) {
        if let Some(character) = self.last {
            for _ in 0..count.min(self.columns * self.rows.len()) {
                self.put(character);
            }
        }
    }

    fn put(&mut self, character: char) {
        // A largura vale por caractere, como os programas a calculam. Uma
        // sequência de emojis unidos ocupa a soma das partes.
        let width = match character {
            ' '..='~' => 1,
            _ => character.width().unwrap_or(0),
        };
        if width == 0 {
            let column = self.pen.column - usize::from(self.before_cursor());
            self.rows[self.pen.row].combine(column, character);
            return;
        }
        let wide = width > 1;
        self.last = Some(character);
        if self.pen.wrap_pending && self.autowrap {
            self.wrap();
        }
        let style = self.pen.style;
        if self.pen.column + width > self.columns {
            // Um caractere largo não cabe na última coluna.
            if !self.autowrap || self.columns < width {
                return;
            }
            self.rows[self.pen.row].erase(self.pen.column..self.columns, style.erased());
            self.wrap();
        }
        let (row, column) = (self.pen.row, self.pen.column);
        if self.insert {
            self.rows[row].insert(column, width, style.erased());
        }
        self.rows[row].write(column, character, wide, style);
        self.pen.column = (column + width).min(self.columns - 1);
        self.pen.wrap_pending = column + width == self.columns;
    }

    /// Se o último caractere escrito está antes do cursor, e não sob ele.
    fn before_cursor(&self) -> bool {
        !self.pen.wrap_pending && self.pen.column > 0
    }

    fn wrap(&mut self) {
        self.pen.column = 0;
        if self.index() && self.pen.row > 0 {
            self.rows[self.pen.row - 1].set_wrapped(true);
        }
    }

    // Movimento.

    /// Desce uma linha, rolando a região no fim dela. Devolve falso se não havia
    /// para onde ir.
    pub(in crate::emulator) fn index(&mut self) -> bool {
        self.pen.wrap_pending = false;
        if self.pen.row == self.region.1 {
            self.scroll(Direction::Up, 1);
        } else if self.pen.row + 1 < self.rows.len() {
            self.pen.row += 1;
        } else {
            return false;
        }
        true
    }

    /// Sobe uma linha, rolando a região no começo dela.
    pub(in crate::emulator) fn reverse_index(&mut self) {
        self.pen.wrap_pending = false;
        if self.pen.row == self.region.0 {
            self.scroll(Direction::Down, 1);
        } else {
            self.pen.row = self.pen.row.saturating_sub(1);
        }
    }

    /// Move entre linhas, sem rolar. Quem parte de dentro da região para nela.
    pub(in crate::emulator) fn move_rows(&mut self, direction: Direction, count: usize) {
        let (top, bottom) = self.region;
        let row = self.pen.row;
        self.pen.row = match direction {
            Direction::Up => {
                let limit = if row >= top { top } else { 0 };
                row.saturating_sub(count).max(limit)
            }
            Direction::Down => {
                let last = self.rows.len() - 1;
                let limit = if row <= bottom { bottom } else { last };
                row.saturating_add(count).min(limit)
            }
        };
        self.pen.wrap_pending = false;
    }

    pub(in crate::emulator) fn move_left(&mut self, count: usize) {
        self.set_column(self.pen.column.saturating_sub(count));
    }

    pub(in crate::emulator) fn move_right(&mut self, count: usize) {
        self.set_column(self.pen.column.saturating_add(count));
    }

    pub(in crate::emulator) fn set_column(&mut self, column: usize) {
        self.pen.column = column.min(self.columns - 1);
        self.pen.wrap_pending = false;
    }

    /// Vai para uma linha, contada a partir da região no modo de origem.
    pub(in crate::emulator) fn set_row(&mut self, row: usize) {
        let (top, bottom) = if self.pen.origin {
            self.region
        } else {
            (0, self.rows.len() - 1)
        };
        self.pen.row = top.saturating_add(row).min(bottom);
        self.pen.wrap_pending = false;
    }

    pub(in crate::emulator) fn tab(&mut self, count: usize) {
        for _ in 0..count {
            let last = self.columns - 1;
            // Na última coluna, a quebra pendente é mantida.
            if self.pen.column == last {
                return;
            }
            let next = (self.pen.column + 1..last).find(|&column| self.tabs[column]);
            self.set_column(next.unwrap_or(last));
        }
    }

    pub(in crate::emulator) fn back_tab(&mut self, count: usize) {
        for _ in 0..count {
            if self.pen.column == 0 {
                break;
            }
            let previous = (0..self.pen.column).rfind(|&column| self.tabs[column]);
            self.set_column(previous.unwrap_or(0));
        }
    }

    pub(in crate::emulator) fn set_tab(&mut self) {
        self.tabs[self.pen.column] = true;
    }

    pub(in crate::emulator) fn clear_tab(&mut self) {
        self.tabs[self.pen.column] = false;
    }

    pub(in crate::emulator) fn clear_all_tabs(&mut self) {
        self.tabs.fill(false);
    }

    pub(in crate::emulator) fn save_cursor(&mut self) {
        self.saved = self.pen;
    }

    pub(in crate::emulator) fn restore_cursor(&mut self) {
        self.pen = self.saved;
    }

    // Edição.

    pub(in crate::emulator) fn erase_line(&mut self, extent: Extent) {
        let column = self.pen.column;
        let range = match extent {
            Extent::ToEnd => column..self.columns,
            Extent::ToStart => 0..column + 1,
            Extent::All => 0..self.columns,
        };
        self.pen.wrap_pending = false;
        self.rows[self.pen.row].erase(range, self.pen.style.erased());
    }

    pub(in crate::emulator) fn erase_screen(&mut self, extent: Extent) {
        let row = self.pen.row;
        let others = match extent {
            Extent::ToEnd => row + 1..self.rows.len(),
            Extent::ToStart => 0..row,
            Extent::All => 0..self.rows.len(),
        };
        self.erase_line(extent);
        for row in &mut self.rows[others] {
            row.erase(0..self.columns, self.pen.style.erased());
        }
    }

    pub(in crate::emulator) fn erase_characters(&mut self, count: usize) {
        let column = self.pen.column;
        let end = column.saturating_add(count).min(self.columns);
        self.pen.wrap_pending = false;
        self.rows[self.pen.row].erase(column..end, self.pen.style.erased());
    }

    pub(in crate::emulator) fn insert_characters(&mut self, count: usize) {
        self.pen.wrap_pending = false;
        self.rows[self.pen.row].insert(self.pen.column, count, self.pen.style.erased());
    }

    pub(in crate::emulator) fn delete_characters(&mut self, count: usize) {
        self.pen.wrap_pending = false;
        self.rows[self.pen.row].delete(self.pen.column, count, self.pen.style.erased());
    }

    /// Insere linhas no cursor, ou remove a partir dele, dentro da região.
    pub(in crate::emulator) fn shift_lines(&mut self, direction: Direction, count: usize) {
        let (top, bottom) = self.region;
        if (top..=bottom).contains(&self.pen.row) {
            self.set_column(0);
            self.shift(self.pen.row..=bottom, direction, count);
        }
    }

    pub(in crate::emulator) fn scroll(&mut self, direction: Direction, count: usize) {
        self.shift(self.region.0..=self.region.1, direction, count);
    }

    /// Desloca as linhas de um trecho. As que saem são perdidas.
    fn shift(&mut self, lines: RangeInclusive<usize>, direction: Direction, count: usize) {
        let (top, bottom) = lines.into_inner();
        let len = bottom + 1 - top;
        let count = count.min(len);
        let rows = &mut self.rows[top..=bottom];
        let fresh = match direction {
            Direction::Up => {
                rows.rotate_left(count);
                len - count..len
            }
            Direction::Down => {
                rows.rotate_right(count);
                0..count
            }
        };
        // Linhas que perderam a continuação.
        if count < len {
            let last = match direction {
                Direction::Up => len - count - 1,
                Direction::Down => len - 1,
            };
            rows[last].set_wrapped(false);
        }
        for row in &mut rows[fresh] {
            row.erase(0..self.columns, self.pen.style.erased());
        }
        if let Some(above) = top.checked_sub(1) {
            self.rows[above].set_wrapped(false);
        }
    }

    /// Preenche a tela com `E`, para alinhamento e testes de conformidade.
    pub(in crate::emulator) fn fill_alignment(&mut self) {
        self.region = (0, self.rows.len() - 1);
        self.pen.origin = false;
        self.set_row(0);
        self.set_column(0);
        for row in &mut self.rows {
            for column in 0..self.columns {
                row.write(column, 'E', false, Style::default());
            }
        }
    }

    // Modos e estilo.

    /// Define a região de rolagem e leva o cursor ao início. Regiões com menos
    /// de duas linhas são ignoradas.
    pub(in crate::emulator) fn set_region(&mut self, top: usize, bottom: usize) {
        let bottom = bottom.min(self.rows.len() - 1);
        if top < bottom {
            self.region = (top, bottom);
            self.set_row(0);
            self.set_column(0);
        }
    }

    pub(in crate::emulator) fn set_origin(&mut self, origin: bool) {
        self.pen.origin = origin;
        self.set_row(0);
        self.set_column(0);
    }

    pub(in crate::emulator) const fn origin(&self) -> bool {
        self.pen.origin
    }

    /// Linha e coluna como o programa as conta: a partir de um e, no modo de
    /// origem, do começo da região.
    pub(in crate::emulator) fn reported_position(&self) -> (usize, usize) {
        let top = if self.pen.origin { self.region.0 } else { 0 };
        (self.pen.row.saturating_sub(top) + 1, self.pen.column + 1)
    }

    pub(in crate::emulator) const fn autowrap(&self) -> bool {
        self.autowrap
    }

    pub(in crate::emulator) const fn insert(&self) -> bool {
        self.insert
    }

    pub(in crate::emulator) fn modes_mut(&mut self) -> &mut Modes {
        &mut self.modes
    }

    pub(in crate::emulator) fn set_charset(&mut self, slot: usize, charset: Charset) {
        self.pen.charsets[slot] = charset;
    }

    /// Escolhe entre G0 e G1.
    pub(in crate::emulator) fn shift_charset(&mut self, slot: usize) {
        self.pen.shift = slot;
    }

    pub(in crate::emulator) fn set_cursor_shape(&mut self, shape: CursorShape) {
        self.cursor_shape = shape;
    }

    pub(in crate::emulator) fn set_cursor_blinking(&mut self, blinking: Option<bool>) {
        self.cursor_blinking = blinking;
    }

    pub(in crate::emulator) fn set_autowrap(&mut self, autowrap: bool) {
        self.autowrap = autowrap;
    }

    pub(in crate::emulator) fn set_insert(&mut self, insert: bool) {
        self.insert = insert;
    }

    pub(in crate::emulator) fn set_cursor_visible(&mut self, visible: bool) {
        self.cursor_visible = visible;
    }

    pub(in crate::emulator) fn style_mut(&mut self) -> &mut Style {
        &mut self.pen.style
    }
}

/// Muda o tamanho de uma tela. O primeiro cursor decide quais linhas saem.
fn resize_rows<const N: usize>(
    lines: &mut Vec<Row>,
    pens: [&mut Pen; N],
    columns: usize,
    rows: usize,
) {
    let hidden = pens
        .first()
        .map_or(0, |pen| (pen.row + 1).saturating_sub(rows));
    lines.drain(..hidden);
    lines.truncate(rows);
    for row in lines.iter_mut() {
        row.resize(columns);
    }
    lines.resize_with(rows, || Row::new(columns, Style::default()));
    for pen in pens {
        pen.row = pen.row.saturating_sub(hidden).min(rows - 1);
        pen.column = pen.column.min(columns - 1);
        pen.wrap_pending &= pen.column == columns - 1;
    }
}

fn dimensions(size: TerminalSize) -> Result<(usize, usize), TerminalError> {
    let columns = usize::from(size.columns.get());
    let rows = usize::from(size.rows.get());
    match columns.checked_mul(rows) {
        Some(cells) if cells <= Screen::CELL_LIMIT => Ok((columns, rows)),
        _ => Err(TerminalError::ScreenTooLarge),
    }
}

fn default_tabs(columns: std::ops::Range<usize>) -> impl Iterator<Item = bool> {
    columns.map(|column| column % TAB_WIDTH == 0)
}
