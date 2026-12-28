//! Estado de uma sessão, alterado sempre sob a mesma trava.

use std::sync::Arc;

use super::{TerminalSnapshot, marks::Mark};
use crate::emulator::{
    Block, TerminalConfig, TerminalError, TerminalSize,
    block::Blocks,
    grid::{Cursor, Place, Position, Query, Row, Screen, SelectionMode, TextRange},
    vt::{Event, Parser, interpret},
};

/// Caracteres guardados de um título. O resto é cortado.
const TITLE_LIMIT: usize = 1024;

pub(super) struct Model {
    parser: Parser,
    screen: Screen,
    title: String,
    /// `None` se a captura está desligada.
    blocks: Option<Blocks>,
    /// Linhas entre o fim e a visão.
    offset: usize,
    revision: u64,
}

/// O que um trecho da saída pediu além de mudar a tela.
#[derive(Default)]
pub(super) struct Effects {
    pub replies: Vec<u8>,
    pub title: Option<String>,
    pub bell: bool,
    /// A lista de blocos mudou.
    pub blocks: bool,
}

impl Model {
    pub fn new(config: TerminalConfig) -> Result<Self, TerminalError> {
        Ok(Self {
            parser: Parser::new(),
            screen: Screen::with_history(config.size, config.history_lines)?,
            title: String::new(),
            blocks: config.capture_blocks.then(Blocks::default),
            offset: 0,
            revision: 0,
        })
    }

    pub const fn screen(&self) -> &Screen {
        &self.screen
    }

    pub fn advance(&mut self, bytes: &[u8], effects: &mut Effects) {
        let received = self.screen.history_received();
        let screen = &mut self.screen;
        let blocks = &mut self.blocks;
        self.parser.advance(bytes, |event| match event {
            Event::Control(0x07) => effects.bell = true,
            Event::Osc(data) => {
                if let Some(text) = title(data) {
                    effects.title = Some(text);
                } else if let (Some(blocks), Some(mark)) = (&mut *blocks, Mark::parse(data)) {
                    effects.blocks |= blocks.mark(mark, screen);
                }
            }
            event => {
                let wipes = screen.wipes();
                interpret(screen, event, &mut effects.replies);
                if screen.wipes() != wipes
                    && let Some(blocks) = &mut *blocks
                {
                    effects.blocks |= blocks.clear();
                }
            }
        });
        if let Some(title) = &effects.title {
            self.title.clone_from(title);
        }
        if self.offset > 0 {
            // Quem está lendo o histórico continua vendo as mesmas linhas.
            let added = self.screen.history_received() - received;
            self.offset = self
                .offset
                .saturating_add(usize::try_from(added).unwrap_or(usize::MAX));
        }
        self.changed();
    }

    pub fn resize(&mut self, size: TerminalSize) -> Result<(), TerminalError> {
        self.screen.resize(size)?;
        self.changed();
        Ok(())
    }

    /// Move a visão. Positivo sobe para o histórico. Devolve se ela mudou.
    pub fn scroll(&mut self, lines: isize) -> bool {
        let previous = self.offset;
        if !self.screen.modes().alternate_screen {
            self.offset = previous.saturating_add_signed(lines);
        }
        self.changed_from(previous)
    }

    pub fn scroll_to_end(&mut self) -> bool {
        let previous = std::mem::take(&mut self.offset);
        self.changed_from(previous)
    }

    /// Leva a visão até uma linha, se ela não está visível. Devolve se mudou.
    pub fn scroll_to(&mut self, line: i64) -> bool {
        let previous = self.offset;
        let height = self.screen.rows().len() as i64;
        let received = self.screen.history_received() as i64;
        let top = received - previous as i64;
        if !self.screen.modes().alternate_screen && !(top..top + height).contains(&line) {
            let above = received.saturating_sub(line).saturating_add(height / 2);
            self.offset = usize::try_from(above).unwrap_or(0);
        }
        self.changed_from(previous)
    }

    pub fn start_selection(&mut self, origin: Position, mode: SelectionMode) {
        self.screen.start_selection(origin, mode);
        self.changed();
    }

    pub fn extend_selection(&mut self, head: Position) {
        self.screen.extend_selection(head);
        self.changed();
    }

    pub fn select_all(&mut self) {
        self.screen.select_all();
        self.changed();
    }

    /// Devolve se havia uma seleção.
    pub fn clear_selection(&mut self) -> bool {
        let cleared = self.screen.clear_selection();
        self.revision += u64::from(cleared);
        cleared
    }

    pub fn selected_text(&self) -> Option<String> {
        let text = self.screen.text(self.screen.selection()?);
        (!text.is_empty()).then_some(text)
    }

    pub fn find(&self, query: &Query) -> Vec<TextRange> {
        self.screen.find(query)
    }

    fn changed_from(&mut self, previous: usize) -> bool {
        self.offset = self.offset.min(self.screen.history().len());
        let changed = self.offset != previous;
        self.revision += u64::from(changed);
        changed
    }

    fn changed(&mut self) {
        self.offset = self.offset.min(self.screen.history().len());
        self.revision += 1;
    }

    pub fn blocks(&self) -> Vec<Arc<Block>> {
        self.blocks.as_ref().map(Blocks::list).unwrap_or_default()
    }

    pub fn snapshot(&self) -> TerminalSnapshot {
        let screen = &self.screen;
        let height = screen.rows().len();
        // A tela alternativa não tem histórico, mas a visão da principal é
        // mantida para a volta.
        let (history_len, offset) = if screen.modes().alternate_screen {
            (0, 0)
        } else {
            (screen.history().len(), self.offset)
        };
        let above = screen.history().skip(history_len - offset).take(height);
        let rows: Vec<Row> = above
            .map(|row| row.widened(screen.columns()))
            .chain(screen.rows().iter().cloned())
            .take(height)
            .collect();
        let cursor = screen.cursor();
        TerminalSnapshot {
            rows,
            columns: screen.columns(),
            cursor: (cursor.row + offset < height).then(|| Cursor {
                row: cursor.row + offset,
                ..cursor
            }),
            modes: *screen.modes(),
            title: self.title.clone(),
            history_len,
            scroll_offset: offset,
            live_start: (!screen.modes().alternate_screen)
                .then(|| screen.anchor_line(Place::Prompt))
                .flatten(),
            first_line: screen.history_received() as i64 - offset as i64,
            selection: screen.selection(),
            running: self.blocks.as_ref().and_then(Blocks::running),
            revision: self.revision,
        }
    }
}

/// Título pedido por OSC 0 ou 2, sem caracteres de controle.
fn title(data: &[u8]) -> Option<String> {
    let text = data.strip_prefix(b"0;").or(data.strip_prefix(b"2;"))?;
    let text = String::from_utf8_lossy(text);
    let visible = text.chars().filter(|ch| !ch.is_control());
    Some(visible.take(TITLE_LIMIT).collect())
}
