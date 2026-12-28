//! Marcas do shell em qualquer ordem, com mudanças de tamanho no meio. Os dois
//! primeiros bytes escolhem o tamanho e o histórico. O byte 0xFF, que nunca faz
//! parte do texto, muda o tamanho conforme os dois seguintes.
#![no_main]

use std::num::NonZeroU16;

use libfuzzer_sys::fuzz_target;
use rats_terminal::emulator::{
    TerminalConfig, TerminalSession, TerminalSize,
    grid::{Cell, CellWidth, Position, Query, SelectionMode},
};

fn size(columns: u8, rows: u8) -> TerminalSize {
    TerminalSize::new(u16::from(columns % 32) + 1, u16::from(rows % 16) + 1).unwrap()
}

fuzz_target!(|data: &[u8]| {
    let [columns, rows, bytes @ ..] = data else {
        return;
    };
    let mut config = TerminalConfig::new(size(*columns, *rows));
    config.history_lines = usize::from(rows / 16);
    let (session, mut transport) = TerminalSession::detached(config).unwrap();
    let mut parts = bytes.split(|byte| *byte == 0xFF);
    transport.output.feed(parts.next().unwrap_or_default());
    for part in parts {
        let [columns, rows, text @ ..] = part else {
            continue;
        };
        session.resize(size(*columns, *rows)).unwrap();
        // Uma seleção que atravessa as mudanças seguintes.
        let mode = match rows % 3 {
            0 => SelectionMode::Character,
            1 => SelectionMode::Word,
            _ => SelectionMode::Line,
        };
        let origin = Position {
            line: i64::from(*rows) - 16,
            column: usize::from(*columns),
        };
        session.start_selection(origin, mode);
        session.extend_selection(session.snapshot().position(1, 1));
        transport.output.feed(text);
        if let Some(range) = session.snapshot().selection() {
            assert!(range.start <= range.end);
            assert!(range.end.column < session.snapshot().columns());
        }
        session.selected_text();
    }
    if let Some(text) = bytes
        .get(..2)
        .and_then(|text| std::str::from_utf8(text).ok())
    {
        for range in session.find(&Query::new(text)) {
            assert!(range.start <= range.end);
        }
    }

    let snapshot = session.snapshot();
    if let Some(start) = snapshot.live_start() {
        assert!(start < snapshot.history_len() + snapshot.rows().len());
    }
    let width = NonZeroU16::new(u16::from(columns % 32) + 2).unwrap();
    let mut last = 0;
    for block in session.blocks() {
        assert!(block.id() > last);
        last = block.id();
        assert!(block.lines().iter().all(|line| !line.is_wrapped()));
        for row in block.rows(width) {
            let cells = row.cells();
            assert!(cells.len() <= usize::from(width.get()));
            assert_ne!(cells.first().map(Cell::width), Some(CellWidth::Spacer));
        }
    }
});
