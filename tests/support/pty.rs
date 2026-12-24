use std::{
    fs::File,
    io::{self, IsTerminal, Read, Write},
    num::NonZeroUsize,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    process::{Child, Stdio},
    thread,
    time::{Duration, Instant},
};

use ratatui::Frame;
use rats_core::{AppInfo, Application, Update};
use rats_input::{Chord, Event as Input, Key, KeyState, Modifiers};
use rats_runtime::{Event, Runtime, View};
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

use super::{SCENARIO, child};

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

pub(super) fn run_scenario(scenario: &str) {
    // Crossterm can open /dev/tty. Make it resolve to the fixture's private PTY.
    setsid().unwrap();
    if scenario.starts_with("no-") {
        assert_ne!(io::stdin().is_terminal(), io::stdout().is_terminal());
        let error = Session::open().err().expect("stream sem TTY");
        assert_eq!(error.kind(), io::ErrorKind::NotConnected);
        eprintln!("scenario-complete");
        return;
    }
    ioctl_tiocsctty(io::stdin()).unwrap();
    match scenario {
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
