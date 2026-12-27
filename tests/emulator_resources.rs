//! Descritores e logs são globais ao processo, então este arquivo tem um só
//! teste e roda separado dos demais.
#![cfg(target_os = "linux")]

#[path = "support/collector.rs"]
mod collector;

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
    process::Command,
    time::Duration,
};

use rats_terminal::emulator::{
    TerminalConfig, TerminalEvent, TerminalSession, TerminalSize,
    process::Process,
    pty::Pty,
    vt::{OSC_LIMIT, Parser},
};

fn descriptors() -> usize {
    fs::read_dir("/proc/self/fd").unwrap().count()
}

/// Uma sessão completa, com conteúdo que não pode aparecer nos logs.
fn cycle() {
    let size = TerminalSize::new(80, 24).unwrap();
    let (mut pty, peer) = Pty::open(size).unwrap();
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            "read x; echo \"$x $SEGREDO\"; exit 4 # segredo-argumento",
        ])
        .env("SEGREDO", "segredo-ambiente");
    let mut process = Process::spawn(command, peer).unwrap();
    pty.resize(TerminalSize::new(100, 30).unwrap()).unwrap();
    pty.writer().write_all(b"segredo-digitado\n").unwrap();
    let mut output = String::new();
    pty.take_reader()
        .unwrap()
        .read_to_string(&mut output)
        .unwrap();
    assert!(output.contains("segredo-digitado segredo-ambiente"));
    assert_eq!(process.wait().unwrap().code(), Some(4));
}

fn failed_start() {
    let (_pty, peer) = Pty::open(TerminalSize::new(80, 24).unwrap()).unwrap();
    Process::spawn(Command::new("/segredo-caminho"), peer).unwrap_err();
}

/// O mesmo por uma sessão, que também perde respostas.
fn session() {
    let mut config = TerminalConfig::new(TerminalSize::new(80, 24).unwrap());
    config.history_lines = 1;
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            "read x; printf \"\\033]0;$x\\007$x $SEGREDO\"; exit 4 # segredo-argumento",
        ])
        .env("SEGREDO", "segredo-ambiente");
    let mut session = TerminalSession::spawn(command, config).unwrap();
    session.write(b"segredo-digitado\n").unwrap();
    let last = session.take_events().unwrap().last();
    assert!(matches!(last, Some(TerminalEvent::Exited(_))));
    assert_eq!(session.snapshot().title(), "segredo-digitado");
    assert!(!format!("{session:?}").contains("segredo"));
    drop(session);

    TerminalSession::spawn(Command::new("/segredo-caminho"), config).unwrap_err();
}

/// Um programa que pergunta sem parar e não lê as respostas.
fn dropped_replies() {
    let config = TerminalConfig::new(TerminalSize::new(80, 24).unwrap());
    let (_session, mut transport) = TerminalSession::detached(config).unwrap();
    transport.output.feed(&b"segredo\x1b[6n".repeat(100_000));
}

/// Duas sequências acima do limite, que devem gerar um só evento.
fn oversized_sequences() {
    let bytes = format!("\x1b]52;c;{}\x07", "segredo".repeat(OSC_LIMIT / 7));
    let mut parser = Parser::new();
    parser.advance(bytes.repeat(2).as_bytes(), |_| panic!("evento inesperado"));
    assert_eq!(parser.discarded().oversized, 2);
}

#[test]
fn releases_descriptors_and_logs_the_lifecycle_without_content() {
    let path =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("emulator-{}.log", std::process::id()));
    collector::install(File::create(&path).unwrap());
    let before = descriptors();
    cycle();
    failed_start();
    oversized_sequences();
    session();
    dropped_replies();
    let log = fs::read_to_string(&path).unwrap();
    for _ in 0..50 {
        cycle();
        failed_start();
        session();
        // Encerrado sem ler a saída.
        let (pty, peer) = Pty::open(TerminalSize::new(80, 24).unwrap()).unwrap();
        let mut command = Command::new("sleep");
        command.arg("60");
        let mut process = Process::spawn(command, peer).unwrap();
        process.terminate(Duration::from_secs(5)).unwrap();
        drop(pty);
    }
    assert_eq!(descriptors(), before, "descritores vazaram");
    fs::remove_file(path).unwrap();

    let (spans, events): (Vec<_>, Vec<_>) = log.lines().partition(|line| line.starts_with("SPAN|"));
    assert_eq!(spans.len(), 3);
    assert_eq!(
        spans[0],
        "SPAN|rats_terminal::emulator::session|emulator.session|session_id=1"
    );
    let events: Vec<_> = events
        .iter()
        .map(|line| line.split('|').find_map(|part| part.strip_prefix("event=")))
        .map(Option::unwrap)
        .collect();
    assert_eq!(
        events,
        [
            "emulator.pty.opened",
            "emulator.process.started",
            "emulator.process.exited",
            "emulator.pty.closed",
            "emulator.pty.opened",
            "emulator.process.start_failed",
            "emulator.pty.closed",
            "emulator.vt.limit_exceeded",
            // Sessão completa.
            "emulator.session.opened",
            "emulator.pty.opened",
            "emulator.process.started",
            "emulator.process.exited",
            "emulator.pty.closed",
            "emulator.session.closed",
            // Programa que não existe.
            "emulator.session.opened",
            "emulator.pty.opened",
            "emulator.process.start_failed",
            "emulator.pty.closed",
            "emulator.session.closed",
            // Respostas perdidas.
            "emulator.session.opened",
            "emulator.session.replies_dropped",
            "emulator.session.closed",
        ],
        "{log}"
    );
    for field in [
        "|exit_code=4",
        "|bytes_written=17",
        "|resizes=1",
        "|error_kind=NotFound",
        "|pty_id=2",
        "|limit=osc",
    ] {
        assert!(log.contains(field), "{field} ausente em {log}");
    }
    assert!(
        !log.contains("segredo") && !log.contains("/bin/sh"),
        "{log}"
    );
}
