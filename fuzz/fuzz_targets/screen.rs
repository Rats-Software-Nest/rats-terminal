//! Nenhuma entrada pode quebrar a tela. Os dois primeiros bytes escolhem o
//! tamanho, e os dois últimos, o tamanho para o qual ela muda no fim. O segundo
//! escolhe também o limite do histórico.
#![no_main]

use libfuzzer_sys::fuzz_target;
use rats_terminal::emulator::{
    TerminalSize,
    grid::{Cell, CellWidth, Screen},
    vt::{Parser, interpret},
};

fn size(columns: u8, rows: u8) -> TerminalSize {
    TerminalSize::new(u16::from(columns % 32) + 1, u16::from(rows % 16) + 1).unwrap()
}

fn check(screen: &Screen) {
    let cursor = screen.cursor();
    assert!(cursor.row < screen.rows().len() && cursor.column < screen.columns());
    for row in screen.rows() {
        assert_eq!(row.cells().len(), screen.columns());
    }
    for row in screen.history().chain(screen.rows()) {
        let cells = row.cells();
        assert!(cells.len() <= screen.columns());
        assert_ne!(cells.first().map(Cell::width), Some(CellWidth::Spacer));
        for (column, cell) in cells.iter().enumerate() {
            let next = cells.get(column + 1).map(Cell::width);
            assert_eq!(
                cell.width() == CellWidth::Wide,
                next == Some(CellWidth::Spacer)
            );
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let [columns, rows, bytes @ .., new_columns, new_rows] = data else {
        return;
    };
    let mut screen = Screen::with_history(size(*columns, *rows), usize::from(rows / 16)).unwrap();
    Parser::new().advance(bytes, |event| {
        interpret(&mut screen, event, &mut Vec::new())
    });
    check(&screen);
    screen.resize(size(*new_columns, *new_rows)).unwrap();
    check(&screen);
    // Repetir o tamanho não muda o texto.
    let cells = |screen: &Screen| -> Vec<Cell> {
        let rows = screen.history().chain(screen.rows());
        rows.flat_map(|row| row.cells()).cloned().collect()
    };
    let before = cells(&screen);
    screen.resize(size(*new_columns, *new_rows)).unwrap();
    assert!(cells(&screen) == before);
    Parser::new().advance(bytes, |event| {
        interpret(&mut screen, event, &mut Vec::new())
    });
    check(&screen);
});
