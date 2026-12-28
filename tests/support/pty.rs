use std::{
    fs::File,
    io::{self, IsTerminal, Read, Write},
    num::NonZeroUsize,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    path::Path,
    process::{Child, Stdio},
    thread,
    time::{Duration, Instant},
};

use ratatui::Frame;
use rats_core::{AppInfo, Application, Update};
use rats_input::{Chord, Event as Input, Key, KeyState, Modifiers};
use rats_runtime::{Clipboard, Event, Runtime, View};
use rats_terminal::{Session, poll, run};
use rustix::{
    event::{PollFd, PollFlags, Timespec},
    fs::{Mode, OFlags, open},
    io::{Errno, dup},
    process::{ioctl_tiocsctty, setsid},
    pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt},
    stdio::dup2_stdout,
    termios::{
        Action, LocalModes, SpecialCodeIndex, Termios, Winsize, tcflow, tcgetattr, tcsetwinsize,
    },
};

use super::{SCENARIO, child, collector};

const LOG: &str = "RATS_TERMINAL_TEST_LOG";

const TIMEOUT: Duration = Duration::from_secs(10);
const OPEN_SEQUENCE: &[&str] = &[
    "\x1b[?1049h",
    "\x1b[?25l",
    "\x1b[?1006h",
    "\x1b[?1004h",
    "\x1b[?2004h",
];
const RESTORE_SEQUENCE: &[&str] = &[
    "\x1b[?2004l",
    "\x1b[?1004l",
    "\x1b[?1006l",
    "\x1b[?25h",
    "\x1b[?1049l",
];

struct Pty {
    master: File,
    slave: File,
    child: Child,
    original: Termios,
    output: Vec<u8>,
}

impl Pty {
    fn start(scenario: &str) -> Self {
        Self::start_with(scenario, None)
    }

    fn start_with(scenario: &str, log: Option<&Path>) -> Self {
        let master =
            openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC).unwrap();
        grantpt(&master).unwrap();
        unlockpt(&master).unwrap();

        let path = ptsname(&master, Vec::new()).unwrap();
        let flags = OFlags::NOCTTY | OFlags::CLOEXEC;
        let slave = File::from(open(path.as_c_str(), flags | OFlags::RDWR, Mode::empty()).unwrap());
        let input =
            File::from(open(path.as_c_str(), flags | OFlags::RDONLY, Mode::empty()).unwrap());
        tcsetwinsize(&slave, size(80, 24)).unwrap();
        let original = tcgetattr(&slave).unwrap();
        assert!(
            original
                .local_modes
                .contains(LocalModes::ICANON | LocalModes::ECHO)
        );

        let mut command = child();
        command
            .env(SCENARIO, scenario)
            .stdin(input)
            .stdout(slave.try_clone().unwrap())
            .stderr(slave.try_clone().unwrap());
        match scenario {
            "no-stdin-tty" => {
                command.stdin(Stdio::null());
            }
            "no-stdout-tty" => {
                command.stdout(Stdio::null());
            }
            _ => {}
        }
        if let Some(path) = log {
            command.env(LOG, path);
        }
        let child = command.spawn().unwrap();
        Self {
            master: master.into(),
            slave,
            child,
            original,
            output: Vec::new(),
        }
    }

    fn expect(&mut self, marker: &str) {
        let deadline = Instant::now() + TIMEOUT;
        let interval = Timespec {
            tv_sec: 0,
            tv_nsec: 50_000_000,
        };
        while !self
            .output
            .windows(marker.len())
            .any(|part| part == marker.as_bytes())
        {
            assert!(
                Instant::now() < deadline,
                "marcador {marker:?} ausente: {:?}",
                String::from_utf8_lossy(&self.output)
            );
            let mut fds = [PollFd::new(&self.master, PollFlags::IN)];
            match rustix::event::poll(&mut fds, Some(&interval)) {
                Ok(0) | Err(Errno::INTR) => {}
                Ok(_) => {
                    let mut buffer = [0; 4096];
                    let len = self.master.read(&mut buffer).unwrap();
                    assert_ne!(len, 0, "fim da saída antes de {marker:?}");
                    self.output.extend_from_slice(&buffer[..len]);
                }
                Err(error) => panic!("leitura da saída do pseudoterminal: {error}"),
            }
        }
    }

    fn finish(mut self, check_sequences: bool) {
        self.expect("scenario-complete");
        let deadline = Instant::now() + TIMEOUT;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(
                    status.success(),
                    "{status}: {:?}",
                    String::from_utf8_lossy(&self.output)
                );
                break;
            }
            assert!(Instant::now() < deadline, "subprocesso não saiu");
            thread::sleep(Duration::from_millis(10));
        }

        if check_sequences {
            let output = String::from_utf8_lossy(&self.output);
            let mut remaining = output.as_ref();
            for sequence in OPEN_SEQUENCE.iter().chain(RESTORE_SEQUENCE) {
                let (_, tail) = remaining.split_once(sequence).unwrap_or_else(|| {
                    panic!("sequência ausente ou fora de ordem {sequence:?}: {output:?}")
                });
                remaining = tail;
            }
            assert!(!remaining.contains("\x1b[?1049l"), "restauração duplicada");
        }

        let restored = tcgetattr(&self.slave).unwrap();
        assert_eq!(restored.local_modes, self.original.local_modes);
        assert_eq!(restored.input_modes, self.original.input_modes);
        assert_eq!(restored.output_modes, self.original.output_modes);
        assert_eq!(restored.control_modes, self.original.control_modes);
        for code in [SpecialCodeIndex::VMIN, SpecialCodeIndex::VTIME] {
            assert_eq!(
                restored.special_codes[code],
                self.original.special_codes[code]
            );
        }
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn size(columns: u16, rows: u16) -> Winsize {
    Winsize {
        ws_row: rows,
        ws_col: columns,
        ws_xpixel: 0,
        ws_ypixel: 0,
    }
}

#[test]
fn session_rejects_each_noninteractive_stream_independently() {
    for scenario in ["no-stdin-tty", "no-stdout-tty"] {
        Pty::start(scenario).finish(false);
    }
}

#[test]
fn opens_and_explicitly_closes_a_session() {
    Pty::start("close").finish(true);
}

#[test]
fn drop_restores_a_session() {
    Pty::start("drop").finish(true);
}

#[test]
fn unwinding_restores_a_session() {
    Pty::start("unwind").finish(true);
}

#[test]
fn partial_open_failure_restores_raw_mode() {
    Pty::start("partial-open").finish(false);
}

#[test]
fn poll_returns_none_on_timeout_and_normalizes_input() {
    let mut pty = Pty::start("poll");
    pty.expect("poll-ready");
    pty.master.write_all(b"A").unwrap();
    pty.finish(true);
}

#[test]
fn runtime_dispatches_input_and_redraws_after_resize_before_shutdown() {
    let mut pty = Pty::start("runtime");
    pty.expect("draw:80x24");
    pty.master.write_all(b"a").unwrap();
    pty.expect("key:a");

    tcsetwinsize(&pty.slave, size(101, 37)).unwrap();
    pty.expect("resize:101x37");
    pty.expect("draw:101x37");

    pty.master.write_all(b"q").unwrap();
    pty.expect("key:q");
    pty.expect("shutdown");
    pty.finish(true);
}

/// Executa o cenário com coletor e devolve as linhas registradas.
fn logged(scenario: &str, drive: impl FnOnce(&mut Pty)) -> Vec<String> {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("host-{scenario}-{}.log", std::process::id()));
    let mut pty = Pty::start_with(scenario, Some(&path));
    drive(&mut pty);
    pty.finish(false);
    let log = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    log.lines().map(str::to_owned).collect()
}

/// Confere nível, target e campos de cada linha, na ordem.
fn assert_log(log: &[String], expected: &[&[&str]]) {
    assert_eq!(log.len(), expected.len(), "{log:#?}");
    for (line, fields) in log.iter().zip(expected) {
        for field in *fields {
            assert!(
                line.split('|').any(|part| part == *field),
                "{field:?} ausente em {line:?}"
            );
        }
    }
}

const READY: &[&str] = &[
    "INFO",
    "rats_terminal::host::session",
    "event=host.session.ready",
    "component=session",
    "session_id=1",
];

#[test]
fn logs_each_way_a_session_ends() {
    for (scenario, reason) in [
        ("close", "reason=close"),
        ("drop", "reason=drop"),
        ("unwind", "reason=unwind"),
    ] {
        let log = logged(scenario, |_| {});
        let closed: &[&str] = &[
            "INFO",
            "rats_terminal::host::session",
            "event=host.session.closed",
            "session_id=1",
            reason,
        ];
        assert_log(&log, &[READY, closed]);
        assert!(log.iter().all(|line| line.contains("|duration_ms=")));
    }
}

#[test]
fn logs_rejected_and_failed_openings_with_their_category() {
    let rejected: &[&str] = &[
        "WARN",
        "rats_terminal::host::session",
        "event=host.session.rejected",
        "error_kind=NotConnected",
        "recoverable=true",
    ];
    assert_log(&logged("no-stdin-tty", |_| {}), &[rejected]);

    let failed: &[&str] = &[
        "ERROR",
        "event=host.session.open_failed",
        "stage=setup",
        "error_kind=WouldBlock",
        "error_code=11",
    ];
    let restoration: &[&str] = &[
        "ERROR",
        "rats_terminal::host::restoration",
        "event=host.restoration.failed",
        "session_id=1",
        "recoverable=false",
    ];
    assert_log(&logged("partial-open", |_| {}), &[failed, restoration]);
}

#[test]
fn logs_runtime_failure_before_the_session_ends() {
    let log = logged("runtime-failure", |_| {});
    assert_log(
        &log,
        &[
            READY,
            &["SPAN", "rats_terminal::host", "host.run", "session_id=1"],
            &[
                "ERROR",
                "rats_terminal::host",
                "event=host.runtime.failed",
                "stage=draw",
                "error_kind=WouldBlock",
                "session_id=1",
            ],
            &["ERROR", "event=host.restoration.failed", "session_id=1"],
        ],
    );
}

#[test]
fn runtime_logs_totals_and_never_the_typed_content() {
    let typed = b"zyxwv";
    let pasted = "segredo-colado";
    let log = logged("runtime", |pty| {
        pty.expect("draw:80x24");
        for key in typed {
            pty.master.write_all(&[*key]).unwrap();
            pty.expect(&format!("key:{}", *key as char));
        }
        write!(pty.master, "\x1b[200~{pasted}\x1b[201~").unwrap();
        // O Crossterm pode perder um SIGWINCH que chega junto com a entrada.
        pty.expect("paste-received");
        tcsetwinsize(&pty.slave, size(101, 37)).unwrap();
        pty.expect("draw:101x37");
        pty.master.write_all(b"q").unwrap();
    });
    // O número de linhas é fixo, sem relação com a quantidade de entradas.
    assert_log(
        &log,
        &[
            READY,
            &["SPAN", "host.run", "session_id=1"],
            &[
                "DEBUG",
                "rats_terminal::host",
                "event=host.runtime.stopped",
                "component=runtime",
                "inputs=8",
                "resizes=1",
            ],
            &["event=host.session.closed", "reason=close"],
        ],
    );
    let log = log.join("\n");
    assert!(!log.contains(pasted) && !log.contains("Char("), "{log}");
}

#[test]
fn runtime_delivers_committed_text_and_services_the_clipboard() {
    let log = logged("clipboard", |pty| {
        pty.expect("draw");
        for (typed, events) in [
            ("a", "<key:a><text:a>"),
            ("A", "<key:a><text:A>"),
            ("Ç", "<key:Ç><text:Ç>"),
            // Alt+x e Control+x não confirmam texto.
            ("\x1bx", "<key:x>"),
            ("\x18", "<key:x>"),
        ] {
            pty.output.clear();
            pty.master.write_all(typed.as_bytes()).unwrap();
            pty.expect(events);
        }
        pty.master.write_all(b"w").unwrap();
        // "cópia privada" em base64, para a seleção do clipboard.
        pty.expect("\x1b]52;c;Y8OzcGlhIHByaXZhZGE=\x1b\\");
        pty.master.write_all(b"r").unwrap();
        pty.expect("<clipboard-error>");
        assert!(!String::from_utf8_lossy(&pty.output).contains("x><text"));
        pty.master.write_all(b"q").unwrap();
    });
    let log = log.join("\n");
    // Tecla e texto do mesmo gesto contam como uma entrada.
    assert!(log.contains("|inputs=8|"), "{log}");
    assert!(!log.contains("privada") && !log.contains("Y8Oz"), "{log}");
}

pub(super) fn run_scenario(scenario: &str) {
    // Crossterm can open /dev/tty. Make it resolve to the fixture's private PTY.
    setsid().unwrap();
    if let Some(path) = std::env::var_os(LOG) {
        collector::install(File::create(path).unwrap());
    }
    if scenario.starts_with("no-") {
        assert_ne!(io::stdin().is_terminal(), io::stdout().is_terminal());
        let error = Session::open().err().expect("stream sem TTY");
        assert_eq!(error.kind(), io::ErrorKind::NotConnected);
        eprintln!("scenario-complete");
        return;
    }
    ioctl_tiocsctty(io::stdin()).unwrap();
    match scenario {
        "runtime-failure" => {
            // Suspende a saída depois da abertura para o primeiro desenho falhar.
            let (runtime, _) = Runtime::new(BlockedApp, Duration::from_secs(1), NonZeroUsize::MIN);
            let stdout = dup(io::stdout()).unwrap();
            let blocked = open("/dev/tty", OFlags::RDWR | OFlags::NONBLOCK, Mode::empty()).unwrap();
            dup2_stdout(&blocked).unwrap();
            let error = run(runtime).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
            tcflow(&blocked, Action::OOn).unwrap();
            dup2_stdout(stdout).unwrap();
            // A restauração também falhou com a saída suspensa.
            crossterm::terminal::disable_raw_mode().unwrap();
        }
        "close" | "drop" | "unwind" => {
            let result = catch_unwind(AssertUnwindSafe(|| {
                let mut session = Session::open().unwrap();
                assert!(crossterm::terminal::is_raw_mode_enabled().unwrap());
                assert_eq!(
                    session.terminal().size().unwrap(),
                    ratatui::layout::Size::new(80, 24)
                );
                match scenario {
                    "unwind" => resume_unwind(Box::new("unwind fixture")),
                    "close" => session.close().unwrap(),
                    _ => drop(session),
                }
            }));
            if scenario == "unwind" {
                let payload = result.unwrap_err();
                assert_eq!(payload.downcast_ref::<&str>(), Some(&"unwind fixture"));
            } else if let Err(payload) = result {
                resume_unwind(payload);
            }
        }
        "partial-open" => {
            // Stop output so writes on the nonblocking TTY fail after raw mode is enabled.
            let stdout = dup(io::stdout()).unwrap();
            let blocked = open("/dev/tty", OFlags::RDWR | OFlags::NONBLOCK, Mode::empty()).unwrap();
            tcflow(&blocked, Action::OOff).unwrap();
            dup2_stdout(&blocked).unwrap();
            assert!(io::stdout().is_terminal());
            let result = Session::open();
            dup2_stdout(stdout).unwrap();
            tcflow(&blocked, Action::OOn).unwrap();

            let error = result.err().expect("saída do TTY suspensa");
            assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
        }
        "poll" => {
            let session = Session::open().unwrap();
            assert_eq!(poll(Duration::ZERO).unwrap(), None);
            eprintln!("poll-ready");
            assert_eq!(
                poll(TIMEOUT).unwrap(),
                Some(Input::Key(
                    Chord {
                        key: Key::Char('a'),
                        modifiers: Modifiers {
                            shift: true,
                            ..Modifiers::default()
                        }
                    },
                    KeyState::Press
                ))
            );
            session.close().unwrap();
        }
        "runtime" => {
            let (runtime, _) = Runtime::new(TestApp, Duration::from_secs(1), NonZeroUsize::MIN);
            run(runtime).unwrap();
        }
        "clipboard" => {
            let app = ClipboardApp::default();
            let (runtime, _) = Runtime::new(app, Duration::from_secs(1), NonZeroUsize::MIN);
            run(runtime).unwrap();
        }
        _ => panic!("cenário desconhecido {scenario}"),
    }
    assert!(!crossterm::terminal::is_raw_mode_enabled().unwrap());
    eprintln!("scenario-complete");
}

struct TestApp;

impl Application for TestApp {
    type Event = Event<()>;

    fn info(&self) -> AppInfo {
        AppInfo {
            id: "terminal-test",
            name: "Terminal test",
            version: "0",
        }
    }

    fn update(&mut self, event: Self::Event) -> Update {
        match event {
            Event::Input(Input::Resize { columns, rows }) => {
                eprintln!("resize:{columns}x{rows}");
                Update::Idle // Only the terminal host invalidates on resize.
            }
            Event::Input(Input::Key(
                Chord {
                    key: Key::Char(ch),
                    modifiers,
                },
                KeyState::Press,
            )) => {
                assert_eq!(modifiers, Modifiers::default());
                eprintln!("key:{ch}");
                if ch == 'q' {
                    Update::Exit
                } else {
                    Update::Idle
                }
            }
            Event::Input(Input::Paste(_)) => {
                eprintln!("paste-received");
                Update::Idle
            }
            _ => Update::Idle,
        }
    }
}

impl View<()> for TestApp {
    fn draw(&self, frame: &mut Frame<'_>) {
        let area = frame.area();
        eprintln!("draw:{}x{}", area.width, area.height);
    }

    fn shutdown(&mut self) {
        eprintln!("shutdown");
    }
}

/// Relata teclas e textos. `w` copia, `r` pede a leitura e `q` encerra.
#[derive(Default)]
struct ClipboardApp(Option<Clipboard>);

impl Application for ClipboardApp {
    type Event = Event<()>;

    fn info(&self) -> AppInfo {
        TestApp.info()
    }

    fn update(&mut self, event: Self::Event) -> Update {
        match event {
            Event::Input(Input::Key(
                Chord {
                    key: Key::Char(ch), ..
                },
                KeyState::Press,
            )) => eprint!("<key:{ch}>"),
            Event::Input(Input::Text(text)) => {
                eprint!("<text:{text}>");
                match text.as_str() {
                    "w" => self.0 = Some(Clipboard::Write("cópia privada".into())),
                    "r" => self.0 = Some(Clipboard::Read),
                    "q" => return Update::Exit,
                    _ => {}
                }
            }
            Event::Input(Input::ClipboardError(_)) => eprint!("<clipboard-error>"),
            _ => {}
        }
        Update::Idle
    }
}

impl View<()> for ClipboardApp {
    fn draw(&self, _: &mut Frame<'_>) {
        eprintln!("draw");
    }

    fn take_clipboard_request(&mut self) -> Option<Clipboard> {
        self.0.take()
    }
}

/// Suspende a própria saída ao desenhar, com stdout não bloqueante.
struct BlockedApp;

impl Application for BlockedApp {
    type Event = Event<()>;

    fn info(&self) -> AppInfo {
        TestApp.info()
    }

    fn update(&mut self, _: Self::Event) -> Update {
        Update::Idle
    }
}

impl View<()> for BlockedApp {
    fn draw(&self, frame: &mut Frame<'_>) {
        frame.render_widget("bloqueado", frame.area());
        tcflow(io::stdin(), Action::OOff).unwrap();
    }
}
