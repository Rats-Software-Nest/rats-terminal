# Uso do emulador

O emulador roda programas em sessões independentes. Cada uma mantém a tela e o histórico, avisa sobre mudanças e recebe a entrada do usuário. Os programas só rodam no Linux. Ele não desenha nada: isso cabe à aplicação. O emulador exige a feature `emulator`:

```toml
rats-terminal = { git = "https://github.com/Rats-Software-Nest/rats-terminal", tag = "v0.2.1", default-features = false, features = ["emulator"] }
```

## Abrir uma sessão

```rust
use rats_terminal::emulator::{TerminalConfig, TerminalEvent, TerminalSession, TerminalSize};
use std::process::Command;

let size = TerminalSize::new(80, 24).expect("tamanho não vazio");
let mut session = TerminalSession::spawn(Command::new("bash"), TerminalConfig::new(size))?;
let events = session.take_events().expect("primeira chamada");
```

O comando pode ser um shell ou qualquer outro programa. Sem `TERM` definido nele, a sessão usa `xterm-256color` e `COLORTERM=truecolor`. vim, less, nano, htop e tmux funcionam assim. O valor descreve o xterm inteiro, então um programa pode usar algo que ainda não existe aqui, e isso é ignorado. A [conformidade](../reference/conformance.md) lista o que falta.

`TerminalConfig::history_lines` define quantas linhas ficam guardadas. O padrão é 10 mil.

## Acompanhar as mudanças

Espere pelos eventos em uma thread e acorde a interface a cada um:

| Evento | O que fazer |
| --- | --- |
| `Changed` | Pedir um snapshot no próximo quadro |
| `Title` | Mostrar o título, que é texto não confiável |
| `Bell` | Chamar a atenção do usuário, se ele quiser |
| `Blocks` | Ler de novo `TerminalSession::blocks`, porque um comando terminou ou a lista foi apagada |
| `Exited` | Fechar a aba ou mostrar o resultado. A saída do programa já está na tela |
| `Failed` | Mostrar o erro. Falhou a leitura da saída ou o acompanhamento do programa |

Os avisos são reunidos, então não é preciso acompanhar o ritmo do programa. A espera termina com erro quando não haverá outros eventos.

## Desenhar

`TerminalSession::snapshot` copia o que está visível. A cópia não muda, e `revision` diz se há algo novo desde a anterior.

- As cores são as que o programa pediu. Inversão, texto oculto e texto esmaecido cabem a quem desenha.
- Um caractere largo ocupa duas células. A segunda é `CellWidth::Spacer` e não deve ser desenhada.
- `Modes::reverse_video` pede a troca das cores padrão na tela inteira.
- `Row::is_wrapped` indica que a linha continua na seguinte, o que permite copiar o texto sem quebras falsas.
- `cursor` é `None` quando a visão está no histórico, longe dele.

`scroll` move a visão: positivo sobe, negativo desce. Enquanto o usuário lê o histórico, a saída nova não tira as linhas do lugar. Chame `scroll_to_end` quando ele voltar a digitar, se quiser esse comportamento.

## Selecionar e copiar

O mouse só é da aplicação quando `Modes::mouse` é `MouseTracking::Off`. É costume deixar o Shift forçar a seleção.

```rust
use rats_terminal::emulator::grid::SelectionMode;

// Botão pressionado, movimento e cópia.
let origin = snapshot.position(row, column);
session.start_selection(origin, SelectionMode::Character);
session.extend_selection(session.snapshot().position(row, column));
let text = session.selected_text();
```

- Pegue a posição no snapshot que foi desenhado, para que ela seja a do texto que o usuário viu.
- `SelectionMode::Word` serve ao clique duplo e `SelectionMode::Line`, ao triplo.
- `TerminalSnapshot::selection` traz o trecho selecionado, e `columns_of` diz quais colunas destacar em cada linha visível.
- `selected_text` não divide as linhas que só a margem dividiu e não inclui os espaços no fim delas.
- A seleção acompanha a rolagem e a mudança de tamanho. Desfaça-a com `clear_selection` quando o usuário digitar, se quiser o comportamento de outros terminais.

## Procurar

```rust
use rats_terminal::emulator::grid::Query;

let found = session.find(&Query::new("erro"));
if let Some(last) = found.last() {
    session.scroll_to(last.start.line);
}
```

`Query::new` ignora maiúsculas, e `Query::case_sensitive` não. A busca cobre a tela e o histórico, não aceita expressões regulares e devolve até 10 mil trechos. Destaque-os com `columns_of`. Procure de novo depois de uma mudança de largura e, com algum intervalo, quando houver saída nova. `Block::find` procura em um bloco.

## Enviar a entrada

`TerminalSession::send` recebe um evento do rats-input e o traduz conforme os modos do programa.

- O texto vem de `Event::Text`. Uma tecla com caractere só produz bytes com Control ou Alt, então passe os dois tipos de evento.
- Atalhos da aplicação devem ser tratados antes. Só as combinações com Super já ficam de fora.
- As coordenadas do mouse são células da tela emulada, a partir de zero.
- Uma colagem perde os caracteres de controle, exceto tabulação e quebras de linha. Se quiser confirmar colagens de várias linhas, faça isso antes.

Nem `send` nem `write` esperam pelo programa. Se ele não lê e a fila enche, os dois falham com `InputFull` sem enviar nada, e você decide se avisa o usuário ou tenta de novo.

## Mudar o tamanho

`TerminalSession::resize` muda a tela e avisa o programa. O texto da tela principal e do histórico é redistribuído na nova largura.

## Separar os comandos

Se o shell marca os comandos com OSC 133, a sessão guarda cada um deles em um `Block`, com o comando, a saída, a duração e o código de saída. A tela e o histórico continuam iguais, e a aplicação escolhe o que mostrar. Sem as marcas, tudo funciona, só que sem blocos.

No Zsh, a biblioteca instala as marcas:

```rust
use rats_terminal::emulator::shell::ZshIntegration;

let zsh = ZshIntegration::install("/home/ana/.local/share/rats/term/zsh")?;
let mut command = Command::new("zsh");
zsh.apply(&mut command);
```

O diretório é da aplicação. Use um em que outros usuários não possam escrever, porque o Zsh executa o que está nele. Os arquivos do usuário não mudam e são lidos normalmente.

- `TerminalSession::blocks` devolve os comandos concluídos, do mais antigo ao mais recente. A lista é barata de copiar.
- `Block::lines` traz a saída como o programa a escreveu, com estilos. `Block::rows` a divide na largura em que você vai desenhar.
- `TerminalSnapshot::live_start` diz em que linha começa o que ainda não está em um bloco: o prompt atual e, durante um comando, também a saída dele. A contagem inclui o histórico. Para mostrar blocos, desenhe-os e depois a grade a partir dessa linha.
- `TerminalSnapshot::running` descreve o comando em execução.
- Durante um programa de tela cheia, como o vim, mostre a grade inteira. `Modes::alternate_screen` indica isso.

Qualquer programa pode escrever essas marcas, então um bloco pode mostrar um comando que o usuário não digitou. Não o execute de novo sem confirmação.

Os comandos e as saídas podem ter segredos. Eles ficam só na memória, até o limite, até o usuário limpar a tela com `clear` ou até a sessão ser descartada. Para não os guardar, use `TerminalConfig::capture_blocks = false`.

`Block::text` devolve a saída sem estilos.

### Guardar em disco

A biblioteca não grava nada sozinha. Se o usuário quiser manter os comandos entre execuções, crie um `BlockArchive` e escolha o que guardar:

```rust
use rats_terminal::emulator::{BlockArchive, Retention};
use std::time::Duration;

let archive = BlockArchive::open(
    "/home/ana/.local/state/rats/term/blocos",
    Retention {
        max_bytes: 16 * 1024 * 1024,
        max_age: Duration::from_secs(30 * 24 * 60 * 60),
    },
)?;
archive.append(&block)?;
let saved = archive.load()?;
```

- Deixe desligado até o usuário pedir. As saídas podem ter senhas e ficam no disco sem criptografia.
- O diretório precisa existir. Só o usuário pode ler o arquivo, no Unix.
- `append` devolve falso quando o bloco sozinho passa do limite.
- `clear` apaga tudo. O `clear` do shell não apaga o arquivo.
- Os métodos esperam pelo disco. Use outra thread.

### Limites da integração com o Zsh


- Um comando que começa com espaço vira bloco sem o texto dele, se `HIST_IGNORE_SPACE` está ligado.
- Só os primeiros 4096 bytes do comando são informados.
- Um shell aberto dentro de outro, por `ssh`, `sudo` ou `zsh`, não é integrado. O que acontece nele fica no bloco do comando que o abriu.
- Se `/etc/zsh/zshenv` define `ZDOTDIR`, a integração não é carregada.

## Encerrar

`TerminalSession::terminate` envia `SIGHUP`, espera o prazo e usa `SIGKILL` se for preciso. Ela bloqueia, então chame-a fora da thread da interface. Descartar a sessão vai direto ao `SIGKILL` e libera tudo.

Como em outros terminais, tarefas iniciadas com `nohup` por um shell interativo continuam ativas.

## Sem pseudoterminal

`TerminalSession::detached` cria uma sessão sem programa, para uma conexão remota, uma gravação ou um teste. Funciona em qualquer sistema. Entregue a saída a `Transport::output` com `feed`, e leve ao outro lado o que `Transport::input` devolver. Descarte `output` quando a saída acabar.

## Usar as partes sozinhas

Os módulos `pty`, `process`, `vt`, `grid` e `input` são públicos, e cada um tem um exemplo no Rustdoc. Prefira a sessão: ela já cuida dos pontos abaixo.

- Leitura e escrita do `Pty` bloqueiam. Se a mesma thread fizer as duas, ela pode ficar presa com um programa que espera a leitura da saída.
- A leitura só termina quando nenhum processo tem mais o terminal aberto. Isso pode acontecer bem depois do fim do programa.
- `vt::interpret` devolve respostas que precisam ser escritas no pseudoterminal, na ordem.
- O conteúdo dos eventos do parser não é confiável. Um OSC pode trazer um título, um link ou um pedido de clipboard.
