# rats-terminal

Biblioteca de terminal do ecossistema rats, com dois módulos independentes. `host` abre uma sessão no terminal em que a aplicação Ratatui roda, traduz eventos Crossterm para os tipos do rats-input e dirige o ciclo do rats-runtime. `emulator` é o núcleo de emulação próprio, em desenvolvimento, que roda programas em sessões, com tela, histórico, notificações e entrada do usuário.

```{toctree}
:maxdepth: 2

guide/index
architecture/index
reference/index
development/index
changelog
```
