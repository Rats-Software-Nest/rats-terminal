# Marco 8 — Histórico estruturado

Executado em 27/12/2026. Critério do roteiro: busca, seleção, extração, linhas lógicas e blocos, com limites de memória e persistência só quando pedida.

## O que foi feito

- Seleção por caractere, palavra e linha, que acompanha a rolagem e a mudança de tamanho.
- Extração do texto selecionado e da saída dos blocos, por linhas lógicas.
- Busca literal na tela, no histórico e nos blocos, com ou sem diferença de maiúsculas.
- `BlockArchive`, que guarda comandos concluídos em disco com limite de tamanho e de idade (D15).

O funcionamento está na [arquitetura](../architecture/emulator.md), e o uso, no [guia](../guide/emulator.md).

## Escolhas desta entrega

- A seleção vale para o lugar do texto. Se o programa escrever por cima, ela mostra e copia o texto novo.
- O `:` separa palavras, então um clique duplo em `src/main.rs:12` pega só o caminho.
- Não há expressões regulares nem seleção retangular.
- A busca devolve até 10 mil trechos, os mais recentes.
- O arquivo não tem criptografia, e a aplicação decide quais blocos gravar.

## Validação

- Testes aleatórios conferem que o texto extraído e a busca não dependem da largura, que nenhuma ordem de operações deixa a seleção inválida e que qualquer saída volta igual do disco, com os estilos.
- O fuzzing de sessões passou a selecionar, copiar e procurar. Fez 63 mil execuções em 61 segundos, sem falhas.
- Com 10 mil linhas de 96 caracteres, uma busca leva de 5 a 7 ms e copiar tudo leva 1,5 ms nesta máquina.
- Os testes com Zsh e com os programas interativos passam sem alteração.
