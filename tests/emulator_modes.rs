//! Tela alternativa, modos, conjuntos de caracteres e respostas aos programas.

use rats_terminal::emulator::{
    TerminalSize,
    grid::{CursorShape, Modes, MouseTracking, Screen},
    vt::{Parser, interpret},
};

fn size(columns: u16, rows: u16) -> TerminalSize {
    TerminalSize::new(columns, rows).unwrap()
}

/// Aplica a entrada e devolve o que o programa receberia.
fn feed(screen: &mut Screen, input: &str) -> String {
    let mut replies = Vec::new();
    Parser::new().advance(input.as_bytes(), |event| {
        interpret(screen, event, &mut replies);
    });
    String::from_utf8(replies).unwrap()
}

fn run(input: &str) -> Screen {
    let mut screen = Screen::new(size(8, 3)).unwrap();
    feed(&mut screen, input);
    screen
}

fn replies(input: &str) -> String {
    feed(&mut Screen::new(size(8, 3)).unwrap(), input)
}

fn lines(screen: &Screen) -> Vec<String> {
    screen.rows().iter().map(|row| row.text()).collect()
}

fn position(screen: &Screen) -> (usize, usize) {
    (screen.cursor().row, screen.cursor().column)
}

#[test]
fn alternate_screen_preserves_the_main_one() {
    let mut screen = run("a\r\nbc\x1b[31m\x1b[?1049h");
    assert!(screen.modes().alternate_screen);
    assert_eq!(lines(&screen), ["", "", ""]);
    // O cursor continua onde estava.
    assert_eq!(position(&screen), (1, 2));

    feed(&mut screen, "\x1b[32m\x1b[Hvim\x1b7\x1b[?1049h");
    assert_eq!(lines(&screen), ["vim", "", ""], "já estava nela");

    feed(&mut screen, "\x1b[?1049l");
    assert!(!screen.modes().alternate_screen);
    assert_eq!(lines(&screen), ["a", "bc", ""]);
    assert_eq!(position(&screen), (1, 2));
    // O estilo do cursor também volta.
    feed(&mut screen, "d");
    let cells = screen.rows()[1].cells();
    assert_eq!(
        cells[2].style(),
        run("\x1b[31md").rows()[0].cells()[0].style()
    );

    // Voltar sem ter entrado não move o cursor.
    feed(&mut screen, "\x1b[?1049l");
    assert_eq!(position(&screen), (1, 3));
    // A alternativa começa sempre vazia.
    feed(&mut screen, "\x1b[?1049h");
    assert_eq!(lines(&screen), ["", "", ""]);
}

#[test]
fn older_alternate_modes_do_not_restore_the_cursor() {
    for mode in [47, 1047] {
        let screen = run(&format!("a\x1b[?{mode}h\x1b[3;3Hx\x1b[?{mode}l"));
        assert_eq!(lines(&screen), ["a", "", ""], "{mode}");
        assert_eq!(position(&screen), (2, 3), "{mode}");
    }
    let screen = run("ab\x1b[?1048h\x1b[3;3H\x1b[?1048l");
    assert_eq!(position(&screen), (0, 2));
}

#[test]
fn each_screen_has_its_own_saved_cursor() {
    let mut screen = run("\x1b[2;2H\x1b7\x1b[?47h\x1b[3;3H\x1b7\x1b[H\x1b8");
    assert_eq!(position(&screen), (2, 2));
    feed(&mut screen, "\x1b[?47l\x1b8");
    assert_eq!(position(&screen), (1, 1));
}

#[test]
fn both_screens_follow_the_size() {
    let mut screen = run("um\r\ndois\r\ntres世\x1b[?1049h\x1b[Halt");
    screen.resize(size(5, 2)).unwrap();
    assert_eq!(lines(&screen), ["alt", ""]);
    feed(&mut screen, "\x1b[?1049l");
    assert_eq!(lines(&screen), ["dois", "tres"]);
    assert_eq!(position(&screen), (1, 4));
    assert!(screen.rows().iter().all(|row| row.cells().len() == 5));
}

#[test]
fn draws_with_the_line_characters() {
    assert_eq!(lines(&run("\x1b(0lqk\x1b(Blqk"))[0], "┌─┐lqk");
    assert_eq!(lines(&run("\x1b)0x\x0ex\x0fx"))[0], "x│x");
    assert_eq!(lines(&run("\x1b(A#\x1b(B#"))[0], "£#");
    // O cursor salvo leva junto o conjunto em uso.
    assert_eq!(lines(&run("\x1b(0\x1b7\x1b(B\x1b8q"))[0], "─");
    // A repetição usa o caractere já desenhado.
    assert_eq!(lines(&run("\x1b(0q\x1b(B\x1b[2b"))[0], "───");
    // Conjuntos desconhecidos não mudam o atual.
    assert_eq!(lines(&run("\x1b(0\x1b(Kq"))[0], "─");
}

#[test]
fn exposes_modes_to_the_application() {
    assert_eq!(*run("").modes(), Modes::default());
    let screen = run("\x1b[?1;5;1004;1006;2004h\x1b[?1007l\x1b[20h");
    let modes = screen.modes();
    assert!(modes.application_cursor && modes.reverse_video && modes.focus);
    assert!(modes.mouse_sgr && modes.bracketed_paste && modes.newline);
    assert!(!modes.alternate_scroll);
    assert_eq!(
        *run("\x1b[?1;5;1004;1006;2004h\x1b[20h\x1bc").modes(),
        Modes::default()
    );

    let mouse = |input: &str| run(input).modes().mouse;
    assert_eq!(mouse("\x1b[?1000h"), MouseTracking::Buttons);
    assert_eq!(mouse("\x1b[?1000h\x1b[?1002h"), MouseTracking::Drag);
    assert_eq!(mouse("\x1b[?1003h"), MouseTracking::Motion);
    assert_eq!(mouse("\x1b[?1003h\x1b[?1000l"), MouseTracking::Off);

    // Com o modo 20, a mudança de linha volta ao começo.
    assert_eq!(lines(&run("\x1b[20ha\nb")), ["a", "b", ""]);
}

#[test]
fn exposes_the_cursor_appearance() {
    let look = |input: &str| {
        let cursor = run(input).cursor();
        (cursor.shape, cursor.blinking)
    };
    assert_eq!(look(""), (CursorShape::Default, None));
    assert_eq!(look("\x1b[1 q"), (CursorShape::Block, Some(true)));
    assert_eq!(look("\x1b[4 q"), (CursorShape::Underline, Some(false)));
    assert_eq!(look("\x1b[5 q"), (CursorShape::Bar, Some(true)));
    assert_eq!(look("\x1b[6 q\x1b[9 q"), (CursorShape::Bar, Some(false)));
    assert_eq!(look("\x1b[6 q\x1b[ q"), (CursorShape::Default, None));
    assert_eq!(look("\x1b[?12h"), (CursorShape::Default, Some(true)));
}

#[test]
fn soft_reset_keeps_the_text_and_the_position() {
    let state = "\x1b[31m\x1b[2;3r\x1b[?6;1h\x1b[?7;25l\x1b[4h\x1b(0\x1b[2;2H";
    let mut screen = run(&format!("abc{state}\x1b[!p"));
    assert_eq!(lines(&screen)[0], "abc");
    assert_eq!(position(&screen), (2, 1));
    assert!(screen.cursor().visible);
    assert!(!screen.modes().application_cursor);
    feed(&mut screen, "\x1b[Hq\x1b[1;8Hxy");
    assert_eq!(lines(&screen), ["qbc    x", "y", ""]);
    assert_eq!(
        screen.rows()[0].cells()[0].style(),
        screen.rows()[0].cells()[1].style()
    );
}

#[test]
fn answers_questions_about_the_terminal() {
    let version = env!("CARGO_PKG_VERSION");
    for (question, answer) in [
        ("\x1b[c", "\x1b[?62;22c"),
        ("\x1b[0c", "\x1b[?62;22c"),
        ("\x1bZ", "\x1b[?62;22c"),
        ("\x1b[5n", "\x1b[0n"),
        ("\x1b[2;4H\x1b[6n", "\x1b[2;4R"),
        ("\x1b[2;4H\x1b[?6n", "\x1b[?2;4R"),
        ("abcdefgh\x1b[6n", "\x1b[1;8R"),
        // No modo de origem, a linha conta a partir da região.
        ("\x1b[2;3r\x1b[?6h\x1b[2;1H\x1b[6n", "\x1b[2;1R"),
        ("\x1b[18t", "\x1b[8;3;8t"),
        ("\x1b[>q", &format!("\x1bP>|rats-terminal({version})\x1b\\")),
        ("\x1b[5n\x1b[6n", "\x1b[0n\x1b[1;1R"),
    ] {
        assert_eq!(replies(question), answer, "{question:?}");
    }
    let secondary = replies("\x1b[>c");
    let number = secondary
        .strip_prefix("\x1b[>0;")
        .and_then(|rest| rest.strip_suffix(";0c"))
        .unwrap();
    assert!(number.parse::<u32>().is_ok(), "{secondary:?}");
}

#[test]
fn reports_modes() {
    for mode in [
        1, 5, 6, 7, 12, 25, 47, 1000, 1002, 1003, 1004, 1006, 1007, 1047, 1049, 2004,
    ] {
        assert_eq!(
            replies(&format!(
                "\x1b[?{mode}h\x1b[?{mode}$p\x1b[?{mode}l\x1b[?{mode}$p"
            )),
            format!("\x1b[?{mode};1$y\x1b[?{mode};2$y")
        );
    }
    assert_eq!(replies("\x1b[4h\x1b[4$p\x1b[20$p"), "\x1b[4;1$y\x1b[20;2$y");
    assert_eq!(
        replies("\x1b[?2026$p\x1b[99$p"),
        "\x1b[?2026;0$y\x1b[99;0$y"
    );
}

/// Uma resposta com texto do programa viraria comando digitado no shell.
#[test]
fn never_echoes_content() {
    assert_eq!(
        replies(
            "\x1b]0;rm\x07\x1b[21t\x1b[20t\x1b]10;?\x07\x1b]52;c;?\x07\x1b]7;x\x07\
             \x1bP$qm\x1b\\\x1bP+q544e\x1b\\\x1b[>1c\x1b[1c\x1b[>1q\x05"
        ),
        ""
    );
}
