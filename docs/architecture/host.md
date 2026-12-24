# Arquitetura do host

A implementação auditada concentra o host em `src/lib.rs`. Crossterm controla o modo raw, a tela alternativa, o cursor e a captura de mouse, foco e colagem. Ratatui oferece `Terminal<CrosstermBackend<Stdout>>`. rats-input fornece os tipos normalizados. rats-runtime dirige a aplicação e depende dos contratos de rats-core.

`run` abre a sessão, avança e desenha o runtime, consulta eventos e despacha entradas normalizadas. Redimensionamentos invalidam o desenho antes do despacho. O pedido de saída da aplicação aciona seu `shutdown` por meio do runtime e encerra a sessão.

A restauração tenta desabilitar a captura, mostrar o cursor, sair da tela alternativa e reverter o modo raw. Ela ocorre no fechamento explícito, na falha parcial de abertura após ativar raw e em `Drop` de uma sessão ativa. A API depende da execução de `Drop` durante unwinding. Abortos de processo ou sinais fatais podem impedir essa limpeza.
