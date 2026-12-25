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
# - Two keys that no keyboard has are bound in every keymap, for Flux to
#   set the line and to ask for it. In a keymap where Escape began no other
#   key (`command`, or one of theirs) it now waits KEYTIMEOUT for more.
#   Where a key of theirs is half typed (Ctrl+X, Ctrl+V, `f`) it takes the
#   first byte of one of Flux's, and the rest is typed on the line. In a
#   widget of theirs that runs `zle recursive-edit` a line submitted ends
#   that, is said to be taken, and is theirs to do with as they will.
# - A line that is asked about before it runs (`setopt correct`) is not said
#   to be: typed ahead, its prompt is taken to be open until it is answered.
# - `zstat` is there, and the shell looks for programs anew (`rehash`) when a
#   folder on their PATH has changed.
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
  __flux_say_names
  __flux_stayed=
  __flux_send A
  __flux_prompted=1
}

# Every name this shell can run, for the colors of what is typed: said at the
# first prompt, and again where one is new or gone. Names alone, and never what
# an alias stands for. zsh keeps its list of programs from when it last looked,
# and one installed since is not on it: it looks again where a folder on PATH
# has changed. One of a completion's own functions (`_git`) is typed by nobody,
# and a name with a blank or a quote in it by nobody as it is. Where a person
# has turned `hash_list_all` off zsh lists no program at all, so it is on in
# here, and as it was once this returns.
__flux_say_names() {
  setopt local_options hash_list_all
  local REPLY
  local -a times names
  builtin zstat -A times +mtime -- ${^path}(N-/) 2>/dev/null
  if [[ "$PATH:$times" != $__flux_path ]]; then
    __flux_path="$PATH:$times"
    builtin rehash
  fi
  local all="$__flux_path:${#commands}:${(k)aliases}:${(k)saliases}:${(k)functions}"
  if [[ $all != $__flux_names ]]; then
    __flux_names=$all
    names=(${(k)commands} ${(k)builtins} ${(k)reswords} ${(k)aliases} ${(k)functions:#_*})
    names=(${(u)names:#*[^A-Za-z0-9._+:@,/%=!?\[\]{}~^-]*})
    __flux_escape "${(j: :)names}"
    __flux_send N "names=$REPLY;"
  fi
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
    __flux_bind_keys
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
  elif [[ $CONTEXT == cont ]]; then
    # The line is not whole, and the rest is read at PROMPT2.
    __flux_send S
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

# The two keys only Flux sends (`flux-shell`, `line_keys.rs`), in every
# keymap, as a line may begin in any and be left in another. Bound before
# each prompt is said to have ended, and as widgets made anew, as a plugin
# may have wrapped them. `.safe` is zsh's own, and takes none.
#
# After a `d` or its like vi's keys wait for a movement (`viopp`), take any
# widget for one, and put the line back as it was; and where a widget's name
# is being typed (`command`) no other is called. There each key first leaves
# that by a third, and is then read again.
__flux_bind_keys() {
  local map
  local -a maps=(main)
  if [[ ${(t)keymaps} == array*special ]]; then
    maps=(${keymaps:#.safe})
  fi
  builtin zle -N __flux_submit
  builtin zle -N __flux_hand_back
  for map in $maps; do
    builtin bindkey -M $map '\e[=133;1~' __flux_submit '\e[=133;2~' __flux_hand_back
  done
  for map in viopp command; do
    builtin bindkey -M $map '\e[=133;0~' send-break
    builtin bindkey -M $map -s '\e[=133;1~' '\e[=133;0~\e[=133;1~' '\e[=133;2~' '\e[=133;0~\e[=133;2~'
  done
}

# What a plugin shows after the line or colors in it was of the line that
# was there.
__flux_set_line() {
  POSTDISPLAY=
  region_highlight=()
  REGION_ACTIVE=0
  BUFFER=$1
  CURSOR=${#1}
}

# What follows one of the two keys, into REPLY, and whether it is whole and
# at a prompt for a command: else the reply says it is not, and nothing is
# done. It is `NUMBER;` and for a submit more, each part with a `;` after it,
# and then how many bytes that is, as a mark ends. $1 is what it looks like.
#
# zsh's own reader of pastes reads it, as none of it is a key. It gives up
# after a pause of KEYTIMEOUT, which a person may have at a hundredth of a
# second and which cannot be changed once the line editor has begun, and does
# not say so: it is asked again until all is there, or nothing has come for a
# second. A terminal drops what is over some thousand bytes while a command
# runs, the end too. What was sent next is then read with it, and is given
# back to be read by itself.
__flux_receive() {
  local key=$'\e[=133;' end=$'\e[201~' part number= why=
  local -i quiet=0
  REPLY=
  while (( quiet < 100 )); do
    part=
    builtin zle .bracketed-paste part
    REPLY+=$part
    if [[ $REPLY == *"$key"* ]]; then
      builtin zle -U "$key${REPLY#*"$key"}$end"
      break
    fi
    REPLY=${REPLY%"$end"}
    if __flux_is_whole "$1"; then
      break
    elif [[ -n $part ]]; then
      quiet=0
    else
      (( quiet += KEYTIMEOUT > 0 ? KEYTIMEOUT : 100 ))
    fi
  done
  REPLY=${REPLY%%$'\e'*}
  if [[ $REPLY == <->\;* ]]; then
    number=${REPLY%%;*}
  fi
  if ! __flux_is_whole "$1"; then
    why=cut
  elif [[ $CONTEXT != start ]]; then
    why=not-at-a-prompt
  else
    REPLY=${REPLY%;*}
    return 0
  fi
  __flux_reply "$number" $why
  return 1
}

# Each says which submit was taken last, as the word of that one may have been
# broken on its way by what a job printed.
__flux_reply() {
  __flux_send R "to=$1;last=$__flux_taken;$2;"
}

# What was handed back is kept until it is known to have come, over any
# number of prompts. $1 is the first ask whose text has not, if one has not:
# what was handed to those before it is let go, and the rest is put in REPLY.
__flux_let_go() {
  while (( ${#__flux_asks} )) && [[ -z $1 || $__flux_asks[1] -lt $1 ]]; do
    __flux_asks[1]=() __flux_handed[1]=()
  done
  REPLY=${(j::)__flux_handed}
}

__flux_is_whole() {
  local count=${REPLY##*;}
  [[ $count == <-> && $REPLY == ${~1}$count ]] && (( count == ${#REPLY} - ${#count} ))
}

# The line is set and accepted by zsh itself, past every widget of theirs
# but a zle-line-finish. It is said to be taken once it is accepted: after an
# interrupt before that it is not run, and not said to be.
__flux_submit() {
  builtin trap - DEBUG
  local REPLY
  __flux_receive '<->;(<->|);*;' || return 0
  local number=${REPLY%%;*}
  REPLY=${REPLY#*;}
  local awaited=${REPLY%%;*}
  # Split and joined, as a `//` for each escape takes seconds where a line
  # has thousands.
  local line=${(g::)${(j:\x:)"${(@s:%:)REPLY#*;}"}}
  __flux_let_go "$awaited"
  if [[ -n $awaited && -n $__flux_stayed ]]; then
    REPLY+=$BUFFER
  fi
  __flux_set_line "$REPLY$line"
  builtin zle .accept-line
  __flux_let_go ''
  __flux_stayed=
  __flux_taken=$number
  __flux_reply $number taken
}

# The line is gone from the screen before the mark says what it was, so it
# is never seen in two places. One that would be past `MOST_BYTES` of
# `flux-marks` with what was kept stays where it is, as does one whose ask was
# cut: a submit that names an ask then runs it from there.
__flux_hand_back() {
  builtin trap - DEBUG
  local REPLY
  if ! __flux_receive '<->;(<->|);'; then
    if [[ $CONTEXT == start ]]; then
      __flux_stayed=1
    fi
    return 0
  fi
  local number=${REPLY%%;*}
  __flux_let_go "${REPLY#*;}"
  local line=$REPLY$BUFFER
  if (( ${#line} > 65536 )); then
    __flux_stayed=1
    __flux_reply $number line-too-long
    return 0
  fi
  __flux_stayed=
  REPLY=
  if [[ -n $BUFFER ]]; then
    __flux_asks+=($number)
    __flux_handed+=("$BUFFER")
    __flux_set_line ''
    builtin zle -R
  fi
  if [[ -n $line ]]; then
    __flux_escape "$line"
  fi
  __flux_reply $number "line=$REPLY"
}

typeset -g __flux_folder= __flux_hooks_run= __flux_prompted= __flux_runs= __flux_word= __flux_stayed= __flux_taken=
typeset -ga __flux_asks=() __flux_handed=()
typeset -g __flux_prompt_away= __flux_their_prompt= __flux_their_rprompt=
typeset -g __flux_path= __flux_names=
typeset -gF __flux_started=0
builtin zmodload -F -s zsh/datetime p:EPOCHREALTIME
builtin zmodload -F -s zsh/stat b:zstat
__flux_keep_hooks
# For the first prompt, should their files set the hooks anew.
__flux_ask_after_hooks 0 ''
