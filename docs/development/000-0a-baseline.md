# Entrega 0-A — Baseline do host

Auditoria e validação em 18/12/2026. Base `a5ced27a206b9094cd3db5264218208d59e4a057` de `origin/develop`, igual à `origin/main` na coleta. Branch de trabalho `feat/marco-0-a-regression-baseline`, criada em worktree separado. Crate `rats-terminal 0.1.0`, edition 2024, MSRV 1.92, `publish = false`. A execução local usou Linux x86_64 com Rust 1.100.1 e 1.92.0.

## Estado inicial

A árvore versionada tinha `src/lib.rs`, os manifests Cargo, README, changelog, gitignore e `.github/workflows/ci.yml`. A biblioteca exportava `Session`, `truecolor`, `normalize`, `poll` e `run`. A [referência da API](../reference/api.md) registra as assinaturas completas. Havia um teste unitário de BackTab e zero doctests. O workflow executava fmt, check, Clippy estrito, testes e Rustdoc em Linux, Windows e macOS, com checkout dos crates irmãos pelo ref padrão. A documentação consistia no README, changelog e comentários Rustdoc. A árvore carecia de Sphinx e de licença explícita.

O clone original tinha alterações locais em `Cargo.toml`, `Cargo.lock` e `src/lib.rs`, além de `src/images.rs` e documentos de planejamento. A troca do clone para `develop`, no mesmo commit, preservou essas alterações. Texto confirmado, clipboard OSC 52 e imagens opcionais pertenciam a esse trabalho local. O baseline e os testes usam a API versionada. A auditoria local encontrou chamadas de `rats_terminal::run` no exemplo `dual` de rats-wgpu e em aplicações como rats-music, rats-claude, rats-chatgpt e rats-editor-explorador. A compatibilidade executável foi testada com um consumidor de integração e uma implementação de `View`, sem compilar essas aplicações nesta entrega.

## Dependências iniciais

| Dependência direta | Origem e configuração |
| --- | --- |
| `ratatui 0.30.2` | Registro Cargo, defaults desativados, feature `crossterm_0_29` |
| `crossterm 0.29.0` | Registro Cargo, features padrão |
| `rats-input 0.1.0` | Path irmão em `main`, `f5981caca2198e8714ab789b0459f22e434b2cc6` |
| `rats-runtime 0.1.0` | Path irmão em `main`, `db8e5df1cc756576f4dec679aaa103710f757fc9` |

`rats-core 0.1.0` entra por rats-runtime, no commit `94bf7655a67a9447ab08fd4b23e8ec194d745900` da `main`. As três refs estáveis foram verificadas no GitHub e fixadas no CI, sem tag estável disponível na coleta. A validação local usou árvores limpas das mesmas revisões. O inventário ao fim do relatório lista os 88 registros transitivos do lockfile, incluindo dependências condicionadas à plataforma.

A entrega declarou `rats-core` também como dependência de desenvolvimento para implementar a aplicação de teste, e `rustix 1.1.6` como dependência de desenvolvimento Linux para a fixture de terminal. Ambos já estavam no lockfile e nenhuma versão ou dependência direta de produção mudou. A documentação usa Sphinx 8.2.3 e MyST Parser 4.0.1.

## Regressões cobertas

- `tests/compatibility.rs` verifica imports, assinaturas e tipos externos, incluindo o bound genérico de `run`.
- `tests/host_events.rs` verifica caixa ASCII e Unicode, modificadores, Press/Repeat/Release, BackTab, teclas especiais e sem mapeamento, botões e coordenadas de mouse, movimento, arraste, rolagem nos dois eixos, foco, colagem e redimensionamento.
- `tests/host_session.rs` e `tests/support/pty.rs` verificam ausência de TTY, valores exatos de `COLORTERM`, abertura, fechamento, Drop, unwinding, falha de escrita após ativar raw, timeout e normalização via `poll`, despacho de teclado, redimensionamento com redesenho e encerramento via runtime. No caso de resize, a aplicação retorna `Update::Idle` para que o teste detecte a ausência de invalidação pelo host.
- Cada sessão Linux roda num subprocesso com terminal privado, prazo de espera e limpeza do filho. A injeção de falha suspende a saída do PTY e usa um descritor não bloqueante. Os testes comparam os modos termios antes e depois e conferem as sequências de restauração nas saídas normais. `COLORTERM` é configurada apenas no ambiente dos subprocessos.

## Validação executada

| Verificação | Inicial | Com a entrega |
| --- | --- | --- |
| `cargo fmt --all --check` | Passou | Passou |
| `cargo check --locked --jobs 5` | Passou | Passou |
| `cargo clippy --locked --all-targets --all-features --jobs 5 -- -D warnings` | Passou | Passou |
| `cargo test --locked --all-features --jobs 5` | 1 teste passou | 18 testes passaram |
| `cargo test --locked --doc --jobs 5` | 0 doctests | 0 doctests |
| `cargo doc --locked --no-deps --jobs 5` | Gerado | Gerado |
| Sphinx HTML com avisos fatais | Estrutura ausente | 6 páginas geradas com MyST, incluindo esta baseline e link para o Rustdoc do artefato |

Rust 1.92.0 passou no check inicial e na execução instrumentada. Na versão final também passou em check, Clippy e testes. A contagem de 18 inclui um teste preexistente e 17 novos. A entrada `subprocess` fica ignorada na execução direta do harness e é chamada explicitamente pelos testes que precisam de ambientes e descritores isolados. O sandbox da sessão de trabalho deixou de entregar SIGWINCH ao PTY. A suíte completa foi validada fora dele, com SIGWINCH observado no teste de resize. Windows e macOS usam a matriz do PR para os testes portáveis; os casos de PTY são Linux.

A cobertura foi medida com Rust 1.92.0, `-C instrument-coverage`, `llvm-profdata` e `llvm-cov`. O escopo é `src/lib.rs`, com perfis dos subprocessos e executáveis de teste reunidos. Antes, 40 de 173 linhas instrumentadas (23,12%). Depois, 171 de 173 (98,84%). A cobertura de regiões passou de 18,44% a 94,97%. O caminho em que o runtime sai durante `advance` antes do polling ficou sem execução na medição. A cobertura de branches não foi medida. Os números correspondem ao host nesta plataforma.

## Decisões e pendências

- Os registros D/D08, C, DEP, SEP, MOD, LOG e CI de 17–18/12/2026 orientam a separação futura e exigem testes antes da reorganização. A revisão D08 substitui a proposta anterior que condicionava a entrega híbrida à interface clássica e que sugeria `TerminalMode` como contrato.
- A política central de documentação de 18/12/2026 prevalece sobre a descrição de publicação apenas na `main` do relatório 0.7. A entrega 0-A valida Sphinx e Rustdoc e guarda o artefato do PR. A integração com o portal e a publicação versionada fazem parte da 0-E. As consultas a `rats-docs` e aos workflows de `Rats-Software-Nest/.github` retornaram 404 com o acesso disponível.
- A busca local e no Drive encontrou a filosofia de modos do ecossistema e o ADR de armazenamento do rats-wak. O ADR trata de outro projeto. Uma especificação oficial de armazenamento aplicável ao rats-terminal, um documento autônomo de filosofia arquitetural com o título indicado e o relatório 0.8 com as decisões VAL ficaram sem fonte localizada. Para esta baseline, a regra de persistência aplicável é D15, que define memória por padrão e persistência opt-in no futuro emulador.
- A normalização existente reduz caixa somente em ASCII, descarta Hyper/Meta e teclas sem equivalente, e oferece uma única representação de tecla lógica. Esses limites foram registrados como comportamento compatível da API versionada. O host documenta uma sessão por processo e a limpeza em Drop descarta falhas.
- Para 0-B, extrair sessão, restauração, capacidades, eventos e ciclo para o host, mantendo os exports na raiz. Reexecutar os testes no mesmo baseline e reconciliar separadamente as alterações locais de entrada de texto, clipboard e imagens antes de mover código que elas também modificam.

Fontes de planejamento e decisões. [Documentação do rats-terminal no Drive](https://drive.google.com/drive/folders/1FN3Lbd_xBtuZDuNxN2jhWIKpW43PP2Ov) · [Especificação de documentação do ecossistema](https://drive.google.com/open?id=1U9ZO9flNKtANutiS6lGhdZhsjMflTejm)

## Inventário transitivo inicial

Entradas por nome e versão em `Cargo.lock` do commit de referência. Repetições de nome representam versões distintas resolvidas pelo Cargo.

```text
allocator-api2@0.2.22, approx@0.5.1, autocfg@1.5.1, bitflags@2.13.2, by_address@1.2.1,
castaway@0.2.4, cfg-if@1.0.5, compact_str@0.9.1, convert_case@0.10.0,
crossterm_winapi@0.9.1, darling@0.24.1, darling_core@0.24.1, darling_macro@0.24.1,
deranged@0.5.9, derive_more@2.1.1, derive_more-impl@2.1.1, document-features@0.2.12,
either@1.19.0, equivalent@1.0.3, errno@0.3.15, foldhash@0.2.0, hashbrown@0.17.2, heck@0.5.0,
ident_case@1.0.1, indoc@2.0.8, instability@0.3.14, itertools@0.14.0, itoa@1.0.19,
kasuari@0.4.13, libc@0.2.191, libm@0.2.16, line-clipping@0.3.8, linux-raw-sys@0.12.1,
litrs@1.1.0, lock_api@0.4.14, log@0.4.35, lru@0.18.5, mio@1.2.5, num-conv@0.2.2,
num-traits@0.2.19, num_threads@0.1.8, palette@0.7.7, palette_derive@0.7.7,
palette_math@0.7.7, parking_lot@0.12.5, parking_lot_core@0.9.12, portable-atomic@1.15.0,
powerfmt@0.2.1, proc-macro2@1.0.107, quote@1.0.47, ratatui-core@0.1.2,
ratatui-crossterm@0.1.2, ratatui-widgets@0.3.2, rats-core@0.1.0, redox_syscall@0.5.18,
rustc_version@0.4.1, rustix@1.1.6, rustversion@1.0.23, ryu@1.0.23, scopeguard@1.2.0,
semver@1.0.28, serde@1.0.229, serde_core@1.0.229, serde_derive@1.0.229, signal-hook@0.3.18,
signal-hook-mio@0.2.5, signal-hook-registry@1.4.8, smallvec@1.16.6, static_assertions@1.1.0,
strsim@0.11.1, strum@0.28.0, strum_macros@0.28.0, syn@2.0.119, syn@3.0.10, thiserror@2.0.21,
thiserror-impl@2.0.21, time@0.3.55, time-core@0.1.9, unicode-ident@1.0.27,
unicode-segmentation@1.13.3, unicode-truncate@2.0.1, unicode-width@0.2.3,
wasi@0.11.1+wasi-snapshot-preview1, winapi@0.3.9, winapi-i686-pc-windows-gnu@0.4.0,
winapi-x86_64-pc-windows-gnu@0.4.0, windows-link@0.2.1, windows-sys@0.61.2
```
