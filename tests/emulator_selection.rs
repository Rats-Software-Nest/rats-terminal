//! Seleção, extração e busca na tela, no histórico e nos blocos.

use proptest::{collection::vec, prelude::*};
use rats_terminal::emulator::{
    TerminalConfig, TerminalSession, TerminalSize,
    grid::{Position, Query, SelectionMode, TextRange},
    session::Transport,
};

struct Terminal {
    session: TerminalSession,
    transport: Transport,
}

impl Terminal {
    fn new(columns: u16, rows: u16, text: &str) -> Self {
        Self::with_history(columns, rows, 10_000, text)
    }

    fn with_history(columns: u16, rows: u16, lines: usize, text: &str) -> Self {
        let mut config = TerminalConfig::new(size(columns, rows));
        config.history_lines = lines;
        let (session, transport) = TerminalSession::detached(config).unwrap();
        let mut terminal = Self { session, transport };
        terminal.feed(text);
        terminal
    }

    fn feed(&mut self, text: &str) {
        self.transport.output.feed(text.as_bytes());
    }

    fn at(&self, row: usize, column: usize) -> Position {
        self.session.snapshot().position(row, column)
    }

    /// Arrasta de uma célula visível até outra.
    fn drag(&self, mode: SelectionMode, from: (usize, usize), to: (usize, usize)) {
        self.session.start_selection(self.at(from.0, from.1), mode);
        self.session.extend_selection(self.at(to.0, to.1));
    }

    fn selected(&self) -> Option<String> {
        self.session.selected_text()
    }

    fn click(&self, mode: SelectionMode, row: usize, column: usize) -> Option<String> {
        self.session.start_selection(self.at(row, column), mode);
        self.selected()
    }

    /// Textos destacados de cada trecho, conferidos pela seleção.
    fn found(&self, query: &Query) -> Vec<String> {
        let found = self.session.find(query);
        found.into_iter().map(|range| self.text(range)).collect()
    }

    fn text(&self, range: TextRange) -> String {
        self.session
            .start_selection(range.start, SelectionMode::Character);
        self.session.extend_selection(range.end);
        self.selected().unwrap_or_default()
    }
}

fn size(columns: u16, rows: u16) -> TerminalSize {
    TerminalSize::new(columns, rows).unwrap()
}

fn some(text: &str) -> Option<String> {
    Some(text.into())
}

use SelectionMode::{Character, Line, Word};

#[test]
fn selects_characters_in_both_directions() {
    let terminal = Terminal::new(10, 4, "um dois\r\n  três\r\n\r\nfim");
    assert_eq!(terminal.click(Character, 0, 3), None);
    assert_eq!(terminal.session.snapshot().selection(), None);
    terminal.drag(Character, (0, 3), (0, 3));
    assert_eq!(terminal.selected(), some("d"));
    for (from, to) in [((0, 3), (3, 1)), ((3, 1), (0, 3))] {
        terminal.drag(Character, from, to);
        assert_eq!(terminal.selected(), some("dois\n  três\n\nfi"));
    }
    // Um espaço no meio do texto foi escolhido. No fim da linha, não.
    terminal.drag(Character, (0, 0), (0, 2));
    assert_eq!(terminal.selected(), some("um "));
    terminal.drag(Character, (0, 3), (0, 9));
    assert_eq!(terminal.selected(), some("dois"));
    terminal.session.clear_selection();
    assert_eq!(terminal.selected(), None);
    terminal.session.extend_selection(terminal.at(0, 0));
    assert_eq!(terminal.selected(), None);
}

#[test]
fn joins_what_the_margin_split_and_keeps_wide_characters_whole() {
    // A segunda linha sobra uma coluna antes do caractere largo.
    let terminal = Terminal::new(5, 6, "abcdefghi世界\r\nfim");
    terminal.drag(Character, (0, 1), (3, 2));
    assert_eq!(terminal.selected(), some("bcdefghi世界\nfim"));
    // O meio de um caractere largo vale por ele inteiro.
    terminal.drag(Character, (2, 1), (2, 2));
    assert_eq!(terminal.selected(), some("世界"));
    let snapshot = terminal.session.snapshot();
    let range = snapshot.selection().unwrap();
    assert_eq!(snapshot.columns_of(&range, 2), 0..4);
    assert_eq!(snapshot.columns_of(&range, 1), 0..0);
    assert_eq!(terminal.click(Line, 1, 0), some("abcdefghi世界"));
    assert_eq!(terminal.click(Word, 1, 0), some("abcdefghi世界"));
}

#[test]
fn selects_words_and_lines() {
    let terminal = Terminal::new(40, 3, "ls -l ~/src/a_b.rs: (não) fim\r\noutra linha");
    assert_eq!(terminal.click(Word, 0, 8), some("~/src/a_b.rs"));
    assert_eq!(terminal.click(Word, 0, 4), some("-l"));
    assert_eq!(terminal.click(Word, 0, 22), some("não"));
    assert_eq!(terminal.click(Word, 0, 18), some(":"));
    // Fora de tudo, não há o que copiar.
    assert_eq!(terminal.click(Word, 0, 39), None);
    terminal.drag(Word, (0, 27), (0, 7));
    assert_eq!(terminal.selected(), some("~/src/a_b.rs: (não) fim"));
    assert_eq!(
        terminal.click(Line, 0, 20),
        some("ls -l ~/src/a_b.rs: (não) fim")
    );
    terminal.drag(Line, (1, 3), (0, 3));
    assert!(terminal.selected().unwrap().ends_with("fim\noutra linha"));
}

#[test]
fn follows_the_text_through_scrolling_and_resizing() {
    let mut terminal = Terminal::new(12, 3, "zero\r\num alvo aqui\r\ndois");
    terminal.drag(Character, (1, 3), (1, 6));
    terminal.feed("\r\n3\r\n4\r\n5\r\n6");
    assert_eq!(terminal.selected(), some("alvo"));
    for (columns, rows) in [(5, 3), (40, 10), (3, 2), (12, 3)] {
        terminal.session.resize(size(columns, rows)).unwrap();
        assert_eq!(terminal.selected(), some("alvo"), "{columns}x{rows}");
    }
    // A visão no histórico mostra o destaque no lugar certo.
    let range = terminal.session.snapshot().selection().unwrap();
    terminal.session.scroll_to(range.start.line);
    let snapshot = terminal.session.snapshot();
    let highlighted: Vec<_> = (0..3)
        .filter(|row| !snapshot.columns_of(&range, *row).is_empty())
        .map(|row| snapshot.rows()[row].text())
        .collect();
    assert_eq!(highlighted, ["um alvo aqui"]);
}

#[test]
fn forgets_what_left_the_history() {
    let mut terminal = Terminal::with_history(10, 2, 2, "aaaa\r\nbbbb");
    terminal.drag(Character, (0, 2), (1, 1));
    terminal.feed("\r\n1\r\n2\r\n3");
    // A primeira linha já saiu do histórico.
    assert_eq!(terminal.selected(), some("bb"));
    terminal.feed("\r\n4\r\n5");
    assert_eq!(terminal.selected(), None);

    let mut terminal = Terminal::with_history(10, 2, 0, "aaaa\r\nbbbb");
    terminal.drag(Character, (1, 0), (1, 1));
    terminal.feed("\r\n1");
    assert_eq!(terminal.selected(), some("bb"));
    terminal.feed("\r\n2");
    assert_eq!(terminal.selected(), None);
}

#[test]
fn clearing_and_switching_screens_undo_the_selection() {
    for cleared in ["\x1b[2J", "\x1b[H\x1b[J", "\x1bc", "\x1b[?1049h"] {
        let mut terminal = Terminal::new(10, 3, "abc");
        terminal.drag(Character, (0, 0), (0, 2));
        assert_eq!(terminal.selected(), some("abc"));
        terminal.feed(cleared);
        assert_eq!(terminal.selected(), None, "{}", cleared.escape_debug());
        assert_eq!(terminal.session.snapshot().selection(), None);
    }

    // Na tela alternativa, a seleção acompanha a rolagem dela e não alcança o
    // histórico.
    let mut terminal = Terminal::new(10, 3, "1\r\n2\r\n3\r\n4\x1b[?1049h\x1b[Ha\r\nb\r\nc");
    terminal.session.select_all();
    assert_eq!(terminal.selected(), some("a\nb\nc"));
    terminal.drag(Character, (1, 0), (1, 0));
    terminal.feed("\x1b[S");
    assert_eq!(terminal.selected(), some("b"));
    terminal.feed("\x1b[?1049l");
    assert_eq!(terminal.selected(), None);
    terminal.session.select_all();
    assert_eq!(terminal.selected(), some("1\n2\n3\n4"));
}

#[test]
fn finds_text_in_the_screen_and_the_history() {
    let mut terminal = Terminal::new(8, 2, "Erro: ÁGUA\r\nnada\r\nerro erroerro\r\nfim");
    assert_eq!(
        terminal.found(&Query::new("ERRO")),
        ["Erro", "erro", "erro", "erro"]
    );
    assert_eq!(terminal.found(&Query::case_sensitive("Erro")), ["Erro"]);
    // Dividido pela margem, com acentos.
    assert_eq!(terminal.found(&Query::new("água")), ["ÁGUA"]);
    assert_eq!(terminal.found(&Query::new("")), [""; 0]);
    assert_eq!(terminal.found(&Query::new("nada\nerro")), [""; 0]);

    let first = terminal.session.find(&Query::new("erro"))[0];
    terminal.session.scroll_to(first.start.line);
    assert_eq!(terminal.session.snapshot().rows()[0].text(), "Erro: ÁG");
    terminal.feed("\x1b[?1049h");
    assert!(terminal.session.find(&Query::new("erro")).is_empty());
}

#[test]
fn finds_wide_and_combined_characters() {
    let terminal = Terminal::new(5, 4, "abcd世界e\u{301}x");
    assert_eq!(terminal.found(&Query::new("d世")), ["d世"]);
    assert_eq!(terminal.found(&Query::new("界")), ["界"]);
    assert_eq!(terminal.found(&Query::new("e\u{301}x")), ["e\u{301}x"]);
    let range = terminal.session.find(&Query::new("世"))[0];
    assert_eq!(terminal.session.snapshot().columns_of(&range, 1), 0..2);
}

#[test]
fn a_search_keeps_the_most_recent_matches() {
    let total = Query::MATCH_LIMIT + 5;
    let terminal = Terminal::with_history(10, 2, usize::MAX, &"x\r\n".repeat(total));
    let found = terminal.session.find(&Query::new("x"));
    assert_eq!(found.len(), Query::MATCH_LIMIT);
    assert_eq!(found[0].start.line, 5);
}

#[test]
fn extracts_and_searches_blocks() {
    let terminal = Terminal::new(
        6,
        4,
        "\x1b]133;C\x07uma linha\r\n\r\n\x1b[1mfim\x1b[m da linha\r\n\x1b]133;D;0\x07",
    );
    let block = terminal.session.blocks().remove(0);
    assert_eq!(block.text(), "uma linha\n\nfim da linha");
    let found: Vec<_> = block
        .find(&Query::new("LINHA"))
        .into_iter()
        .map(|range| (range.start.line, range.start.column, range.end.column))
        .collect();
    assert_eq!(found, [(0, 4, 8), (2, 7, 11)]);
}

fn piece() -> impl Strategy<Value = String> {
    prop_oneof![
        "[ab ]{1,12}",
        "[世é]{1,5}",
        Just("\r\n".to_owned()),
        Just("\x1b[S".to_owned()),
        Just("\x1b[2;4r".to_owned()),
        Just("\x1b[r".to_owned()),
        Just("\x1bM".to_owned()),
        Just("\x1b[2L".to_owned()),
        Just("\x1b[3J".to_owned()),
        Just("\x1b[?1049h".to_owned()),
        Just("\x1b[?1049l".to_owned()),
    ]
}

proptest! {
    /// Nenhuma ordem de operações deixa a seleção fora do texto, e a visão
    /// destaca só o que existe.
    #[test]
    fn a_selection_is_always_valid(
        history in 0usize..6,
        mode in prop_oneof![Just(Character), Just(Word), Just(Line)],
        points in vec((-20i64..20, 0usize..20), 2),
        steps in vec((piece(), 1u16..12, 1u16..6), 1..20),
    ) {
        let mut terminal = Terminal::with_history(6, 4, history, "");
        for (index, (text, columns, rows)) in steps.into_iter().enumerate() {
            terminal.feed(&text);
            if index % 3 == 0 {
                terminal.session.resize(size(columns, rows)).unwrap();
            }
            if index % 4 == 0 {
                let point = |at: usize| Position { line: points[at].0, column: points[at].1 };
                terminal.session.start_selection(point(0), mode);
                terminal.session.extend_selection(point(1));
            }
            let snapshot = terminal.session.snapshot();
            if let Some(range) = snapshot.selection() {
                prop_assert!(range.start <= range.end);
                prop_assert!(range.end.column < snapshot.columns());
                for row in 0..snapshot.rows().len() {
                    prop_assert!(snapshot.columns_of(&range, row).end <= snapshot.columns());
                }
            }
            terminal.session.selected_text();
        }
    }

    /// Selecionar tudo devolve o texto que o programa escreveu, em qualquer
    /// largura, e a busca o encontra no mesmo lugar.
    #[test]
    fn extraction_and_search_do_not_depend_on_the_width(
        lines in vec("[a-c世é]{0,20}", 1..12),
        widths in vec(2u16..30, 1..4),
        wanted in "[a-c世é]{1,3}",
    ) {
        let text = lines.join("\n");
        let terminal = Terminal::new(10, 3, &text.replace('\n', "\r\n"));
        let expected: Vec<&str> = lines.iter().flat_map(|line| line.matches(&wanted)).collect();
        for width in widths {
            terminal.session.resize(size(width, 3)).unwrap();
            prop_assert_eq!(terminal.found(&Query::case_sensitive(&wanted)), &expected[..]);
            terminal.session.select_all();
            let selected = terminal.selected().unwrap_or_default();
            prop_assert_eq!(selected.trim_end_matches('\n'), text.trim_end_matches('\n'));
        }
    }
}
