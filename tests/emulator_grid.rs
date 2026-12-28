//! A tela é conferida por casos diretos, por snapshots e contra o
//! `alacritty_terminal`, usado só como oráculo (D03.1).

use std::fmt::Write;

use alacritty_terminal::{
    Term,
    event::VoidListener,
    grid::Dimensions,
    index::{Column, Line},
    term::{Config, cell::Flags},
    vte::ansi::{Color as AnsiColor, NamedColor, Processor},
};
use proptest::{collection::vec, prelude::*, sample::select};
use rats_terminal::emulator::{
    TerminalError, TerminalSize,
    grid::{Cell, CellWidth, Color, Screen, Style, Underline},
    vt::{Parser, interpret},
};

fn size(columns: u16, rows: u16) -> TerminalSize {
    TerminalSize::new(columns, rows).unwrap()
}

fn feed(screen: &mut Screen, bytes: &[u8]) {
    Parser::new().advance(bytes, |event| interpret(screen, event, &mut Vec::new()));
}

fn run(columns: u16, rows: u16, input: &str) -> Screen {
    let mut screen = Screen::new(size(columns, rows)).unwrap();
    feed(&mut screen, input.as_bytes());
    screen
}

fn lines(screen: &Screen) -> Vec<String> {
    screen.rows().iter().map(|row| row.text()).collect()
}

fn position(screen: &Screen) -> (usize, usize) {
    (screen.cursor().row, screen.cursor().column)
}

fn wrapped(screen: &Screen) -> Vec<bool> {
    screen.rows().iter().map(|row| row.is_wrapped()).collect()
}

#[track_caller]
fn check(input: &str, expected: [&str; 4], cursor: (usize, usize)) {
    let screen = run(6, 4, input);
    assert_eq!(lines(&screen), expected, "{input:?}");
    assert_eq!(position(&screen), cursor, "{input:?}");
    assert_consistent(&screen);
}

/// Quatro linhas cheias, com o cursor no início.
const FULL: &str = "aaaaaa\r\nbbbbbb\r\ncccccc\r\ndddddd\x1b[H";

fn full(input: &str) -> String {
    format!("{FULL}{input}")
}

#[test]
fn wraps_only_when_the_next_character_arrives() {
    check("abcdef", ["abcdef", "", "", ""], (0, 5));
    check("abcdefg", ["abcdef", "g", "", ""], (1, 1));
    check("abcdef\r\ng", ["abcdef", "g", "", ""], (1, 1));
    // Movimentos desfazem a quebra pendente.
    check("abcdef\x1b[Cg", ["abcdeg", "", "", ""], (0, 5));
    check("abcdef\x08g", ["abcdgf", "", "", ""], (0, 5));
    check("abcdef\ng", ["abcdef", "     g", "", ""], (1, 5));
    check("abcdef\tg", ["abcdef", "g", "", ""], (1, 1));
    // Salvar o cursor guarda também a quebra pendente.
    check("abcdef\x1b7\x1b[H\x1b8g", ["abcdef", "g", "", ""], (1, 1));
    check("\x1b[?7labcdefgh", ["abcdeh", "", "", ""], (0, 5));
    check("\x1b[?7lab\x1b[?7hcdefg", ["abcdef", "g", "", ""], (1, 1));
}

#[test]
fn records_which_lines_continue() {
    assert_eq!(
        wrapped(&run(3, 3, "abcdefg")),
        [true, true, false],
        "quebras na margem"
    );
    assert_eq!(wrapped(&run(3, 3, "abc\r\ndef\r\n")), [false; 3]);
    // A rolagem leva a marca junto.
    assert_eq!(wrapped(&run(3, 2, "abcdefg")), [true, false]);
    // Reescrever a última coluna desfaz a continuação.
    assert_eq!(wrapped(&run(3, 3, "abcd\x1b[1;3Hx")), [false; 3]);
    assert_eq!(wrapped(&run(3, 3, "abcd\x1b[H\x1b[K")), [false; 3]);
    // A linha seguinte saiu do lugar.
    assert_eq!(wrapped(&run(3, 3, "abcd\x1b[L")), [false; 3]);
    assert_eq!(wrapped(&run(3, 3, "abcd\x1b[M")), [false; 3]);
}

#[test]
fn moves_the_cursor_within_the_screen() {
    let at = |input: &str| position(&run(20, 10, input));
    assert_eq!(at("\x1b[5;7H"), (4, 6));
    assert_eq!(at("\x1b[5;7H\x1b[2A\x1b[3C"), (2, 9));
    assert_eq!(at("\x1b[5;7H\x1b[B\x1b[0D"), (5, 5));
    assert_eq!(at("\x1b[5;7H\x1b[2E"), (6, 0));
    assert_eq!(at("\x1b[5;7H\x1b[2F"), (2, 0));
    assert_eq!(at("\x1b[5;7H\x1b[3G"), (4, 2));
    assert_eq!(at("\x1b[5;7H\x1b[3d"), (2, 6));
    assert_eq!(at("\x1b[99;99H"), (9, 19));
    assert_eq!(at("\x1b[99;99H\x1b[65535A\x1b[65535D"), (0, 0));
    assert_eq!(at("\x1b[5;7H\x1b[H"), (0, 0));
    assert_eq!(at("\x1b[5;7H\x1b7\x1b[H\x1b8"), (4, 6));
    assert_eq!(at("\x1b[5;7H\x1b[s\x1b[H\x1b[u"), (4, 6));
    assert_eq!(at("\x1b[5;7H\x1b8"), (0, 0));
    assert_eq!(at("\x1b[5;7H\x1bE"), (5, 0));
}

#[test]
fn stops_at_tabs() {
    let column = |input: &str| run(20, 1, input).cursor().column;
    assert_eq!(column("\t"), 8);
    assert_eq!(column("\t\t"), 16);
    assert_eq!(column("\t\t\t\t"), 19);
    assert_eq!(column("\x1b[2I"), 16);
    assert_eq!(column("\x1b[18G\x1b[Z"), 16);
    assert_eq!(column("\x1b[18G\x1b[9Z"), 0);
    assert_eq!(column("\x1b[4G\x1bH\r\t"), 3);
    assert_eq!(column("\x1b[9G\x1b[g\r\t"), 16);
    assert_eq!(column("\x1b[3g\t"), 19);
}

#[test]
fn erases_parts_of_the_screen() {
    let at = "\x1b[2;3H";
    let after = |sequence: &str| full(&format!("{at}{sequence}"));
    let cursor = (1, 2);
    check(
        &after("\x1b[K"),
        ["aaaaaa", "bb", "cccccc", "dddddd"],
        cursor,
    );
    check(
        &after("\x1b[1K"),
        ["aaaaaa", "   bbb", "cccccc", "dddddd"],
        cursor,
    );
    check(
        &after("\x1b[2K"),
        ["aaaaaa", "", "cccccc", "dddddd"],
        cursor,
    );
    check(&after("\x1b[J"), ["aaaaaa", "bb", "", ""], cursor);
    check(
        &after("\x1b[1J"),
        ["", "   bbb", "cccccc", "dddddd"],
        cursor,
    );
    check(&after("\x1b[2J"), [""; 4], cursor);
    check(
        &after("\x1b[2X"),
        ["aaaaaa", "bb  bb", "cccccc", "dddddd"],
        cursor,
    );
    // Só o histórico, que ainda não existe, e a forma seletiva.
    let same = ["aaaaaa", "bbbbbb", "cccccc", "dddddd"];
    check(&after("\x1b[3J"), same, cursor);
    check(&after("\x1b[?J"), same, cursor);
}

#[test]
fn erasing_keeps_only_the_background() {
    let screen = run(4, 1, "\x1b[1;4;31;44mab\x1b[K");
    let style = *screen.rows()[0].cells()[3].style();
    assert_eq!(
        style,
        Style {
            background: Color::Indexed(4),
            ..Style::default()
        }
    );
}

#[test]
fn edits_within_a_line() {
    let rest = |line| [line, "", "", ""];
    check("abcdef\x1b[2G\x1b[2@", rest("a  bcd"), (0, 1));
    check("abcdef\x1b[2G\x1b[2P", rest("adef"), (0, 1));
    check("abcdef\x1b[2G\x1b[99P", rest("a"), (0, 1));
    check("abcdef\x1b[2G\x1b[99@", rest("a"), (0, 1));
    check("abcdef\x1b[2G\x1b[4hXY\x1b[4lZ", rest("aXYZcd"), (0, 4));
    check("ab\x1b[3b", rest("abbbb"), (0, 5));
    // Sem caractere anterior, não há o que repetir.
    check("\x1b[3b", rest(""), (0, 0));
}

#[test]
fn scrolls_the_region_only() {
    let region = "\x1b[2;3r";
    let after = |sequence: &str| full(&format!("{region}{sequence}"));
    check(
        &after("\x1b[3;1H\n"),
        ["aaaaaa", "cccccc", "", "dddddd"],
        (2, 0),
    );
    check(
        &after("\x1b[2;1H\x1bM"),
        ["aaaaaa", "", "bbbbbb", "dddddd"],
        (1, 0),
    );
    check(&after("\x1b[S"), ["aaaaaa", "cccccc", "", "dddddd"], (0, 0));
    check(&after("\x1b[T"), ["aaaaaa", "", "bbbbbb", "dddddd"], (0, 0));
    check(&after("\x1b[99S"), ["aaaaaa", "", "", "dddddd"], (0, 0));
    check(
        &after("\x1b[2;4H\x1b[L"),
        ["aaaaaa", "", "bbbbbb", "dddddd"],
        (1, 0),
    );
    check(
        &after("\x1b[2;4H\x1b[M"),
        ["aaaaaa", "cccccc", "", "dddddd"],
        (1, 0),
    );
    // Fora da região, linhas não são inseridas e o fim da tela não rola.
    let same = ["aaaaaa", "bbbbbb", "cccccc", "dddddd"];
    check(&after("\x1b[4;4H\x1b[L"), same, (3, 3));
    check(&after("\x1b[4;4H\n"), same, (3, 3));
    check(
        &after("\x1b[4;5Hxyz"),
        ["aaaaaa", "bbbbbb", "cccccc", "zdddxy"],
        (3, 1),
    );
    // Regiões inválidas não mudam nada, nem o cursor.
    check(&full("\x1b[2;2H\x1b[3;3r"), same, (1, 1));
}

#[test]
fn margins_limit_vertical_movement() {
    let at = |input: &str| position(&run(10, 10, &format!("\x1b[3;6r{input}")));
    assert_eq!(at("\x1b[5;1H\x1b[9A"), (2, 0));
    assert_eq!(at("\x1b[5;1H\x1b[9B"), (5, 0));
    // De fora, o limite é a tela.
    assert_eq!(at("\x1b[2;1H\x1b[9A"), (0, 0));
    assert_eq!(at("\x1b[8;1H\x1b[9B"), (9, 0));
    // No modo de origem, as linhas contam a partir da região.
    assert_eq!(at("\x1b[?6h"), (2, 0));
    assert_eq!(at("\x1b[?6h\x1b[2;4H"), (3, 3));
    assert_eq!(at("\x1b[?6h\x1b[99;1H"), (5, 0));
    assert_eq!(at("\x1b[?6h\x1b[?6l"), (0, 0));
}

#[test]
fn selects_colors_and_attributes() {
    let style = |sgr: &str| {
        let screen = run(2, 1, &format!("\x1b[{sgr}mx"));
        *screen.rows()[0].cells()[0].style()
    };
    let none = Style::default();
    let foreground = |foreground| Style { foreground, ..none };
    assert_eq!(
        style("1;2;3;4;5;7;8;9;53"),
        Style {
            bold: true,
            faint: true,
            italic: true,
            underline: Underline::Single,
            blink: true,
            inverse: true,
            hidden: true,
            strikethrough: true,
            overline: true,
            ..none
        }
    );
    assert_eq!(
        style("1;2;3;4;5;7;8;9;53;31;42;58;5;3;22;23;24;25;27;28;29;55;39;49;59"),
        none
    );
    assert_eq!(style("31;1;0"), none);
    assert_eq!(style("31;"), none);
    for (sgr, underline) in [
        ("4:0", Underline::None),
        ("4:1", Underline::Single),
        ("4:2", Underline::Double),
        ("21", Underline::Double),
        ("4:3", Underline::Curly),
        ("4:4", Underline::Dotted),
        ("4:5", Underline::Dashed),
    ] {
        assert_eq!(style(sgr), Style { underline, ..none }, "{sgr}");
    }
    for (sgr, color) in [
        ("37", Color::Indexed(7)),
        ("97", Color::Indexed(15)),
        ("38;5;200", Color::Indexed(200)),
        ("38:5:200", Color::Indexed(200)),
        ("38;2;1;2;3", Color::Rgb(1, 2, 3)),
        ("38:2:1:2:3", Color::Rgb(1, 2, 3)),
        ("38:2::1:2:3", Color::Rgb(1, 2, 3)),
        ("38:2::1:2:3:0:1", Color::Rgb(1, 2, 3)),
    ] {
        assert_eq!(style(sgr), foreground(color), "{sgr}");
    }
    assert_eq!(
        style("102;58:2::1:2:3"),
        Style {
            background: Color::Indexed(10),
            underline_color: Color::Rgb(1, 2, 3),
            ..none
        }
    );
    // Cores incompletas ou fora do intervalo são ignoradas. Os parâmetros que
    // pertencem a elas não viram outros atributos.
    for sgr in [
        "38",
        "38;5",
        "38;2;1;1",
        "38;5;300",
        "38;2;1;1;999",
        "38:9:1",
    ] {
        assert_eq!(style(sgr), none, "{sgr}");
    }
    assert_eq!(style("38;5;300;1"), Style { bold: true, ..none });
    assert_eq!(style("1;12;3").italic, style("1;3").italic);
    // Sequências parecidas, com outro significado.
    assert_eq!(style("31m\x1b[>4;1m\x1b[?4"), foreground(Color::Indexed(1)));
}

fn widths(screen: &Screen) -> Vec<CellWidth> {
    screen.rows()[0].cells().iter().map(Cell::width).collect()
}

#[test]
fn wide_characters_use_two_cells() {
    use CellWidth::{Narrow, Spacer, Wide};
    let screen = run(6, 1, "a世🐀");
    assert_eq!(
        widths(&screen),
        [Narrow, Wide, Spacer, Wide, Spacer, Narrow]
    );
    assert_eq!(screen.rows()[0].text(), "a世🐀");

    // Não cabe na última coluna: vai inteiro para a linha seguinte.
    check("abcde世", ["abcde", "世", "", ""], (1, 2));
    assert_eq!(wrapped(&run(6, 2, "abcde世")), [true, false]);
    check("\x1b[?7labcde世", ["abcde", "", "", ""], (0, 5));
    check("abcd世f", ["abcd世", "f", "", ""], (1, 1));
    // Nunca cabe em uma tela de uma coluna.
    assert_eq!(lines(&run(1, 2, "世a")), ["a", ""]);

    // Alterar uma metade apaga a outra.
    let first = |line| [line, "", "", ""];
    check("世界\x1b[2Gx", first(" x界"), (0, 2));
    check("世界\x1b[1Gx", first("x 界"), (0, 1));
    check("世界\x1b[2G語", first(" 語"), (0, 3));
    check("世界\x1b[2G\x1b[2X", first(""), (0, 1));
    check("世界\x1b[2G\x1b[P", first(" 界"), (0, 1));
    check("世界\x1b[1G\x1b[P", first(" 界"), (0, 0));
    check("世界語\x1b[1G\x1b[@", first(" 世界"), (0, 0));
}

#[test]
fn zero_width_characters_join_the_previous_one() {
    let screen = run(6, 1, "e\u{301}a");
    let cells = screen.rows()[0].cells();
    assert_eq!(
        (cells[0].character(), cells[0].combining()),
        ('e', "\u{301}")
    );
    assert_eq!(screen.rows()[0].text(), "e\u{301}a");

    // Sobre um caractere largo e na última coluna.
    check("世\u{301}", ["世\u{301}", "", "", ""], (0, 2));
    check("abcdef\u{301}", ["abcdef\u{301}", "", "", ""], (0, 5));
    // Sem nada antes, a marca fica sobre a primeira célula.
    check("\u{301}", [" \u{301}", "", "", ""], (0, 0));
    // Emojis unidos somam as larguras.
    check("👩\u{200d}💻", ["👩\u{200d}💻", "", "", ""], (0, 4));

    // A memória de uma célula tem limite.
    let marks = "\u{301}".repeat(1000);
    let screen = run(6, 1, &format!("e{marks}"));
    let kept = screen.rows()[0].cells()[0].combining().chars().count();
    assert_eq!(kept, 16);
}

#[test]
fn resets_and_fills() {
    let state = "\x1b[31m\x1b[2;3r\x1b[?6;25l\x1b[?7l\x1b[4h\x1b[3g";
    let screen = run(6, 4, &format!("{state}abc\x1bcabcdefg\t"));
    let fresh = run(6, 4, "abcdefg\t");
    assert_eq!(screen.rows(), fresh.rows());
    assert_eq!(screen.cursor(), fresh.cursor());
    assert!(!run(6, 4, "\x1b[?25l").cursor().visible);
    check("abc\x1b#8", ["EEEEEE"; 4], (0, 0));
}

#[test]
fn ignores_what_it_does_not_represent() {
    check(
        "a\x07\x0e\x0f\u{85}\u{84}\x1b[?2026h\x1b[5n\x1b[3 q\x1b[?2004h\x1b]0;t\x07\x1bPqx\x1b\\\x1b(Bb",
        ["ab", "", "", ""],
        (0, 2),
    );
}

#[test]
fn resizes_around_the_cursor() {
    let mut screen = run(6, 4, "aaaaaa\r\nbbbbbb\r\n世世世\x1b[2;3H");
    // Primeiro sai o espaço livre do fim.
    screen.resize(size(6, 3)).unwrap();
    assert_eq!(lines(&screen), ["aaaaaa", "bbbbbb", "世世世"]);
    // Depois, as linhas do começo, até a do cursor.
    screen.resize(size(6, 2)).unwrap();
    assert_eq!(lines(&screen), ["bbbbbb", "世世世"]);
    assert_eq!(position(&screen), (0, 2));
    // Por fim, as que estão abaixo dele.
    screen.resize(size(6, 1)).unwrap();
    assert_eq!(lines(&screen), ["bbbbbb"]);
    screen.resize(size(20, 2)).unwrap();
    assert_eq!(lines(&screen), ["bbbbbb", ""]);
    assert_eq!(position(&screen), (0, 2));
    feed(&mut screen, b"\t\t.");
    assert_eq!(position(&screen), (0, 17));
    assert_consistent(&screen);

    // A região volta à tela inteira.
    let mut screen = run(6, 4, "\x1b[2;3r");
    screen.resize(size(6, 5)).unwrap();
    feed(&mut screen, b"\x1b[9B");
    assert_eq!(position(&screen), (4, 0));
}

#[test]
fn refuses_huge_screens() {
    assert!(matches!(
        Screen::new(size(u16::MAX, u16::MAX)),
        Err(TerminalError::ScreenTooLarge)
    ));
    let mut screen = run(6, 4, "abc");
    assert!(screen.resize(size(1001, 1000)).is_err());
    assert_eq!((screen.columns(), screen.rows().len()), (6, 4));
    assert_eq!(lines(&screen)[0], "abc");
    assert!(Screen::new(size(1000, 1000)).is_ok());
}

/// O que sempre vale, qualquer que seja a entrada.
fn assert_consistent(screen: &Screen) {
    let cursor = screen.cursor();
    assert!(cursor.row < screen.rows().len());
    assert!(cursor.column < screen.columns());
    for row in screen.rows() {
        let cells = row.cells();
        assert_eq!(cells.len(), screen.columns());
        for (column, cell) in cells.iter().enumerate() {
            let next = cells.get(column + 1).map(Cell::width);
            assert_eq!(
                cell.width() == CellWidth::Wide,
                next == Some(CellWidth::Spacer),
                "coluna {column}: {row:?}"
            );
        }
        assert_ne!(cells[0].width(), CellWidth::Spacer);
    }
}

/// Texto da tela e, abaixo de cada linha, os trechos com estilo próprio.
fn describe(screen: &Screen) -> String {
    let mut out = format!("{:?}\n", screen.cursor());
    for (index, row) in screen.rows().iter().enumerate() {
        let mark = if row.is_wrapped() { "↩" } else { "" };
        writeln!(out, "{index:2}|{}{mark}", row.text()).unwrap();
        let mut start = 0;
        for run in row.cells().chunk_by(|a, b| a.style() == b.style()) {
            let end = start + run.len();
            let style = describe_style(run[0].style());
            if !style.is_empty() {
                writeln!(out, "     {start}..{end}{style}").unwrap();
            }
            start = end;
        }
    }
    out
}

fn describe_style(style: &Style) -> String {
    let mut out = String::new();
    for (name, color) in [
        ("texto", style.foreground),
        ("fundo", style.background),
        ("linha", style.underline_color),
    ] {
        if color != Color::Default {
            write!(out, " {name}={color:?}").unwrap();
        }
    }
    if style.underline != Underline::None {
        write!(out, " {:?}", style.underline).unwrap();
    }
    for (name, on) in [
        ("bold", style.bold),
        ("faint", style.faint),
        ("italic", style.italic),
        ("blink", style.blink),
        ("inverse", style.inverse),
        ("hidden", style.hidden),
        ("strikethrough", style.strikethrough),
        ("overline", style.overline),
    ] {
        if on {
            write!(out, " {name}").unwrap();
        }
    }
    out
}

#[test]
fn styled_unicode_matches_its_snapshot() {
    let screen = run(
        24,
        8,
        "\x1b[1;32mrats\x1b[m:\x1b[34m~/ação\x1b[m$ ls\r\n\
         \x1b[38;2;250;80;10mlaranja\x1b[m \x1b[48;5;236mfundo\x1b[K\x1b[m\r\n\
         \x1b[4:3;58:5:1merro\x1b[m \x1b[7minvertido\x1b[27m \x1b[9mfora\x1b[m\r\n\
         世界 e\u{301} 🐀 uma linha que passa da margem\r\n\
         \x1b[2;3mfim\x1b[m",
    );
    insta::assert_snapshot!(describe(&screen));
}

/// Programas gravados em um terminal de 50 colunas por 12 linhas, e o ponto em
/// que cada um começa a encerrar.
const PROGRAMS: [(&str, &[u8], &str); 3] = [
    ("vim", include_bytes!("fixtures/vt/vim.bin"), ":q!"),
    (
        "less",
        include_bytes!("fixtures/vt/less.bin"),
        "\r\x1b[K\x1b[?1l",
    ),
    (
        "tmux",
        include_bytes!("fixtures/vt/tmux.bin"),
        "\x1b[?1l\x1b>",
    ),
];

fn session((name, bytes, end): (&'static str, &[u8], &str)) -> (&'static str, String) {
    let text = str::from_utf8(bytes).unwrap();
    (name, text[..text.rfind(end).unwrap()].into())
}

#[test]
fn real_programs_match_their_snapshots() {
    for (name, input) in PROGRAMS.map(session) {
        let screen = run(50, 12, &input);
        assert_consistent(&screen);
        insta::assert_snapshot!(name, describe(&screen));
    }
}

struct OracleSize(usize, usize);

impl Dimensions for OracleSize {
    fn total_lines(&self) -> usize {
        self.1
    }

    fn screen_lines(&self) -> usize {
        self.1
    }

    fn columns(&self) -> usize {
        self.0
    }
}

/// O que os dois modelos representam em comum.
struct Common {
    cursor: (usize, usize),
    rows: Vec<Vec<(String, Style)>>,
}

/// Em um espaço, a cor do texto não aparece.
fn common_cell(text: String, mut style: Style) -> (String, Style) {
    style.blink = false;
    style.overline = false;
    if text == " " {
        style.foreground = Color::Default;
    }
    (text, style)
}

fn ours(screen: &Screen) -> Common {
    let cell = |cell: &Cell| {
        let text = match cell.width() {
            CellWidth::Spacer => String::new(),
            _ => format!("{}{}", cell.character(), cell.combining()),
        };
        common_cell(text, *cell.style())
    };
    Common {
        cursor: position(screen),
        rows: screen
            .rows()
            .iter()
            .map(|row| row.cells().iter().map(cell).collect())
            .collect(),
    }
}

fn oracle_color(color: AnsiColor) -> Color {
    match color {
        AnsiColor::Named(NamedColor::Foreground | NamedColor::Background) => Color::Default,
        AnsiColor::Named(name) => Color::Indexed(u8::try_from(name as usize).unwrap()),
        AnsiColor::Indexed(index) => Color::Indexed(index),
        AnsiColor::Spec(rgb) => Color::Rgb(rgb.r, rgb.g, rgb.b),
    }
}

fn oracle(columns: usize, rows: usize, bytes: &[u8]) -> Common {
    let mut term = Term::new(Config::default(), &OracleSize(columns, rows), VoidListener);
    Processor::<alacritty_terminal::vte::ansi::StdSyncHandler>::new().advance(&mut term, bytes);
    let grid = term.grid();
    let cell = |row: usize, column: usize| {
        let cell = &grid[Line(i32::try_from(row).unwrap())][Column(column)];
        let has = |flag| cell.flags.contains(flag);
        let underlines = [
            (Flags::UNDERLINE, Underline::Single),
            (Flags::DOUBLE_UNDERLINE, Underline::Double),
            (Flags::UNDERCURL, Underline::Curly),
            (Flags::DOTTED_UNDERLINE, Underline::Dotted),
            (Flags::DASHED_UNDERLINE, Underline::Dashed),
        ];
        let background = oracle_color(cell.bg);
        // Espaço deixado por um caractere largo que não coube na linha.
        if has(Flags::LEADING_WIDE_CHAR_SPACER) {
            let style = Style {
                background,
                ..Style::default()
            };
            return common_cell(" ".into(), style);
        }
        let style = Style {
            foreground: oracle_color(cell.fg),
            background,
            underline_color: cell.underline_color().map_or(Color::Default, oracle_color),
            underline: underlines
                .into_iter()
                .find(|(flag, _)| has(*flag))
                .map_or(Underline::None, |(_, underline)| underline),
            bold: has(Flags::BOLD),
            faint: has(Flags::DIM),
            italic: has(Flags::ITALIC),
            inverse: has(Flags::INVERSE),
            hidden: has(Flags::HIDDEN),
            strikethrough: has(Flags::STRIKEOUT),
            ..Style::default()
        };
        let mut text = String::new();
        if !has(Flags::WIDE_CHAR_SPACER) {
            // Ele guarda a tabulação na célula.
            text.push(if cell.c == '\t' { ' ' } else { cell.c });
            text.extend(cell.zerowidth().into_iter().flatten());
        }
        common_cell(text, style)
    };
    Common {
        cursor: (
            usize::try_from(grid.cursor.point.line.0).unwrap(),
            grid.cursor.point.column.0,
        ),
        rows: (0..rows)
            .map(|row| (0..columns).map(|column| cell(row, column)).collect())
            .collect(),
    }
}

/// A primeira diferença entre a nossa tela e a do Alacritty.
fn difference(columns: u16, rows: u16, bytes: &[u8]) -> Option<String> {
    let mut screen = Screen::new(size(columns, rows)).unwrap();
    feed(&mut screen, bytes);
    let ours = ours(&screen);
    let oracle = oracle(columns.into(), rows.into(), bytes);
    if ours.cursor != oracle.cursor {
        return Some(format!("cursor: {:?}, {:?}", ours.cursor, oracle.cursor));
    }
    for (row, (ours, oracle)) in ours.rows.iter().zip(&oracle.rows).enumerate() {
        for (column, (ours, oracle)) in ours.iter().zip(oracle).enumerate() {
            if ours != oracle {
                return Some(format!("({row}, {column}): {ours:?}, {oracle:?}"));
            }
        }
    }
    None
}

#[test]
fn real_programs_match_the_oracle_at_every_step() {
    for (name, input) in PROGRAMS.map(session) {
        for (end, _) in input.char_indices().step_by(7) {
            let part = &input.as_bytes()[..end];
            assert_eq!(difference(50, 12, part), None, "{name} até {end}");
        }
        assert_eq!(difference(50, 12, input.as_bytes()), None, "{name}");
    }
}

/// Operações em que os dois devem concordar. O movimento antes de cada uma evita
/// a quebra pendente, que o Alacritty trata de outro modo em algumas delas.
fn operation(finals: &'static str) -> impl Strategy<Value = String> {
    let finals: Vec<char> = finals.chars().collect();
    (1..8, 1..14_u16, 0..8_u16, select(finals)).prop_map(|(row, column, count, last)| {
        let (count, after) = match last {
            // Ao limpar acima da segunda linha, ele esquece a primeira.
            'J' if row == 2 => (0, ""),
            'J' | 'K' => (count % 3, ""),
            // Se passa da margem, ele apaga também antes do cursor.
            'P' => (count.min(12_u16.saturating_sub(column)), ""),
            // Como o xterm, levamos o cursor ao começo da linha.
            'L' | 'M' => (count, "\r"),
            _ => (count, ""),
        };
        format!("\x1b[{row};{column}H\x1b[{count}{last}{after}")
    })
}

/// O 21 fica de fora: sublinha duas vezes no xterm e tira o negrito no Alacritty.
fn styles() -> impl Strategy<Value = String> {
    "\x1b\\[(0|[1-57-9]|2[2-57-9]|3[0-79]|4[0-79]|9[0-7]|10[0-7]|4:[0-5]|38;5;[0-9]{1,2}|48;2;1;2;[0-9]|58:5:[0-9]|59)m"
}

/// O SI depois da tela alternativa iguala o conjunto de caracteres: como o xterm,
/// voltamos ao que foi salvo com o cursor, e o Alacritty mantém o atual.
fn agreed() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => "[ -~]{1,20}",
        2 => styles(),
        1 => select(vec!["\x1b(0", "\x1b(B", "\x1b)0", "\x0e", "\x0f", "\x1b[?1049h", "\x1b[?1049l\x0f"])
            .prop_map(String::from),
        1 => Just("\r\n".to_owned()),
        1 => (1..8, 1..14).prop_map(|(row, column)| format!("\x1b[{row};{column}H\n\x1b[H")),
        1 => (1..8).prop_map(|row| format!("\x1b[{row};1H\x1bM")),
        1 => (1..8, 1..14).prop_map(|(row, column)| format!("\x1b[{row};{column}H\t\x08")),
        1 => (1..8, 1..14).prop_map(|(row, column)| format!("\x1b[{row};{column}H\x1b7\x1b[H\x1b8")),
        4 => operation("@CDGJKLMPSTXZ`ad"),
    ]
}

/// Bytes com muitas operações, válidas ou não, e texto de toda largura.
fn anything() -> impl Strategy<Value = Vec<u8>> {
    let sequence = "\x1b\\[\\??([0-9]{1,2}|65535)?(;[0-9]{1,2}){0,2}[@-~]";
    prop_oneof![
        4 => sequence.prop_map(String::into_bytes),
        3 => "[a世🐀\u{301}\u{200d}é]{1,12}".prop_map(String::into_bytes),
        1 => "\x1b[78DEHMc]|\x1b#8|\x1b[()][0AB]|[\x0e\x0f]|\x1b\\[\\?(47|1047|1048|1049)[hl]|[\r\n\t\x08]|\x1b\\[\\?(6|7)[hl]|\x1b\\[4[hl]"
            .prop_map(String::into_bytes),
        1 => vec(any::<u8>(), 1..8),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::with_cases(2000) })]

    #[test]
    fn matches_the_oracle(parts in vec(agreed(), 0..24)) {
        let input = parts.concat();
        prop_assert_eq!(difference(12, 6, input.as_bytes()), None);
    }

    #[test]
    fn matches_the_oracle_without_a_region(
        parts in vec(prop_oneof![agreed(), operation("ABEFe")], 0..24),
    ) {
        let input = parts.concat();
        prop_assert_eq!(difference(12, 6, input.as_bytes()), None);
    }

    #[test]
    fn matches_the_oracle_with_a_region(
        (top, bottom) in (1..6_u16, 1..7_u16),
        parts in vec(agreed(), 0..24),
    ) {
        let input = format!("\x1b[{top};{bottom}r{}", parts.concat());
        prop_assert_eq!(difference(12, 6, input.as_bytes()), None);
    }

    #[test]
    fn unicode_text_matches_the_oracle(
        parts in vec(prop_oneof!["[a-é世界🐀ｱ\u{301}\u{fe0f}\u{200d}]{1,16}", styles(), Just("\r\n".to_owned())], 0..12),
    ) {
        let input = parts.concat();
        prop_assert_eq!(difference(11, 5, input.as_bytes()), None);
    }

    #[test]
    fn any_input_keeps_the_screen_consistent(
        (columns, rows) in (1..10_u16, 1..6_u16),
        steps in vec((vec(anything(), 0..12), 1..10_u16, 1..6_u16), 1..4),
    ) {
        let mut screen = Screen::new(size(columns, rows)).unwrap();
        let mut parser = Parser::new();
        for (parts, columns, rows) in steps {
            parser.advance(&parts.concat(), |event| interpret(&mut screen, event, &mut Vec::new()));
            assert_consistent(&screen);
            screen.resize(size(columns, rows)).unwrap();
            assert_consistent(&screen);
        }
    }
    #[test]
    fn text_does_not_depend_on_how_it_is_split(parts in vec(anything(), 0..24)) {
        let input = parts.concat();
        let mut whole = Screen::new(size(12, 6)).unwrap();
        feed(&mut whole, &input);
        let mut split = Screen::new(size(12, 6)).unwrap();
        let mut parser = Parser::new();
        for byte in input.chunks(1) {
            parser.advance(byte, |event| interpret(&mut split, event, &mut Vec::new()));
        }
        prop_assert_eq!(describe(&whole), describe(&split));
        prop_assert_eq!(wrapped(&whole), wrapped(&split));
        prop_assert_eq!(position(&whole), position(&split));
    }
}
