# Logs e diagnósticos

O host emite eventos estruturados com [`tracing`](https://docs.rs/tracing). A biblioteca não instala coletor, não abre arquivos e não escolhe destino, nível ou retenção. Isso cabe à aplicação. Sem coletor, os eventos são descartados e o host funciona igual.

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

`run` abre o span `host.run`, de nível INFO, com o `session_id`. Os eventos que a aplicação emitir na mesma thread durante o ciclo ficam dentro dele.

## Campos

| Campo | Conteúdo |
| --- | --- |
| `event` | Identificador estável da tabela acima |
| `component` | `session`, `restoration` ou `runtime` |
| `session_id` | Número da tentativa de abertura, único no processo |
| `duration_ms` | Duração em milissegundos |
| `stage`, `reason` | Etapa da falha ou motivo do encerramento |
| `error_kind` | `std::io::ErrorKind` |
| `error_code` | Código do sistema operacional, quando existe |
| `recoverable` | `true` quando a operação pode ser tentada de novo |
| `inputs`, `resizes` | Totais de eventos recebidos por `run`. `inputs` inclui os redimensionamentos, e uma tecla que também confirma texto conta uma vez |

O texto de `message` é para leitura humana e pode mudar. Filtre por `event`.

## Privacidade e volume

Nenhum nível registra teclas, texto digitado, colado ou copiado, posição do mouse, conteúdo da tela, valor de `COLORTERM` ou a mensagem dos erros. O erro completo continua sendo devolvido a quem chamou a função.

A quantidade de eventos por sessão é fixa. `run` soma as entradas e registra só o total no fim. `poll`, `normalize` e `truecolor` não registram nada, e quem os usa diretamente recebe o erro pela API.
