# rats-terminal

Tela alternativa, modo raw, mouse, foco, colagem, redimensionamento, restauração na saída e durante unwinding. TrueColor pode ser indicado por `COLORTERM`. A reversão em abortos ou sinais fatais depende do processo e do terminal.

## Desenvolvimento

Requer Rust 1.92 ou posterior. Em um checkout integrado, mantenha os repositórios irmãos no mesmo diretório. Este crate usa `rats-input`, `rats-runtime`, `rats-core`.

```sh
cargo test --locked
cargo doc --locked --no-deps
```
