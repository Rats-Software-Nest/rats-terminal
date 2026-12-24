# Uso do terminal hospedeiro

Uma aplicação que implementa `rats_runtime::View<M>` pode passar seu `Runtime<A, M>` para `rats_terminal::run`. Para dirigir o ciclo diretamente, abra uma `Session`, desenhe por meio de `session.terminal()`, leia eventos com `poll` e encerre com `session.close()`. Use uma sessão por processo e execute com stdin e stdout interativos.

O host lê `COLORTERM` como indicação conservadora de TrueColor. Os valores aceitos são `truecolor` e `24bit`, com distinção de maiúsculas e minúsculas.

## Erros

A abertura sem stdin ou stdout interativo devolve `NotConnected`. As demais falhas de sessão, desenho e leitura chegam ao consumidor como `io::Error`. A limpeza em `Drop` é uma tentativa: o erro não chega ao consumidor, mas é registrado nos [logs](../reference/logs.md).

Abortos do processo e sinais fatais podem impedir a restauração. Nesse caso, o comando `reset` do shell recupera o terminal.
