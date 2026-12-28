# Gravado pelo rats-terminal. Mudanças feitas aqui são perdidas.
#
# Marca o começo do prompt (A), o começo da saída (C) e o fim de cada comando (D)
# com OSC 133.

# Só instala as marcas no primeiro prompt, depois dos arquivos do usuário.
_rats_terminal_init() {
  'builtin' 'local' '-i' code=$?
  'builtin' 'emulate' '-L' 'zsh'
  'builtin' 'typeset' '-ga' precmd_functions preexec_functions
  precmd_functions=(${precmd_functions:#_rats_terminal_init} _rats_terminal_precmd)
  preexec_functions+=(_rats_terminal_preexec)
  _rats_terminal_mark_end
  'builtin' 'print' '-rn' '--' $'\e]133;A\a'
  'builtin' 'unfunction' '_rats_terminal_init'
  'builtin' 'return' code
}

# Antes do prompt, o Zsh escreve PROMPT_EOL_MARK se a saída não terminou em uma
# linha nova, e só depois chama precmd. A marca do fim vai junto, para que esse
# sinal não pareça parte da saída.
_rats_terminal_mark_end() {
  if [[ "${PROMPT_EOL_MARK-}" != *']133;D;'* ]]; then
    'builtin' 'typeset' '-g' PROMPT_EOL_MARK=$'%{\e]133;D;%?\a%}'"${PROMPT_EOL_MARK-%B%S%#%s%b}"
  fi
}

_rats_terminal_precmd() {
  'builtin' 'local' '-i' code=$?
  # Sem PROMPT_SP, o Zsh não escreve PROMPT_EOL_MARK. Repetir o fim não tem efeito.
  'builtin' 'print' '-rn' '--' $'\e]133;D;'"$code"$'\a\e]133;A\a'
  'builtin' 'emulate' '-L' 'zsh'
  _rats_terminal_mark_end
}

_rats_terminal_preexec() {
  # O usuário pediu que comandos com um espaço no começo não sejam lembrados.
  if [[ -o 'hist_ignore_space' && "$1" == ' '* ]]; then
    'builtin' 'print' '-rn' '--' $'\e]133;C\a'
    'builtin' 'return'
  fi
  'builtin' 'emulate' '-L' 'zsh'
  'builtin' 'local' LC_ALL=C
  'builtin' 'local' text="${1[1,4096]}" encoded='' byte hex
  for byte in "${(@s::)text}"; do
    if [[ "$byte" != [a-zA-Z0-9/._~-] ]]; then
      'builtin' 'printf' '-v' hex '%%%02X' "'$byte"
      byte="$hex"
    fi
    encoded+="$byte"
  done
  'builtin' 'print' '-rn' '--' $'\e]133;C;cmdline_url='"$encoded"$'\a'
}

'builtin' 'typeset' '-ga' precmd_functions
precmd_functions+=(_rats_terminal_init)
