# Implementação do rats-terminal — Marco 0

## 1. Objetivo

Implementar o Marco 0 — Auditoria e Preparação do `rats-terminal`, seguindo integralmente as especificações, decisões arquiteturais e políticas aprovadas para o ecossistema rats.

O objetivo deste marco é preparar uma base modular, segura, testável, documentada e observável para a futura implementação de um motor próprio de emulação de terminal em Rust, preservando a compatibilidade com a biblioteca existente.

Não iniciar a implementação do Marco 1.

## 2. Ambiente de trabalho

- Raiz do ecossistema: `/home/jpbeckner/rats/`
- Diretório do projeto: `/home/jpbeckner/rats/software/bibliotecas/rats-terminal/`
- Repositório: https://github.com/Rats-Software-Nest/rats-terminal
- Branch de integração: `develop`
- Branch estável: `main`
- Linguagem: Rust.
- Edition atual: 2024.
- Versão mínima atual: Rust 1.92.
- Plataforma prioritária do emulador: Linux.
- Plataformas do host: Linux, Windows e macOS.

## 3. Leitura obrigatória

Antes de alterar qualquer arquivo:

1. Leia integralmente `/home/jpbeckner/rats/AGENTS.md`.
2. Leia eventuais arquivos `AGENTS.md` específicos do projeto.
3. Consulte a documentação oficial do ecossistema rats no Google Drive.
4. Leia todos os documentos Markdown do rats-terminal.
5. Leia a especificação oficial de documentação Sphinx.
6. Leia a filosofia arquitetural rats v1.
7. Leia a especificação oficial de armazenamento.
8. Leia as políticas de Git, GitHub, versionamento e releases.
9. Examine o código-fonte existente, manifests, testes e workflows.

Fonte central de conhecimento:

https://drive.google.com/drive/folders/1FPwtzbNjgVBOfwx2-QKt4msNg13Kiobh

Documentação do rats-terminal:

https://drive.google.com/drive/folders/1FN3Lbd_xBtuZDuNxN2jhWIKpW43PP2Ov

Consulte especialmente:

- `decisoes.md`
- `especificacao.md`
- `arquitetura.md`
- `roadmap.md`
- `api-publica.md`
- `protocolos.md`
- `seguranca.md`
- `testes.md`
- `000-01-auditoria.md`
- `000-02-api-publica.md`
- `000-03-dependencias.md`
- `000-04-separacao.md`
- `000-05-estrutura-modular.md`
- `000-06-logs.md`
- `000-07-testes-sphinx-ci.md`
- Relatório do marco 0.8, caso disponível.

Respeite integralmente as decisões D, D08, C, DEP, SEP, MOD, LOG, CI e VAL aprovadas.

Não trate propostas antigas superadas como decisões vigentes. Em caso de conflito documental, identifique a decisão aprovada mais recente e registre a divergência.

## 4. Princípios obrigatórios

- Rust como linguagem principal.
- Reutilização das bibliotecas compartilhadas do rats.
- Independência entre host e emulator.
- Preservação da API pública existente.
- Compatibilidade retroativa.
- Separação entre mecanismos e políticas.
- Linux prioritário para o novo emulador.
- Ausência de dependências gráficas no núcleo de emulação.
- Logs claros, estruturados e completos.
- Proteção de informações sensíveis.
- Documentação automática com Sphinx.
- Testes automatizados.
- Implementação incremental.
- Não duplicar funcionalidades existentes.
- Não criar APIs fictícias.
- Não introduzir funcionalidades incompletas como contratos estáveis.

## 5. Preparação do Git

Antes de implementar:

1. Verifique a raiz do repositório Git.
2. Verifique o remoto `origin`.
3. Confirme que pertence à organização `Rats-Software-Nest`.
4. Inspecione alterações locais existentes.
5. Preserve todo trabalho não relacionado.
6. Confirme que o clone original está na branch `develop`.
7. Atualize a branch `develop` por fast-forward a partir de `origin/develop`.
8. Crie uma branch de implementação própria.
9. Crie um worktree separado para a implementação.

Utilize inicialmente uma branch com nome equivalente a:

`feat/marco-0-a-regression-baseline`

Não implemente diretamente na `develop` ou na `main`.

## 6. Planejamento das entregas

O Marco 0 está dividido em:

- 0-A — Baseline e testes de regressão.
- 0-B — Refatoração do host.
- 0-C — Cargo features e estrutura do emulador.
- 0-D — Logs e diagnósticos.
- 0-E — Documentação e automação.
- 0-F — Validação e integração.

**Comece exclusivamente pela entrega 0-A.**

As demais entregas devem permanecer como referência de planejamento. Não execute todas simultaneamente.

## 7. Entrega 0-A — Baseline

Inspecione integralmente o código existente.

Registre:

- Commit inicial.
- Branch utilizada.
- Versão da biblioteca.
- Versão do Rust.
- Dependências diretas e transitivas.
- Commits das bibliotecas compartilhadas utilizadas.
- API pública.
- Estrutura existente.
- Testes existentes.
- Workflows existentes.
- Estado inicial da compilação.
- Estado inicial do Clippy.
- Estado inicial dos testes.
- Estado inicial da documentação.
- Cobertura inicial, quando mensurável.
- Problemas encontrados.
- Limitações do ambiente.

Utilize as versões estáveis das bibliotecas compartilhadas provenientes da branch `main`.

Não presuma que uma funcionalidade esteja implementada apenas porque consta na documentação.

## 8. Preservação da API pública

A API existente inclui:

```rust
Session::open()
Session::terminal()
Session::close()

truecolor()
normalize()
poll()
run()
```

Preserve:

- Nomes.
- Imports.
- Assinaturas.
- Tipos de retorno.
- Trait bounds.
- Comportamento existente.
- Integração com Ratatui.
- Integração com Crossterm.
- Integração com rats-input.
- Integração com rats-runtime.
- Restauração automática via Drop.

Não altere nesta entrega a semântica da normalização de teclado, mesmo que sejam identificadas limitações.

Registre essas limitações separadamente.

## 9. Testes de regressão

Amplie a cobertura do código atual antes de iniciar qualquer reorganização arquitetural.

Implemente testes aplicáveis para:

### Compatibilidade da API

- Imports existentes.
- Assinaturas públicas.
- Tipos públicos.
- Trait bounds.
- Compatibilidade com consumidores.

### Eventos de teclado

- Caracteres ASCII.
- Caracteres Unicode.
- Maiúsculas e minúsculas.
- Modificadores.
- Teclas especiais.
- BackTab.
- Pressionamento.
- Repetição.
- Liberação.
- Eventos não suportados.

### Eventos de mouse

- Botão esquerdo.
- Botão direito.
- Botão central.
- Pressionamento e liberação.
- Movimento.
- Arraste.
- Rolagem vertical.
- Rolagem horizontal.
- Coordenadas.
- Modificadores.

### Outros eventos

- Foco.
- Perda de foco.
- Colagem.
- Redimensionamento.

### Sessão e restauração

- Inicialização.
- Ausência de TTY.
- Encerramento.
- Restauração.
- Falhas parciais.
- Comportamento durante unwinding, quando testável.

Testes que alterem o terminal global devem ser isolados, evitando interferência entre testes paralelos.

### Runtime

- Preservação dos contratos de integração.
- Despacho de eventos.
- Invalidação após redimensionamento.
- Encerramento.

### TrueColor

- Comportamento de acordo com o contrato atual de COLORTERM.
- Valores reconhecidos.
- Valores não reconhecidos.
- Variável ausente.

Evite alterações globais de ambiente inseguras em testes concorrentes.

## 10. Limites da entrega 0-A

Nesta entrega, não implemente:

- PTY próprio.
- Gerenciamento de processos filhos.
- Parser VT.
- Grade de emulação.
- Cursor do emulador.
- Scrollback.
- OSC 133.
- Histórico documental.
- Renderização gráfica.
- Novas APIs públicas de emulação.
- Refatoração completa do host.
- Cargo features definitivas.

Não faça correções comportamentais não relacionadas à criação dos testes.

O objetivo é estabelecer uma referência verificável para as próximas entregas.

## 11. Validação obrigatória

Execute, quando aplicável:

```bash
cargo fmt --all --check
cargo check --locked --jobs 5
cargo clippy --locked --all-targets --all-features --jobs 5 -- -D warnings
cargo test --locked --all-features --jobs 5
cargo test --locked --doc --jobs 5
cargo doc --locked --no-deps --jobs 5
```

Valide também a versão mínima declarada do Rust, quando possível.

Utilize pelo menos cinco jobs em comandos Cargo que compilam código, respeitando os recursos disponíveis.

Não ignore falhas de compilação, testes ou Clippy.

Diferencie claramente:

- Falhas preexistentes.
- Falhas introduzidas pela implementação.
- Limitações do ambiente.
- Verificações não executadas.

Não declare sucesso em testes que não foram executados.

## 12. Documentação

Registre os resultados em Markdown.

Inclua:

- Baseline anterior à implementação.
- Alterações realizadas.
- Testes adicionados.
- Resultados efetivamente obtidos.
- Problemas identificados.
- Dependências utilizadas.
- Limitações conhecidas.
- Próximas ações.

Atualize a documentação e o changelog conforme necessário, preservando a distinção entre funcionalidades implementadas e planejadas.

Não declare funcionalidades futuras como disponíveis.

Mantenha todos os arquivos Markdown e a estrutura de pastas sincronizados com o Google Drive, preservando os caminhos relativos.

Salve este prompt em:

`prompts/000-implementacao.md`

## 13. Code review e integração

Após concluir a entrega 0-A:

1. Revise integralmente o diff.
2. Verifique possíveis regressões.
3. Verifique a qualidade dos testes.
4. Verifique possíveis problemas de segurança.
5. Corrija problemas bloqueantes.
6. Execute novamente as validações necessárias.
7. Faça commit das alterações.
8. Envie a branch ao GitHub.
9. Abra um PR com destino à `develop`.
10. Realize ou solicite o code review.
11. Resolva os apontamentos bloqueantes.
12. Revalide o diff caso seja alterado após aprovação.
13. Faça merge somente após aprovação válida e sucesso dos checks obrigatórios.

Caso alguma condição de integração não possa ser atendida, mantenha o PR aberto e documente o bloqueio.

Após o merge confirmado:

- Preserve alterações locais e arquivos necessários.
- Remova o worktree com `git worktree remove`.
- Confirme a remoção com `git worktree list`.

Não publique uma release diretamente pela `develop`.

## 14. Critérios de conclusão da entrega 0-A

- [ ] Documentação obrigatória consultada.
- [ ] Repositório e origin verificados.
- [ ] Worktree separado criado.
- [ ] Baseline registrado.
- [ ] API existente mapeada.
- [ ] Testes de regressão adicionados.
- [ ] Compatibilidade preservada.
- [ ] Compilação validada.
- [ ] Clippy validado.
- [ ] Testes executados.
- [ ] Resultados documentados.
- [ ] Google Drive atualizado.
- [ ] Commit realizado.
- [ ] Branch enviada.
- [ ] PR criado.
- [ ] Code review aprovado.
- [ ] Checks obrigatórios aprovados.
- [ ] Merge confirmado.
- [ ] Worktree removido após merge.

## 15. Relatório final

Ao terminar, apresente um relatório contendo:

1. Resumo da implementação.
2. Arquivos criados.
3. Arquivos alterados.
4. Testes adicionados.
5. Resultados das validações.
6. Cobertura antes e depois, quando medida.
7. Dependências utilizadas.
8. Problemas encontrados.
9. Decisões técnicas tomadas.
10. Commit e branch.
11. Link do PR.
12. Estado do code review.
13. Estado dos checks.
14. Estado do merge.
15. Estado do worktree.
16. Estado da sincronização com o Google Drive.
17. Pendências e bloqueios.
18. Recomendações para a entrega 0-B.

Encerre o trabalho após a entrega 0-A.

Não avance automaticamente para a entrega 0-B ou para o Marco 1.

## 16. Instrução de execução

Comece agora.

Não se limite a apresentar um plano. Examine o ambiente, leia a documentação, estabeleça o baseline, implemente os testes de regressão, execute as validações e siga o fluxo Git definido.

Se houver impedimentos técnicos, avance com tudo que puder ser realizado com segurança e registre precisamente os bloqueios encontrados.

O código existente deve permanecer funcional durante todo o processo.