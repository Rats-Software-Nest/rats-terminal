# Logs e diagnósticos

O host e o emulador emitem eventos estruturados com [`tracing`](https://docs.rs/tracing). A biblioteca não instala coletor, não abre arquivos e não escolhe destino, nível ou retenção. Isso cabe à aplicação. Sem coletor, os eventos são descartados e a biblioteca funciona igual.

Não direcione os logs para o stdout nem para o stderr do mesmo terminal enquanto a sessão estiver aberta, porque eles aparecem por cima da interface.

## Eventos

| Evento | Nível | Target | Quando |
| --- | --- | --- | --- |
| `host.session.rejected` | WARN | `rats_terminal::host::session` | stdin ou stdout não é um terminal |
| `host.session.open_failed` | ERROR | `rats_terminal::host::session` | Falha ao preparar o terminal. `stage` é `raw_mode` ou `setup` |
| `host.session.ready` | INFO | `rats_terminal::host::session` | Sessão aberta. `duration_ms` é o tempo de abertura |
| `host.session.closed` | INFO | `rats_terminal::host::session` | Terminal restaurado. `reason` é `close`, `drop` ou `unwind`, e `duration_ms` é o tempo de sessão |
| `host.restoration.retrying` | WARN | `rats_terminal::host::restoration` | `Session::close` falhou. O `Drop` tenta de novo |
| `host.restoration.failed` | ERROR | `rats_terminal::host::restoration` | A última tentativa falhou e o terminal pode ter ficado alterado |
| `host.runtime.stopped` | DEBUG | `rats_terminal::host` | `run` terminou normalmente |
| `host.runtime.failed` | ERROR | `rats_terminal::host` | `run` parou por erro de terminal. `stage` é `draw` ou `poll` |
| `emulator.session.opened` | DEBUG | `rats_terminal::emulator::session` | Sessão criada, com ou sem programa |
| `emulator.session.read_failed` | ERROR | `rats_terminal::emulator::session` | A leitura da saída falhou. A aplicação também recebe `TerminalEvent::Failed` |
| `emulator.session.replies_dropped` | WARN | `rats_terminal::emulator::session` | O programa não lê a entrada, e as respostas a ele passaram do limite. Um aviso por sessão |
| `emulator.block.captured` | DEBUG | `rats_terminal::emulator::session` | Comando concluído guardado como bloco |
| `emulator.session.closed` | DEBUG | `rats_terminal::emulator::session` | Sessão descartada, com as threads encerradas |
| `emulator.pty.opened` | DEBUG | `rats_terminal::emulator::pty` | Pseudoterminal aberto |
| `emulator.pty.open_failed` | ERROR | `rats_terminal::emulator::pty` | Falha ao abrir ou configurar |
| `emulator.pty.closed` | DEBUG | `rats_terminal::emulator::pty` | Descritores liberados, com os totais do canal |
| `emulator.process.started` | INFO | `rats_terminal::emulator::process` | Programa iniciado |
| `emulator.process.start_failed` | ERROR | `rats_terminal::emulator::process` | O programa não iniciou |
| `emulator.process.killing` | WARN | `rats_terminal::emulator::process` | O programa não atendeu ao `SIGHUP` no prazo |
| `emulator.process.exited` | INFO | `rats_terminal::emulator::process` | Programa recolhido |
| `emulator.process.cleanup_failed` | ERROR | `rats_terminal::emulator::process` | O descarte não conseguiu encerrar ou recolher o programa |
| `emulator.vt.limit_exceeded` | WARN | `rats_terminal::emulator::vt` | Primeira sequência acima de um limite em cada parser. `limit` é `osc` ou `header` |

`run` abre o span `host.run`, de nível INFO, com o `session_id`. Os eventos que a aplicação emitir na mesma thread durante o ciclo ficam dentro dele.

Cada sessão emulada tem o span `emulator.session`, de nível INFO, com o seu `session_id`. As threads dela trabalham dentro desse span, o que associa os eventos de PTY, processo e parser à sessão certa.

## Campos

| Campo | Conteúdo |
| --- | --- |
| `event` | Identificador estável da tabela acima |
| `component` | `session`, `restoration`, `runtime`, `pty`, `process`, `vt` ou `block` |
| `session_id` | Número da sessão, único no processo. O host e o emulador contam separadamente. No emulador, é o de `TerminalSession::id` |
| `duration_ms` | Duração em milissegundos |
| `stage`, `reason` | Etapa da falha ou motivo do encerramento |
| `error_kind` | `std::io::ErrorKind` |
| `error_code` | Código do sistema operacional, quando existe |
| `recoverable` | `true` quando a operação pode ser tentada de novo |
| `inputs`, `resizes` | Totais de eventos recebidos por `run`. `inputs` inclui os redimensionamentos, e uma tecla que também confirma texto conta uma vez |
| `pty_id` | Número do pseudoterminal, único no processo |
| `process_id` | PID do programa |
| `exit_code`, `signal` | Resultado do programa |
| `block_id`, `lines`, `truncated` | Número do bloco na sessão, linhas de saída e se faltam as do começo |
| `bytes_read`, `bytes_written`, `resizes` | Totais do pseudoterminal. No emulador, `resizes` conta os pedidos |

O texto de `message` é para leitura humana e pode mudar. Filtre por `event`.

## Privacidade e volume

Nenhum nível registra teclas, texto digitado, colado ou copiado, posição do mouse, conteúdo da tela ou do histórico, título, bytes do pseudoterminal, comandos dos blocos, programa, argumentos, ambiente, valor de `COLORTERM` ou a mensagem dos erros. O erro completo continua sendo devolvido a quem chamou a função.

A quantidade de eventos por sessão é fixa, exceto `emulator.block.captured`, que aparece uma vez por comando. No emulador, leituras, escritas e redimensionamentos só aparecem nos totais. O parser avisa uma vez sobre limites, porque quem controla a frequência é o programa, e a contagem completa fica em `Parser::discarded`. `run` soma as entradas e registra só o total no fim. `poll`, `normalize` e `truecolor` não registram nada, e quem os usa diretamente recebe o erro pela API.
