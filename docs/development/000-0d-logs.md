# Entrega 0-D — Logs e diagnósticos

Executada em 24/12/2026 sobre a 0-C. Segue DEP13, DEP14 e LOG01–LOG25 no que se aplica ao host.

## O que mudou

- `tracing` entrou como dependência da feature `host`, sem as features padrão.
- Sessão, restauração e runtime emitem os eventos do [catálogo](../reference/logs.md).
- Falhas de restauração no `Drop`, antes descartadas em silêncio (achado A06), agora geram `host.restoration.failed`. O comportamento da API não mudou, e o `Drop` continua sem propagar o erro.
- O terminal é restaurado antes de cada registro de encerramento ou falha, então a limpeza não depende do coletor.

## Decisões de implementação

- Os identificadores levam o prefixo `host.`, para não se confundirem com os futuros eventos de sessão do emulador.
- O target `rats_terminal::host::events`, previsto em LOG08, não tem eventos. Registrar cada entrada seria de alta frequência (LOG20) e exporia a digitação (LOG16). Os totais saem em `host.runtime.stopped` e `host.runtime.failed`.
- `operation_id` e `process_id` não foram usados. No host, `session_id` e o span `host.run` bastam para correlacionar.
- O módulo `emulator` não depende de `tracing` por enquanto, porque ainda não tem o que registrar (LOG25).

## Testes

Um coletor mínimo em `tests/support/collector.rs` grava todos os níveis em arquivo, dentro dos subprocessos com PTY privado. Os testes conferem:

- os três modos de encerramento, a recusa sem TTY e a falha parcial de abertura;
- a falha de desenho durante `run` e a falha de restauração em seguida;
- que o número de eventos não cresce com as entradas;
- que as teclas e o texto colado não aparecem no log, nem em TRACE.

Os testes de sessão da baseline continuam rodando sem coletor. `host.restoration.retrying`, a falha em `enable_raw_mode` e a falha de `poll` não têm teste próprio. O custo dos registros não foi medido.

## Validação

Linux x86_64, com Rust 1.97.0 e com a versão mínima 1.92.0. `cargo fmt`, Clippy com avisos como erros, Rustdoc e as quatro combinações de features passaram, com 23 testes do host (19 anteriores e 4 novos). Sphinx com avisos fatais também passou. Como os testes usam PTY e tempo, a suíte de sessão foi repetida 200 vezes sem falha. Windows e macOS são verificados pela CI, sem os casos de PTY, que são exclusivos do Linux.

## Limitação encontrada no Crossterm

Se um redimensionamento chega no mesmo instante que uma entrada do teclado ou uma colagem, o Crossterm 0.29 pode devolver só a entrada e perder o aviso de tamanho. O runtime então não é invalidado, e a interface só se ajusta no próximo desenho feito por outro motivo. O caso apareceu ao escrever o teste de privacidade, que envia uma colagem e um redimensionamento, e a causa está em `event/source/unix/mio.rs`: a função retorna no primeiro evento lido e descarta o sinal pendente. O comportamento é anterior a esta entrega e não foi alterado.
