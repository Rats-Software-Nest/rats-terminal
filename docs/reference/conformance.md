# Conformidade do emulador

O emulador anuncia `xterm-256color` e segue o xterm onde os terminais divergem. Ele não implementa o xterm inteiro. Esta página diz o que é atendido e o que falta. Sequências desconhecidas são lidas até o fim e ignoradas.

## O que é atendido

| Grupo | Sequências |
| --- | --- |
| Cursor | `CUU`, `CUD`, `CUF`, `CUB`, `CNL`, `CPL`, `CHA`, `CUP`, `HVP`, `HPA`, `HPR`, `VPA`, `VPR`, `DECSC`, `DECRC`, `SCOSC`, `SCORC`, `DECSCUSR` |
| Edição | `ED`, `EL`, `ECH`, `ICH`, `DCH`, `IL`, `DL`, `REP`, `IRM`, `DECALN` |
| Rolagem | `IND`, `RI`, `NEL`, `SU`, `SD`, `DECSTBM`, `ED 3` |
| Tabulação | `HT`, `CHT`, `CBT`, `HTS`, `TBC` |
| Aparência | `SGR` com 16 e 256 cores, TrueColor, cinco sublinhados e a cor deles |
| Caracteres | UTF-8, desenho do VT100 e britânico em G0 e G1 |
| Modos privados | 1, 5, 6, 7, 12, 25, 47, 1000, 1002, 1003, 1004, 1006, 1007, 1047, 1048, 1049 e 2004 |
| Respostas | `DA1`, `DA2`, `DSR`, `DECRQM`, `XTVERSION` e o tamanho em células |
| OSC | 0 e 2, título; 133, marcas de comandos |
| Reinício | `RIS` e `DECSTR` |

## O que falta

| Falta | Efeito |
| --- | --- |
| Perguntas e mudanças de cores (OSC 4, 10, 11, 12, 104) | Um programa não descobre se o fundo é claro ou escuro |
| Clipboard e links (OSC 52 e 8) | A cópia feita por um programa não chega ao sistema, e links aparecem como texto comum |
| `DECRQSS` e `XTGETTCAP` | Um programa não confirma recursos e usa o que `TERM` descreve |
| Atualização sincronizada (modo 2026) | Uma tela pode ser desenhada pela metade |
| Protocolo de teclado do kitty e imagens | Os programas usam as formas tradicionais |
| Margens laterais, retângulos e células protegidas do VT420 | Raros. O emulador se identifica como VT220, que não os tem |
| Voltar à linha anterior com backspace (modo 45) | Raro |
| Troca para 132 colunas e operações da janela | O tamanho e a janela cabem à aplicação |

Ler de volta o título, o clipboard ou o conteúdo da tela não é uma falta: é recusado por segurança, porque a resposta chegaria ao shell como se fosse digitada.

## Como é verificado

| Prova | Resultado |
| --- | --- |
| [esctest](https://github.com/ThomasDickey/esctest2), a bateria do xterm, no nível VT420 | 259 testes passam, 335 falham e 46 são pulados pela própria bateria |
| `alacritty_terminal` como comparação | Telas iguais em cada passo das gravações do vim, do less e do tmux e em entradas aleatórias |
| `vte` como comparação do parser | Eventos iguais nas mesmas gravações |
| bash, Zsh, vim, less, nano, htop e tmux em sessões | Passam |

As 335 falhas do esctest estão listadas por motivo em `tests/fixtures/conformance/esctest.txt`, e todas vêm das faltas acima ou de escolhas da [arquitetura](../architecture/emulator.md). Para ler a tela, a bateria usa um pedido que só o teste responde. A CI do Linux a roda e reprova se um teste passar a falhar ou se uma falta deixar de existir sem sair da lista.
