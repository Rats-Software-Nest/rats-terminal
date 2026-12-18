# rats-terminal

Tela alternativa, modo raw, mouse, foco, colagem, redimensionamento, restauração na saída e durante unwinding. TrueColor pode ser indicado por `COLORTERM`. A reversão em abortos ou sinais fatais depende do processo e do terminal.

## Desenvolvimento

Requer Rust 1.92 ou posterior. Em um checkout integrado, mantenha os repositórios irmãos no mesmo diretório. Este crate usa `rats-input`, `rats-runtime`, `rats-core`.

```sh
cargo test --locked
cargo doc --locked --no-deps
```

Consulte o [guia do host](docs/guide/host.md) e o [relatório da baseline 0-A](docs/development/000-0a-baseline.md).
