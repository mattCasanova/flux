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
# - Their PROMPT and RPROMPT are empty while a prompt is there, as Flux
#   draws its own header above it, and are theirs again for a command
#   and for the hooks on their two lists: not for a widget, nor for a
#   function of theirs named `preexec`, or `precmd` after a line that ran
#   nothing, as zsh calls those before either list. One that a widget
#   sets there and then draws (a theme that works its prompt out in the
#   background) is shown until the next and kept no longer. One they
#   made readonly stays, under the header. PROMPT2 and the rest stay as
#   they are.
# - PROMPT_SP is off, whatever they set: zsh would write a `%` and
#   blanks to the row's end after output that ends no line, before any
#   hook runs, and so into the command's block. Flux puts what comes
#   next on a row of its own by itself.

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
# Of the hooks before a command the first gives their prompt back, and
# the last says its start, which is said if the command runs: a hook
# that fails there stops the command too.
# Both lists are put right before each prompt, whatever was done to
# them.
__flux_keep_hooks() {
  if [[ ${precmd_functions[1]-} != __flux_precmd ]]; then
    precmd_functions=(__flux_precmd "${(@)precmd_functions:#__flux_precmd}")
  fi
  if [[ ${preexec_functions[1]-} != __flux_before_theirs || ${preexec_functions[-1]-} != __flux_preexec ]]; then
    preexec_functions=(__flux_before_theirs "${(@)preexec_functions:#(__flux_before_theirs|__flux_preexec)}" __flux_preexec)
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
  # The option is set here, as in a function of ours it would be ours.
  builtin sched +0 "case x in x) __flux_after_hooks; builtin unsetopt prompt_sp;; esac 2>/dev/null; $again"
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
  __flux_give_prompt_back
  __flux_end_command $1
  __flux_ask_after_hooks "$@"
  __flux_watch_line
}

# Theirs is set anew by a theme's hook before each prompt, so it is taken
# after all of them. It may be away still, where the list of hooks was
# set anew: it is then one that a hook has set since, if one has.
__flux_take_prompt() {
  if [[ -z $__flux_prompt_away || -n ${PROMPT-} ]]; then
    __flux_their_prompt=${PROMPT-}
  fi
  local right=${RPROMPT-}${RPS1-}
  if [[ -z $__flux_prompt_away || -n $right ]]; then
    __flux_their_rprompt=${RPROMPT-${RPS1-}}
  fi
  __flux_prompt_away=1
  __flux_set PROMPT ''
  __flux_set_right ''
}

# To set one they made readonly would end every function under way, and
# no mark would be sent.
__flux_set() {
  if [[ ${(Pt)1} != *readonly* ]]; then
    builtin typeset -g "$1=$2"
  fi
}

# It has two names, and each is there only where it was set by that one.
# One they never set stays not set.
__flux_set_right() {
  if (( ${+RPROMPT} )); then
    __flux_set RPROMPT "$1"
  elif (( ${+RPS1} )); then
    __flux_set RPS1 "$1"
  fi
}

# In the place of one a widget has set meanwhile: a theme that builds on
# what is there would else build on its own, without theirs.
__flux_give_prompt_back() {
  if [[ -n $__flux_prompt_away ]]; then
    __flux_prompt_away=
    __flux_set PROMPT "$__flux_their_prompt"
    __flux_set_right "$__flux_their_rprompt"
  fi
}

__flux_before_theirs() {
  builtin trap - DEBUG
  __flux_give_prompt_back
}

# A hook that fails ends the hooks after it, and this waits: it is
# then run at the prompt, when the line editor has done its work.
__flux_after_hooks() {
  builtin trap - DEBUG
  if [[ -n $__flux_hooks_run ]]; then
    __flux_take_prompt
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
      # Theirs is drawn already: it is drawn again as none, and out
      # before the mark that says where it starts.
      __flux_take_prompt
      builtin zle reset-prompt
      builtin zle -R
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
typeset -g __flux_prompt_away= __flux_their_prompt= __flux_their_rprompt=
typeset -gF __flux_started=0
builtin zmodload -F -s zsh/datetime p:EPOCHREALTIME
__flux_keep_hooks
# For the first prompt, should their files set the hooks anew.
__flux_ask_after_hooks 0 ''
