# Marco 7 — Núcleo híbrido

Executado em 27/12/2026. Critério do roteiro: OSC 133, Zsh e blocos com metadados, sem comprometer a grade nem a tela alternativa.

O marco 6, a aplicação de referência, fica no repositório [rats-term](https://github.com/Rats-Software-Nest/rats-term).

## O que foi feito

- Marcas OSC 133 (D09) e blocos com comando, saída, estilos, duração e código de saída (D08).
- Integração com o Zsh (D06), sem mudar os arquivos do usuário.
- Captura que a aplicação pode desligar, com limites de quantidade e de memória.
- `TerminalSnapshot::live_start`, para uma aplicação desenhar blocos e grade juntos.
- Correção de um pânico em builds de debug, com `ESC c` enquanto a visão está no histórico.
- Correção de uma mudança de largura entre o CR e o LF de uma linha, que juntava essa linha à seguinte. O teste com o Zsh a encontrou.

O funcionamento está na [arquitetura](../architecture/emulator.md), e o uso, no [guia](../guide/emulator.md).

## Escolhas desta entrega

- Um bloco é uma cópia feita no fim do comando, e não uma referência à grade.
- O texto do comando só vem do shell. Sem `cmdline_url`, o bloco não tem comando.
- `clear` apaga também os blocos, porque o usuário pediu para apagar o que estava na tela e no histórico.
- Um comando com espaço no começo não é informado quando `HIST_IGNORE_SPACE` está ligado.
- A biblioteca grava os arquivos do Zsh, mas o lugar é da aplicação.

Busca, seleção, extração e gravação em disco são do marco 8.

## Validação

- Um Zsh de verdade roda na CI do Linux, com comandos de várias linhas, saída sem quebra final, `clear`, programas de tela cheia, mudança de tamanho durante a saída e configuração do usuário.
- Testes com entradas aleatórias conferem que mudar o tamanho não altera a saída guardada e que nenhuma ordem de marcas quebra a sessão.
- O fuzzing ganhou o alvo `session`. Ele e os testes aleatórios acharam duas falhas, corrigidas: um prompt que saía da tela ao diminuir a altura e um caractere largo cortado no começo da saída. Depois disso, fez 64 mil execuções em 46 segundos, sem falhas.
- Os testes do host e dos marcos anteriores passam sem alteração.
