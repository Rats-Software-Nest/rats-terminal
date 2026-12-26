# Arquitetura do emulador

A feature `emulator` compila o módulo `emulator`, desligado por padrão. Hoje ele abre pseudoterminais e controla programas dentro deles, só no Linux. Parser, grade, histórico e sessões ainda não existem no código.

## Fronteiras em vigor

- O emulador não usa o módulo `host`, e o host não usa o emulador. A CI compila cada um sozinho, então uma referência cruzada quebra a compilação.
- O emulador não depende de Ratatui, Crossterm, rats-runtime, rats-config, rats-logging nem rats-wgpu. Motores de emulação prontos também ficam fora do núcleo (D03) e só podem entrar como dependências de testes (D03.1).
- A apresentação cabe à aplicação consumidora.

`.github/scripts/check-features.sh` verifica essas regras.

## PTY e processos

| Arquivo | Responsabilidade |
| --- | --- |
| `config.rs` | `TerminalSize` |
| `error.rs` | `TerminalError`, com a causa original |
| `pty/mod.rs` | Contrato público do pseudoterminal, leitor e escritor |
| `pty/linux.rs` | Chamadas de sistema, por rustix |
| `process/mod.rs` | Início, acompanhamento e encerramento do programa |
| `diagnostics.rs` | Targets dos [logs](../reference/logs.md) |

O pseudoterminal não conhece o programa, e o programa recebe só a ponta que lhe cabe (SEP09). Com isso, uma sessão futura pode ser alimentada com bytes sem PTY.

Leitura e escrita bloqueiam a thread de quem chama, sem criar threads internas. O descritor é não bloqueante por baixo, e cada espera observa também um eventfd. `Pty::close` sinaliza esse eventfd, o que interrompe as duas operações mesmo que um processo em segundo plano mantenha o terminal aberto. Filas e canais entre threads ficam para as sessões.

O programa lidera uma sessão própria, com o pseudoterminal como terminal de controle. Isso exige código entre `fork` e `exec`, o único trecho `unsafe` do emulador, com duas chamadas de sistema. O fim do programa é observado por um pidfd sem recolhê-lo, então os sinais nunca atingem um PID reaproveitado.

## Crescimento

Os submódulos previstos entram junto com o marco que os implementa, sem arquivos vazios antecipados (MOD05). A API pública é definida nos mesmos marcos (MOD19).
