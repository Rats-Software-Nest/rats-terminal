//! Tela visível e as operações que os programas pedem sobre ela.

use std::ops::RangeInclusive;

use unicode_width::UnicodeWidthChar;

use super::{
    Cell, Charset, Cursor, CursorShape, Modes, Place, Row, Style, Wrap,
    anchor::{Anchor, Anchors},
    cursor::Pen,
    reflow::{Mark, join, reflow},
    scrollback::Scrollback,
    selection::Selecting,
};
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

/// Tela visível de um terminal e o histórico das linhas que saíram dela.
#[derive(Clone, Debug)]
pub struct Screen {
    pub(super) rows: Vec<Row>,
    /// Só da tela principal.
    pub(super) history: Scrollback,
    pub(super) columns: usize,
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
    pub(super) main: Option<Hidden>,
    /// Último caractere escrito, para `REP`.
    last: Option<char>,
    /// Pontos do texto, por [`Place`].
    pub(super) anchors: Anchors,
    pub(super) selecting: Option<Selecting>,
    /// Quantas vezes o histórico foi apagado a pedido do programa.
    wipes: u64,
    /// Quantas vezes a tela alternativa foi usada.
    alternations: u64,
    line_break: LineBreak,
}

/// Situação de uma quebra de linha (CR LF), que pode chegar em duas partes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum LineBreak {
    #[default]
    None,
    /// O último evento foi CR.
    Returned,
    /// O último evento foi CR, e a largura mudou depois dele.
    Split,
}

#[derive(Clone, Debug)]
pub(super) struct Hidden {
    rows: Vec<Row>,
    saved: Pen,
}

impl Screen {
    /// Máximo de células. Acima dele, a tela não é criada.
    pub const CELL_LIMIT: usize = 1_000_000;

    /// Máximo de células do histórico, qualquer que seja o limite de linhas.
    pub const HISTORY_CELL_LIMIT: usize = Scrollback::CELL_LIMIT;

    /// Tela vazia e sem histórico. Falha se o tamanho passar de
    /// [`Self::CELL_LIMIT`].
    pub fn new(size: TerminalSize) -> Result<Self, TerminalError> {
        Self::with_history(size, 0)
    }

    /// Tela vazia que guarda até `lines` linhas que saírem pelo começo. As mais
    /// antigas são descartadas ao passar disso ou de
    /// [`Self::HISTORY_CELL_LIMIT`].
    pub fn with_history(size: TerminalSize, lines: usize) -> Result<Self, TerminalError> {
        let (columns, rows) = dimensions(size)?;
        Ok(Self::blank(columns, rows, lines))
    }

    fn blank(columns: usize, rows: usize, history: usize) -> Self {
        Self {
            history: Scrollback::new(history),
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
            anchors: Anchors::default(),
            selecting: None,
            wipes: 0,
            alternations: 0,
            line_break: LineBreak::None,
        }
    }

    /// Linhas, de cima para baixo. Todas têm [`Self::columns`] células.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub const fn columns(&self) -> usize {
        self.columns
    }

    /// Se [`Self::resize`] aceita o tamanho.
    pub(in crate::emulator) fn check(size: TerminalSize) -> Result<(), TerminalError> {
        dimensions(size).map(drop)
    }

    /// Linhas que saíram pelo começo da tela principal, da mais antiga para a
    /// mais recente. Podem ter menos células que a tela.
    pub fn history(&self) -> impl DoubleEndedIterator<Item = &Row> + ExactSizeIterator {
        self.history.iter()
    }

    /// Quantas linhas já entraram no histórico, inclusive as descartadas.
    pub(in crate::emulator) const fn history_received(&self) -> u64 {
        self.history.received()
    }

    pub(in crate::emulator) fn clear_history(&mut self) {
        self.wipes += 1;
        self.history.clear();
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

    /// Muda o tamanho e desfaz a região de rolagem.
    ///
    /// Na tela principal, o texto é redistribuído na nova largura, junto com o
    /// histórico. O que não couber na altura vai para o histórico, e volta dele
    /// se a tela estava cheia e sobrar espaço. O cursor continua no mesmo
    /// caractere. A tela alternativa só é cortada, porque os programas a
    /// redesenham.
    ///
    /// Se o tamanho passar de [`Self::CELL_LIMIT`], falha e a tela não muda.
    pub fn resize(&mut self, size: TerminalSize) -> Result<(), TerminalError> {
        let (columns, rows) = dimensions(size)?;
        let reflowed = columns != self.columns;
        let history = &mut self.history;
        let anchors = &mut self.anchors;
        if let Some(Hidden { rows: main, saved }) = &mut self.main {
            self.selecting = None;
            crop(
                &mut self.rows,
                [&mut self.pen, &mut self.saved],
                columns,
                rows,
            );
            // O cursor salvo é o que a tela principal terá ao voltar.
            let mut unused = *saved;
            let pens = [saved, &mut unused];
            fit(history, main, pens, anchors, columns, rows, reflowed);
        } else {
            let pens = [&mut self.pen, &mut self.saved];
            let lines = &mut self.rows;
            fit(history, lines, pens, anchors, columns, rows, reflowed);
            if reflowed && self.line_break == LineBreak::Returned {
                self.line_break = LineBreak::Split;
            }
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

    /// Volta ao estado inicial, com o mesmo tamanho e sem histórico.
    pub(in crate::emulator) fn reset(&mut self) {
        let mut blank = Self::blank(self.columns, self.rows.len(), self.history.line_limit());
        // As contagens continuam, para que os pontos e quem as compara não se
        // percam.
        blank.history = std::mem::replace(&mut self.history, Scrollback::new(0));
        blank.history.clear();
        blank.wipes = self.wipes + 1;
        blank.alternations = self.alternations;
        blank.anchors = self.anchors;
        blank.clear_selection();
        blank.anchors_to_top();
        *self = blank;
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
        self.clear_selection();
        let blank = Row::new(self.columns, self.pen.style.erased());
        let blank = vec![blank; self.rows.len()];
        self.main = Some(Hidden {
            rows: std::mem::replace(&mut self.rows, blank),
            saved: std::mem::take(&mut self.saved),
        });
        self.modes.alternate_screen = true;
        self.alternations += 1;
    }

    /// Volta à tela principal e descarta a alternativa. Devolve falso se já
    /// estava nela.
    pub(in crate::emulator) fn leave_alternate(&mut self) -> bool {
        let Some(main) = self.main.take() else {
            return false;
        };
        self.clear_selection();
        self.rows = main.rows;
        self.saved = main.saved;
        self.modes.alternate_screen = false;
        true
    }

    pub(in crate::emulator) const fn alternations(&self) -> u64 {
        self.alternations
    }

    // Pontos do texto. Os da seleção ficam em `selection.rs`.

    /// Marca a posição do cursor.
    pub(in crate::emulator) fn set_anchor(&mut self, place: Place) {
        self.anchors[place as usize] = Some(Anchor {
            line: self.history.received() as i64 + self.pen.row as i64,
            column: self.pen.column,
        });
    }

    /// Linha do ponto, contada do começo do histórico. Zero se o texto já saiu
    /// dele.
    pub(in crate::emulator) fn anchor_line(&self, place: Place) -> Option<usize> {
        let anchor = self.anchors[place as usize]?;
        Some(usize::try_from(anchor.line - self.history.first_line()).unwrap_or(0))
    }

    /// Copia o texto do ponto até o cursor, com as linhas quebradas pela margem
    /// reunidas. O segundo valor diz se o começo já tinha sido descartado.
    pub(in crate::emulator) fn text_since(&self, place: Place) -> (Vec<Row>, bool) {
        let Some(anchor) = self.anchors[place as usize] else {
            return (Vec::new(), false);
        };
        let first = anchor.line - self.history.first_line();
        let (first, column, lost) = match usize::try_from(first) {
            Ok(first) => (first, anchor.column, false),
            Err(_) => (0, 0, true),
        };
        // Sem texto, a linha do cursor é só onde o prompt vai aparecer.
        let row = self.pen.row;
        let end = row + usize::from(!self.rows[row].is_empty());
        let history = self.history.iter();
        let screen_first = first.saturating_sub(history.len());
        let rows = history
            .skip(first)
            .chain(self.rows[..end].iter().skip(screen_first));
        (join(rows, column), lost)
    }

    /// Quantas vezes o programa pediu para apagar o histórico.
    pub(in crate::emulator) const fn wipes(&self) -> u64 {
        self.wipes
    }

    /// A tela inteira foi apagada: o que estava nela começa de novo no alto.
    fn anchors_to_top(&mut self) {
        let top = Anchor {
            line: self.history.received() as i64,
            column: 0,
        };
        for anchor in self.anchors.iter_mut().flatten() {
            if anchor.line >= top.line {
                *anchor = top;
            }
        }
    }

    /// Acompanha linhas deslocadas sem passar pelo histórico.
    fn shift_anchors(&mut self, top: usize, bottom: usize, direction: Direction, count: usize) {
        let received = self.history.received() as i64;
        // Os outros são da tela principal, que não está se movendo.
        let hidden = if self.main.is_some() {
            Place::SelectionOrigin as usize
        } else {
            0
        };
        for anchor in self.anchors[hidden..].iter_mut().flatten() {
            let Ok(row) = usize::try_from(anchor.line - received) else {
                continue;
            };
            if !(top..=bottom).contains(&row) {
                continue;
            }
            let moved = match direction {
                Direction::Up => (row - top).checked_sub(count).map(|row| top + row),
                Direction::Down => row.checked_add(count).filter(|row| *row <= bottom),
            };
            *anchor = match (moved, direction) {
                (Some(row), _) => Anchor {
                    line: received + row as i64,
                    ..*anchor
                },
                // A linha saiu da tela sem histórico para recebê-la.
                (None, Direction::Up) if top == 0 => Anchor {
                    line: received - 1,
                    column: 0,
                },
                (None, Direction::Up) => Anchor {
                    line: received + top as i64,
                    column: 0,
                },
                (None, Direction::Down) => Anchor {
                    line: received + bottom as i64,
                    column: 0,
                },
            };
        }
    }

    // Escrita.

    pub(in crate::emulator) fn print(&mut self, text: &str) {
        let charset = self.pen.charsets[self.pen.shift];
        let mut rest = text;
        while !rest.is_empty() {
            // O caso mais comum, em que cada byte ocupa uma coluna.
            let plain = if charset == Charset::Ascii && !self.insert {
                let bytes = rest.bytes();
                bytes.take_while(|byte| matches!(byte, b' '..=b'~')).count()
            } else {
                0
            };
            let (run, tail) = rest.split_at(plain);
            self.put_ascii(run.as_bytes());
            let mut characters = tail.chars();
            if let Some(character) = characters.next() {
                self.put(charset.map(character));
            }
            rest = characters.as_str();
        }
    }

    /// O mesmo que [`Self::put`] para cada byte, sem o modo de inserção, mas uma
    /// linha por vez.
    fn put_ascii(&mut self, mut text: &[u8]) {
        if let Some(&last) = text.last() {
            self.last = Some(last.into());
        }
        while !text.is_empty() {
            if self.pen.wrap_pending && self.autowrap {
                self.wrap(Wrap::Full);
            }
            let column = self.pen.column;
            let (now, later) = text.split_at(text.len().min(self.columns - column));
            self.rows[self.pen.row].write_ascii(column, now, self.pen.style);
            let end = column + now.len();
            self.pen.column = end.min(self.columns - 1);
            self.pen.wrap_pending = end == self.columns;
            text = later;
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
            self.wrap(Wrap::Full);
        }
        let style = self.pen.style;
        if self.pen.column + width > self.columns {
            // Um caractere largo não cabe na última coluna.
            if !self.autowrap || self.columns < width {
                return;
            }
            self.rows[self.pen.row].erase(self.pen.column..self.columns, style.erased());
            self.wrap(Wrap::Gap);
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

    fn wrap(&mut self, wrap: Wrap) {
        self.pen.column = 0;
        if self.rows.len() == 1 {
            // A linha vai direto para o histórico.
            self.rows[0].set_wrap(wrap);
        }
        if self.index() && self.pen.row > 0 {
            self.rows[self.pen.row - 1].set_wrap(wrap);
        }
    }

    // Movimento.

    /// Registra se o evento aplicado foi CR.
    pub(in crate::emulator) const fn set_returned(&mut self, returned: bool) {
        self.line_break = if returned {
            LineBreak::Returned
        } else {
            LineBreak::None
        };
    }

    /// Conclui uma quebra de linha interrompida por uma mudança de largura. O CR
    /// deixou o cursor no começo de uma linha da tela que já não existe, então o
    /// LF parte do fim do texto redistribuído, e não do meio dele.
    pub(in crate::emulator) fn finish_line_break(&mut self) {
        if self.line_break == LineBreak::Split {
            while self.pen.row + 1 < self.rows.len() && self.rows[self.pen.row].is_wrapped() {
                self.pen.row += 1;
            }
            self.set_column(0);
        }
    }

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
        let everything = match extent {
            Extent::ToEnd => (row, self.pen.column) == (0, 0),
            Extent::ToStart => false,
            Extent::All => true,
        };
        if everything {
            self.clear_selection_on_screen();
            if self.main.is_none() {
                self.anchors_to_top();
            }
        }
        self.erase_line(extent);
        for row in &mut self.rows[others] {
            row.erase(0..self.columns, self.pen.style.erased());
        }
        if self.rows[0].cells().iter().all(Cell::is_blank) {
            self.detach(0);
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
            self.shift_anchors(self.pen.row, bottom, direction, count);
            self.shift(self.pen.row..=bottom, direction, count);
            self.detach(self.pen.row);
        }
    }

    /// Rola a região. O que sai pelo começo da tela principal vai para o
    /// histórico, mesmo que a região não chegue ao fim da tela, como no xterm.
    pub(in crate::emulator) fn scroll(&mut self, direction: Direction, count: usize) {
        let (top, bottom) = self.region;
        let kept = matches!(direction, Direction::Up)
            && top == 0
            && self.main.is_none()
            && self.history.line_limit() > 0;
        if kept {
            let below = self.history.received() as i64 + bottom as i64;
            for row in self.rows[..=bottom].iter_mut().take(count) {
                self.history.push(row.archive());
            }
            // As linhas abaixo da região não se moveram, mas a contagem sim.
            for anchor in self.anchors.iter_mut().flatten() {
                if anchor.line > below {
                    anchor.line += count.min(bottom + 1) as i64;
                }
            }
        } else {
            self.shift_anchors(top, bottom, direction, count);
        }
        self.shift(top..=bottom, direction, count);
        // Rolar tudo separa o histórico da tela. Com uma linha só, quem decide é
        // a quebra.
        if !kept || (count > bottom && bottom > 0) {
            self.detach(top);
        }
    }

    /// A linha deixa de ser continuação da anterior.
    fn detach(&mut self, row: usize) {
        if let Some(above) = row.checked_sub(1) {
            self.rows[above].set_wrap(Wrap::None);
        } else if self.main.is_none() {
            self.history.end_last();
        }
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
            rows[last].set_wrap(Wrap::None);
        }
        for row in &mut rows[fresh] {
            row.erase(0..self.columns, self.pen.style.erased());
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

/// Ajusta a tela principal e o histórico ao novo tamanho. O primeiro cursor é o
/// que precisa continuar visível.
fn fit(
    history: &mut Scrollback,
    rows: &mut Vec<Row>,
    [cursor, saved]: [&mut Pen; 2],
    anchors: &mut Anchors,
    columns: usize,
    height: usize,
    reflowed: bool,
) {
    let previous = rows.len();
    // Linhas vazias depois do cursor são só espaço livre.
    let empty = rows[cursor.row + 1..]
        .iter()
        .rev()
        .take_while(|row| row.is_empty())
        .count();
    rows.truncate(previous - empty);
    let full = empty == 0;

    let oldest = history.first_line();
    let mut lines = history.take();
    let top = lines.len();
    let below = (saved.row + 1).saturating_sub(rows.len());
    let mark = |pen: &Pen| Mark {
        row: top + pen.row,
        column: pen.column + usize::from(pen.wrap_pending),
    };
    // Depois do último texto só há espaço livre.
    let last = top + rows.len() - 1;
    let [prompt, output, origin, head] = anchors.map(|anchor| {
        let anchor = anchor.unwrap_or(Anchor {
            line: oldest,
            column: 0,
        });
        Mark {
            row: usize::try_from(anchor.line - oldest).map_or(0, |row| row.min(last)),
            column: anchor.column,
        }
    });
    let mut marks = [
        mark(cursor),
        Mark {
            row: top + saved.row - below,
            ..mark(saved)
        },
        Mark {
            row: top,
            column: 0,
        },
        prompt,
        output,
        origin,
        head,
    ];
    lines.extend(rows.drain(..));
    if reflowed {
        lines = reflow(lines, columns, &mut marks);
    }

    let [cursor_mark, saved_mark, top_mark, anchor_marks @ ..] = marks;
    let needed = lines.len().saturating_sub(height);
    let first = if full {
        needed
    } else {
        needed.max(top_mark.row)
    };
    let first = first.min(cursor_mark.row);
    let mut visible = lines.split_off(first);
    if visible.len() > height {
        visible.truncate(height);
        visible[height - 1].set_wrap(Wrap::None);
    }
    rows.extend(visible);
    for row in rows.iter_mut() {
        row.resize(columns);
    }
    rows.resize_with(height, || Row::new(columns, Style::default()));
    let bottom = first + height - 1;
    let renumbered = history.received() as i64 - first as i64;
    history.restore(lines);
    for (anchor, mark) in anchors.iter_mut().zip(anchor_marks) {
        if let Some(anchor) = anchor {
            *anchor = if anchor.line < oldest {
                // Continua antes de tudo que restou.
                Anchor {
                    line: renumbered - 1,
                    column: 0,
                }
            } else if mark.row > bottom {
                // A linha dele, abaixo do cursor, não coube na nova altura.
                Anchor {
                    line: renumbered + bottom as i64,
                    column: 0,
                }
            } else {
                Anchor {
                    line: renumbered + mark.row as i64,
                    column: mark.column,
                }
            };
        }
    }

    for (pen, mark, below) in [(cursor, cursor_mark, 0), (saved, saved_mark, below)] {
        pen.row = (mark.row + below).saturating_sub(first).min(height - 1);
        pen.wrap_pending = mark.column >= columns;
        pen.column = mark.column.min(columns - 1);
    }
}

/// Corta ou completa a tela alternativa. O primeiro cursor decide quais linhas
/// saem.
fn crop<const N: usize>(lines: &mut Vec<Row>, pens: [&mut Pen; N], columns: usize, rows: usize) {
    let hidden = pens
        .first()
        .map_or(0, |pen| (pen.row + 1).saturating_sub(rows));
    lines.drain(..hidden);
    lines.truncate(rows);
    for row in lines.iter_mut() {
        if row.cells().len() != columns {
            row.resize(columns);
            row.set_wrap(Wrap::None);
        }
    }
    if let Some(last) = lines.last_mut() {
        last.set_wrap(Wrap::None);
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
