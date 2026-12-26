# Uso do emulador

O emulador está em desenvolvimento. Hoje ele roda programas em um pseudoterminal e separa em eventos os bytes que eles escrevem, sem interpretar cores, cursor ou tela. Os programas só rodam no Linux. O emulador exige a feature `emulator`:

```toml
rats-terminal = { git = "https://github.com/Rats-Software-Nest/rats-terminal", rev = "<commit>", default-features = false, features = ["emulator"] }
```

Os exemplos completos estão na documentação dos módulos `pty` e `vt`, no Rustdoc.

## Iniciar um programa

`Pty::open` recebe o tamanho e devolve as duas pontas. Entregue a segunda a `Process::spawn` com um `std::process::Command`. O comando pode ser um shell ou qualquer outro programa.

Defina `TERM` no comando. Enquanto o parser não existir, nenhum valor descreve bem este terminal, e `dumb` é o mais honesto.

## Ler e escrever

Use uma thread para ler e outra para escrever. Quando o programa não lê, a escrita espera em vez de descartar bytes. Se a mesma thread fizer as duas coisas, ela pode ficar presa com um programa que espera a leitura da saída.

A leitura termina quando nenhum processo tem mais o terminal aberto. Isso pode acontecer bem depois do fim do programa, se ele deixou algo em segundo plano. Observe o fim com `Process::wait_timeout` e chame `Pty::close` quando não quiser esperar o resto.

## Separar texto e sequências

`vt::Parser::advance` recebe os bytes lidos, em partes de qualquer tamanho, e chama uma função para cada evento: texto, controle ou sequência ESC, CSI, OSC e DCS. Use um parser por terminal, porque ele guarda o que ficou incompleto entre as chamadas.

Trate o conteúdo como não confiável. Um OSC pode trazer um título, um link ou um pedido de clipboard, e o parser não julga nenhum deles. `Parser::discarded` informa quantas sequências foram descartadas e quantos trechos de UTF-8 eram inválidos.

## Encerrar

`Process::terminate` envia `SIGHUP`, espera o prazo e usa `SIGKILL` se for preciso. Descartar o `Process` vai direto ao `SIGKILL`. As duas formas recolhem o programa.

Como em outros terminais, tarefas iniciadas com `nohup` por um shell interativo continuam ativas.
