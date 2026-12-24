# Entrega 0-F — Validação e integração

Executada em 24/12/2026 sobre a `develop` em `cce9d9a`, com as entregas 0-A a 0-E. Segue os passos 9 e 10 da ordem definida nas decisões MOD. Não altera o código da biblioteca.

## Consumidores

A busca cobriu os repositórios acessíveis da organização. Todos os consumidores encontrados chamam apenas `rats_terminal::run`.

| Consumidor | Referência | Resultado com a `develop` do rats-terminal |
| --- | --- | --- |
| rats-wgpu, exemplo `dual` | `develop` `67709cb` | Compila com todas as features, 12 testes passam |
| rats-wak, protótipo `gui` | `30b3f60` | Compila; o protótipo não tem testes |
| rats-chatgpt, só terminal | `feat/rats-chatgpt-v0.1.0` `4d5bd2b` | Compila, 11 testes passam |
| rats-chatgpt, todas as features | `feat/rats-chatgpt-v0.1.0` `4d5bd2b` | Compila com a branch de compatibilidade do rats-wgpu, 12 testes passam |
| rats-music | `develop` `72cdbb7` | Compila com a branch de compatibilidade do rats-wgpu, 4 testes passam |
| rats-music | `paridade-rbm` `9dcc58b` | Compila com a branch de compatibilidade do rats-wgpu, 17 testes passam |

rats-claude, rats-editor e rats-widgets não usam o rats-terminal nas branches consultadas. Diretórios que só existem em máquinas de desenvolvimento ficaram de fora.

Os consumidores foram compilados em cópias, com `[patch]` do Cargo apontando para a biblioteca. Nenhum repositório consumidor foi alterado. Atualizar o `rev` de cada um continua sendo um passo próprio, que precisa mover juntas as bibliotecas rats do grafo.

## Falhas que não vêm do rats-terminal

rats-chatgpt com janela e rats-music não compilam com a `develop` do rats-wgpu. Eles usam `run_with_resources`, `WindowResources` e, no rats-music, `system_monospace`, que só existem em `feat/rtm-wgpu-compat` (`467fce4`). O protótipo do rats-wak compila com a revisão do rats-wgpu que ele fixa, mas não com a `develop`, por causa do campo novo `Options::decorations`.

Os mesmos erros aparecem com o rats-terminal anterior ao Marco 0 (`4f6f6ad`).

## Comportamento no terminal

O exemplo `dual --terminal` do rats-wgpu foi executado em um PTY com o rats-terminal `4f6f6ad` e com a `develop`, com a mesma sequência: abertura, redimensionamento de 80×24 para 100×30, uma tecla e Escape. As duas execuções terminaram com código 0, restauraram os atributos do terminal e emitiram os mesmos 5554 bytes.

A comparação foi feita só no Linux. No Windows e no macOS, a cobertura é a dos testes da CI.

## Situação do Marco 0

| Entrega | Situação |
| --- | --- |
| 0-A, baseline da API e testes de regressão | Na `develop`, PR 8 |
| 0-B, extração do host | Na `develop`, PR 8 |
| 0-C, features e estrutura do emulador | Na `develop`, PR 9 |
| 0-D, logs estruturados | Na `develop`, PR 10 |
| 0-E, documentação e automação | Na `develop`, PR 11 |
| 0-F, validação dos consumidores | Este registro |

A API da raiz do crate foi preservada. A única mudança que exige ação é de quem usa `default-features = false`, que precisa pedir `features = ["host"]`. Nenhum consumidor encontrado faz isso.

## Pendências fora do Marco 0

- Texto confirmado e clipboard OSC 52, do PR 2, precisam ser reaplicados em `src/host/`.
- `release.yml` e a primeira versão publicada.
- A licença do repositório.
- A inclusão de `msrv`, `cargo-deny` e `cargo-audit` na proteção das branches.
- O Crossterm 0.29 pode perder um redimensionamento que chega junto com entrada, como descrito na [entrega 0-D](000-0d-logs.md).
