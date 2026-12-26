# Marco 1 — PTY e processos

Executado em 26/12/2026. Critério do roteiro: iniciar um shell, transmitir bytes nos dois sentidos, redimensionar e encerrar, com a liberação de recursos testada.

## O que foi feito

- `emulator::pty` e `emulator::process`, separados como pede SEP09, com chamadas de sistema por rustix (D03) e só no Linux (SEP18).
- `TerminalSize` e `TerminalError`, os dois primeiros tipos previstos para a API do emulador.
- Eventos de ciclo de vida, sem conteúdo do terminal (LOG16 e LOG17).

## Escolhas desta entrega

As decisões aprovadas não detalham estes pontos:

- A API é pública, para poder ser usada e testada, mas está documentada como sujeita a mudança até as sessões do marco 5 (MOD19).
- A biblioteca não cria threads. `Read` e `Write` bloqueiam, e `Pty::close` os interrompe. Canais e filas limitadas (D07) entram com as sessões.
- O encerramento atinge o grupo do programa. Tarefas de um shell em outros grupos seguem a convenção dos terminais e podem sobreviver com `nohup`.
- `TERM` cabe a quem chama, porque ainda não há capacidades para anunciar.
- `thiserror`, que era só candidata, não entrou. O tipo de erro tem dois casos.

## Validação

Os testes usam programas reais e cobrem saída volumosa sem perda, entrada maior que a fila do kernel, programas que ignoram `SIGHUP`, programas parados, processos em segundo plano, falha ao iniciar e sessões simultâneas. Um teste próprio confere que os descritores voltam ao número inicial depois de 150 sessões.

A cobertura de linhas é de 84% a 89% nos arquivos de PTY e processos. A meta progressiva para eles é 85% (CI18). O que falta são ramos de erro do sistema operacional.

## Limitações

- Não há benchmark de vazão. A linha de base entra com o parser, que define o custo relevante.
- Falhas de `openpt` e de `pidfd_open` não têm teste.
- É preciso Linux 5.3 ou mais novo, por causa do pidfd.
