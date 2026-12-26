//! Vazão do parser com a tela: texto comum, Unicode, cores e uma tela do vim.

use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use rats_terminal::emulator::{
    TerminalSize,
    grid::Screen,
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
        group.bench_function(*name, |bencher| {
            let mut parser = Parser::new();
            let mut screen = Screen::new(TerminalSize::new(200, 50).unwrap()).unwrap();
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
    group.finish();
}

criterion_group!(benches, throughput);
criterion_main!(benches);
