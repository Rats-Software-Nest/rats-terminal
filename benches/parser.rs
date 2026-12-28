//! Vazão do parser com texto comum, texto colorido e uma tela do vim.

use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use rats_terminal::emulator::vt::Parser;

fn throughput(criterion: &mut Criterion) {
    let size = 1024 * 1024;
    let samples = [
        (
            "ascii",
            "uma linha comum de log, sem cores\r\n".repeat(size / 35),
        ),
        (
            "unicode",
            "ação, 世界 e 🐀 na mesma linha\r\n".repeat(size / 42),
        ),
        (
            "cores",
            "\x1b[1;38;2;10;20;30mcor\x1b[0m \x1b[4:3mx\x1b[m\r\n".repeat(size / 42),
        ),
    ];
    let vim = include_bytes!("../tests/fixtures/vt/vim.bin");
    let vim = vim.repeat(size / vim.len());

    let mut group = criterion.benchmark_group("parser");
    for (name, bytes) in samples
        .iter()
        .map(|(name, text)| (*name, text.as_bytes()))
        .chain([("vim", &vim[..])])
    {
        group.throughput(Throughput::Bytes(bytes.len() as u64));
        group.bench_function(name, |bencher| {
            let mut parser = Parser::new();
            bencher.iter(|| {
                parser.advance(black_box(bytes), |event| {
                    black_box(event);
                })
            });
        });
    }
    group.finish();
}

criterion_group!(benches, throughput);
criterion_main!(benches);
