# Arquitetura do emulador

A feature `emulator` compila o módulo `emulator`, desligado por padrão. Hoje ele abre pseudoterminais e controla programas dentro deles, só no Linux, separa em eventos os bytes que eles escrevem, aplica esses eventos a uma tela e traduz a entrada do usuário. Histórico e sessões ainda não existem no código.

## Fronteiras em vigor

- O emulador não usa o módulo `host`, e o host não usa o emulador. A CI compila cada um sozinho, então uma referência cruzada quebra a compilação.
- O emulador não depende de Ratatui, Crossterm, rats-runtime, rats-config, rats-logging nem rats-wgpu. Motores de emulação prontos também ficam fora do núcleo (D03) e só podem entrar como dependências de testes (D03.1).
- A apresentação cabe à aplicação consumidora.

`.github/scripts/check-features.sh` verifica essas regras.

## PTY e processos

| Arquivo | Responsabilidade |
| --- | --- |
| `config.rs` | `TerminalSize` |
| `error.rs` | `TerminalError`, com a causa original |
| `pty/mod.rs` | Contrato público do pseudoterminal, leitor e escritor |
| `pty/linux.rs` | Chamadas de sistema, por rustix |
| `process/mod.rs` | Início, acompanhamento e encerramento do programa |
| `diagnostics.rs` | Targets dos [logs](../reference/logs.md) |

O pseudoterminal não conhece o programa, e o programa recebe só a ponta que lhe cabe (SEP09). Com isso, uma sessão futura pode ser alimentada com bytes sem PTY.

Leitura e escrita bloqueiam a thread de quem chama, sem criar threads internas. O descritor é não bloqueante por baixo, e cada espera observa também um eventfd. `Pty::close` sinaliza esse eventfd, o que interrompe as duas operações mesmo que um processo em segundo plano mantenha o terminal aberto. Filas e canais entre threads ficam para as sessões.

O programa lidera uma sessão própria, com o pseudoterminal como terminal de controle. Isso exige código entre `fork` e `exec`, o único trecho `unsafe` do emulador, com duas chamadas de sistema. O fim do programa é observado por um pidfd sem recolhê-lo, então os sinais nunca atingem um PID reaproveitado.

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
| Marcas de largura zero por célula | 16 | As seguintes são ignoradas |
| Repetições por sequência `REP` | Uma tela | O resto é ignorado |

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

## Crescimento

Os submódulos previstos entram junto com o marco que os implementa, sem arquivos vazios antecipados (MOD05). A API pública é definida nos mesmos marcos (MOD19).
