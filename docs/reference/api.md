# API pública

Cada item abaixo está na raiz do crate e no módulo `host`. As assinaturas são as da baseline 0-A. Eles exigem a feature `host`, ativa por padrão. O módulo `emulator` ainda não tem API pública.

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

[Rustdoc da biblioteca](../rustdoc/rats_terminal/index.html){.external}
