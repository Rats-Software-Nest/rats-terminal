//! Blocos: comandos marcados com OSC 133, guardados sem tirar nada da grade.

use std::{num::NonZeroU16, sync::Arc, time::Duration};

use proptest::{collection::vec, prelude::*};
use rats_terminal::emulator::{
    Block, TerminalConfig, TerminalEvent, TerminalSession, TerminalSize, TerminalSnapshot,
    grid::{CellWidth, Color, Row},
    session::Transport,
};

const PROMPT: &str = "\x1b]133;A\x07$ ";
const OUTPUT: &str = "\r\n\x1b]133;C\x07";
const END: &str = "\x1b]133;D;0\x07";

struct Terminal {
    session: TerminalSession,
    transport: Transport,
}

fn size(columns: u16, rows: u16) -> TerminalSize {
    TerminalSize::new(columns, rows).unwrap()
}

impl Terminal {
    fn new(columns: u16, rows: u16) -> Self {
        Self::with(TerminalConfig::new(size(columns, rows)))
    }

    fn with(config: TerminalConfig) -> Self {
        let (session, transport) = TerminalSession::detached(config).unwrap();
        Self { session, transport }
    }

    fn feed(&mut self, text: &str) -> &mut Self {
        self.transport.output.feed(text.as_bytes());
        self
    }

    /// Um comando inteiro, do prompt ao fim.
    fn command(&mut self, name: &str, output: &str, code: &str) -> &mut Self {
        self.feed(PROMPT).feed(name);
        self.feed(&format!("\r\n\x1b]133;C;cmdline_url={name}\x07"));
        self.feed(output).feed(&format!("\x1b]133;D;{code}\x07"))
    }

    fn resize(&mut self, columns: u16, rows: u16) -> &mut Self {
        self.session.resize(size(columns, rows)).unwrap();
        self
    }

    fn blocks(&self) -> Vec<Arc<Block>> {
        self.session.blocks()
    }

    #[track_caller]
    fn only_block(&self) -> Arc<Block> {
        let mut blocks = self.blocks();
        assert_eq!(blocks.len(), 1);
        blocks.remove(0)
    }

    /// Texto da tela a partir do prompt mais recente.
    #[track_caller]
    fn live(&self) -> Vec<String> {
        let snapshot = self.session.snapshot();
        let start = snapshot.live_start().expect("há um prompt");
        let first = start
            .checked_sub(snapshot.history_len() - snapshot.scroll_offset())
            .expect("prompt visível");
        screen(&snapshot)[first..].to_vec()
    }
}

fn texts(rows: &[Row]) -> Vec<String> {
    rows.iter().map(Row::text).collect()
}

fn screen(snapshot: &TerminalSnapshot) -> Vec<String> {
    let mut lines = texts(snapshot.rows());
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

#[test]
fn keeps_each_command_and_the_grid() {
    let mut terminal = Terminal::new(20, 8);
    terminal.command("um", "a\r\n\r\n\x1b[31mb\x1b[m\r\n", "0");
    terminal.command("dois", "erro", "2");
    terminal.feed("\r\n").feed(PROMPT);

    let blocks = terminal.blocks();
    let summary: Vec<_> = blocks
        .iter()
        .map(|block| (block.id(), block.command(), block.exit_code()))
        .collect();
    assert_eq!(
        summary,
        [(1, Some("um"), Some(0)), (2, Some("dois"), Some(2))]
    );
    assert_eq!(texts(blocks[0].lines()), ["a", "", "b"]);
    let style = blocks[0].lines()[2].cells()[0].style();
    assert_eq!(style.foreground, Color::Indexed(1));
    assert_eq!(texts(blocks[1].lines()), ["erro"]);
    assert!(blocks[0].started_at() <= blocks[1].started_at());
    for block in &blocks {
        assert!(!block.is_truncated() && !block.used_alternate_screen());
        assert!(block.duration() < Duration::from_secs(60));
    }

    let snapshot = terminal.session.snapshot();
    assert_eq!(
        screen(&snapshot),
        ["$ um", "a", "", "b", "$ dois", "erro", "$"]
    );
    assert_eq!(terminal.live(), ["$"]);
}

#[test]
fn tells_what_is_running() {
    let mut terminal = Terminal::new(20, 5);
    let running = |terminal: &Terminal| {
        let snapshot = terminal.session.snapshot();
        let command = snapshot.running()?.command();
        Some(command.map(str::to_owned))
    };
    assert_eq!(terminal.session.snapshot().live_start(), None);
    terminal.feed(PROMPT).feed("x");
    assert_eq!(running(&terminal), None);
    terminal.feed("\r\n\x1b]133;C;cmdline_url=make%20all\x07...");
    assert_eq!(running(&terminal), Some(Some("make all".into())));
    // O prompt continua sendo o começo do que está vivo.
    assert_eq!(terminal.live(), ["$ x", "..."]);
    assert!(terminal.blocks().is_empty());
    terminal.feed(END);
    assert_eq!(running(&terminal), None);
    assert_eq!(terminal.only_block().command(), Some("make all"));
}

#[test]
fn works_without_marks() {
    let mut terminal = Terminal::new(10, 3);
    terminal.feed("a\r\nb\x1b]133;B\x07\x1b]133;D;0\x07\x1b]133;Z\x07\x1b]133\x07");
    assert!(terminal.blocks().is_empty());
    let snapshot = terminal.session.snapshot();
    assert_eq!(screen(&snapshot), ["a", "b"]);
    assert_eq!(snapshot.live_start(), None);
    assert!(snapshot.running().is_none());
}

#[test]
fn capture_can_be_disabled() {
    let mut config = TerminalConfig::new(size(10, 4));
    config.capture_blocks = false;
    let mut terminal = Terminal::with(config);
    terminal.command("um", "a\r\n", "0").feed(PROMPT);
    assert!(terminal.blocks().is_empty());
    let snapshot = terminal.session.snapshot();
    assert_eq!(screen(&snapshot), ["$ um", "a", "$"]);
    assert_eq!(snapshot.live_start(), None);
}

#[test]
fn events_tell_when_the_list_changes() {
    let mut terminal = Terminal::new(10, 4);
    let events = terminal.session.take_events().unwrap();
    let pending = |terminal: &mut Terminal, text: &str| {
        terminal.feed(text);
        let found = std::iter::from_fn(|| events.try_recv().ok());
        found
            .filter(|event| matches!(event, TerminalEvent::Blocks))
            .count()
    };
    assert_eq!(pending(&mut terminal, PROMPT), 0);
    assert_eq!(pending(&mut terminal, OUTPUT), 0);
    assert_eq!(pending(&mut terminal, END), 1);
    assert_eq!(pending(&mut terminal, END), 0);
    assert_eq!(pending(&mut terminal, "\x1b[3J"), 1);
    assert_eq!(pending(&mut terminal, "\x1b[3J"), 0);
}

#[test]
fn incomplete_marks_lose_nothing() {
    // Um shell dentro do outro: o comando de fora termina sem código.
    let mut terminal = Terminal::new(20, 8);
    terminal
        .feed(PROMPT)
        .feed("zsh")
        .feed(OUTPUT)
        .feed("oi\r\n");
    terminal.command("ls", "x\r\n", "1");
    // O fim do comando de fora chega quando ele já não está em execução.
    terminal.feed("\x1b]133;D;0\x07");
    // A saída de um comando que começa sem o fim do anterior.
    terminal.feed(OUTPUT).feed("y\r\n").feed(OUTPUT).feed("z");
    terminal.feed("\x1b]133;D;erro\x07");
    let found: Vec<_> = terminal
        .blocks()
        .iter()
        .map(|block| (texts(block.lines()), block.exit_code()))
        .collect();
    let line = |text: &str| vec![text.to_owned()];
    // A quebra que `OUTPUT` escreve antes da marca é uma linha em branco.
    let expected = [
        (line("oi"), None),
        (line("x"), Some(1)),
        (vec!["y".to_owned(), String::new()], None),
        (line("z"), None),
    ];
    assert_eq!(found, expected);
}

#[test]
fn full_screen_programs_stay_in_the_grid() {
    let mut terminal = Terminal::new(20, 4);
    terminal
        .feed(PROMPT)
        .feed("vim")
        .feed(OUTPUT)
        .feed("antes\r\n");
    terminal.feed("\x1b[?1049h\x1b[Htexto\x1b[2J\x1b[5S");
    // Marcas de um shell dentro do programa não são desta sessão.
    terminal.command("dentro", "x", "0");
    assert_eq!(terminal.session.snapshot().live_start(), None);
    assert!(terminal.blocks().is_empty());
    terminal.feed("\x1b[?1049ldepois").feed(END);
    let block = terminal.only_block();
    assert!(block.used_alternate_screen());
    assert_eq!(texts(block.lines()), ["antes", "depois"]);

    terminal.command("ls", "", "0");
    let blocks = terminal.blocks();
    assert!(!blocks[1].used_alternate_screen());
    assert!(blocks[1].lines().is_empty());
}

#[test]
fn output_longer_than_the_history_loses_the_start() {
    let mut config = TerminalConfig::new(size(10, 3));
    config.history_lines = 4;
    let mut terminal = Terminal::with(config);
    let output: String = (1..=20).map(|n| format!("{n}\r\n")).collect();
    terminal.command("seq", &output, "0");
    let block = terminal.only_block();
    assert!(block.is_truncated());
    assert_eq!(texts(block.lines()), ["15", "16", "17", "18", "19", "20"]);

    // Sem histórico, resta o que está na tela.
    config.history_lines = 0;
    let mut terminal = Terminal::with(config);
    terminal.command("seq", &output, "0");
    let block = terminal.only_block();
    assert!(block.is_truncated());
    assert_eq!(texts(block.lines()), ["19", "20"]);
    terminal.command("eco", "a\r\nb", "0");
    let blocks = terminal.blocks();
    assert!(!blocks[1].is_truncated());
    assert_eq!(texts(blocks[1].lines()), ["a", "b"]);
}

#[test]
fn clearing_starts_the_output_over() {
    // Sem apagar o histórico, os blocos ficam.
    let mut terminal = Terminal::new(10, 4);
    terminal.command("um", "a\r\n", "0");
    terminal.command("limpa", "b\r\nc\x1b[H\x1b[Jd", "0");
    let blocks = terminal.blocks();
    assert_eq!(texts(blocks[1].lines()), ["d"]);
    assert!(!blocks[1].is_truncated());

    // O `clear` e o `reset` apagam também o que já foi guardado.
    for wipe in ["\x1b[H\x1b[2J\x1b[3J", "\x1bc"] {
        let mut terminal = Terminal::new(10, 4);
        terminal.command("um", "a\r\nb\r\nc\r\nd\r\ne\r\n", "0");
        terminal.command("clear", wipe, "0").feed(PROMPT);
        let block = terminal.only_block();
        assert_eq!((block.id(), block.command()), (2, Some("clear")));
        assert!(block.lines().is_empty() && !block.is_truncated());
        assert_eq!(terminal.live(), ["$"]);
    }

    // Control+L redesenha o prompt no alto.
    let mut terminal = Terminal::new(10, 4);
    terminal.command("um", "a\r\n", "0").feed(PROMPT);
    terminal.feed("\x1b[H\x1b[2J$ x");
    assert_eq!(terminal.live(), ["$ x"]);
}

#[test]
fn resetting_while_reading_the_history_goes_back_to_the_screen() {
    let mut terminal = Terminal::new(10, 2);
    terminal.feed("a\r\nb\r\nc\r\nd");
    terminal.session.scroll(1);
    terminal.feed("\x1bcx");
    let snapshot = terminal.session.snapshot();
    assert_eq!(
        (screen(&snapshot), snapshot.scroll_offset()),
        (vec!["x".into()], 0)
    );
}

#[test]
fn follows_lines_moved_without_the_history() {
    // A saída começa na linha 4 e a tela muda acima dela.
    let start = "$\r\nx\r\n$ c";
    for (movement, expected) in [
        // Remove e insere uma linha no alto.
        ("\x1b7\x1b[1;1H\x1b[M\x1b8\x1b[A", vec!["um", "dois"]),
        ("\x1b7\x1b[1;1H\x1b[L\x1b8\x1b[B", vec!["um", "dois"]),
        // Rola uma região que acaba acima do cursor.
        ("\x1b7\x1b[1;2r\x1b[2;1H\n\x1b[r\x1b8", vec!["um", "dois"]),
        // Remove a primeira linha da saída.
        ("\x1b7\x1b[4;1H\x1b[M\x1b8\x1b[A", vec!["dois"]),
    ] {
        let mut terminal = Terminal::new(10, 8);
        terminal.feed(start).feed(OUTPUT).feed("um\r\ndois\r\n");
        terminal.feed(movement).feed(END);
        let block = terminal.only_block();
        assert_eq!(texts(block.lines()), expected, "{movement:?}");
        assert!(!block.is_truncated());
    }
}

#[test]
fn blocks_can_be_divided_in_any_width() {
    let mut terminal = Terminal::new(6, 4);
    terminal.command("x", "abcdefgh漢字\r\nij\r\n", "0");
    let block = terminal.only_block();
    assert_eq!(texts(block.lines()), ["abcdefgh漢字", "ij"]);
    let rows = |columns| texts(&block.rows(NonZeroU16::new(columns).unwrap()));
    assert_eq!(rows(80), ["abcdefgh漢字", "ij"]);
    assert_eq!(rows(9), ["abcdefgh", "漢字", "ij"]);
    assert_eq!(rows(3), ["abc", "def", "gh", "漢", "字", "ij"]);
}

#[test]
fn blocks_have_limits() {
    let mut terminal = Terminal::new(10, 3);
    for number in 0..Block::COUNT_LIMIT + 5 {
        terminal.command(&number.to_string(), "", "0");
    }
    let blocks = terminal.blocks();
    assert_eq!(blocks.len(), Block::COUNT_LIMIT);
    assert_eq!(blocks[0].command(), Some("5"));

    let mut terminal = Terminal::new(200, 3);
    let output = format!("{}\r\n", "x".repeat(200)).repeat(4000);
    for name in ["a", "b", "c"] {
        terminal.command(name, &output, "0");
    }
    let names: Vec<_> = terminal
        .blocks()
        .iter()
        .map(|block| block.command().unwrap().to_owned())
        .collect();
    assert_eq!(names, ["b", "c"]);
}

#[test]
fn debug_hides_the_content() {
    let mut terminal = Terminal::new(20, 4);
    terminal.command("segredo", "senha", "0");
    terminal.feed("\x1b]133;C;cmdline_url=segredo\x07");
    let snapshot = terminal.session.snapshot();
    let text = format!("{:?} {:?}", terminal.only_block(), snapshot.running());
    assert!(
        !text.contains("segredo") && !text.contains("senha"),
        "{text}"
    );
}

/// Linhas com texto comum, estreito e largo.
/// O prompt desce com `CSI T`, fica abaixo do cursor e não cabe na nova altura.
#[test]
fn a_prompt_below_the_cursor_can_leave_the_screen() {
    let mut terminal = Terminal::new(8, 4);
    terminal.feed(PROMPT).feed("\x1b[2T\x1b[H");
    terminal.resize(8, 1);
    let snapshot = terminal.session.snapshot();
    let start = snapshot.live_start().unwrap();
    assert!(start < snapshot.history_len() + snapshot.rows().len());
}

/// O comando volta ao começo da linha e cobre o ponto em que a saída começou
/// com a segunda metade de um caractere largo.
#[test]
fn a_wide_character_over_the_start_is_kept_whole() {
    let mut terminal = Terminal::new(20, 5);
    terminal.feed("\x1b]133;A\x07$").feed(OUTPUT);
    terminal.feed("\r漢b\r\n").feed(END);
    assert_eq!(texts(terminal.only_block().lines()), ["漢b"]);
}

fn output() -> impl Strategy<Value = Vec<String>> {
    vec("([a-z漢é]| [a-z]){0,30}", 0..12)
}

proptest! {
    /// A saída guardada é a que o programa escreveu, por mais que a janela mude
    /// de tamanho no meio dela.
    #[test]
    fn resizing_never_changes_the_output(
        before in output(),
        parts in vec((output(), 2_u16..40, 1_u16..10), 1..5),
    ) {
        let mut terminal = Terminal::new(20, 5);
        for line in &before {
            terminal.feed(line).feed("\r\n");
        }
        terminal.feed(PROMPT).feed(OUTPUT);
        let mut expected = Vec::new();
        for (lines, columns, rows) in parts {
            for line in lines {
                terminal.feed(&line).feed("\r\n");
                expected.push(line);
            }
            terminal.resize(columns, rows);
        }
        terminal.feed(END).feed(PROMPT);
        let block = terminal.only_block();
        prop_assert!(!block.is_truncated());
        prop_assert_eq!(texts(block.lines()), expected);
        terminal.session.scroll(isize::MAX);
        let snapshot = terminal.session.snapshot();
        let start = snapshot.live_start().unwrap();
        prop_assert!(start < snapshot.history_len() + snapshot.rows().len());
        let last = snapshot.history_len() + snapshot.rows().len() - start;
        terminal.session.scroll_to_end();
        let rows = screen(&terminal.session.snapshot());
        if last <= terminal.session.snapshot().rows().len() {
            prop_assert_eq!(rows.last().map(String::as_str), Some("$"));
        }
    }

    /// Nenhuma sequência de marcas e movimentos quebra a sessão.
    #[test]
    fn any_order_of_marks_is_safe(
        parts in vec(
            prop_oneof![
                Just(PROMPT), Just(OUTPUT), Just(END), Just("abc漢def\r\n"), Just("\n\n\n"),
                Just("\x1b[H"), Just("\x1b[2J"), Just("\x1b[3J"), Just("\x1bc"), Just("\x1b[2;3r"),
                Just("\x1b[2L"), Just("\x1b[3M"), Just("\x1b[2S"), Just("\x1b[2T"), Just("\x1bM"),
                Just("\x1b[?1049h"), Just("\x1b[?1049l"), Just("\x1b[A"), Just("resize"),
            ],
            0..60,
        ),
        history in 0_usize..6,
        widths in vec(1_u16..12, 60),
    ) {
        let mut config = TerminalConfig::new(size(8, 4));
        config.history_lines = history;
        let mut terminal = Terminal::with(config);
        for (index, part) in parts.into_iter().enumerate() {
            if part == "resize" {
                terminal.resize(widths[index], widths[59 - index]);
            } else {
                terminal.feed(part);
            }
            let snapshot = terminal.session.snapshot();
            if let Some(start) = snapshot.live_start() {
                prop_assert!(start < snapshot.history_len() + snapshot.rows().len());
            }
        }
        for block in terminal.blocks() {
            for row in block.rows(NonZeroU16::new(3).unwrap()) {
                prop_assert!(row.cells().len() <= 3);
                prop_assert!(row.cells().first().map(|cell| cell.width()) != Some(CellWidth::Spacer));
            }
        }
    }
}
