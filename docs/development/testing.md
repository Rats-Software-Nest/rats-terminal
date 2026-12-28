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
| `tests/emulator_grid.rs` | Tela: cursor, estilos, rolagem, edição, Unicode, tamanho e comparação com o `alacritty_terminal` | Todos |
| `tests/emulator_modes.rs` | Tela alternativa, modos, conjuntos de caracteres e respostas | Todos |
| `tests/emulator_input.rs` | Bytes de teclado, mouse, colagem e foco | Todos |
| `tests/emulator_history.rs` | Histórico, seus limites e redistribuição do texto | Todos |
| `tests/emulator_session.rs` | Sessões: isolamento, eventos, snapshots, visão, limites e encerramento | Todos, com programas só no Linux |
| `tests/emulator_blocks.rs` | Blocos: marcas OSC 133, limites, tela cheia e mudança de tamanho | Todos |
| `tests/emulator_selection.rs` | Seleção, extração e busca na tela, no histórico e nos blocos | Todos |
| `tests/emulator_archive.rs` | Blocos em disco: ida e volta, retenção, acesso simultâneo e arquivos estragados | Todos |
| `tests/emulator_conformance.rs` | Bateria esctest, do xterm | Linux |
| `tests/emulator_zsh.rs` | Integração com um Zsh de verdade | Linux |
| `tests/emulator_programs.rs` | Programas interativos em sessões, comandados pela entrada | Linux |
| `tests/emulator_resources.rs` | Descritores liberados e logs sem conteúdo no emulador | Linux |

Os testes do emulador usam `/bin/sh` e comandos do coreutils e do procps.

Cada cenário de terminal roda em um subprocesso com PTY próprio, porque a sessão altera o estado global do terminal. O teste `subprocess` aparece como ignorado: ele é a entrada desses subprocessos e não deve ser chamado diretamente.

Para rodar um cenário só:

```sh
cargo test --test host_session unwinding_restores_a_session
```

Os testes com bash, vim, less, nano, htop e tmux ficam ignorados, porque dependem de programas que a CI pode não ter. Com eles instalados:

```sh
cargo test --features emulator --test emulator_programs -- --include-ignored
```

Os testes com o Zsh também ficam ignorados, mas a CI do Linux o instala e os roda:

```sh
cargo test --features emulator --test emulator_zsh -- --ignored
```

A bateria esctest é um programa externo em Python, com licença GPL, que não faz parte deste repositório. A CI do Linux a baixa na revisão fixada em `ci.yml`. Para rodar aqui:

```sh
git clone https://github.com/ThomasDickey/esctest2 /tmp/esctest2
RATS_ESCTEST=/tmp/esctest2/esctest cargo test --features emulator --test emulator_conformance -- --ignored
```

## Parser e tela

As fixtures de `tests/fixtures/vt/` são saídas reais do vim, do less e do tmux, mais três arquivos escritos à mão, com casos de protocolo, com as marcas de comandos e com o formato dos blocos em disco. As gravações foram feitas em um terminal de 50 colunas por 12 linhas. Os eventos e as telas esperados ficam em `tests/snapshots/`. Depois de uma mudança intencional, gere de novo e revise o diff:

```sh
INSTA_UPDATE=always cargo test --features emulator --test emulator_vt --test emulator_grid
```

O `vte` e o `alacritty_terminal` servem só de comparação (D03.1). Os casos em que eles e o rats-terminal divergem de propósito estão comentados nos testes. O fuzzing exige o Rust nightly e o [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz):

```sh
mkdir -p fuzz/corpus/parser
cargo +nightly fuzz run parser fuzz/corpus/parser tests/fixtures/vt
mkdir -p fuzz/corpus/screen
cargo +nightly fuzz run screen fuzz/corpus/screen tests/fixtures/vt
mkdir -p fuzz/corpus/session
cargo +nightly fuzz run session fuzz/corpus/session tests/fixtures/vt
mkdir -p fuzz/corpus/archive
cargo +nightly fuzz run archive fuzz/corpus/archive tests/fixtures/vt
```

Para medir a vazão, o snapshot, a mudança de largura e a busca:

```sh
cargo bench --features emulator --bench parser --bench screen
```

## Cobertura

Com [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) instalado:

```sh
cargo llvm-cov --locked --all-features --summary-only
```

Em 24/12/2026, no Linux com Rust 1.97.0, a cobertura do host era de 95,56% das linhas (237 de 248) e 91,89% das regiões. Faltam as falhas de `enable_raw_mode` e de `poll`, e a falha de restauração em `Session::close`.

A cobertura não é verificada na CI. A do emulador está no registro de cada marco.
