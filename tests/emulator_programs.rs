//! Programas reais em um pseudoterminal, com a tela, as respostas e a entrada do
//! emulador trabalhando juntas.
#![cfg(target_os = "linux")]

use std::{
    io::{Read, Write},
    process::Command,
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

use rats_input::{Chord, Event, Key, KeyState, Modifiers};
use rats_terminal::emulator::{
    TerminalSize,
    grid::Screen,
    input::encode,
    process::Process,
    pty::{Pty, PtyWriter},
    vt::{Parser, interpret},
};

const TIMEOUT: Duration = Duration::from_secs(10);

struct Terminal {
    pty: Pty,
    process: Process,
    writer: PtyWriter,
    output: Receiver<Vec<u8>>,
    parser: Parser,
    screen: Screen,
}

impl Terminal {
    fn start(program: &str, args: &[&str]) -> Self {
        let size = TerminalSize::new(60, 16).unwrap();
        let (mut pty, peer) = Pty::open(size).unwrap();
        let mut command = Command::new(program);
        command
            .args(args)
            .env("TERM", "xterm-256color")
            .env("LANG", "C.UTF-8")
            .env_remove("LESS")
            .env_remove("TMUX");
        let process = Process::spawn(command, peer).unwrap();
        let mut reader = pty.take_reader().unwrap();
        let (send, output) = mpsc::channel();
        thread::spawn(move || {
            let mut buffer = [0; 4096];
            while let Ok(count) = reader.read(&mut buffer) {
                if count == 0 || send.send(buffer[..count].to_vec()).is_err() {
                    break;
                }
            }
        });
        Self {
            writer: pty.writer(),
            pty,
            process,
            output,
            parser: Parser::new(),
            screen: Screen::new(size).unwrap(),
        }
    }

    fn apply(&mut self, bytes: &[u8]) {
        let mut replies = Vec::new();
        self.parser.advance(bytes, |event| {
            interpret(&mut self.screen, event, &mut replies);
        });
        // O programa pode ter terminado antes de ler a resposta.
        let _ = self.writer.write_all(&replies);
    }

    fn text(&self) -> String {
        let lines: Vec<_> = self.screen.rows().iter().map(|row| row.text()).collect();
        lines.join("\n")
    }

    /// Atualiza a tela até a condição valer.
    #[track_caller]
    fn wait(&mut self, what: &str, done: impl Fn(&Screen, &str) -> bool) {
        let deadline = Instant::now() + TIMEOUT;
        while !done(&self.screen, &self.text()) {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.output.recv_timeout(left) {
                Ok(bytes) => self.apply(&bytes),
                Err(err) => panic!("{what}: {err}\n{}", self.text()),
            }
        }
    }

    #[track_caller]
    fn expect(&mut self, text: &str) {
        self.wait(text, |_, screen| screen.contains(text));
    }

    fn send(&self, event: &Event) {
        let bytes = encode(event, self.screen.modes()).unwrap();
        self.pty.writer().write_all(&bytes).unwrap();
    }

    fn type_text(&self, text: &str) {
        self.send(&Event::Text(text.into()));
    }

    fn press(&self, key: Key) {
        self.press_with(key, Modifiers::default());
    }

    fn press_with(&self, key: Key, modifiers: Modifiers) {
        self.send(&Event::Key(Chord { key, modifiers }, KeyState::Press));
    }

    #[track_caller]
    fn finish(mut self) {
        while let Ok(bytes) = self.output.recv_timeout(TIMEOUT) {
            self.apply(&bytes);
        }
        let status = self.process.wait_timeout(TIMEOUT).unwrap();
        assert!(
            status.is_some_and(|status| status.success()),
            "{status:?}\n{}",
            self.text()
        );
    }
}

const CONTROL: Modifiers = Modifiers {
    shift: false,
    control: true,
    alt: false,
    super_key: false,
};

#[test]
fn a_program_reads_the_replies() {
    let script = r#"stty raw -echo
        printf 'abc\033[6n'; reply=$(dd bs=1 count=6 2>/dev/null)
        stty sane; printf '\r\n%s\n' "$reply" | tr '\033' '^'"#;
    let mut terminal = Terminal::start("/bin/sh", &["-c", script]);
    terminal.expect("^[1;4R");
    terminal.finish();
}

#[test]
fn a_shell_runs_what_is_typed_and_pasted() {
    let mut terminal = Terminal::start("/bin/sh", &["-c", "cat; echo fim"]);
    terminal.type_text("olá");
    terminal.press(Key::Enter);
    terminal.wait("eco e saída", |_, text| text.matches("olá").count() == 2);
    terminal.send(&Event::Paste("um\ndois\n".into()));
    terminal.wait("colagem", |_, text| text.matches("dois").count() == 2);
    terminal.press_with(Key::Char('d'), CONTROL);
    terminal.expect("fim");
    terminal.finish();
}

#[test]
fn the_main_screen_returns_after_a_full_screen_program() {
    let script = r#"echo antes; printf '\033[?1049h\033[2J\033[Hcheia'; read -r line
        printf '\033[?1049l'; echo depois"#;
    let mut terminal = Terminal::start("/bin/sh", &["-c", script]);
    terminal.expect("cheia");
    assert!(terminal.screen.modes().alternate_screen);
    assert!(!terminal.text().contains("antes"));
    terminal.press(Key::Enter);
    terminal.expect("antes\ndepois");
    terminal.finish();
}

// Os testes abaixo dependem de programas que podem não estar instalados.
// `cargo test --features emulator --test emulator_programs -- --ignored`

#[test]
#[ignore = "exige vim"]
fn vim_edits_a_file() {
    let mut terminal = Terminal::start("vim", &["-u", "NONE", "-N", "-c", "set mouse=a", "-n"]);
    terminal.expect("~");
    terminal.type_text("i");
    terminal.expect("-- INSERT --");
    terminal.type_text("primeira linha");
    terminal.press(Key::Enter);
    terminal.type_text("ação 世界");
    terminal.press(Key::Up);
    terminal.press(Key::Home);
    terminal.type_text(">");
    terminal.press(Key::Escape);
    terminal.expect(">primeira linha\nação 世界\n~");
    terminal.type_text(":q!");
    terminal.press(Key::Enter);
    terminal.finish();
}

#[test]
#[ignore = "exige less"]
fn less_pages_with_the_keys_and_the_wheel() {
    let mut terminal = Terminal::start("/bin/sh", &["-c", "seq 100 | less"]);
    terminal.expect("15\n:");
    terminal.press(Key::PageDown);
    terminal.expect("30\n:");
    let scroll = Event::Mouse {
        action: rats_input::Mouse::Scroll {
            horizontal: 0,
            vertical: 1,
        },
        column: 0,
        row: 0,
        modifiers: Modifiers::default(),
    };
    terminal.send(&scroll);
    terminal.wait("roda", |screen, _| screen.rows()[0].text() == "13");
    terminal.type_text("q");
    terminal.finish();
}

#[test]
#[ignore = "exige nano"]
fn nano_draws_its_interface() {
    let mut terminal = Terminal::start("nano", &["-I"]);
    terminal.expect("GNU nano");
    terminal.type_text("texto");
    terminal.expect("texto");
    terminal.press_with(Key::Char('x'), CONTROL);
    terminal.expect("Save modified buffer");
    terminal.type_text("n");
    terminal.finish();
}

#[test]
#[ignore = "exige htop"]
fn htop_draws_and_quits() {
    let mut terminal = Terminal::start("htop", &[]);
    terminal.expect("PID");
    terminal.expect("Load average");
    terminal.press(Key::Function(10));
    terminal.finish();
}

#[test]
#[ignore = "exige tmux"]
fn tmux_splits_with_line_characters() {
    let socket = format!("rats-terminal-{}", std::process::id());
    let args = ["-L", &socket, "-f", "/dev/null", "new-session", "sh"];
    let mut terminal = Terminal::start("tmux", &args);
    terminal.expect("[0] 0:");
    terminal.press_with(Key::Char('b'), CONTROL);
    terminal.type_text("%");
    terminal.expect("│");
    terminal.type_text("exit");
    terminal.press(Key::Enter);
    terminal.wait("um painel", |_, text| !text.contains('│'));
    terminal.type_text("exit");
    terminal.press(Key::Enter);
    terminal.expect("[exited]");
    terminal.finish();
}
