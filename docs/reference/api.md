# API pública

Cada item abaixo está na raiz do crate e no módulo `host`. As assinaturas são as da baseline 0-A. Eles exigem a feature `host`, ativa por padrão. O módulo `emulator` está descrito [abaixo](emulador).

| Export na raiz | Contrato |
| --- | --- |
| `Session::open() -> io::Result<Session>` | Exige stdin e stdout interativos e prepara uma sessão. |
| `Session::terminal(&mut self) -> &mut Terminal<CrosstermBackend<Stdout>>` | Entrega o terminal Ratatui mutável. |
| `Session::close(self) -> io::Result<()>` | Consome a sessão e retorna o erro de restauração, se houver. |
| `truecolor() -> bool` | Consulta os valores exatos de `COLORTERM`. |
| `normalize(crossterm::event::Event) -> Option<rats_input::Event>` | Traduz teclado, mouse, foco, colagem e redimensionamento. Descarta teclas fora do conjunto suportado. |
| `poll(Duration) -> io::Result<Option<rats_input::Event>>` | Aguarda e normaliza um evento. Retorna `None` no timeout ou para um evento sem mapeamento. |
| `run<A: View<M>, M>(Runtime<A, M>) -> io::Result<()>` | Dirige a aplicação Ratatui em uma sessão interativa. Entrega também `Event::Text` e atende pedidos de cópia, como descrito no [guia](../guide/host.md). |

A normalização reduz maiúsculas ASCII para minúsculas, mantém a caixa de Unicode fora de ASCII e converte BackTab em Shift+Tab. Mantém Shift, Control, Alt e Super, além de Press, Repeat e Release. Coordenadas de mouse seguem as fornecidas pelo Crossterm. A colagem conserva o conteúdo original da string.

(emulador)=
## Emulador

Exige a feature `emulator`. Os itens ficam em `rats_terminal::emulator` e podem mudar até as sessões existirem. `pty` e `process` só existem no Linux.

| Item | Contrato |
| --- | --- |
| `TerminalSize` | Colunas e linhas maiores que zero e, quando conhecida, a dimensão em pixels. |
| `TerminalError` | `Pty` ou `Process`, com o `io::Error` original em `source`, ou `ScreenTooLarge`. |
| `pty::Pty` | Abre o pseudoterminal, redimensiona e fecha. |
| `pty::PtyPeer` | Ponta do programa, consumida por `Process::spawn`. |
| `pty::PtyReader` | Saída do programa, por `std::io::Read`. Existe um por pseudoterminal. |
| `pty::PtyWriter` | Entrada do programa, por `std::io::Write`. Pode ser clonado. |
| `process::Process` | Inicia um `std::process::Command`, espera o fim e encerra. |
| `vt::Parser` | Recebe bytes e produz eventos, com o estado guardado entre as chamadas. |
| `vt::Event` | Texto, controle, ESC, CSI, OSC ou DCS, com dados emprestados. |
| `vt::Sequence`, `vt::Params` | Cabeçalho de uma sequência e seus parâmetros. |
| `vt::Discarded` | Contagem de sequências descartadas e de UTF-8 inválido. |
| `vt::interpret` | Aplica um evento a uma tela e acrescenta as respostas ao programa. |
| `grid::Screen` | Linhas, cursor, modos e mudança de tamanho. Só `vt::interpret` altera o conteúdo. |
| `grid::Row`, `grid::Cell`, `grid::CellWidth` | Linha, continuação, caractere, marcas de largura zero e largura. |
| `grid::Style`, `grid::Color`, `grid::Underline` | Cores e atributos pedidos pelo programa. |
| `grid::Cursor`, `grid::CursorShape` | Linha, coluna, visibilidade, forma e piscar. |
| `grid::Modes`, `grid::MouseTracking` | Modos que o programa ligou. |
| `input::encode` | Traduz um evento do rats-input nos bytes para o programa. |

[Rustdoc da biblioteca](../rustdoc/rats_terminal/index.html){.external}
