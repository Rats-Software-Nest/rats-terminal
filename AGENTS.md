# Instruções do rats-terminal

- Siga o `AGENTS.md` da raiz do ecossistema rats, quando disponível, e as decisões aprovadas do projeto (D, DEP, SEP, MOD, LOG e CI).
- `host` e `emulator` são independentes. Nenhum usa o outro, e o emulador não depende de Ratatui, Crossterm, rats-runtime ou de motores de emulação prontos (D03).
- Preserve as assinaturas e o comportamento dos itens exportados na raiz do crate. Mudanças de comportamento exigem decisão própria.
- Não registre conteúdo do terminal em nenhum nível de log. Eventos novos entram no [catálogo](docs/reference/logs.md).
- Crie módulos quando houver implementação, sem arquivos vazios nem API sem uso.
- Trabalhe em branch própria e abra PR para `develop`. Rode as [validações](docs/development/contributing.md) antes. Mescle com merge commit, porque outros repositórios fixam revisões deste.
- Código, testes, documentação e changelog mudam no mesmo PR.
