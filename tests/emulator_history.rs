//! Histórico da tela principal e redistribuição do texto ao mudar o tamanho.

use proptest::{collection::vec, prelude::*};
use rats_terminal::emulator::{
    TerminalSize,
    grid::{CellWidth, Row, Screen},
    vt::{Parser, interpret},
};

fn size(columns: u16, rows: u16) -> TerminalSize {
    TerminalSize::new(columns, rows).unwrap()
}

fn feed(screen: &mut Screen, input: &str) {
    Parser::new().advance(input.as_bytes(), |event| {
        interpret(screen, event, &mut Vec::new());
    });
}

fn run(columns: u16, rows: u16, input: &str) -> Screen {
    let mut screen = Screen::with_history(size(columns, rows), 100).unwrap();
    feed(&mut screen, input);
    screen
}

fn texts<'a>(rows: impl IntoIterator<Item = &'a Row>) -> Vec<String> {
    rows.into_iter().map(Row::text).collect()
}

#[track_caller]
fn check(screen: &Screen, history: &[&str], rows: &[&str], cursor: (usize, usize)) {
    assert_eq!(texts(screen.history()), history, "histórico");
    assert_eq!(texts(screen.rows()), rows, "tela");
    assert_eq!(
        (screen.cursor().row, screen.cursor().column),
        cursor,
        "cursor"
    );
}

/// A saída do kernel pode chegar cortada entre o CR e o LF.
#[test]
fn a_line_break_split_by_a_resize_stays_whole() {
    for (from, to, rows) in [
        (4, 8, ["abcdef", "x", "", ""]),
        (8, 4, ["abcd", "ef", "x", ""]),
        (3, 2, ["ab", "cd", "ef", "x"]),
    ] {
        let mut screen = run(from, 4, "abcdef\r");
        screen.resize(size(to, 4)).unwrap();
        feed(&mut screen, "\nx");
        assert_eq!(texts(screen.rows()), rows, "{from} para {to}");
    }
    // Sem o LF, o programa continua a escrever onde estava.
    let mut screen = run(8, 3, "abcdef\r");
    screen.resize(size(4, 3)).unwrap();
    feed(&mut screen, "x");
    check(&screen, &[], &["xbcd", "ef", ""], (0, 1));
}

#[test]
fn keeps_what_leaves_the_top_of_the_main_screen() {
    check(
        &run(4, 2, "a\r\nb\r\nc\r\nd"),
        &["a", "b"],
        &["c", "d"],
        (1, 1),
    );
    check(&run(4, 2, "a\r\nb\x1b[9S"), &["a", "b"], &["", ""], (1, 1));
    // A região começa no alto da tela.
    let screen = run(4, 3, "a\r\nb\r\nc\x1b[1;2r\x1b[2H\n");
    check(&screen, &["a"], &["b", "", "c"], (1, 0));
    // Não vão para o histórico: região mais abaixo, remoção de linhas, rolagem
    // para baixo e tela alternativa.
    for input in [
        "a\r\nb\r\nc\x1b[2;3r\x1b[3H\n\n",
        "a\r\nb\r\nc\x1b[H\x1b[2M",
        "a\r\nb\r\nc\x1b[2T",
        "\x1b[?1049ha\r\nb\r\nc\r\nd",
    ] {
        assert_eq!(run(4, 3, input).history().len(), 0, "{input:?}");
    }
    // Sem histórico, as linhas são perdidas.
    let mut screen = Screen::new(size(4, 2)).unwrap();
    feed(&mut screen, "a\r\nb\r\nc");
    check(&screen, &[], &["b", "c"], (1, 1));
}

#[test]
fn history_has_limits() {
    let mut screen = Screen::with_history(size(4, 1), 3).unwrap();
    feed(&mut screen, "1\r\n2\r\n3\r\n4\r\n5\r\n6");
    check(&screen, &["3", "4", "5"], &["6"], (0, 1));

    // Só o conteúdo ocupa espaço.
    let screen = run(80, 1, "ab\r\n\r\n\x1b[44m\x1b[Kx\x1b[m\r\n");
    let cells: Vec<_> = screen.history().map(|row| row.cells().len()).collect();
    assert_eq!(cells, [2, 0, 80]);

    let mut screen = Screen::with_history(size(1000, 1), usize::MAX).unwrap();
    let line = format!("{}\r\n", "x".repeat(1000));
    feed(
        &mut screen,
        &line.repeat(Screen::HISTORY_CELL_LIMIT / 1000 + 7),
    );
    assert_eq!(screen.history().len(), Screen::HISTORY_CELL_LIMIT / 1000);
}

#[test]
fn programs_can_clear_the_history() {
    check(&run(4, 1, "a\r\nb\x1b[3J"), &[], &["b"], (0, 1));
    check(&run(4, 1, "a\r\nb\x1bc"), &[], &[""], (0, 0));
    // O limite continua valendo depois do reinício.
    check(&run(4, 1, "\x1bca\r\nb"), &["a"], &["b"], (0, 1));
}

#[test]
fn reflows_the_screen_and_the_history() {
    let mut screen = run(6, 2, "abcdefghij\r\nxy");
    check(&screen, &["abcdef"], &["ghij", "xy"], (1, 2));
    screen.resize(size(4, 2)).unwrap();
    check(&screen, &["abcd", "efgh"], &["ij", "xy"], (1, 2));
    screen.resize(size(20, 2)).unwrap();
    check(&screen, &[], &["abcdefghij", "xy"], (1, 2));

    // O cursor continua no mesmo caractere.
    let mut screen = run(6, 3, "abcdefghi\x1b[1;5H");
    screen.resize(size(3, 3)).unwrap();
    check(&screen, &[], &["abc", "def", "ghi"], (1, 1));
    // E a quebra pendente existe só na margem.
    let mut screen = run(4, 2, "abcd");
    screen.resize(size(6, 2)).unwrap();
    check(&screen, &[], &["abcd", ""], (0, 4));
    screen.resize(size(2, 2)).unwrap();
    check(&screen, &[], &["ab", "cd"], (1, 1));
    feed(&mut screen, "e");
    check(&screen, &["ab"], &["cd", "e"], (1, 1));
}

#[test]
fn reflow_does_not_invent_or_lose_spaces() {
    // A coluna que sobra antes de um caractere largo não faz parte do texto.
    let mut screen = run(4, 2, "abc世x");
    check(&screen, &[], &["abc", "世x"], (1, 3));
    screen.resize(size(8, 2)).unwrap();
    check(&screen, &[], &["abc世x", ""], (0, 6));
    screen.resize(size(4, 2)).unwrap();
    check(&screen, &[], &["abc", "世x"], (1, 3));
    // Já um espaço escrito faz.
    let mut screen = run(4, 2, "abc 世x");
    screen.resize(size(8, 2)).unwrap();
    check(&screen, &[], &["abc 世x", ""], (0, 7));
    // Também quando a linha vai direto para o histórico.
    let mut screen = run(4, 1, "abc世x");
    screen.resize(size(8, 1)).unwrap();
    check(&screen, &[], &["abc世x"], (0, 6));
    // O fundo pintado até a margem não vira linhas novas.
    let mut screen = run(6, 3, "\x1b[41mab\x1b[K\x1b[m\r\nx");
    screen.resize(size(3, 3)).unwrap();
    check(&screen, &[], &["ab", "x", ""], (1, 1));
    // Um caractere largo não cabe em uma coluna.
    let mut screen = run(4, 2, "世a");
    screen.resize(size(1, 2)).unwrap();
    assert!(screen.rows().iter().all(|row| row.cells().len() == 1));
}

#[test]
fn lines_come_back_only_to_a_full_screen() {
    let mut screen = run(4, 2, "a\r\nb\r\nc\r\nd");
    screen.resize(size(4, 3)).unwrap();
    check(&screen, &["a"], &["b", "c", "d"], (2, 1));
    screen.resize(size(4, 5)).unwrap();
    check(&screen, &[], &["a", "b", "c", "d", ""], (3, 1));
    // Depois de limpar a tela, o que o usuário tirou da vista não reaparece.
    let mut screen = run(4, 2, "a\r\nb\r\nc\r\nd\x1b[H\x1b[2J$ ");
    screen.resize(size(6, 4)).unwrap();
    check(&screen, &["a", "b"], &["$", "", "", ""], (0, 2));
}

#[test]
fn unrelated_lines_are_not_joined() {
    for input in [
        // O começo da linha está no histórico, e a continuação foi trocada.
        "abcdefghijkl\x1b[H\x1b[2Jxy",
        "abcdefghijkl\x1b[H\x1b[Mxy",
        "abcdefghijkl\x1b[H\x1b[Lxy",
        "abcdefghijkl\x1b[H\x1bMxy",
        "abcdefghijkl\x1b[2Sxy",
    ] {
        let mut screen = run(4, 2, input);
        assert_eq!(screen.history().next().unwrap().text(), "abcd");
        screen.resize(size(12, 2)).unwrap();
        let all = texts(screen.history().chain(screen.rows()));
        assert!(
            !all.iter()
                .any(|line| line.contains('d') && line.contains('x')),
            "{input:?}: {all:?}"
        );
    }
}

#[test]
fn the_alternate_screen_is_cropped_and_the_main_one_reflows() {
    let mut screen = run(6, 2, "abcdefgh\x1b[?1049h\x1b[Hvimvim\r\nfim");
    screen.resize(size(4, 2)).unwrap();
    check(&screen, &[], &["vimv", "fim"], (1, 3));
    feed(&mut screen, "\x1b[?1049l");
    check(&screen, &[], &["abcd", "efgh"], (1, 3));
    screen.resize(size(8, 2)).unwrap();
    check(&screen, &[], &["abcdefgh", ""], (0, 7));
}

#[test]
fn a_cut_line_does_not_continue() {
    // O cursor no alto obriga a cortar o fim do texto.
    let mut screen = run(6, 2, "abcdef\x1b[H");
    screen.resize(size(2, 2)).unwrap();
    check(&screen, &[], &["ab", "cd"], (0, 0));
    let wrapped: Vec<_> = screen.rows().iter().map(Row::is_wrapped).collect();
    assert_eq!(wrapped, [true, false]);

    let mut screen = run(4, 3, "\x1b[?1049h\x1b[Habcdef");
    screen.resize(size(6, 3)).unwrap();
    check(&screen, &[], &["abcd", "ef", ""], (1, 2));
    assert!(!screen.rows()[0].is_wrapped());
}

/// Texto lógico: histórico e tela, com as linhas quebradas pela margem juntas.
fn logical(screen: &Screen) -> Vec<String> {
    let mut lines = vec![String::new()];
    let rows: Vec<_> = screen.history().chain(screen.rows()).collect();
    for (index, row) in rows.iter().enumerate() {
        let line = lines.last_mut().unwrap();
        let mut cells = row.cells();
        let next = rows.get(index + 1).and_then(|row| row.cells().first());
        if row.is_wrapped() {
            // Sem espaços no texto gerado, um só pode ser sobra da margem.
            if let [rest @ .., last] = cells
                && last.character() == ' '
                && last.width() == CellWidth::Narrow
            {
                assert_eq!(next.unwrap().width(), CellWidth::Wide);
                cells = rest;
            }
        }
        for cell in cells {
            if cell.width() != CellWidth::Spacer {
                line.push(cell.character());
                line.push_str(cell.combining());
            }
        }
        if !row.is_wrapped() {
            line.truncate(line.trim_end().len());
            lines.push(String::new());
        }
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

/// O que está sob o cursor, ou logo antes dele no fim do texto.
fn before_cursor(screen: &Screen) -> Option<char> {
    let cursor = screen.cursor();
    let cells = screen.rows()[cursor.row].cells();
    let column = cells[..=cursor.column]
        .iter()
        .rposition(|cell| cell.character() != ' ')?;
    Some(cells[column].character())
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::with_cases(2000) })]

    #[test]
    fn resizing_keeps_the_text(
        lines in vec("[a-z世界🐀é]{0,30}", 1..12),
        sizes in vec((2..24_u16, 1..8_u16), 2..6),
    ) {
        let text = format!("{}!", lines.join("\r\n"));
        let mut screen = Screen::with_history(size(sizes[0].0, sizes[0].1), 10_000).unwrap();
        feed(&mut screen, &text);
        let expected = logical(&screen);
        prop_assert_eq!(expected.join("\r\n"), text);
        for (columns, rows) in &sizes[1..] {
            screen.resize(size(*columns, *rows)).unwrap();
            prop_assert_eq!(logical(&screen), expected.clone());
            prop_assert_eq!(before_cursor(&screen), Some('!'));
            for row in screen.rows() {
                prop_assert_eq!(row.cells().len(), usize::from(*columns));
            }
        }
        // O programa continua escrevendo de onde estava.
        feed(&mut screen, "?");
        let last = logical(&screen).pop().unwrap();
        prop_assert!(last.ends_with("!?"), "{}", last);
    }
}
