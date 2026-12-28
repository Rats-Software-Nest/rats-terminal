# Arquitetura do emulador

A feature `emulator` compila o módulo `emulator`, desligado por padrão. Uma sessão reúne as partes dele: pseudoterminal e programa, só no Linux, parser, tela com histórico e tradução da entrada.

## Fronteiras em vigor

- O emulador não usa o módulo `host`, e o host não usa o emulador. A CI compila cada um sozinho, então uma referência cruzada quebra a compilação.
- O emulador não depende de Ratatui, Crossterm, rats-runtime, rats-config, rats-logging nem rats-wgpu. Motores de emulação prontos também ficam fora do núcleo (D03) e só podem entrar como dependências de testes (D03.1).
- A apresentação cabe à aplicação consumidora.

`.github/scripts/check-features.sh` verifica essas regras.

## PTY e processos

| Arquivo | Responsabilidade |
| --- | --- |
| `config.rs` | `TerminalSize` e `TerminalConfig` |
| `error.rs` | `TerminalError`, com a causa original |
| `pty/mod.rs` | Contrato público do pseudoterminal, leitor e escritor |
| `pty/linux.rs` | Chamadas de sistema, por rustix |
| `process/mod.rs` | Início, acompanhamento e encerramento do programa |
| `diagnostics.rs` | Targets dos [logs](../reference/logs.md) |

O pseudoterminal não conhece o programa, e o programa recebe só a ponta que lhe cabe (SEP09). Com isso, uma sessão também pode ser alimentada com bytes sem PTY.

Leitura e escrita bloqueiam a thread de quem chama, sem criar threads internas. O descritor é não bloqueante por baixo, e cada espera observa também um eventfd. `Pty::close` sinaliza esse eventfd, o que interrompe as duas operações mesmo que um processo em segundo plano mantenha o terminal aberto. As threads são das [sessões](sessoes).

O programa lidera uma sessão própria, com o pseudoterminal como terminal de controle. Isso exige código entre `fork` e `exec`, o único trecho `unsafe` do emulador, só com chamadas de sistema. Ele também devolve os sinais à ação padrão, porque um sinal ignorado por quem abriu o terminal seria herdado, e o Ctrl+C não funcionaria. O fim do programa é observado por um pidfd sem recolhê-lo, então os sinais nunca atingem um PID reaproveitado.

## Parser

| Arquivo | Responsabilidade |
| --- | --- |
| `vt/parser.rs` | Máquina de estados, UTF-8, limites e contagem do que foi descartado |
| `vt/sequence.rs` | Eventos, cabeçalho das sequências e parâmetros |

O parser segue o [diagrama de Paul Williams](https://vt100.net/emu/dec_ansi_parser), com entrada em UTF-8. Ele reconhece a forma das sequências e não o significado, que cabe ao interpretador (SEP08). Os eventos emprestam os dados da entrada, então texto e DCS não são copiados. Ele não usa o PTY e compila em qualquer sistema.

Regras que a gramática deixa em aberto:

- Os controles C1 só existem codificados em UTF-8 e chegam como `Control`. Eles nunca iniciam uma sequência, para que texto comum não vire comando.
- OSC termina com BEL ou ST. DCS, só com ST. Uma string interrompida por outra sequência é descartada, e DCS avisa com `complete: false`.
- SOS, PM e APC são lidos até o fim, sem evento.
- Um caractere fora de ASCII no meio de um cabeçalho encerra a sequência e é lido como texto.

| Limite | Valor | Ao passar |
| --- | --- | --- |
| Dados de OSC | 64 KiB (`OSC_LIMIT`) | A sequência inteira é descartada |
| Parâmetros e subparâmetros | 64 valores (`Params::LIMIT`) | A sequência inteira é descartada |
| Bytes intermediários | 2 | A sequência inteira é descartada |
| Valor de um parâmetro | 65535 | O valor fica no máximo |

Os dados de DCS são entregues em partes, sem acumular, e quem os consome define o limite.

## Tela

| Arquivo | Responsabilidade |
| --- | --- |
| `vt/interpreter.rs` | Significado de cada sequência, inclusive cores e atributos, e respostas |
| `grid/screen.rs` | Linhas, região de rolagem, tabulações, modos e operações |
| `grid/row.rs` | Edição de uma linha, com os pares de caracteres largos inteiros |
| `grid/cell.rs`, `grid/style.rs`, `grid/cursor.rs` | Conteúdo, aparência e posição |
| `grid/scrollback.rs` | Linhas que saíram da tela principal, com limites |
| `grid/reflow.rs` | Redistribuição do texto quando a largura muda |
| `grid/selection.rs`, `grid/search.rs` | [Seleção, extração e busca](selecao) |
| `grid/modes.rs`, `grid/charset.rs` | Modos vistos pela aplicação e caracteres de desenho |

A dependência tem um só sentido: o interpretador conhece a tela, e a tela não conhece sequências (SEP20). As operações são internas, então a aplicação só lê a tela.

Regras seguidas onde os terminais variam. A referência é o xterm:

- Escrever na última coluna deixa a quebra pendente. Ela só acontece com o próximo caractere, e movimentos, limpezas e edições a desfazem.
- Células apagadas mantêm só a cor de fundo atual.
- Os movimentos verticais param na margem da região quando partem de dentro dela.
- Inserir e remover linhas leva o cursor à primeira coluna.
- A largura vale por caractere, pelo Unicode, como os programas a calculam. Um emoji formado por vários, unidos por U+200D, ocupa a soma das partes.
- Alterar metade de um caractere largo apaga a outra.
- A tela alternativa começa sempre vazia e é descartada na volta. O xterm a preserva nos modos 47 e 1047.
- Voltar com o modo 1049 sem ter entrado não move o cursor.
- A mudança para 132 colunas é ignorada, como no xterm sem configuração. O tamanho cabe à aplicação.
- Os controles C1, que o parser entrega como `Control`, são ignorados.

| Limite | Valor | Ao passar |
| --- | --- | --- |
| Células da tela | 1.000.000 (`Screen::CELL_LIMIT`) | `new` e `resize` falham, e a tela não muda |
| Células do histórico | 2.000.000 (`Screen::HISTORY_CELL_LIMIT`) | As linhas mais antigas saem, como ao passar do limite de linhas |
| Marcas de largura zero por célula | 16 | As seguintes são ignoradas |
| Repetições por sequência `REP` | Uma tela | O resto é ignorado |

### Histórico e mudança de tamanho

O histórico é matricial, então fica junto da grade. O documental, com [blocos](blocos), é outro (SEP12). Só a tela principal alimenta o histórico, e só quando a região de rolagem começa no alto da tela, como no xterm. Os espaços sem estilo no fim das linhas não são guardados. Os programas podem limpá-lo com `CSI 3 J` e `ESC c`.

Ao mudar a largura, as linhas que são continuação umas das outras são juntadas e divididas de novo, na tela principal e no histórico. O cursor continua no mesmo caractere. O xterm não redistribui o texto, então aqui as regras são nossas:

- O que não cabe na altura vai para o histórico. Só há perda abaixo do cursor, quando ele está alto demais para que tudo caiba.
- Linhas voltam do histórico só se a tela estava cheia. Depois de um `clear`, aumentar a janela não traz de volta o que foi limpo.
- Espaços coloridos até a margem são cortados, em vez de criar linhas novas.
- A tela alternativa é cortada, porque os programas a redesenham.

### Respostas

O programa pode perguntar a posição do cursor, o estado de um modo, o tamanho em células, a identificação e a versão. As respostas só levam números e o nome da biblioteca. Título, clipboard e qualquer texto que o programa tenha enviado nunca voltam, porque chegariam ao shell como se fossem digitados.

A identificação é a de um VT220 com cores (`CSI ? 62 ; 22 c`). As perguntas sobre as cores do tema ficam sem resposta: só a aplicação as conhece.

## Entrada

| Arquivo | Responsabilidade |
| --- | --- |
| `input/mod.rs` | Escolha do que é para o programa |
| `input/keyboard.rs` | Teclas e modificadores, no formato do xterm |
| `input/mouse.rs` | Formatos original e SGR, e roda como setas |
| `input/paste.rs` | Colagem, com ou sem delimitadores |

A codificação é separada da interpretação da saída (SEP10) e usa os tipos do rats-input (DEP04). Os dois lados se encontram só em `Modes`. O texto digitado é separado dos atalhos (DEP05).

A roda vira setas, três por passo, quando a tela alternativa está em uso e o programa não pediu o mouse. O modo 1007 desliga isso.

(sessoes)=
## Sessões

| Arquivo | Responsabilidade |
| --- | --- |
| `session/mod.rs` | `TerminalSession`, transporte e eventos |
| `session/model.rs` | Parser, tela, título e visão, alterados sob uma só trava |
| `session/snapshot.rs` | Cópia para desenhar |
| `session/program.rs` | Pseudoterminal, programa e as três threads, só no Linux |
| `session/signals.rs`, `session/queue.rs` | Avisos pendentes e bytes a caminho do programa |
| `session/lock.rs` | Trava justa |
| `event.rs` | `TerminalEvent` |

Uma sessão com programa usa três threads (D07). A de leitura aplica a saída direto ao modelo, em trechos de 4 KiB, sem fila intermediária. Se ela não acompanha, o buffer do kernel enche e o programa espera, então nenhum byte é descartado. A de escrita leva a entrada e as respostas ao programa, que pode demorar a ler. A terceira espera o fim do programa. Sem programa, a aplicação faz o papel das duas primeiras pelo `Transport`, com o mesmo código.

As garantias são estas:

- **Consistência.** Snapshot, mudança de tamanho e saída disputam uma trava só. O programa é avisado do novo tamanho sob ela, então o que ele desenhar em resposta encontra a tela já alterada.
- **Interface livre.** A trava é justa: quem espera é atendido depois do trecho em andamento, mesmo com saída contínua. Só `terminate` e o descarte esperam pelo programa.
- **Eventos sem fila.** Cada tipo de aviso ocupa um lugar. Uma aplicação lenta recebe um `Changed` em vez de mil, e o título mais recente.
- **Fim ordenado.** `Exited` vem depois da saída do programa. Se outro processo mantém o terminal aberto, ele é avisado após no máximo 250 ms, e a sessão continua a receber a saída desse processo.
- **Encerramento.** O descarte encerra o programa, fecha o pseudoterminal e espera as três threads, mesmo que um processo em segundo plano continue vivo.

| Limite | Valor | Ao passar |
| --- | --- | --- |
| Entrada pendente | 1 MiB (`TerminalSession::INPUT_LIMIT`) | `write` e `send` falham com `InputFull`, sem enviar uma parte |
| Respostas pendentes | 64 KiB | As novas são descartadas, com um aviso no log |
| Título | 1024 caracteres | O resto é cortado |
| Histórico | 10 mil linhas (`TerminalConfig::history_lines`) | As mais antigas saem |

A entrada é aceita enquanto a fila está abaixo do limite, então uma colagem maior que ele cabe inteira em uma fila vazia. As respostas têm um limite menor para que um programa que só pergunta não impeça o usuário de digitar.

(blocos)=
## Blocos

| Arquivo | Responsabilidade |
| --- | --- |
| `block.rs` | `Block`, `RunningCommand` e a lista da sessão, com os limites |
| `session/marks.rs` | Leitura das marcas OSC 133 |
| `grid/anchor.rs` | Pontos do texto que a tela acompanha |
| `shell/zsh.rs`, `shell/*.zsh` | Integração com o Zsh |

Há um só motor (D08). A grade não sabe o que é um bloco: ela só acompanha dois pontos, o começo do prompt e o da saída, enquanto o texto rola e é redistribuído. Quando o comando termina, a sessão copia o que está entre o ponto e o cursor. A cópia não depende mais da grade, então limpar, rolar ou mudar o tamanho da janela não a altera.

| Marca | Efeito |
| --- | --- |
| `A` | Começo do prompt. Encerra, sem código de saída, um comando que ainda estivesse aberto |
| `C` | Começo da saída. Aceita o comando em `cmdline_url`, a extensão do kitty |
| `D` | Fim do comando, com o código de saída. Sem comando aberto, é ignorada |

As outras marcas, e o `A` de uma linha de continuação (`k=s`), não têm efeito. O texto do comando nunca é lido da grade, onde ele se mistura com o prompt, sugestões e o que o usuário apagou.

- As marcas são ignoradas enquanto a tela alternativa está em uso. O que apareceu nela não entra na saída do bloco.
- `CSI 3 J` e `ESC c` apagam os blocos, como apagam o histórico. O `clear` faz isso, e o Ctrl+L não.
- Se o começo da saída já saiu do histórico, o bloco guarda o resto e avisa em `is_truncated`.

| Limite | Valor | Ao passar |
| --- | --- | --- |
| Blocos por sessão | 1000 (`Block::COUNT_LIMIT`) | Os mais antigos saem |
| Células em todos os blocos | 2.000.000 (`Block::CELL_LIMIT`) | Os mais antigos saem, menos o último |
| Texto do comando | 8192 caracteres | O resto é cortado |

A integração usa `ZDOTDIR`. O `.zshenv` dela devolve o valor original, carrega o do usuário e registra as funções `precmd` e `preexec`. A marca `D` vai em `PROMPT_EOL_MARK`, porque o Zsh escreve o sinal de linha incompleta antes de chamar `precmd`, e ele pareceria parte da saída.

(selecao)=
## Seleção e busca

As duas trabalham sobre as células e não conhecem quem desenha (SEP15). Uma posição usa o número da linha desde o começo da sessão, então ela continua certa enquanto a tela rola, mesmo que a saída chegue entre o desenho e o clique.

A sessão guarda só o ponto em que a seleção começou e o ponto até onde ela foi. A tela os acompanha como acompanha o começo de um bloco, inclusive na redistribuição do texto. Palavras e linhas inteiras são calculadas a cada consulta, sobre o texto atual. A seleção é desfeita quando a tela é limpa ou trocada pela alternativa, e não quando o programa escreve sobre ela.

A busca é literal, percorre linhas lógicas e compara caractere a caractere, sem normalizar o Unicode: um "é" composto não encontra um "e" com acento separado. Expressões regulares ficaram de fora, porque exigiriam uma dependência ou limites próprios para que um padrão não travasse a sessão.

(arquivo)=
## Blocos em disco

`archive.rs` só é usado se a aplicação criar um `BlockArchive`, com uma `Retention` que não tem valor padrão (D15). Nada na sessão o conhece.

O arquivo é uma saída de terminal. Cada registro tem um OSC com começo, duração, código de saída, avisos e comando, depois a saída com SGR e, por fim, outro OSC. O texto das células não tem caracteres de controle, então não pode imitar um cabeçalho. A leitura usa o parser e a tela da sessão, com os mesmos limites. O formato tem um número de versão, e registros de outra versão são ignorados.

- Um registro só vale com o marcador de fim. Uma gravação interrompida perde só o próprio registro.
- Gravar acrescenta ao fim. Ao passar do tamanho, o arquivo é reescrito com os registros mais recentes, até 75% do limite, e trocado de uma vez.
- Registros expirados nunca são devolvidos. Eles saem do disco na abertura ou na gravação seguinte.
- Um arquivo `.lock` organiza o acesso entre processos.
- No Unix, os arquivos têm permissão `0600`. Não há criptografia.

Falhas voltam à aplicação como `io::Error` e não geram logs. O histórico de comandos para sugestões e pesquisa entre aplicações é do rats-history. Este arquivo guarda as saídas, com estilos, para mostrá-las de novo.

## Crescimento

Os submódulos previstos entram junto com o marco que os implementa, sem arquivos vazios antecipados (MOD05). A API pública é definida nos mesmos marcos (MOD19).
