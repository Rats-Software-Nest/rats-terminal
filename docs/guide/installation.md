# Instalação

Requer Rust 1.92 ou posterior. O host funciona no Linux, no Windows e no macOS.

O crate não está publicado no crates.io. Declare-o como dependência Git, fixada em uma [versão](https://github.com/Rats-Software-Nest/rats-terminal/releases):

```toml
[dependencies]
rats-terminal = { git = "https://github.com/Rats-Software-Nest/rats-terminal", tag = "v0.2.1" }
```

Use as mesmas referências de rats-input e rats-runtime que constam no `Cargo.toml` do rats-terminal. Referências diferentes para a mesma biblioteca viram crates distintos para o Cargo, e os tipos deixam de ser compatíveis.

## Features

| Feature | Padrão | Conteúdo |
| --- | --- | --- |
| `host` | Sim | [Terminal hospedeiro](host.md) |
| `emulator` | Não | [Núcleo de emulação](../architecture/emulator.md) |

Com `default-features = false`, peça `features = ["host"]` para continuar usando o host.

## Configuração

A biblioteca não lê arquivos de configuração. A única variável de ambiente consultada é `COLORTERM`, por `truecolor`.

## Licença

MIT ou Apache-2.0, à escolha de quem usa.
