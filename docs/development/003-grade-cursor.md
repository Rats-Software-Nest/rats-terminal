# Marco 3 — Grade e cursor

Executado em 26/12/2026. Critério do roteiro: células, estilos, cursor, rolagem, edição, quebra de linha e Unicode testados por snapshots.

## O que foi feito

- `emulator::grid`, com tela, linhas, células, estilos e cursor em módulos separados (SEP11).
- `vt::interpret`, que aplica os eventos do parser à tela (SEP08).
- Cursor: movimento, tabulações, salvar e restaurar, modo de origem e visibilidade.
- Edição: limpar, inserir e remover caracteres e linhas, região de rolagem, modo de inserção e repetição.
- Estilos: 16 cores, 256 cores, TrueColor, cinco formas de sublinhado com cor própria e os demais atributos comuns.
- Dependência nova no núcleo: `unicode-width`, prevista nas decisões. `alacritty_terminal` entra só nos testes (D03.1).

## Escolhas desta entrega

As decisões aprovadas não detalham estes pontos:

- Onde os terminais divergem, a referência é o xterm. As regras estão na [arquitetura](../architecture/emulator.md).
- A largura é calculada por caractere, e não por grafema, para concordar com o que vim, shells e tmux calculam. Por isso `unicode-segmentation` não entrou.
- A mudança de tamanho corta as linhas. Redistribuir o texto depende do histórico, que chega no marco 5.
- A tela tem limite de um milhão de células. Um monitor 4K com letras de 4 por 8 pixels usa cerca de 260 mil.

## Validação

- As telas do vim, do less e do tmux são iguais às do Alacritty ao longo de toda a saída gravada.
- Sequências de operações geradas dão a mesma tela que o Alacritty. Foram 60 mil casos em cada uma das quatro propriedades na validação local, e são 2 mil em cada execução dos testes.
- Entradas arbitrárias nunca deixam o cursor fora da tela nem um caractere largo pela metade, inclusive com mudanças de tamanho. O fuzzing local da tela fez 156 mil execuções em um minuto, sem falhas.
- A cobertura de linhas é de 100% em `grid` e de 99% no interpretador.

A comparação evita os pontos em que o Alacritty se comporta de outro modo, e cada um está comentado em `tests/emulator_grid.rs`. Dois parecem defeitos dele: limpar acima da segunda linha não limpa a primeira, e remover mais caracteres do que restam apaga também antes do cursor.

## Linha de base de desempenho

Parser e tela de 200 colunas por 50 linhas, em uma máquina virtual de 4 núcleos com Rust 1.97. Serve para comparar no mesmo ambiente, não como garantia.

| Entrada | Vazão |
| --- | --- |
| Texto ASCII | 53 MiB/s |
| Texto Unicode | 43 MiB/s |
| Texto muito colorido | 72 MiB/s |
| Tela do vim | 40 MiB/s |

Nada foi otimizado ainda. A escrita é feita caractere por caractere, e cada linha rolada é apagada inteira.

## Limitações

- Tela alternativa, conjuntos de caracteres de desenho, formas do cursor, títulos, links e respostas ao programa são ignorados. Eles chegam no marco 4 ou depois.
- As linhas que saem pelo alto são perdidas até existir histórico.
