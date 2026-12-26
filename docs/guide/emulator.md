# Uso do emulador

O emulador está em desenvolvimento. Hoje ele roda programas em um pseudoterminal e entrega os bytes que eles escrevem, sem interpretar cores, cursor ou tela. Ele existe só no Linux e exige a feature `emulator`:

```toml
rats-terminal = { git = "https://github.com/Rats-Software-Nest/rats-terminal", rev = "<commit>", default-features = false, features = ["emulator"] }
```

O exemplo completo está na documentação do módulo `pty`, no Rustdoc.

## Iniciar um programa

`Pty::open` recebe o tamanho e devolve as duas pontas. Entregue a segunda a `Process::spawn` com um `std::process::Command`. O comando pode ser um shell ou qualquer outro programa.

Defina `TERM` no comando. Enquanto o parser não existir, nenhum valor descreve bem este terminal, e `dumb` é o mais honesto.

## Ler e escrever

Use uma thread para ler e outra para escrever. Quando o programa não lê, a escrita espera em vez de descartar bytes. Se a mesma thread fizer as duas coisas, ela pode ficar presa com um programa que espera a leitura da saída.

A leitura termina quando nenhum processo tem mais o terminal aberto. Isso pode acontecer bem depois do fim do programa, se ele deixou algo em segundo plano. Observe o fim com `Process::wait_timeout` e chame `Pty::close` quando não quiser esperar o resto.

## Encerrar

`Process::terminate` envia `SIGHUP`, espera o prazo e usa `SIGKILL` se for preciso. Descartar o `Process` vai direto ao `SIGKILL`. As duas formas recolhem o programa.

Como em outros terminais, tarefas iniciadas com `nohup` por um shell interativo continuam ativas.
