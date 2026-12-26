# Marco 2 — Parser VT

Executado em 26/12/2026. Critério do roteiro: máquina de estados incremental para UTF-8, ESC, CSI, OSC e DCS, com fixtures e fuzzing sem pânico para entradas arbitrárias dentro dos limites.

## O que foi feito

- `emulator::vt`, com parser próprio (D03) separado da interpretação (SEP08) e independente do PTY.
- Limites para OSC, parâmetros e bytes intermediários, com contagem do que foi descartado. Os valores estão na [arquitetura](../architecture/emulator.md).
- Testes de propriedades com Proptest (CI13), snapshots com Insta (CI14), fuzzing com cargo-fuzz (CI15 e CI21) e benchmark com Criterion (CI16). Todos são dependências só de desenvolvimento.
- Comparação com o crate `vte`, permitida apenas em testes (D03.1).

## Escolhas desta entrega

As decisões aprovadas não detalham estes pontos:

- Controles C1 codificados em UTF-8 não iniciam sequências. O xterm os aceita, mas isso permite que texto comum carregue comandos.
- Uma string OSC ou DCS interrompida por outra sequência não é entregue como completa. O `vte` a entrega.
- Sequências acima de um limite são descartadas inteiras, em vez de truncadas, para não executar um comando diferente do enviado.

## Validação

- O resultado é o mesmo qualquer que seja a divisão da entrada. Isso é verificado em cada posição das fixtures, em entradas geradas e no fuzzing.
- As saídas do vim, do less e do tmux e as sequências bem formadas geradas produzem os mesmos eventos que o `vte`.
- O fuzzing local somou cerca de 450 mil execuções em 100 segundos, sem falhas.
- A cobertura de linhas é de 98% em `parser.rs` e 96% em `sequence.rs`. A meta é 95% (CI18).

## Linha de base de desempenho

Medida em uma máquina virtual de 4 núcleos com Rust 1.97, só com o parser e sem interpretação. Serve para comparar no mesmo ambiente, não como garantia.

| Entrada | Vazão |
| --- | --- |
| Texto ASCII | 750 MiB/s |
| Texto Unicode | 525 MiB/s |
| Texto muito colorido | 225 MiB/s |
| Tela do vim | 270 MiB/s |

## Limitações

- O parser não interpreta nada: cores, cursor e tela chegam com o marco 3.
- APC, usado pelo protocolo gráfico do Kitty, é ignorado. Ele tem prioridade posterior no roteiro.
- Não há workflow de benchmarks. A comparação automática (CI22) precisa de um ambiente estável.
