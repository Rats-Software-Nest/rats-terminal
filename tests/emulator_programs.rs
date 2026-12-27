//! Programas reais em uma sessão, comandados pela entrada do usuário.
#![cfg(target_os = "linux")]

use std::{
    process::Command,
    time::{Duration, Instant},
};

use rats_input::{Chord, Event, Key, KeyState, Modifiers};
use rats_terminal::emulator::{
    TerminalConfig, TerminalEvent, TerminalSession, TerminalSize, TerminalSnapshot,
    session::TerminalEvents,
};

const TIMEOUT: Duration = Duration::from_secs(10);

struct Terminal {
    session: TerminalSession,
    events: TerminalEvents,
}

impl Terminal {
    fn start(program: &str, args: &[&str]) -> Self {
        let size = TerminalSize::new(60, 16).unwrap();
        let mut command = Command::new(program);
        command
            .args(args)
            .env("LANG", "C.UTF-8")
            .env_remove("LESS")
            .env_remove("TMUX");
        let mut session = TerminalSession::spawn(command, TerminalConfig::new(size)).unwrap();
        let events = session.take_events().unwrap();
        Self { session, events }
    }

    fn text(&self) -> String {
        text(&self.session.snapshot())
    }

    /// Espera até a condição valer.
    #[track_caller]
    fn wait(&self, what: &str, done: impl Fn(&TerminalSnapshot, &str) -> bool) {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let snapshot = self.session.snapshot();
            if done(&snapshot, &text(&snapshot)) {
                return;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if let Err(err) = self.events.recv_timeout(left) {
                panic!("{what}: {err}\n{}", self.text());
            }
        }
    }

    #[track_caller]
    fn expect(&self, text: &str) {
        self.wait(text, |_, screen| screen.contains(text));
    }

    fn send(&self, event: &Event) {
        self.session.send(event).unwrap();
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
    fn finish(self) {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.events.recv_timeout(left) {
                Ok(TerminalEvent::Exited(status)) => {
                    return assert!(status.success(), "{status:?}\n{}", self.text());
                }
                Ok(_) => {}
                Err(err) => panic!("fim: {err}\n{}", self.text()),
            }
        }
    }
}

fn text(snapshot: &TerminalSnapshot) -> String {
    let lines: Vec<_> = snapshot.rows().iter().map(|row| row.text()).collect();
    lines.join("\n")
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
    let terminal = Terminal::start("/bin/sh", &["-c", script]);
    terminal.expect("^[1;4R");
    terminal.finish();
}

#[test]
fn a_shell_runs_what_is_typed_and_pasted() {
    let terminal = Terminal::start("/bin/sh", &["-c", "cat; echo fim"]);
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
    let terminal = Terminal::start("/bin/sh", &["-c", script]);
    terminal.expect("cheia");
    assert!(terminal.session.snapshot().modes().alternate_screen);
    assert!(!terminal.text().contains("antes"));
    terminal.press(Key::Enter);
    terminal.expect("antes\ndepois");
    terminal.finish();
}

// Os testes abaixo dependem de programas que podem não estar instalados.
// `cargo test --features emulator --test emulator_programs -- --ignored`

#[test]
#[ignore = "exige bash"]
fn a_shell_prompt_survives_resizing() {
    let terminal = Terminal::start("bash", &["--norc", "--noprofile"]);
    let resize = |columns, rows| {
        let size = TerminalSize::new(columns, rows).unwrap();
        terminal.session.resize(size).unwrap();
    };
    terminal.type_text("PS1='pronto> '; seq 30; printf '%s\\n' {a..z}{0..3} | paste -sd ' '");
    terminal.press(Key::Enter);
    terminal.wait("comando", |_, text| text.ends_with("z3\npronto>"));
    let before = terminal.text();
    resize(25, 9);
    terminal.wait("tela menor", |_, text| text.ends_with("z3\npronto>"));
    resize(60, 16);
    terminal.wait("tela original", |_, text| text == before);
    terminal.type_text("exit");
    terminal.press(Key::Enter);
    terminal.finish();
}

#[test]
#[ignore = "exige vim"]
fn vim_edits_a_file() {
    let terminal = Terminal::start("vim", &["-u", "NONE", "-N", "-c", "set mouse=a", "-n"]);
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
    let terminal = Terminal::start("/bin/sh", &["-c", "seq 100 | less"]);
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
    let terminal = Terminal::start("nano", &["-I"]);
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
    let terminal = Terminal::start("htop", &[]);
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
    let terminal = Terminal::start("tmux", &args);
    terminal.expect("[0] 0:");
    terminal.press_with(Key::Char('b'), CONTROL);
    // Teclas a menos de um milissegundo são uma colagem para o tmux
    // (`assume-paste-time`), e o prefixo não vale nela.
    std::thread::sleep(Duration::from_millis(20));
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
