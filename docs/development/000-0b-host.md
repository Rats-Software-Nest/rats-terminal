# Entrega 0-B — Refatoração do host

Executada em 24/12/2026 sobre a `develop` em `7e4dce2`, já com a baseline 0-A integrada. Segue SEP01–SEP04, MOD02, MOD05–MOD09 e MOD18.

## O que mudou

O conteúdo de `src/lib.rs` foi movido para `src/host/`, dividido em sessão, restauração, capacidades, eventos e runtime. A [arquitetura do host](../architecture/host.md) descreve cada arquivo. `src/lib.rs` passou a declarar o módulo `host` e a reexportar `Session`, `normalize`, `poll`, `run` e `truecolor`.

O corpo das funções não mudou. A comparação das linhas de código antes e depois mostra diferença apenas em imports, declarações de módulo, visibilidade de `restore` e comentários. O teste `root_exports_are_the_host_items` garante que os caminhos da raiz e de `host` nomeiam os mesmos itens.

`host/error.rs`, previsto na estrutura-alvo, não foi criado. O host mantém `io::Result` (SEP17) e o arquivo ficaria vazio, o que MOD05 evita.

## Integração da baseline 0-A

A 0-A foi escrita antes de as dependências rats passarem de `path` para Git. Ao integrá-la, os manifests e os workflows ficaram com as dependências Git da `develop`, e `rats-core` entrou como dependência de testes na mesma revisão que o rats-runtime usa. Os 18 testes da baseline passaram nessa base antes da refatoração. O check `build-docs` passou do `ci.yml` para o `docs.yml`, que gera Sphinx e Rustdoc.

## Validação

Linux x86_64, com Rust 1.97.0 e com a versão mínima 1.92.0.

| Verificação | Resultado |
| --- | --- |
| `cargo fmt --all --check` | Passou |
| `cargo clippy --locked --all-targets --all-features --jobs 5 -- -D warnings` | Passou nas duas versões |
| `cargo test --locked --all-features --jobs 5` | 19 testes passaram nas duas versões (18 da baseline e 1 novo) |
| `cargo doc --locked --no-deps --jobs 5` com `RUSTDOCFLAGS="-D warnings"` | Gerado em 1.97.0 |
| Sphinx HTML com avisos fatais | Gerado |

Os casos de PTY são exclusivos do Linux. Windows e macOS são verificados pela matriz do PR. A cobertura não foi medida de novo nesta entrega.

## Pendências

- O PR 2 (`feat/rtm-terminal-compat`, texto confirmado e clipboard OSC 52) altera `run` e cria `committed_text` no antigo `src/lib.rs` e usa dependências por `path`. Ele precisa ser reaplicado em `host/events.rs` e `host/runtime.rs`. O mesmo vale para as imagens nativas que existem só no clone local.
- A compilação das aplicações consumidoras reais fica para a 0-F. Nesta entrega a compatibilidade foi verificada pelos testes de integração.
- As features `host` e `emulator` são da entrega 0-C, e os logs com `tracing` são da 0-D.
