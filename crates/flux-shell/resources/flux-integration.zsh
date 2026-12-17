# Flux shell integration for zsh.
# Emits OSC 7 (cwd) and OSC 133 (prompt/command lifecycle) sequences
# so Flux can track the shell state, and tells Flux the names this
# shell can run (so its input box can color a command as you type).
#
# Lifecycle markers: A = prompt start, B = prompt end (input begins),
# C = command execution start, D;code = command finished.
# A and B wrap PROMPT itself (zero-width via %{...%}) so they hug the
# rendered prompt exactly; D/C come from precmd/preexec hooks.

# Idempotency: sourcing twice (auto-inject + user rc) must not
# double-register hooks or double-wrap the prompt.
[[ -n ${__FLUX_INTEGRATION_LOADED:-} ]] && return 0
typeset -g __FLUX_INTEGRATION_LOADED=1

__flux_command_finished() {
    local exit_code=$?
    if (( __flux_setup_line )); then
        __flux_setup_line=0
        return
    fi
    printf '\x1b]133;D;%d\x1b\\' "$exit_code"
}

# Flux's own setup line (`source '.../flux-integration.zsh'`, sent at
# startup where the ZDOTDIR bootstrap could not be written) is no
# command of the user's. Where the rc has sourced this file already,
# the hooks are live when the shell reads it: it gets no C and no D,
# so no block. `$3` is the full text about to run.
typeset -gi __flux_setup_line=0
__flux_command_start() {
    __flux_ensure_hook_order
    if [[ $3 == "source '"*"/flux-integration.zsh'" ]]; then
        __flux_setup_line=1
        return
    fi
    printf '\x1b]133;C\x1b\\'
}

# Re-assert hook ordering: exit-code capture must run FIRST in precmd
# (before anything clobbers $?) and the prompt-marker wrap must run
# LAST (after themes rewrite PROMPT). Needed because the ZDOTDIR
# bootstrap loads this file BEFORE the user's rc, so oh-my-zsh / p10k
# register their hooks after ours. Idempotent; runs from preexec so it
# never mutates precmd_functions mid-iteration.
__flux_ensure_hook_order() {
    local others=(${precmd_functions:#__flux_*})
    precmd_functions=(__flux_command_finished __flux_update_cwd "${others[@]}" __flux_report_names __flux_wrap_prompt)
}

# Tell Flux every name this shell can run: commands on PATH, builtins,
# reserved words, aliases and functions. Flux's input box is not zsh's
# line editor, so it cannot ask as you type; it is told, here, and
# again only when something has changed (a new PATH, a new alias or
# function, a `rehash`). Names only: never what an alias expands to.
# Runs after the user's own precmd hooks, late enough to see what
# their rc files defined.
__flux_report_names() {
    emulate -L zsh
    # zsh keeps its list of commands from when it last looked. A
    # program installed since (brew, cargo) is not on it until
    # `rehash`; so when a folder on PATH has changed, look again.
    local -a stamps
    if zmodload -F zsh/stat b:zstat 2>/dev/null; then
        zstat -A stamps +mtime -- ${^path}(N-/) 2>/dev/null
    fi
    if [[ "$PATH:$stamps" != ${__flux_path_sig:-} ]]; then
        typeset -g __flux_path_sig="$PATH:$stamps"
        rehash
    fi
    local sig="$__flux_path_sig:${#commands}:${(k)aliases}:${(k)saliases}:${(k)functions}"
    [[ $sig == ${__flux_names_sig:-} ]] && return 0
    typeset -g __flux_names_sig=$sig
    local -a names
    # Completion and private functions (`_git`, `__flux_*`) are not
    # things anyone types.
    names=(${(k)commands} ${(k)builtins} ${(k)reswords} ${(k)aliases} ${(k)functions:#_*})
    # A name with a space, a `;` or a control character in it cannot
    # be sent in this message, and is not typed as a bare word either.
    names=(${names:#*[^A-Za-z0-9._+:@,/%=!?\[\]{}~^-]*})
    printf '\x1b]7770;names;%s\x1b\\' "${(j: :)names}"
}

__flux_update_cwd() {
    # Percent-encode ASCII characters outside the URL-safe set. Raw
    # multibyte UTF-8 passes through unchanged — Flux's decoder handles
    # it — but an unencoded space or '%' would corrupt the URL.
    local encoded='' ch
    for ch in ${(s::)PWD}; do
        if [[ $ch == [A-Za-z0-9/._~-] ]]; then
            encoded+=$ch
        elif (( #ch > 127 )); then
            encoded+=$ch
        else
            printf -v ch '%%%02X' $(( #ch ))
            encoded+=$ch
        fi
    done
    printf '\x1b]7;file://%s%s\x1b\\' "$HOST" "$encoded"
}

# Flux draws each block's heading itself (the folder, the branch, how
# long it took), so the shell draws no prompt: a blank row for the
# heading, then A (start) and B (end) with nothing between, and no
# right prompt. Set every prompt, because themes (oh-my-zsh,
# powerlevel10k) set their own from their precmd hooks; runs LAST in
# precmd_functions so it has the last word. On SIGWINCH zle draws only
# the last line again, the marks, so the blank row stays and the
# block is marked again.
__flux_wrap_prompt() {
    PROMPT=$'\n%{\x1b]133;A\x1b\\%}%{\x1b]133;B\x1b\\%}'
    RPROMPT=''
}

# Order matters: __flux_command_finished MUST run first so $? is still
# the previous command's exit code before any other precmd hook
# overwrites it; __flux_wrap_prompt MUST run last (see above).
precmd_functions=(__flux_command_finished __flux_update_cwd "${precmd_functions[@]}" __flux_report_names __flux_wrap_prompt)
preexec_functions+=(__flux_command_start)

# Emit cwd immediately so the very first prompt has it (the first
# precmd only fires after the first command otherwise... it does fire
# before the first prompt, but a cd in zshrc after sourcing would be
# missed until then).
__flux_update_cwd
