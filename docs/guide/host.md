# Uso do terminal hospedeiro

Uma aplicação que implementa `rats_runtime::View<M>` pode passar seu `Runtime<A, M>` para `rats_terminal::run`. Para dirigir o ciclo diretamente, abra uma `Session`, desenhe por meio de `session.terminal()`, leia eventos com `poll` e encerre com `session.close()`. Use uma sessão por processo e execute com stdin e stdout interativos.

O host lê `COLORTERM` como indicação conservadora de TrueColor. Os valores aceitos são `truecolor` e `24bit`, com distinção de maiúsculas e minúsculas.

## Texto digitado

`run` entrega um caractere digitado em dois eventos: `Event::Key`, para atalhos, com letras ASCII em minúsculas, e depois `Event::Text`, com o caractere original. Insira texto a partir de `Event::Text` e trate comandos em `Event::Key`. Um campo que insere texto a partir dos dois duplica o que foi digitado.

Combinações com Control, Alt ou Super geram só a tecla. No Windows, AltGr chega como Control+Alt e confirma texto quando o caractere não é letra ASCII nem dígito. Caracteres digitados pelo código numérico com Alt no Windows não geram `Event::Text`.

Quem usa `poll` ou `normalize` recebe apenas o evento normalizado, sem o texto confirmado.

## Clipboard

A aplicação pede uma cópia devolvendo `Clipboard::Write` em `View::take_clipboard_request`. O host envia o texto ao terminal por OSC 52, o que também funciona por SSH. O terminal precisa aceitar a sequência, e alguns limitam o tamanho. No tmux, `set-clipboard` precisa estar ativo. OSC 52 não confirma a cópia, então a aplicação não fica sabendo se o terminal a recusou.

A leitura não é oferecida. `Clipboard::Read` volta como `Event::ClipboardError`, e o conteúdo entra pelo atalho de colagem do terminal, como `Event::Paste`. Falhas ao escrever no terminal também chegam como `Event::ClipboardError`.

## Erros

A abertura sem stdin ou stdout interativo devolve `NotConnected`. As demais falhas de sessão, desenho e leitura chegam ao consumidor como `io::Error`. A limpeza em `Drop` é uma tentativa: o erro não chega ao consumidor, mas é registrado nos [logs](../reference/logs.md).

Abortos do processo e sinais fatais podem impedir a restauração. Nesse caso, o comando `reset` do shell recupera o terminal.
