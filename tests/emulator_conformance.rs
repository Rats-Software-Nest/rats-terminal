//! Bateria esctest, do xterm, contra a tela e as respostas do emulador.
//!
//! O programa é externo, com licença própria, e não faz parte deste repositório.
//! Aponte `RATS_ESCTEST` para a pasta `esctest` dele e rode com `--ignored`.
#![cfg(target_os = "linux")]

use std::{
    collections::BTreeSet,
    env, fs,
    io::{ErrorKind, Read, Write},
    path::Path,
    process::Command,
    time::Duration,
};

use rats_terminal::emulator::{
    TerminalSize,
    grid::Screen,
    process::Process,
    pty::Pty,
    vt::{Event, Parser, Sequence, interpret},
};

/// Parâmetros de uma sequência, sem subparâmetros.
fn values(sequence: Sequence<'_>) -> Vec<u16> {
    sequence.params.iter().map(|group| group[0]).collect()
}

/// O que a bateria pede e o emulador não oferece aos programas, por segurança ou
/// por caber à janela: ler o conteúdo da tela e mudar o tamanho.
fn assist(screen: &mut Screen, pty: &Pty, sequence: Sequence<'_>, replies: &mut Vec<u8>) {
    let values = values(sequence);
    match (
        sequence.private,
        sequence.intermediates,
        sequence.final_byte,
    ) {
        (None, b"*", b'y') => {
            let [id, _, top, left, bottom, right] = values[..] else {
                return;
            };
            let mut sum = 0u32;
            for row in top..=bottom {
                let row = &screen.rows()[usize::from(row) - 1];
                for column in left..=right {
                    let text = row.cells()[usize::from(column) - 1].character();
                    sum += u32::from(text);
                }
            }
            replies.extend(format!("\x1bP{id}!~{:04X}\x1b\\", sum & 0xffff).bytes());
        }
        (None, [], b't') if values.first() == Some(&8) => {
            let part = |index: usize, current: usize| {
                values
                    .get(index)
                    .map_or(current, |&value| usize::from(value))
                    .max(1) as u16
            };
            let (rows, columns) = (part(1, screen.rows().len()), part(2, screen.columns()));
            if let Some(size) = TerminalSize::new(columns, rows) {
                screen.resize(size).unwrap();
                pty.resize(size).unwrap();
            }
        }
        _ => {}
    }
}

/// Roda a bateria e devolve o registro dela.
fn run(suite: &Path, log: &Path) -> String {
    let size = TerminalSize::new(80, 25).unwrap();
    let (mut pty, peer) = Pty::open(size).unwrap();
    let mut screen = Screen::new(size).unwrap();
    let mut parser = Parser::new();
    let mut command = Command::new("python3");
    command
        .current_dir(suite)
        .env("TERM", "xterm-256color")
        .args(["-B", "esctest.py", "--no-print-logs", "--v=2"])
        .args(["--expected-terminal=xterm", "--xterm-version=400"])
        .args(["--max-vt-level=4", "--timeout=0.5"])
        .arg(format!("--logfile={}", log.display()));
    let mut process = Process::spawn(command, peer).unwrap();
    let mut reader = pty.take_reader().unwrap();
    let mut writer = pty.writer();
    let mut buffer = [0; 4096];
    loop {
        let read = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(err) if err.kind() == ErrorKind::Interrupted => continue,
            Err(err) => panic!("saída da bateria: {err}"),
        };
        let mut replies = Vec::new();
        parser.advance(&buffer[..read], |event| {
            if let Event::Csi(sequence) = event {
                assist(&mut screen, &pty, sequence, &mut replies);
            }
            interpret(&mut screen, event, &mut replies);
        });
        // Quando o programa termina, a última resposta pode não ter leitor.
        let _ = writer.write_all(&replies);
    }
    process.wait_timeout(Duration::from_secs(5)).unwrap();
    String::from_utf8_lossy(&fs::read(log).unwrap()).into_owned()
}

/// Nomes dos testes, um por linha, sem comentários nem títulos de grupo.
fn names(text: &str) -> BTreeSet<&str> {
    text.lines()
        .map(str::trim)
        .filter(|line| line.contains(".test_") && !line.starts_with('#'))
        .collect()
}

#[test]
#[ignore = "exige a bateria esctest em RATS_ESCTEST"]
fn esctest_fails_only_where_expected() {
    let suite = env::var_os("RATS_ESCTEST").expect("RATS_ESCTEST");
    let log = Path::new(env!("CARGO_TARGET_TMPDIR")).join("esctest.log");
    let report = run(Path::new(&suite), &log);
    assert!(
        report.contains(" passed, "),
        "a bateria não terminou:\n{report}"
    );
    let failed = report
        .rsplit_once("Failing tests:")
        .map_or("", |(_, names)| names);

    let failed = names(failed);
    let expected = names(include_str!("fixtures/conformance/esctest.txt"));
    let new: Vec<_> = failed.difference(&expected).collect();
    let fixed: Vec<_> = expected.difference(&failed).collect();
    assert!(
        new.is_empty() && fixed.is_empty(),
        "falhas novas: {new:#?}\npassaram e devem sair da lista: {fixed:#?}\nregistro: {}",
        log.display()
    );
}
