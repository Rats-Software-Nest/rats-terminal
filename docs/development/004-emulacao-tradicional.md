# Marco 4 — Emulação tradicional

Executado em 26/12/2026. Critério do roteiro: tela alternativa, modos privados, respostas e codificação de entrada, com conformidade básica. O marco não exige um produto com interface própria.

## O que foi feito

- Tela alternativa (modos 47, 1047, 1048 e 1049), com cursor salvo próprio em cada tela.
- Modos: setas de aplicação, vídeo reverso, mouse, foco, colagem delimitada, roda como setas e nova linha.
- Caracteres de desenho do VT100, forma e piscar do cursor e reinício suave.
- Respostas sobre posição, estado, modos, tamanho, identificação e versão.
- `emulator::input::encode`, para teclado, mouse, colagem e foco, com os tipos do rats-input (DEP04 a DEP06).

`vt::interpret` ganhou um terceiro parâmetro, que recebe as respostas.

## Escolhas desta entrega

As decisões aprovadas não detalham estes pontos:

- O terminal se identifica como VT220 com cores, com o nome `rats-terminal` na pergunta de versão.
- Nenhuma resposta devolve texto enviado pelo programa. Isso inclui o título da janela, que o xterm também omite por padrão.
- Uma colagem perde os caracteres de controle, exceto tabulação e quebras de linha.
- Em `Event::Text`, caracteres de controle são ignorados, porque Enter e Tab já chegam como teclas.
- Combinações com Super nunca vão para o programa.

## Validação

- vim, less, nano, htop e tmux rodam no pseudoterminal com `TERM=xterm-256color`, comandados pela codificação de entrada. São testes que exigem os programas instalados e não rodam na CI.
- A CI roda três cenários com `/bin/sh`: leitura de uma resposta, texto digitado e colado, e volta da tela alternativa.
- No vttest 2.7, foram conferidos à mão os testes de cursor, recursos de tela, conjuntos de caracteres do VT100, inserção e remoção do VT102 e os relatórios de estado e identificação. O resultado foi o esperado, exceto nas telas de 132 colunas, que o emulador ignora. Os testes de VT52, linhas de tamanho duplo e teclado não foram feitos.
- A comparação com o Alacritty passou a incluir a tela alternativa e os caracteres de desenho.
- O fuzzing local da tela fez 195 mil execuções em um minuto, sem falhas.
- A cobertura de linhas é de 100% em `grid` e `input`, e de 99% no interpretador.

Isso não é uma declaração de conformidade completa com o VT220 nem com o xterm.

## Limitações

- Títulos, diretório atual, links e perguntas sobre as cores do tema são ignorados.
- Não há VT52, linhas de tamanho duplo, 132 colunas nem conjuntos nacionais além do britânico.
- O teclado numérico não tem modo próprio, porque o rats-input não distingue suas teclas. O protocolo de teclado do Kitty tem prioridade posterior.
- Cada parte ainda é ligada à mão pela aplicação. As sessões do marco 5 vão reunir pseudoterminal, parser, tela e respostas.
