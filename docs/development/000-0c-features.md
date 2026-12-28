# Entrega 0-C — Cargo features e estrutura do emulador

Executada em 24/12/2026 sobre a 0-B. Segue DEP02, DEP03, SEP18–SEP20, MOD03, MOD05, MOD19 e CI04.

## O que mudou

- `default = ["host"]`. A feature `host` ativa Ratatui, Crossterm, rats-input e rats-runtime, que passaram a ser opcionais.
- A feature `emulator` compila o módulo `emulator`, sem dependências e sem API.
- Sem features, o crate compila vazio e sem dependências.
- Os testes do host declaram `required-features = ["host"]`.
- `.github/scripts/check-features.sh` roda Clippy, testes e Rustdoc em cada combinação e confere a árvore de dependências do emulador. A CI executa o script nos três sistemas. As combinações com `emulator` rodam só no Linux.

## Compatibilidade

Consumidores com as features padrão não mudam nada. Antes desta entrega, `default-features = false` não tinha efeito. Agora ele remove o host, e o consumidor precisa pedir `features = ["host"]`.

## Decisões de implementação

- A estrutura inicial do emulador é só `src/emulator/mod.rs`. Criar os submódulos ou tipos previstos agora daria arquivos vazios ou contratos sem implementação, o que MOD05 e MOD19 evitam.
- O módulo `emulator` compila em qualquer sistema, para que `--all-features` funcione no Windows e no macOS. O suporte previsto continua sendo Linux, e o código de PTY será condicionado à plataforma quando existir.
- rats-input não está na lista de dependências proibidas do emulador, porque DEP04 prevê reutilizar seus tipos na entrada.

## Validação

Linux x86_64, com Rust 1.97.0 e com a versão mínima 1.92.0. O script passou nas quatro combinações: sem features, `host`, `emulator` e `host,emulator`. Os 19 testes do host passaram nas duas combinações que o incluem. As outras duas não têm testes, e nelas a verificação é a compilação sem avisos. Sphinx com avisos fatais também passou. Windows e macOS são verificados pela CI.

## Pendências

- Logs com `tracing` na 0-D. Versão mínima do Rust na CI e publicação da documentação na 0-E. Compilação dos consumidores reais na 0-F.
