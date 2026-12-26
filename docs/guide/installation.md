# Instalação

Requer Rust 1.92 ou posterior. O host funciona no Linux, no Windows e no macOS.

O crate não está publicado no crates.io e ainda não tem tag de versão. Declare-o como dependência Git, fixada em uma revisão da `main`:

```toml
[dependencies]
rats-terminal = { git = "https://github.com/Rats-Software-Nest/rats-terminal", rev = "SHA_COMPLETO_DA_MAIN" }
```

Use as mesmas referências de rats-input e rats-runtime que constam no `Cargo.toml` do rats-terminal. Referências diferentes para a mesma biblioteca viram crates distintos para o Cargo, e os tipos deixam de ser compatíveis.

## Features

| Feature | Padrão | Conteúdo |
| --- | --- | --- |
| `host` | Sim | [Terminal hospedeiro](host.md) |
| `emulator` | Não | [Núcleo de emulação](../architecture/emulator.md), em desenvolvimento |

Com `default-features = false`, peça `features = ["host"]` para continuar usando o host.

## Configuração

A biblioteca não lê arquivos de configuração. A única variável de ambiente consultada é `COLORTERM`, por `truecolor`.

## Licença

O repositório ainda não tem arquivo de licença nem o campo `license` no `Cargo.toml`.
