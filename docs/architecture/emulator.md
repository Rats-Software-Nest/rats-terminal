# Arquitetura do emulador

A feature `emulator` compila o módulo `emulator`, desligado por padrão. Hoje ele contém apenas a documentação das suas fronteiras. PTY, parser, grade, histórico e sessões ainda não existem no código.

## Fronteiras em vigor

- O emulador não usa o módulo `host`, e o host não usa o emulador. A CI compila cada um sozinho, então uma referência cruzada quebra a compilação.
- O emulador não depende de Ratatui, Crossterm, rats-runtime, rats-config, rats-logging nem rats-wgpu. Motores de emulação prontos também ficam fora do núcleo (D03) e só podem entrar como dependências de testes (D03.1).
- A apresentação cabe à aplicação consumidora.

`.github/scripts/check-features.sh` verifica essas regras.

## Crescimento

Os submódulos previstos entram junto com o marco que os implementa, sem arquivos vazios antecipados (MOD05). A API pública é definida nos mesmos marcos (MOD19).
