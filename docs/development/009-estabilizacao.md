# Marco 9 — Estabilização

Executado em 28/12/2026. Critério do roteiro: conformidade, fuzzing, benchmarks, documentação, regressão e release.

## O que foi feito

- Conformidade medida com a bateria esctest, do xterm, e documentada em [Conformidade](../reference/conformance.md). A CI passa a rodá-la.
- Texto ASCII escrito na tela por trechos, e não por caractere.
- Fuzzing também da leitura dos blocos em disco.
- Workflows de benchmarks e de release.
- Licença MIT ou Apache-2.0 e versão 0.2.0.

## Escolhas desta entrega

- As 335 falhas do esctest foram lidas e agrupadas por motivo. Nenhuma é um erro no que o emulador diz atender: vêm de recursos ausentes ou de escolhas anteriores, então nada foi implementado só para a contagem subir.
- A versão é 0.2.0, e não 1.0. O emulador só tem um consumidor, e a API ainda pode mudar.
- A promoção da `develop` para a `main` publica a versão, como nas outras bibliotecas. Uma promoção sem versão nova não publica nada.
- Os benchmarks da CI não reprovam, porque as máquinas variam. As metas numéricas esperam alguns registros.

## Desempenho

Referência em uma máquina virtual x86-64 com 4 núcleos, Linux e Rust 1.97, com uma tela de 200 por 50 e histórico de 10 mil linhas:

| Medida | Antes | Depois |
| --- | --- | --- |
| Linhas ASCII | 52 MiB/s | 99 MiB/s |
| Unicode misto | 62 MiB/s | 94 MiB/s |
| Muitas cores | 118 MiB/s | 129 MiB/s |
| Gravação do vim | 31 MiB/s | 32 MiB/s |
| Snapshot | 20 µs | Igual |
| Mudança de largura, ida e volta | 8 ms | Igual |
| Busca no histórico inteiro | 4 a 5 ms | Igual |

Cada célula ocupa 48 bytes. O histórico tem no máximo 2 milhões de células, cerca de 92 MiB, e os blocos têm o mesmo limite. Uma linha guarda só as células usadas.

## Validação

- Fuzzing por 20 minutos em cada alvo, sem falhas: 1,39 milhão de execuções do parser, 1,51 milhão da tela, 849 mil de sessões e 835 mil dos blocos em disco.
- Os testes comparam a tela alimentada de uma vez com a alimentada byte a byte, com entradas aleatórias, além da comparação com o `alacritty_terminal`.
- rats-term, rats-wgpu, rats-music e rats-chatgpt, com e sem janela, compilam e passam nos testes com esta versão. O protótipo do rats-wak compila, depois de um ajuste que o rats-wgpu atual exige.
- bash, Zsh, vim, less, nano, htop e tmux passam em sessões.

## Limites

- Wayland, GPU real e o uso prolongado não foram testados aqui.
- Quem declara `version = "0.1.0"` junto da dependência precisa mudar para `0.2.0` ao atualizar.
