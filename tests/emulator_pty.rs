#![cfg(target_os = "linux")]

use std::{
    io::{ErrorKind, Read, Write},
    os::unix::process::ExitStatusExt,
    path::Path,
    process::Command,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use rats_terminal::emulator::{
    TerminalError, TerminalSize,
    process::Process,
    pty::{Pty, PtyReader},
};

const TIMEOUT: Duration = Duration::from_secs(10);

fn size(columns: u16, rows: u16) -> TerminalSize {
    TerminalSize::new(columns, rows).unwrap()
}

fn sh(script: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", script]).env("TERM", "dumb");
    command
}

struct Terminal {
    pty: Pty,
    process: Process,
    reader: PtyReader,
    output: String,
}

fn start(script: &str) -> Terminal {
    let (mut pty, peer) = Pty::open(size(80, 24)).unwrap();
    let process = Process::spawn(sh(script), peer).unwrap();
    let reader = pty.take_reader().unwrap();
    Terminal {
        pty,
        process,
        reader,
        output: String::new(),
    }
}

impl Terminal {
    fn send(&self, text: &str) {
        self.pty.writer().write_all(text.as_bytes()).unwrap();
    }

    /// Lê até o texto aparecer. O fim da saída antes disso é falha.
    fn expect(&mut self, text: &str) {
        let mut buffer = [0; 4096];
        while !self.output.contains(text) {
            let count = self.reader.read(&mut buffer).unwrap();
            assert_ne!(count, 0, "{text:?} ausente em {:?}", self.output);
            self.output
                .push_str(std::str::from_utf8(&buffer[..count]).unwrap());
        }
    }

    /// Lê o resto da saída e confere que o programa terminou bem.
    fn finish(mut self) -> String {
        self.reader.read_to_string(&mut self.output).unwrap();
        let status = self.process.wait_timeout(TIMEOUT).unwrap();
        assert!(status.is_some_and(|status| status.success()), "{status:?}");
        self.output
    }
}

/// Falha em vez de travar quando uma operação que deveria terminar não termina.
fn within<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || send.send(work()));
    receive.recv_timeout(TIMEOUT).expect("operação travada")
}

fn alive(pid: &str) -> bool {
    // Um processo morto e ainda não recolhido pelo init conta como encerrado.
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .is_ok_and(|stat| !stat.rsplit(") ").next().unwrap().starts_with('Z'))
}

fn wait_until_gone(pid: &str) {
    let deadline = Instant::now() + TIMEOUT;
    while alive(pid) {
        assert!(Instant::now() < deadline, "processo {pid} continua ativo");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn exchanges_bytes_in_both_directions() {
    let mut terminal = start("stty -echo; printf 'nome? '; read nome; echo \"olá, $nome\"");
    terminal.expect("nome? ");
    terminal.send("Ação 🐀\n");
    assert!(terminal.finish().ends_with("olá, Ação 🐀\r\n"));
}

#[test]
fn program_leads_a_session_with_the_pty_as_controlling_terminal() {
    let output = start(
        "test -t 0 && test -t 1 && test -t 2 && : </dev/tty && echo tty
         test \"$(ps -o sid= -p $$ | tr -d ' ')\" = $$ && echo leader
         stty -a | grep -o '[-]*iutf8'",
    )
    .finish();
    assert_eq!(output, "tty\r\nleader\r\niutf8\r\n");
}

#[test]
fn program_does_not_inherit_ignored_signals() {
    // Como em um terminal aberto em segundo plano por um script, ou com nohup.
    // SAFETY: só muda a ação dos sinais, sem instalar uma função.
    unsafe {
        libc::signal(libc::SIGINT, libc::SIG_IGN);
        libc::signal(libc::SIGHUP, libc::SIG_IGN);
    }
    let mut terminal = start("grep SigIgn /proc/self/status; echo pronto; read -r _");
    terminal.expect("pronto");
    let output = &terminal.output;
    assert!(output.contains("SigIgn:\t0000000000000000"), "{output:?}");
    // O Ctrl+C digitado encerra o programa.
    terminal.send("\x03");
    let status = terminal.process.wait().unwrap();
    assert_eq!(status.signal(), Some(libc::SIGINT));
}

#[test]
fn program_inherits_only_its_own_end_of_the_pty() {
    let output = start("ls -l /proc/self/fd").finish();
    assert_eq!(output.matches("/dev/pts/").count(), 3, "{output}");
    assert!(
        !output.contains("ptmx") && !output.contains("eventfd"),
        "{output}"
    );
}

#[test]
fn applies_the_initial_size_and_notifies_resizes() {
    let mut terminal =
        start("trap 'stty size; exit' WINCH; stty size; echo pronto; while :; do sleep 0.01; done");
    terminal.expect("24 80\r\npronto");
    terminal.pty.resize(size(132, 43)).unwrap();
    terminal.expect("43 132");
    terminal.finish();
}

#[test]
fn delivers_all_output_of_a_program_that_exits_at_once() {
    let expected: String = (1..=50_000).map(|line| format!("{line}\r\n")).collect();
    assert_eq!(start("seq 1 50000").finish(), expected);
}

#[test]
fn large_input_waits_for_the_program_without_losing_bytes() {
    // Sem eco e sem edição de linha, o programa devolve o que recebe.
    let mut terminal = start("stty raw -echo; echo pronto; head -c 1000000");
    terminal.expect("pronto\n");
    terminal.output.clear();
    let input: String = ('a'..='z').cycle().take(1_000_000).collect();
    let mut writer = terminal.pty.writer();
    let sent = input.clone();
    let worker = thread::spawn(move || writer.write_all(sent.as_bytes()));
    assert!(terminal.finish() == input, "conteúdo alterado");
    worker.join().unwrap().unwrap();
}

#[test]
fn sessions_are_independent() {
    let mut first = start("read x; echo primeiro $x");
    let mut second = start("read x; echo segundo $x");
    second.send("b\n");
    second.expect("segundo b");
    assert!(first.process.try_wait().unwrap().is_none());
    first.send("a\n");
    first.expect("primeiro a");
    assert!(!first.finish().contains("segundo"));
    second.finish();
}

#[test]
fn reports_exit_codes_and_signals() {
    let mut terminal = start("exit 7");
    assert_eq!(terminal.process.wait().unwrap().code(), Some(7));
    // O resultado continua disponível depois de recolhido.
    assert_eq!(
        terminal.process.try_wait().unwrap().unwrap().code(),
        Some(7)
    );
    let status = terminal.process.terminate(Duration::ZERO).unwrap();
    assert_eq!(status.code(), Some(7));

    let status = start("kill -TERM $$").process.wait().unwrap();
    assert_eq!(status.signal(), Some(15));
}

#[test]
fn start_failure_keeps_the_cause_and_ends_the_output() {
    let (mut pty, peer) = Pty::open(size(80, 24)).unwrap();
    let error = Process::spawn(Command::new("/rats/inexistente"), peer).unwrap_err();
    assert!(matches!(&error, TerminalError::Process(err) if err.kind() == ErrorKind::NotFound));
    assert!(std::error::Error::source(&error).is_some());

    let mut reader = pty.take_reader().unwrap();
    assert!(pty.take_reader().is_none());
    assert_eq!(within(move || reader.read(&mut [0; 8]).unwrap()), 0);
    let mut writer = pty.writer();
    let error = within(move || writer.write(b"x").unwrap_err());
    assert_eq!(error.kind(), ErrorKind::BrokenPipe);
}

#[test]
fn close_interrupts_blocked_reads_and_writes() {
    let terminal = start("stty raw -echo; echo pronto; exec sleep 60");
    let Terminal {
        pty,
        process,
        mut reader,
        ..
    } = terminal;
    let mut writer = pty.writer();
    let (blocked, waiting) = mpsc::channel();
    let write = thread::spawn(move || {
        // O programa não lê, então a fila do kernel enche.
        loop {
            match writer.write_all(&[b'x'; 1024]) {
                Ok(()) => blocked.send(()).unwrap(),
                Err(error) => return error.kind(),
            }
        }
    });
    let read = thread::spawn(move || {
        let mut output = Vec::new();
        reader.read_to_end(&mut output).unwrap();
    });
    while waiting.recv_timeout(Duration::from_millis(300)).is_ok() {}
    assert!(!write.is_finished() && !read.is_finished());

    pty.close();
    within(move || read.join().unwrap());
    let kind = within(move || write.join().unwrap());
    assert_eq!(kind, ErrorKind::BrokenPipe);
    drop(process);
}

#[test]
fn background_process_keeps_the_output_open_until_close() {
    let mut terminal = start("trap '' HUP; sleep 60 & echo pid=$!");
    terminal.expect("\r\n");
    let status = terminal.process.wait_timeout(TIMEOUT).unwrap().unwrap();
    assert!(status.success());
    let mut reader = terminal.reader;
    let read = thread::spawn(move || reader.read_to_end(&mut Vec::new()).unwrap());
    thread::sleep(Duration::from_millis(200));
    assert!(!read.is_finished(), "o sleep ainda tem o terminal aberto");
    drop(terminal.pty);
    within(move || read.join().unwrap());

    let pid = terminal.output.trim().strip_prefix("pid=").unwrap();
    Command::new("kill").arg(pid).status().unwrap();
}

#[test]
fn terminate_lets_the_program_clean_up() {
    let mut terminal =
        start("trap 'echo salvo; exit 3' HUP; echo pronto; while :; do sleep 0.01; done");
    terminal.expect("pronto");
    assert_eq!(terminal.process.terminate(TIMEOUT).unwrap().code(), Some(3));
    terminal.expect("salvo");
}

#[test]
fn terminate_reaches_a_stopped_program() {
    let mut terminal = start("trap 'exit 3' HUP; echo pronto; kill -STOP $$; sleep 60");
    terminal.expect("pronto");
    let stat = format!("/proc/{}/stat", terminal.process.id());
    while !std::fs::read_to_string(&stat).unwrap().contains(") T ") {
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(terminal.process.terminate(TIMEOUT).unwrap().code(), Some(3));
}

#[test]
fn terminate_kills_a_group_that_ignores_the_hangup() {
    let mut terminal = start("trap '' HUP; sleep 60 & echo pid=$!; wait");
    terminal.expect("\r\n");
    let grace = Duration::from_millis(100);
    let started = Instant::now();
    let status = terminal.process.terminate(grace).unwrap();
    assert!(started.elapsed() >= grace);
    assert_eq!(status.signal(), Some(9));
    wait_until_gone(terminal.output.trim().strip_prefix("pid=").unwrap());
}

#[test]
fn drop_kills_and_reaps_the_program() {
    let mut terminal = start("trap '' HUP; sleep 60 & echo pid=$!; wait");
    terminal.expect("\r\n");
    let leader = terminal.process.id();
    drop(terminal.process);
    assert!(!Path::new(&format!("/proc/{leader}")).exists());
    wait_until_gone(terminal.output.trim().strip_prefix("pid=").unwrap());
}

#[test]
fn hangup_reaches_the_foreground_job_of_an_interactive_shell() {
    // Com controle de tarefas, o comando roda em um grupo próprio.
    let mut terminal = start("set -m; sh -c 'echo pid=$$; exec sleep 60'; echo fim");
    terminal.expect("\r\n");
    let pid = terminal.output.trim().strip_prefix("pid=").unwrap();
    assert_ne!(pid, terminal.process.id().to_string());
    terminal
        .process
        .terminate(Duration::from_millis(100))
        .unwrap();
    wait_until_gone(pid);
}
