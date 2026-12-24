# rats-terminal

Tela alternativa, modo raw, mouse, foco, colagem, redimensionamento, restauração na saída e durante unwinding. TrueColor pode ser indicado por `COLORTERM`. A reversão em abortos ou sinais fatais depende do processo e do terminal.

## Features

| Feature | Padrão | Conteúdo |
| --- | --- | --- |
| `host` | Sim | Sessão, eventos e ciclo do rats-runtime no terminal hospedeiro. Linux, Windows e macOS. |
| `emulator` | Não | Módulo reservado ao núcleo de emulação, ainda sem API. Linux inicialmente. |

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

Consulte o [guia do host](docs/guide/host.md) e o [relatório da baseline 0-A](docs/development/000-0a-baseline.md). O código do host está em `src/host/`.
