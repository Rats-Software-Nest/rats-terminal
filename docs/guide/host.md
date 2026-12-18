# Uso do terminal hospedeiro

Requer Rust 1.92 ou posterior. Em um checkout integrado, coloque os repositórios `rats-core`, `rats-input`, `rats-runtime` e `rats-terminal` lado a lado. Use as revisões estáveis registradas na [baseline](../development/000-0a-baseline.md). Execute no diretório do `rats-terminal`:

```sh
cargo check --locked --jobs 5
cargo test --locked --all-features --jobs 5
cargo doc --locked --no-deps --jobs 5
```

Uma aplicação que implementa `rats_runtime::View<M>` pode passar seu `Runtime<A, M>` para `rats_terminal::run`. Para dirigir o ciclo diretamente, abra uma `Session`, desenhe por meio de `session.terminal()`, leia eventos com `poll` e encerre com `session.close()`. Use uma sessão por processo e execute com stdin e stdout interativos.

O host lê `COLORTERM` como indicação conservadora de TrueColor. Os valores aceitos são `truecolor` e `24bit`, com distinção de maiúsculas e minúsculas. A instalação da fonte Monaspice Xe Nerd Font Mono é opcional para visualizar esta documentação.

## Diagnóstico e licenciamento

As operações de sessão e de leitura devolvem erros de I/O ao consumidor. A abertura sem stdin ou stdout interativo devolve `NotConnected`. A limpeza em `Drop` é uma tentativa e descarta erros. O commit da baseline carece de um arquivo de licença explícito.

## Compilação da documentação

Com Python 3.12 e um ambiente virtual ativo, gere o guia e anexe o Rustdoc compilado pelos comandos anteriores.

```sh
python -m pip install -r docs/requirements.txt
sphinx-build -b html -W --keep-going docs docs/_build/html
cp -a target/doc/. docs/_build/html/rustdoc/
```

O ponto de entrada é `docs/_build/html/index.html`. Para contribuir com o host, mantenha as assinaturas públicas e valide eventos e restauração pelo caminho de teste correspondente. Consulte os comandos e as limitações na [baseline](../development/000-0a-baseline.md).
