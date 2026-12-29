preexec_lade() {
    # § one vqrcg1d6p.a@8sx9j
    if [ "${1:0:5}" = "lade " ] || [ "$1" = "lade" ] || [ "$1" = "source off.bash" ] || [ "$1" = 'eval "$(lade off)"' ]; then
        return
    fi
    # A PROMPT_COMMAND set since dropped the after-hook: without it, the
    # secrets would stay in the shell.
    if declare -F __bp_install_prompt_command >/dev/null; then __bp_install_prompt_command; fi
    LADE="$1"
    eval "$(lade set -- "$LADE")"
}

preexec_functions+=(preexec_lade)

precmd_lade() {
    # § jfxr4rmae.b@ctey1
    if [ -n "${LADE+x}" ]; then
        if [ "$LADE" != "source on.bash" ]; then
            eval "$(lade unset -- "$LADE")"
        fi
        unset -v LADE
    fi
}

precmd_functions+=(precmd_lade)
