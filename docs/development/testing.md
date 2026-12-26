# Testes

| Arquivo | O que cobre | Sistemas |
| --- | --- | --- |
| `tests/compatibility.rs` | Imports, assinaturas e tipos públicos | Todos |
| `tests/host_events.rs` | Normalização de teclado, mouse, foco, colagem e redimensionamento | Todos |
| `tests/host_session.rs` | Recusa sem TTY e valores de `COLORTERM` | Todos |
| `tests/support/pty.rs` | Sessão, restauração, runtime e logs em um pseudoterminal privado | Linux |
| `tests/support/collector.rs` | Coletor `tracing` usado pelos testes de log do host e do emulador | Linux |
| `tests/emulator_pty.rs` | Pseudoterminal e programas reais: bytes, tamanho, sinais, encerramento e erros | Linux |
| `tests/emulator_vt.rs` | Parser: gramática, limites, divisão da entrada e comparação com o crate `vte` | Todos |
| `tests/emulator_resources.rs` | Descritores liberados e logs sem conteúdo no emulador | Linux |

Os testes do emulador usam `/bin/sh` e comandos do coreutils e do procps.

Cada cenário de terminal roda em um subprocesso com PTY próprio, porque a sessão altera o estado global do terminal. O teste `subprocess` aparece como ignorado: ele é a entrada desses subprocessos e não deve ser chamado diretamente.

Para rodar um cenário só:

```sh
cargo test --test host_session unwinding_restores_a_session
```

## Parser

As fixtures de `tests/fixtures/vt/` são saídas reais do vim, do less e do tmux, mais um arquivo escrito à mão com casos de protocolo. Os eventos esperados ficam em `tests/snapshots/`. Depois de uma mudança intencional, gere de novo e revise o diff:

```sh
INSTA_UPDATE=always cargo test --features emulator --test emulator_vt
```

O `vte` serve só de comparação (D03.1). O fuzzing exige o Rust nightly e o [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz):

```sh
mkdir -p fuzz/corpus/parser
cargo +nightly fuzz run parser fuzz/corpus/parser tests/fixtures/vt
```

Para medir a vazão:

```sh
cargo bench --features emulator --bench parser
```

## Cobertura

Com [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) instalado:

```sh
cargo llvm-cov --locked --all-features --summary-only
```

Em 24/12/2026, no Linux com Rust 1.97.0, a cobertura do host era de 95,56% das linhas (237 de 248) e 91,89% das regiões. Faltam as falhas de `enable_raw_mode` e de `poll`, e a falha de restauração em `Session::close`.

A cobertura não é verificada na CI. As metas por componente (CI18) passam a valer quando o emulador tiver código.
