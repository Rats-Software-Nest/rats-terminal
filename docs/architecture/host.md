# Arquitetura do host

O host é compilado pela feature `host`, ativa por padrão, e funciona no Linux, no Windows e no macOS.

O host fica no módulo público `host`, em `src/host/`. Os submódulos são privados e a raiz do crate reexporta os mesmos itens, então `rats_terminal::Session` e `rats_terminal::host::Session` são o mesmo tipo.

| Arquivo | Responsabilidade |
| --- | --- |
| `session.rs` | `Session`: abertura, acesso ao terminal, fechamento e `Drop` |
| `restoration.rs` | Reversão do terminal, usada pela sessão |
| `capabilities.rs` | `truecolor` |
| `events.rs` | `normalize` e `poll` |
| `clipboard.rs` | Cópia por OSC 52, usada pelo ciclo |
| `runtime.rs` | `run`, que liga a sessão ao rats-runtime |
| `diagnostics.rs` | Targets e identificadores dos [logs](../reference/logs.md) |

`runtime.rs` usa a sessão, os eventos e o clipboard, e `session.rs` usa a restauração. Não há dependência no sentido contrário. Os erros continuam sendo `io::Error`, sem tipo próprio do host.

Crossterm controla o modo raw, a tela alternativa, o cursor e a captura de mouse, foco e colagem. Ratatui oferece `Terminal<CrosstermBackend<Stdout>>`. rats-input fornece os tipos normalizados. rats-runtime dirige a aplicação e depende dos contratos de rats-core.

`run` abre a sessão, avança e desenha o runtime, consulta eventos e despacha entradas normalizadas, seguidas do texto que elas confirmam. Pedidos de clipboard são atendidos antes de cada desenho, para que uma falha já apareça nele. Redimensionamentos invalidam o desenho antes do despacho. O pedido de saída da aplicação aciona seu `shutdown` por meio do runtime e encerra a sessão.

A restauração tenta desabilitar a captura, mostrar o cursor, sair da tela alternativa e reverter o modo raw. Ela ocorre no fechamento explícito, na falha parcial de abertura após ativar raw e em `Drop` de uma sessão ativa. A API depende da execução de `Drop` durante unwinding. Abortos de processo ou sinais fatais podem impedir essa limpeza.
