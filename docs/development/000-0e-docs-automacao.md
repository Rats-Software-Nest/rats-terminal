# Entrega 0-E — Documentação e automação

Executada em 24/12/2026 sobre a 0-D. Segue MOD16, CI05, CI06, CI17, CI19, CI20, CI23–CI29 e a especificação oficial de documentação do rats v1.

## Documentação

- As páginas foram agrupadas em guia, arquitetura, referência e desenvolvimento, cada grupo com seu índice.
- São novas as páginas de instalação, contribuição e testes, e o `AGENTS.md` do repositório.
- `hybrid-model.md`, `protocols.md` e `guide/emulator.md`, previstos em MOD16, ficam para os marcos que os implementam.
- As cores da barra lateral passaram a seguir o tema, porque os links estavam ilegíveis sobre o fundo escuro.

## Automação

- `ci.yml` ganhou o job `msrv`, que lê a versão mínima do `Cargo.toml` e roda todas as combinações de features.
- `security.yml` roda `cargo-deny`, com a política do `deny.toml`, e `cargo-audit`. Também roda toda segunda-feira, porque vulnerabilidades aparecem sem mudança no código.
- `docs.yml` ganhou a publicação no GitHub Pages, com a `develop` e as versões estáveis em diretórios separados. Ela depende da variável `RATS_DOCS_PAGES`, a mesma convenção do rats-config.
- Os scripts de `.github/scripts/` rodam igual na CI e na máquina de quem contribui.

O `cargo-audit` apontou que serde, serde_core e serde_derive 1.0.229 foram retirados do crates.io. O `Cargo.lock` passou para a 1.0.230.

## Validação

No Linux, `cargo-deny` 0.22.3, `cargo-audit` 0.23.0 e as combinações de features no Rust 1.97.0 e no 1.92.0 passaram. A montagem do site foi testada em um clone com uma tag de versão simulada. A publicação em si só pode ser verificada no GitHub.

## Pendências

- Os checks `msrv`, `cargo-deny` e `cargo-audit` só bloqueiam merges depois de incluídos na proteção das branches.
- `release.yml` não foi criado. Ele publicaria uma versão a cada promoção para a `main`, e a primeira versão deve sair depois da validação da 0-F.
- A licença do repositório ainda precisa ser aplicada.
- Fuzzing, benchmarks, Proptest e Insta dependem de código do emulador. A cobertura é medida localmente.
- `rats-docs` não existe com o acesso disponível, então o tema fica no próprio repositório.
