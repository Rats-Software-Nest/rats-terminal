# Histórico

## Não lançado

- Corrigido o Ctrl+C que não chegava aos programas quando a aplicação era aberta em segundo plano por um script ou com `nohup`. O programa não herda mais os sinais ignorados.
- A documentação de uma versão nova é publicada pela `develop`, a única branch que o ambiente do site aceita.

## 0.2.0

Primeira versão com o emulador. A API dele pode mudar entre versões 0.x.

- rats-runtime sobe de `6c6680f` para `d91f062` (etapa 2A e camada raster), a mesma revisão usada por rats-wgpu e rats-widgets, para o grafo dos consumidores ter uma só cópia do runtime. Camadas raster são ignoradas no terminal.
- Dependências rats (rats-input, rats-runtime) trocadas de `path = "../…"` por `git` com tag ou `rev` fixo, para o crate resolver como dependência Git. O CI deixa de clonar as irmãs lado a lado.
- Registrada a baseline 0-A da API do terminal hospedeiro e ampliados os testes de regressão de eventos, sessão, TrueColor e integração com o runtime.
- Incluída a validação da documentação da baseline com Sphinx, MyST e Rustdoc.
- Host extraído de `src/lib.rs` para o módulo público `host` (entrega 0-B), sem mudança de comportamento. Os itens existentes continuam na raiz do crate.
- Features `host` (padrão) e `emulator` (entrega 0-C). As dependências do host passam a ser opcionais. Quem já usa `default-features = false` precisa pedir `features = ["host"]`.
- Logs estruturados do host com `tracing` (entrega 0-D): abertura, encerramento, falhas de restauração e totais do ciclo, sem conteúdo do terminal. A aplicação escolhe o coletor e o destino.
- Documentação organizada em guia, arquitetura, referência e desenvolvimento, com publicação no GitHub Pages (entrega 0-E). A CI valida a versão mínima do Rust, vulnerabilidades conhecidas, licenças e origem das dependências.
- Consumidores rats-wgpu, rats-wak, rats-chatgpt e rats-music validados contra a nova estrutura (entrega 0-F), sem mudança necessária no uso de `run`.
- `run` entrega `Event::Text` depois de `Event::Key` para cada caractere digitado, com a caixa original, e copia para o clipboard por OSC 52. Aplicações que inserem texto a partir de `Event::Key` e também tratam `Event::Text` precisam escolher um dos dois.
- Primeira parte do emulador (marco 1), na feature `emulator` e só no Linux: `pty` abre pseudoterminais com leitura, escrita e redimensionamento, e `process` inicia, acompanha e encerra programas neles.
- Parser VT incremental no emulador (marco 2), em `emulator::vt`: separa texto UTF-8, controles e sequências ESC, CSI, OSC e DCS, com limites de memória.
- Grade e cursor no emulador (marco 3), em `emulator::grid`: células, cores, atributos, rolagem, edição, quebra de linha e caracteres largos. `vt::interpret` aplica os eventos do parser à tela.
- Emulação tradicional no emulador (marco 4): tela alternativa, modos privados, caracteres de desenho, forma do cursor e respostas às perguntas dos programas. `emulator::input::encode` traduz teclado, mouse, colagem e foco do rats-input. A feature `emulator` passa a depender do rats-input.
- Sessões no emulador (marco 5): `emulator::TerminalSession` roda um programa, mantém tela e histórico, avisa sobre mudanças e recebe a entrada, com ou sem pseudoterminal. A tela principal guarda um histórico limitado e redistribui o texto quando a largura muda, em vez de cortar as linhas.
- Núcleo híbrido no emulador (marco 7): com as marcas OSC 133 do shell, a sessão guarda cada comando concluído em um `Block`, com texto, saída, duração e código de saída, sem mudar a tela. `emulator::shell::ZshIntegration` faz o Zsh enviar as marcas sem alterar os arquivos do usuário. `TerminalConfig` ganhou `capture_blocks`, ligado por padrão.
- Corrigido o emulador ao receber `ESC c` com a visão no histórico, que causava pânico em builds de debug.
- Corrigida a mudança de largura no meio de uma quebra de linha do programa, que podia juntar ou sobrescrever linhas da saída.
- Histórico estruturado no emulador (marco 8): `TerminalSession` ganhou seleção por caractere, palavra e linha, cópia do texto sem as quebras da margem e busca na tela e no histórico. `Block` ganhou `text` e `find`. `emulator::BlockArchive` guarda comandos concluídos em disco, só se a aplicação pedir e com limite de tamanho e de idade.
- Texto ASCII é escrito na tela do emulador cerca de duas vezes mais rápido (marco 9).
- Conformidade do emulador medida com a bateria esctest, do xterm, e documentada com o que é atendido e o que falta (marco 9).
- Licença MIT ou Apache-2.0. A promoção para a `main` passa a criar a tag e a release.

## 0.1.0

Tela alternativa, modo raw, mouse, foco, colagem, redimensionamento, restauração na saída e durante unwinding. TrueColor pode ser indicado por `COLORTERM`. A reversão em abortos ou sinais fatais depende do processo e do terminal.
