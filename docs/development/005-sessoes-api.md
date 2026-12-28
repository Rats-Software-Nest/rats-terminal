# Marco 5 — Sessões e API

Executado em 26/12/2026. Critério do roteiro: snapshots e eventos consistentes, histórico limitado, alimentação direta e sessões isoladas, com regressão do host.

## O que foi feito

- `TerminalSession` (SEP05), com programa em um pseudoterminal ou sem ele (SEP07). Várias podem existir ao mesmo tempo (SEP06).
- `TerminalSnapshot` (SEP13), `TerminalEvent` (SEP14) e `TerminalConfig` (SEP16).
- Histórico matricial limitado em linhas e em células, com visão que não sai do lugar quando chega saída nova.
- Redistribuição do texto ao mudar a largura, na tela principal e no histórico.
- Título da janela e aviso sonoro, que antes eram ignorados.
- Logs do ciclo da sessão, com um span que associa a ela os eventos das outras partes (LOG10 a LOG13).

`Screen::with_history` liga o histórico para quem usa a tela sozinha. `Screen::new` continua sem ele. `Screen::resize` passou a redistribuir o texto, em vez de cortá-lo.

## Escolhas desta entrega

As decisões aprovadas deixavam estes pontos em aberto. O funcionamento está na [arquitetura](../architecture/emulator.md).

- A saída é aplicada pela própria thread de leitura, sem canal. A contenção vem do kernel, e nenhum byte é descartado.
- Os eventos avisam que algo mudou, e o estado vem do snapshot. Por isso não há fila de eventos.
- A posição da visão pertence à sessão. Duas janelas sobre a mesma sessão veem o mesmo trecho.
- Uma sessão sem programa usa o mesmo caminho das demais. O `Transport` separa os dois lados, então não é possível misturar bytes na saída de um programa.
- O histórico padrão tem 10 mil linhas.
- Linhas só voltam do histórico quando a tela estava cheia, para que um `clear` não seja desfeito ao aumentar a janela.
- `TerminalCapabilities`, candidato no desenho da API, não foi criado. Ainda não há o que ele informaria (MOD19).

## Validação

- Isolamento, ordem entre entrada e respostas, limites, fim da sessão, encerramento de programas que recusam `SIGHUP` e processos em segundo plano são testados com programas reais.
- `seq 1 300000` chega inteiro enquanto a aplicação pede snapshots sem parar, e as dez mil linhas do histórico são conferidas.
- 2000 textos aleatórios, com caracteres largos, mantêm o texto e o cursor depois de várias mudanças de tamanho.
- bash, vim, less, nano, htop e tmux rodam em sessões. O bash também muda de tamanho e volta à tela original.
- O fuzzing local da tela, agora com histórico e redistribuição, fez 118 mil execuções em um minuto, sem falhas.
- Os testes do host passam sem alteração.

| Medida, com tela de 200 por 50 | Resultado nesta máquina |
| --- | --- |
| Texto comum, com e sem histórico | 48 e 55 MiB/s |
| Snapshot | 20 µs |
| Nova largura com 10 mil linhas de histórico | 6 ms |

A vazão não caiu com o histórico, porque limpar e guardar linhas deixou de percorrer a parte vazia delas. Na gravação do vim, ela foi de 14 para 23 MiB/s.

## Limitações

- Links, diretório atual, clipboard pedido pelo programa e perguntas sobre as cores do tema continuam ignorados. A pilha de títulos (`CSI 22 t` e `CSI 23 t`) também.
- Seleção, busca e leitura do histórico inteiro ficam para o marco 8. Hoje a aplicação lê o que está na visão.
- O snapshot não informa quais linhas mudaram. A necessidade será medida com a aplicação de referência, no marco 6.
- Não há saída sincronizada (modo 2026), então um quadro pode ser copiado pela metade.
- O emulador roda programas só no Linux (SEP18).
