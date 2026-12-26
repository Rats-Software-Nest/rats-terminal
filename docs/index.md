# rats-terminal

Biblioteca de terminal do ecossistema rats, com dois módulos independentes. `host` abre uma sessão no terminal em que a aplicação Ratatui roda, traduz eventos Crossterm para os tipos do rats-input e dirige o ciclo do rats-runtime. `emulator` é o núcleo de emulação próprio, em desenvolvimento, que hoje abre pseudoterminais, controla programas dentro deles, mantém a tela que eles desenham e traduz a entrada do usuário.

```{toctree}
:maxdepth: 2

guide/index
architecture/index
reference/index
development/index
changelog
```
