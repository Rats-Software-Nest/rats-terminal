# Gravado pelo rats-terminal. Mudanças feitas aqui são perdidas.
#
# O Zsh lê este arquivo no lugar do .zshenv do usuário. Ele devolve o ZDOTDIR
# original, carrega o .zshenv de verdade e registra a integração. Daí em diante,
# o Zsh segue sozinho para os outros arquivos do usuário.
#
# Os nomes entre aspas não são trocados por aliases.

if [[ -n "${RATS_TERMINAL_ZDOTDIR+x}" ]]; then
  'builtin' 'export' ZDOTDIR="$RATS_TERMINAL_ZDOTDIR"
  'builtin' 'unset' 'RATS_TERMINAL_ZDOTDIR'
else
  'builtin' 'unset' 'ZDOTDIR'
fi

if [[ -o 'interactive' ]]; then
  'builtin' 'source' '--' "${${(%):-%x}:h}/integration.zsh"
fi

# Por último, para que um erro ou um return no arquivo do usuário não impeça a
# integração.
if [[ -r "${ZDOTDIR-$HOME}/.zshenv" ]]; then
  'builtin' 'source' '--' "${ZDOTDIR-$HOME}/.zshenv"
fi
