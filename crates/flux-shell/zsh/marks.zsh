# The marks Flux reads from zsh: see `flux-marks`, `read.rs`, for what
# each one says. In here an option is as zsh has it by default, but
# for four: no trace, a string is bytes, patterns are extended, and a
# trap is a function's own. That last is for a person's DEBUG trap,
# which each function zsh calls here puts away with its first
# command, so theirs runs once for each and not for every line.

# What it does not do, or shows:
# - Flux's `.zshenv` is not read where an `/etc/zshenv` sets ZDOTDIR:
#   there are no marks then, and the nonce stays in the environment.
#   One that sets it only where it is not set finds it set, and what
#   it would have set is lost.
# - The nonce is seen by programs an `/etc/zshenv` runs, and on Linux
#   in `/proc/PID/environ`, by the same user, for as long as the shell
#   runs. It keeps out neither the system nor the person's own
#   programs. zsh hides it from its lists, and not from who asks for
#   it by its name or by a pattern (`typeset -m`).
# - `$0` in a person's `.zshenv` is that file, and not the shell.
# - EPOCHREALTIME is there, and both lists of hooks, though the person
#   has none.
# - A DEBUG trap of theirs runs some dozen times more at each prompt,
#   and a trace shows the one call that hands a `zle-line-init` of
#   theirs on.
# - `$pipestatus` is one code, `$?`, on the line after a `!` before a
#   pipeline.
# - A prompt that is drawn again (a job's notice, Ctrl+L, a new width,
#   `zle reset-prompt`) sends nothing: marks are no part of it. With
#   no line editor (`unsetopt zle`) nothing says where typing starts.

# How a mark leaves: whole, in one write, to the terminal itself, as
# a person may have sent the shell's own output to a file. What is
# before the signature is $1, and what is after it, `;` and all, $2.
__flux_send() {
  local mark="133;$1;flux=$__flux_nonce;${2-}"
  { builtin printf '\e]%s%d\e\\' "$mark" ${#mark} >/dev/tty } 2>/dev/null
}

# Into REPLY.
__flux_escape() {
  local MATCH MBEGIN MEND
  REPLY=${1//(#m)[^ -\$\&-:<-~]/%${(l:2::0:)$(( [##16] #MATCH ))}}
}

# Before each prompt come three things of Flux's. First, before the
# person's own hooks print anything, the command's end. Then, after
# every hook of theirs, the prompt's start. The list of hooks cannot
# promise that second place: zsh goes through a copy of it, and their
# files and themes add to it, set it anew and change it as it runs.
# So it is asked of `sched`: what is due now runs once the hooks have,
# and is on its list no longer when the prompt comes. Last, the line
# editor says where typing starts.
#
# A command's start is the last of the hooks before it, and is said if
# the command runs: a hook that fails there stops the command too.
# Both lists are put right before each prompt, whatever was done to
# them.
__flux_keep_hooks() {
  if [[ ${precmd_functions[1]-} != __flux_precmd ]]; then
    precmd_functions=(__flux_precmd "${(@)precmd_functions:#__flux_precmd}")
  fi
  if [[ ${preexec_functions[-1]-} != __flux_preexec ]]; then
    preexec_functions=("${(@)preexec_functions:#__flux_preexec}" __flux_preexec)
  fi
}

# What `sched` runs must leave `$?`, `$_` and `$pipestatus` as the
# command left them: the person's prompt shows them, and their next
# line may ask. Any command of ours sets all three, so the last one
# here sets them back, as a pipeline of as many as the person's was:
# that is most often one, and then forks nothing.
#
# The line is read under the person's options, and `set -x` would show
# it: it shows nothing of a `case` with its errors sent away, which is
# a `case` whatever they set. The `&& :` is for `err_exit`: a
# command's old failure must not be taken for one of now, which would
# end their shell.
#
# $1 is `$?`, $2 is `$_`, and the rest `$pipestatus`.
__flux_ask_after_hooks() {
  __flux_word=$2
  __flux_hooks_run=1
  local code=$1 one again=
  shift 2
  # After a `!`, or an interrupt at the prompt, the code is none of
  # `$pipestatus`: there the code is what is kept.
  if (( ! ${argv[(Ie)$code]} )); then
    argv=($code)
  fi
  for one in $argv; do
    again+="${again:+ | }case x in x) __flux_give $one \"\$__flux_word\";; esac 2>/dev/null"
  done
  if (( code )); then
    again+=' && :'
  fi
  builtin sched +0 "case x in x) __flux_after_hooks;; esac 2>/dev/null; $again"
}

__flux_give() {
  return $1
}

# zsh hands every hook the command's own code, whatever ran before it.
# `$_` is `local` by the time a `local` is handed it.
__flux_precmd() {
  __flux_ended $? "$_" $pipestatus
}

__flux_ended() {
  builtin trap - DEBUG
  __flux_end_command $1
  __flux_ask_after_hooks "$@"
  __flux_watch_line
}

# A hook that fails ends the hooks after it, and this waits: it is
# then run at the prompt, when the line editor has done its work.
__flux_after_hooks() {
  builtin trap - DEBUG
  if [[ -n $__flux_hooks_run ]]; then
    __flux_start_prompt
    __flux_keep_hooks
    __flux_watch_line
  fi
}

__flux_preexec() {
  local REPLY said= && builtin trap - DEBUG
  # The bound is `MOST_BYTES` of `flux-marks`. No line is there where
  # zsh kept no copy of it.
  if (( ${#1} > 65536 )); then
    said='line-too-long;'
  elif [[ -n $1 ]]; then
    __flux_escape "$1"
    said="line=$REPLY;"
  fi
  __flux_send C "$said"
  __flux_runs=1
  __flux_started=${EPOCHREALTIME-0}
}

__flux_end_command() {
  if [[ -n $__flux_runs ]]; then
    __flux_runs=
    local said=
    if (( __flux_started && ${+EPOCHREALTIME} )); then
      local -i ms=$(( (EPOCHREALTIME - __flux_started) * 1000 ))
      # A clock set back in the meantime gives no time.
      if (( ms >= 0 )); then
        said="ms=$ms;"
      fi
    fi
    __flux_send "D;$1" "$said"
  fi
}

__flux_start_prompt() {
  __flux_hooks_run=
  if [[ $PWD != $__flux_folder ]]; then
    local REPLY
    __flux_escape "$PWD"
    __flux_send F "folder=$REPLY;"
    __flux_folder=$PWD
  fi
  __flux_send A
  __flux_prompted=1
}

# Called by the line editor once the prompt is drawn. What was not
# said before it, as a hook failed or the list was set anew, is said
# here: late, and not never.
#
# $1 is the last command's code, and what it returns: a hook of the
# person's sees it after this.
__flux_end_prompt() {
  builtin trap - DEBUG
  local code=$1
  if [[ $CONTEXT == start ]]; then
    __flux_end_command $code
    if [[ -z $__flux_prompted ]]; then
      __flux_start_prompt
      __flux_keep_hooks
    fi
    __flux_prompted=
    # Text the line begins with is drawn already, and typing starts
    # before it.
    if [[ -n $BUFFER ]]; then
      local buffer=$BUFFER cursor=$CURSOR
      BUFFER=
      builtin zle -R
      __flux_send B
      BUFFER=$buffer
      CURSOR=$cursor
    else
      __flux_send B
    fi
  fi
  return $code
}

# `__flux_inside` is set while Flux's calls a hook of theirs. One set by
# `add-zle-hook-widget` calls those it found there, and so Flux's
# again, which then does nothing: else the two would call each other
# without end.
__flux_line_init() {
  if [[ -z ${__flux_inside-} ]]; then
    __flux_end_prompt $? && :
  fi
}

# Looked at before each prompt, and again after their hooks, as a
# person's files or a theme may set their own at any time. Theirs is
# kept, and called after Flux's. Not done as this file is read: the
# line editor picks vi's keys or emacs' by EDITOR as it is loaded,
# which the person's files have yet to set.
__flux_watch_line() {
  if [[ -o zle && ${(t)widgets} == association*special ]]; then
    case ${widgets[zle-line-init]-} in
      (user:__flux_line_init|user:__flux_line_init_beside) ;;
      ('') builtin zle -N zle-line-init __flux_line_init ;;
      (*)
        builtin zle -A zle-line-init __flux_their_line_init
        builtin zle -N zle-line-init __flux_line_init_beside
        ;;
    esac
  fi
}

typeset -g __flux_folder= __flux_hooks_run= __flux_prompted= __flux_runs= __flux_word=
typeset -gF __flux_started=0
builtin zmodload -F -s zsh/datetime p:EPOCHREALTIME
__flux_keep_hooks
# For the first prompt, should their files set the hooks anew.
__flux_ask_after_hooks 0 ''
