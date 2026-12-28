# rats-terminal

Biblioteca de terminal do ecossistema rats. O módulo `host` controla o terminal em que a aplicação Ratatui roda: tela alternativa, modo raw, mouse, foco, colagem, redimensionamento e restauração na saída, inclusive durante unwinding. O módulo `emulator` é o núcleo de emulação próprio: roda programas em sessões e entrega a tela para a aplicação desenhar.

## Features

| Feature | Padrão | Conteúdo |
| --- | --- | --- |
| `host` | Sim | Sessão, eventos e ciclo do rats-runtime no terminal hospedeiro. Linux, Windows e macOS. |
| `emulator` | Não | Núcleo de emulação: sessões com programa, tela, histórico, eventos e entrada. Os programas só rodam no Linux. |

As duas são independentes. Com `default-features = false` e sem features, o crate não traz dependências.

## Logs

O host emite eventos `tracing` sem instalar coletor. Veja o [catálogo de eventos](docs/reference/logs.md).

## Desenvolvimento

Requer Rust 1.92 ou posterior. As dependências rats vêm do GitHub por `git`, fixadas em tag de release ou em `rev` da `main`, então o crate compila isolado e também como dependência Git de outros projetos. Todos os consumidores devem usar a mesma referência para cada biblioteca, senão o Cargo trata as cópias como crates diferentes. Este crate usa `rats-input`, `rats-runtime`, `rats-core`.

```sh
cargo test --locked
cargo doc --locked --no-deps
```

Para validar contra um checkout local de uma irmã, use um patch temporário, sem commitá-lo:

```sh
cargo test --config 'patch."https://github.com/Rats-Software-Nest/rats-input".rats-input.path="../rats-input"'
```

A documentação está em [`docs/`](docs/index.md): [instalação](docs/guide/installation.md), [uso do host](docs/guide/host.md), [arquitetura](docs/architecture/index.md), [logs](docs/reference/logs.md), [conformidade](docs/reference/conformance.md) e [contribuição](docs/development/contributing.md).

## Licença

MIT ou Apache-2.0, à sua escolha. Veja [LICENSE-MIT](LICENSE-MIT) e [LICENSE-APACHE](LICENSE-APACHE).
