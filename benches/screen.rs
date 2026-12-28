//! Vazão do parser com a tela, com e sem histórico, e custo das operações que a
//! aplicação pede a uma sessão.

use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use rats_terminal::emulator::{
    TerminalConfig, TerminalSession, TerminalSize,
    grid::{Query, Screen},
    vt::{Parser, interpret},
};

fn throughput(criterion: &mut Criterion) {
    let size = 1024 * 1024;
    let vim = include_bytes!("../tests/fixtures/vt/vim.bin");
    let samples = [
        (
            "ascii",
            b"uma linha comum de log, sem cores\r\n".repeat(size / 35),
        ),
        (
            "unicode",
            "ação, 世界 e 🐀 na mesma linha\r\n"
                .as_bytes()
                .repeat(size / 42),
        ),
        (
            "cores",
            b"\x1b[1;38;2;10;20;30mcor\x1b[0m \x1b[4:3mx\x1b[m\r\n".repeat(size / 42),
        ),
        ("vim", vim.repeat(size / vim.len())),
    ];

    let mut group = criterion.benchmark_group("tela");
    for (name, bytes) in &samples {
        group.throughput(Throughput::Bytes(bytes.len() as u64));
        for (suffix, history) in [("", 0), ("-historico", 10_000)] {
            group.bench_function(format!("{name}{suffix}"), |bencher| {
                let size = TerminalSize::new(200, 50).unwrap();
                let mut parser = Parser::new();
                let mut screen = Screen::with_history(size, history).unwrap();
                let mut replies = Vec::new();
                bencher.iter(|| {
                    parser.advance(black_box(bytes), |event| {
                        interpret(&mut screen, event, &mut replies);
                    });
                    replies.clear();
                    black_box(&screen);
                });
            });
        }
    }
    group.finish();
}

/// Uma tela de 200 por 50 com dez mil linhas de histórico.
fn session(criterion: &mut Criterion) {
    let size = |columns| TerminalSize::new(columns, 50).unwrap();
    let (session, mut transport) =
        TerminalSession::detached(TerminalConfig::new(size(200))).unwrap();
    let line = format!("{}\r\n", "palavra ".repeat(12));
    transport.output.feed(line.repeat(11_000).as_bytes());

    let mut group = criterion.benchmark_group("sessao");
    group.bench_function("snapshot", |bencher| {
        bencher.iter(|| black_box(session.snapshot()));
    });
    group.bench_function("largura", |bencher| {
        bencher.iter(|| {
            session.resize(size(80)).unwrap();
            session.resize(size(200)).unwrap();
        });
    });
    for (name, wanted) in [("ausente", "palavrão"), ("frequente", "palavra")] {
        let query = Query::new(wanted);
        group.bench_function(format!("busca-{name}"), |bencher| {
            bencher.iter(|| black_box(session.find(&query)));
        });
    }
    session.select_all();
    group.bench_function("copia-de-tudo", |bencher| {
        bencher.iter(|| black_box(session.selected_text()));
    });
    group.finish();
}

criterion_group!(benches, throughput, session);
criterion_main!(benches);
