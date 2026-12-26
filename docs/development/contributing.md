# Contribuição

Crie uma branch a partir da `develop` e abra o PR para ela. A `main` recebe só promoções da `develop`. Use merge commit, porque outros repositórios fixam revisões deste.

Antes de abrir o PR, rode:

```sh
cargo fmt --all --check
./.github/scripts/check-features.sh
python -m pip install -r docs/requirements.txt
./.github/scripts/build-docs.sh docs/_build/html
```

O primeiro script roda Clippy, testes e Rustdoc em cada combinação de features e confere as dependências do emulador. O segundo gera o site com o Rustdoc e trata avisos como erros. O resultado fica em `docs/_build/html/index.html`. Use Python 3.12 em um ambiente virtual.

Código, testes, documentação e changelog mudam no mesmo PR.

## Dependências

As bibliotecas rats são fixadas por tag ou por `rev` da `main`. Para testar contra um checkout local, use `--config` sem commitar a mudança:

```sh
cargo test --config 'patch."https://github.com/Rats-Software-Nest/rats-input".rats-input.path="../rats-input"'
```

Dependências novas passam pela política do `deny.toml`: licenças permissivas, crates.io ou a organização Rats-Software-Nest, sem versões retiradas nem vulnerabilidades conhecidas.

## Automação

| Workflow | Quando | O que faz |
| --- | --- | --- |
| `ci.yml` | PR, `develop` e `main` | Formatação, Clippy, testes e features nos três sistemas, e a versão mínima do Rust no Linux |
| `docs.yml` | PR, `develop`, `main` e releases | Gera a documentação e guarda o artefato. Fora de PRs, publica no GitHub Pages se a variável `RATS_DOCS_PAGES` for `enabled` |
| `security.yml` | PR, `develop`, `main` e toda segunda-feira | `cargo-deny` e `cargo-audit` |
| `fuzz.yml` | PR que muda o parser e toda segunda-feira | Fuzzing do parser, por 1 minuto em PRs e 20 na execução semanal |

O site publicado reúne a documentação da `develop` e a de cada versão estável com tag na `main`.
