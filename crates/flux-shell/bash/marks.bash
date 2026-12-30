# The marks Flux reads from bash: see `flux-marks`, `read.rs`, for what
# each one says. Flux's `bashrc` reads this after the person's own
# files, with no alias in force. It is written for bash 3.2, which a
# Mac has as `/bin/bash`, and for each one since.

# What it does not do, or shows:
# - bash has no list of hooks. Flux's are the first and the last of
#   PROMPT_COMMAND, with the person's between, and a DEBUG trap, with
#   theirs after it. Each is put right before the next prompt where a
#   file or a line of theirs set it anew: the one prompt after a line
#   that sets PROMPT_COMMAND has no marks, and that line is said to
#   end when the command after it has. A DEBUG trap they set shows in
#   `trap -p` with Flux's in front.
# - bash calls a DEBUG trap for no line that is only a function's
#   definition, and one older than 4 for none that is only a `[[` or
#   a `((`: such a line starts and ends no command. The names are
#   listed after it all the same.
# - A function of theirs bound to a key with `bind -x` is taken for a
#   command in a bash older than 4, which does not say what it is.
# - PS1 draws nothing while a prompt is there, as Flux draws its own
#   header above it, and is theirs again for a command and for their
#   PROMPT_COMMAND. PS2 has a mark in front of theirs, for good: the
#   one that says a line goes on. PS1 holds it too, and says it where
#   bash draws PS1 a second time for one line, as a bash older than 4
#   does for the rest of a line Flux submitted.
# - A prompt that is drawn again (Ctrl+L, a new width) sends nothing,
#   but for that mark, which is sent again and says no more than it
#   did. With no line editor (`set +o emacs +o vi`) nothing says
#   where typing starts.
# - `$PIPESTATUS` is one code, `$?`, in their PROMPT_COMMAND and at
#   the prompt. `$?` and `$_` are as the command left them.
# - A command's line is the one Flux submitted. One typed at bash's
#   own line is the one bash put in its history, and where it put none
#   there (HISTCONTROL, HISTIGNORE, `set +o history`) it is not said.
# - The shell forks before each command, to read its history, and
#   after each, to list the names, and at a prompt no command came
#   before, for the history again: some twenty milliseconds a command
#   where the search path has three thousand programs, as bash has no
#   way to learn that a folder has changed without listing it.
# - A run time is whole seconds before bash 5.
# - Two keys that no keyboard has are bound in the three keymaps a
#   line is typed in. Each stands for keys that begin with Ctrl+X:
#   Ctrl+X Ctrl+^ and Ctrl+X Ctrl+_, as a bash older than 4.3 calls a
#   function from no key longer than two, and Ctrl+X Ctrl+] and a
#   digit. Those are theirs no longer. None begins with Escape: with
#   vi's keys an old bash reads one that a key stands for as the
#   Escape key itself.
# - A bash older than 4 hands no function its line. There what was
#   typed ahead of a prompt is erased when Flux asks for it, and is not
#   handed back; a line Flux submits is typed in key by key, and one of
#   several rows is run row by row, each a command of its own. It also
#   goes down a row before it calls a key's function: the cursor is put
#   back up, which is a row too high where the line was on two.
# - A line that bash asks about before it runs (`shopt -s histverify`)
#   is said to be taken, and waits on bash's own line.
# - Where the end of what Flux sent is lost on the way, bash waits a
#   second for it.

# How a mark leaves: whole, in one write, to the terminal itself, as
# a person may have sent the shell's own output to a file. What is
# before the signature is $1, and what is after it, `;` and all, $2.
__flux_send() {
  local mark="133;$1;flux=$__flux_nonce;${2-}"
  { builtin printf '\e]%s%d\e\\' "$mark" ${#mark} >/dev/tty; } 2>/dev/null
}

# Into REPLY, byte by byte. Most of what is said needs none escaped,
# and is looked at whole first.
__flux_escape() {
  local LC_ALL=C
  REPLY=$1
  case $1 in
    *[!\ -\$\&-:\<-~]*) ;;
    *) return 0 ;;
  esac
  local i byte code
  REPLY=
  for ((i = 0; i < ${#1}; i++)); do
    byte=${1:i:1}
    case $byte in
      [\ -\$\&-:\<-~]) REPLY+=$byte ;;
      *)
        # bash 3.2 says a byte over 127 as a number below none.
        builtin printf -v code '%d' "'$byte"
        builtin printf -v byte '%%%02X' $((code & 255))
        REPLY+=$byte
        ;;
    esac
  done
}

# $1 cut at each $2 into the words of `__flux_words`, with no name of a
# file put in the place of a `*`. A long string is taken apart so, and
# put together again by `printf` or `$*`: bash 3.2 takes twenty seconds
# to change each newline in twenty thousand bytes with `${1//…}`.
__flux_split() {
  local IFS=$2 off=
  if [[ $- != *f* ]]; then
    off=1
    builtin set -f
  fi
  __flux_words=($1)
  if [[ -n $off ]]; then
    builtin set +f
  fi
}

# `%` and two hex digits to the byte, into REPLY: each `%` is made what
# `%b` reads as a byte by its number. Flux sends no `\` as it is.
__flux_unescape() {
  REPLY=$1
  if [[ $1 == *%* ]]; then
    __flux_split "$1" %
    builtin printf -v REPLY '%s\\x' "${__flux_words[@]}"
    builtin printf -v REPLY '%b' "${REPLY%\\x}"
    __flux_words=()
  fi
}

# Milliseconds where bash has a clock that fine, and seconds as
# thousands where it has not, into REPLY.
__flux_now() {
  if [[ -n ${EPOCHREALTIME-} ]]; then
    REPLY=${EPOCHREALTIME//[!0-9]/}
    REPLY=$((REPLY / 1000))
  else
    REPLY=$((SECONDS * 1000))
  fi
}

# The first of PROMPT_COMMAND. $1 is `$_`, and what this leaves there;
# `$?` is the command's, and what this returns: their own PROMPT_COMMAND
# sees both as the command left them.
__flux_precmd() {
  local code=$? REPLY
  __flux_at_prompt=
  __flux_give_prompt_back
  if [[ -n $__flux_runs ]]; then
    __flux_runs=
    __flux_ran=1
    local said=
    __flux_now
    # A clock set back in the meantime gives no time.
    if ((REPLY >= __flux_started)); then
      said="ms=$((REPLY - __flux_started));"
    fi
    __flux_send "D;$code" "$said"
  fi
  # The trap is called for the last of PROMPT_COMMAND, if it is there
  # still.
  __flux_trapped=
  builtin : "$1"
  return $code
}

# The last of PROMPT_COMMAND, after all of theirs: a theme sets PS1
# from there.
__flux_postcmd() {
  local REPLY
  # A second time for one prompt, where this was put in twice.
  if [[ -n $__flux_at_prompt ]]; then
    return 0
  fi
  __flux_keep_hooks
  __flux_take_prompt
  if [[ $PWD != "$__flux_folder" ]]; then
    __flux_escape "$PWD"
    __flux_send F "folder=$REPLY;"
    __flux_folder=$PWD
  fi
  # A line that is only a function's definition began no command, and
  # is in the history all the same: the names are listed for it, and
  # it is not taken for the line of a later command that is not there.
  if [[ -z $__flux_ran ]]; then
    __flux_last_entry
    if [[ -n $REPLY && ${REPLY%%[!0-9]*} != "$__flux_entry" ]]; then
      __flux_entry=${REPLY%%[!0-9]*}
      __flux_ran=1
    fi
  fi
  if [[ -n $__flux_ran ]]; then
    __flux_ran=
    __flux_say_names
  fi
  __flux_stayed=
  # PS1 counts how often it was drawn, where bash lets it.
  if builtin shopt -q promptvars; then
    __flux_shown=0
  else
    __flux_shown=1
  fi
  __flux_send A
  if [[ -o emacs || -o vi ]]; then
    __flux_bind_keys
    __flux_send B
  fi
  # The next command the trap is called for after the prompt is drawn
  # is the person's. What they put after this in PROMPT_COMMAND runs
  # before it is drawn, and is put before this by the next prompt.
  __flux_at_prompt=1
}

# Theirs is set anew by a theme before each prompt, so it is taken
# after all of them. It may be away still, where a line of theirs ran
# no PROMPT_COMMAND of Flux's: it is then one set since, if one was.
__flux_take_prompt() {
  local first= rest=$__flux_goes_on
  # Where a person has bash put no variable in a prompt, the words
  # that count would be shown.
  if builtin shopt -q promptvars; then
    first=$__flux_first rest=$__flux_rest
  fi
  if [[ -z $__flux_prompt_away || ${PS1-} != "$first" ]]; then
    __flux_their_prompt=${PS1-}
  fi
  __flux_prompt_away=1
  PS1=$first
  if [[ ${PS2-} != "$rest"* ]]; then
    local theirs=${PS2-}
    theirs=${theirs//"$__flux_rest"/}
    PS2=$rest${theirs//"$__flux_goes_on"/}
  fi
}

__flux_give_prompt_back() {
  if [[ -n $__flux_prompt_away ]]; then
    __flux_prompt_away=
    PS1=$__flux_their_prompt
  fi
}

# PROMPT_COMMAND is one line of commands, or since bash 5.1 a list of
# them. Flux's two are put back at its ends where they are not there,
# and theirs is kept between as it is. A bash that runs no list runs
# the first of one, and the two are put in that.
__flux_keep_hooks() {
  local first=$__flux_hook_first last=$__flux_hook_last end=$'\n' one REPLY
  # A copy is counted: where an unset variable is an error, bash
  # takes the count of one that is no list for one.
  if [[ -n $__flux_runs_a_list && -n ${PROMPT_COMMAND+set} ]]; then
    local -a all theirs
    all=("${PROMPT_COMMAND[@]}") theirs=()
    if ((${#all[@]} > 1)); then
      if [[ ${all[0]} == "$first" && ${all[${#all[@]} - 1]} == "$last" ]]; then
        return 0
      fi
      for one in "${all[@]}"; do
        __flux_theirs "$one"
        if [[ -n $REPLY ]]; then
          theirs+=("$REPLY")
        fi
      done
      PROMPT_COMMAND=("$first" "${theirs[@]}" "$last")
      return 0
    fi
  fi
  one=${PROMPT_COMMAND-}
  if [[ $one == "$first$end"*"$end$last" || $one == "$first$end$last" ]]; then
    return 0
  fi
  __flux_theirs "$one"
  PROMPT_COMMAND=$first$end${REPLY:+$REPLY$end}$last
}

# $1 with neither of Flux's two in it, into REPLY.
__flux_theirs() {
  local end=$'\n'
  REPLY=${1//"$__flux_hook_first$end"/}
  REPLY=${REPLY//"$end$__flux_hook_last"/}
  REPLY=${REPLY//"$__flux_hook_first"/}
  REPLY=${REPLY//"$__flux_hook_last"/}
}

# Flux's first, then theirs as they wrote it, each on a line of its
# own, into `__flux_trap`. $1 is what `trap -p DEBUG` printed.
__flux_chain() {
  local ours='__flux_debug "$_"' theirs=$1
  theirs=${theirs#"trap -- '"}
  theirs=${theirs%"' DEBUG"}
  theirs=${theirs//"'\''"/"'"}
  theirs=${theirs#"$ours"}
  theirs=${theirs#$'\n'}
  __flux_trap=$ours${theirs:+$'\n'$theirs}
}

# Called before each command of a line, and before much else: each
# part of PROMPT_COMMAND, a function a key is bound to, what completes
# a word. The first after a prompt that is none of those is the
# person's command. $1 is `$_`, and what this leaves there.
__flux_debug() {
  local code=$?
  __flux_trapped=1
  if [[ ${PROMPT_COMMAND-} != "$__flux_hook_first"* ]]; then
    __flux_keep_hooks
  fi
  if [[ -n $__flux_at_prompt && $__flux_shown != 0 && -z ${COMP_LINE-} && -z ${READLINE_POINT+set} && $BASH_COMMAND != __flux_* ]]; then
    __flux_at_prompt=
    __flux_give_prompt_back
    __flux_start_command
  fi
  builtin : "$1"
  return $code
}

# The last line of the history with its number before it, as bash
# prints it, into REPLY: a fork, as bash says neither any other way.
__flux_last_entry() {
  REPLY=$(HISTTIMEFORMAT= builtin history 1 2>/dev/null)
  REPLY=${REPLY#"${REPLY%%[![:space:]]*}"}
}

# The bound is `MOST_BYTES` of `flux-marks`.
__flux_start_command() {
  local REPLY entry number said= line=$__flux_sent known=$__flux_sent_one
  __flux_sent= __flux_sent_one=
  __flux_last_entry
  entry=$REPLY
  number=${entry%%[!0-9]*}
  if [[ -n $number && $number != "$__flux_entry" ]]; then
    __flux_entry=$number
    # What Flux sent was not whole, and the person ended it.
    if [[ -z $known ]] || ((__flux_shown > 1)); then
      line=${entry#"$number"}
      line=${line:2}
      known=1
    fi
  elif ((__flux_shown > 1)); then
    known=
  fi
  if [[ -n $known ]]; then
    local LC_ALL=C
    if ((${#line} > 65536)); then
      said='line-too-long;'
    else
      __flux_escape "$line"
      said="line=$REPLY;"
    fi
  fi
  __flux_send C "$said"
  __flux_runs=1
  __flux_now
  __flux_started=$REPLY
}

# Every name this shell can run, for the colors of what is typed: said
# at the first prompt, and again after a command where one is new or
# gone. Names alone, and never what an alias stands for. One of a
# completion's own functions (`_git`) is typed by nobody, and a name
# with a blank or a quote in it by nobody as it is: the pattern keeps
# the rest, and needs `extglob` for as long as it is read. It keeps
# none with a `%` either, so that no byte of the list needs escaping,
# which bash does a byte at a time.
__flux_say_names() {
  local names off=
  if ! builtin shopt -q extglob; then
    off=1
    builtin shopt -s extglob
  fi
  names=$(builtin compgen -c -X '!@([][A-Za-z0-9.+:@,/=!?{}~^])*([][A-Za-z0-9._+:@,/=!?{}~^-])' 2>/dev/null)
  if [[ -n $off ]]; then
    builtin shopt -u extglob
  fi
  if [[ $names != "$__flux_names" ]]; then
    __flux_names=$names
    __flux_split "$names" $'\n'
    local IFS=' '
    __flux_escape "${__flux_words[*]-}"
    __flux_words=()
    __flux_send N "names=$REPLY;"
  fi
}

# The two keys only Flux sends (`flux-shell`, `line_keys.rs`), in each
# keymap a line begins in, before each prompt is said to have ended, as
# a file of theirs may have set the keys anew. Each stands for two
# more: a short one, which calls the function that reads what came
# with it, and one that function binds to what is to be done next, as
# no function can run a line.
__flux_bind_keys() {
  local map
  __flux_then ''
  for map in emacs vi-insert vi-command; do
    builtin bind -m $map '"\e[=133;1~": "\C-x\C-^\C-x\C-]4"' 2>/dev/null
    builtin bind -m $map '"\e[=133;2~": "\C-x\C-_\C-x\C-]4"' 2>/dev/null
    builtin bind -m $map -x '"\C-x\C-^": __flux_key submit "$_"' 2>/dev/null
    builtin bind -m $map -x '"\C-x\C-_": __flux_key hand_back "$_"' 2>/dev/null
    builtin bind -m $map '"\C-x\C-]5": quoted-insert' 2>/dev/null
    builtin bind -m $map '"\C-x\C-]6": kill-whole-line' 2>/dev/null
    builtin bind -m $map '"\C-x\C-]7": accept-line' 2>/dev/null
  done
  # A line typed in with vi's keys in their command mode would be read
  # as commands: there the line is erased, and then typed as text.
  builtin bind -m vi-command '"\C-x\C-]6": "\C-x\C-]8\C-x\C-]9"' 2>/dev/null
  builtin bind -m vi-command '"\C-x\C-]8": kill-whole-line' 2>/dev/null
  builtin bind -m vi-command '"\C-x\C-]9": vi-insertion-mode' 2>/dev/null
}

# What the key after a short one stands for, in each keymap, as a line
# with vi's keys may be in either of two when it comes: $1 is the keys
# it is read as.
__flux_then() {
  local map
  for map in emacs vi-insert vi-command; do
    builtin bind -m $map "\"\C-x\C-]4\": \"$1\"" 2>/dev/null
  done
}

# Each says which submit was taken last, as the word of that one may
# have been broken on its way by what a job printed.
__flux_reply() {
  __flux_send R "to=$1;last=$__flux_taken;$2;"
}

# What was handed back is kept until it is known to have come, over
# any number of prompts. $1 is the first ask whose text has not, if
# one has not: what was handed to those before it is let go, and the
# rest is put in REPLY.
__flux_let_go() {
  while ((${#__flux_asks[@]})) && [[ -z $1 || ${__flux_asks[0]} -lt $1 ]]; do
    __flux_asks=("${__flux_asks[@]:1}")
    __flux_handed=("${__flux_handed[@]:1}")
  done
  local IFS=
  # With a word for where it is empty: a bash older than 4.4 takes a
  # list of nothing for a variable that is not set.
  REPLY="${__flux_handed[*]-}"
}

# Called by either short key. $1 is which, and $2 is `$_`, left there;
# `$?` is returned as it was: the line Flux submits may ask for both.
#
# What came with the key is read here, from the terminal: `NUMBER;` and
# more, each part with a `;` after it, then how many bytes that is, as a
# mark ends, and the end of a paste. A terminal drops what is over some
# thousand bytes while a command runs, the end too: then the next key
# of Flux's is read with it, and what came with that one is read here
# as well.
__flux_key() {
  local code=$? kind=$1 text tail REPLY
  __flux_then ''
  while :; do
    text= tail=
    if ! IFS= builtin read -r -s -d $'\e' -t 1 text || ! IFS= builtin read -r -s -n 5 -t 1 tail; then
      __flux_cut $kind "$text"
      break
    elif [[ $tail == '[201~' ]]; then
      __flux_took $kind "$text"
      break
    fi
    __flux_cut $kind "$text"
    if [[ $tail != '[=133' ]] || ! IFS= builtin read -r -s -n 3 -t 1 tail; then
      break
    fi
    case $tail in
      ';1~') kind=submit ;;
      ';2~') kind=hand_back ;;
      *) break ;;
    esac
  done
  # A bash that hands no function its line went down a row to call
  # this one, and draws its line again where the cursor is.
  if [[ -z ${READLINE_POINT+set} ]]; then
    { builtin printf '\e[A' >/dev/tty; } 2>/dev/null
  fi
  builtin : "$2"
  return $code
}

# What came is not whole. The number it came with is said where it can
# be read.
__flux_cut() {
  local number=
  if [[ $2 == [0-9]*\;* ]]; then
    number=${2%%;*}
  fi
  if [[ $1 == hand_back && -n $__flux_at_prompt ]]; then
    __flux_stayed=1
  fi
  __flux_reply "${number##*[!0-9]*}" cut
}

# The parts of what came, where the count after them is theirs, and
# the prompt is one for a command: else the reply says which it is not,
# and nothing is done.
__flux_took() {
  local count=${2##*;} parts number awaited rest
  parts=${2%"$count"}
  rest=${parts#*;}
  number=${parts%%;*}
  awaited=${rest%%;*}
  rest=${rest#*;}
  if [[ $1 == submit ]]; then
    if [[ $rest != *\; || ${rest%;} == *\;* ]]; then
      count=
    fi
  elif [[ -n $rest ]]; then
    count=
  fi
  if [[ $count != "${#parts}" || -z $number || $number == *[!0-9]* || $awaited == *[!0-9]* ]]; then
    __flux_cut $1 "$2"
  elif [[ -z $__flux_at_prompt ]] || ((__flux_shown != 1)); then
    __flux_reply $number not-at-a-prompt
  else
    __flux_$1 $number "$awaited" "${rest%;}"
  fi
}

# The line is set and accepted by bash itself. It is said to be taken
# once it is set: bash runs it when the key's function has returned.
__flux_submit() {
  local line
  __flux_let_go "$2"
  line=$REPLY
  if [[ -n $2 && -n $__flux_stayed ]]; then
    line+=${READLINE_LINE-}
  fi
  __flux_unescape "$3"
  line+=$REPLY
  __flux_set_line "$line" '\C-x\C-]7'
  __flux_let_go ''
  __flux_stayed=
  __flux_taken=$1
  # A bash that is typed its line runs one of several rows row by row,
  # each a command of its own, and its history says which.
  if [[ -n ${READLINE_POINT+set} || $line != *$'\n'* ]]; then
    __flux_sent=$line __flux_sent_one=1
  fi
  __flux_reply $1 taken
}

# One that would be past `MOST_BYTES` of `flux-marks` with what was
# kept stays where it is, as does one whose ask was cut: a submit that
# names an ask then runs it from there.
__flux_hand_back() {
  local lies=${READLINE_LINE-} line
  __flux_let_go "$2"
  line=$REPLY$lies
  local LC_ALL=C
  if ((${#line} > 65536)); then
    __flux_stayed=1
    __flux_reply $1 line-too-long
    return 0
  fi
  __flux_stayed=
  if [[ -n $lies ]]; then
    __flux_asks+=($1)
    __flux_handed+=("$lies")
  fi
  __flux_set_line '' ''
  __flux_escape "$line"
  __flux_reply $1 "line=$REPLY"
}

# bash since 4 takes the line from two variables as the key's function
# returns. One before that is typed it: its line erased, then each
# character, with a key before it that has bash take the next as it
# is. A byte over 127 is typed as it is, as that key would take the
# first of a character's and lose the next. $2 is the key that comes
# after, in the place of the one this binds.
__flux_set_line() {
  if [[ -n ${READLINE_POINT+set} ]]; then
    READLINE_LINE=$1
    READLINE_POINT=${#1}
    __flux_then "$2"
    return 0
  fi
  local i one typed='\C-x\C-]6'
  for ((i = 0; i < ${#1}; i++)); do
    one=${1:i:1}
    case $one in
      '\' | '"') typed+="\C-x\C-]5\\$one" ;;
      [[:ascii:]]) typed+="\C-x\C-]5$one" ;;
      *) typed+=$one ;;
    esac
  done
  __flux_then "$typed$2"
}

__flux_folder= __flux_names= __flux_runs= __flux_ran=1 __flux_started=0
__flux_at_prompt= __flux_shown=0 __flux_trapped=
__flux_stayed= __flux_taken= __flux_sent= __flux_sent_one= __flux_entry= __flux_trap=
__flux_prompt_away= __flux_their_prompt=
__flux_asks=() __flux_handed=() __flux_words=()

# The mark that says a line goes on, made once. A prompt is drawn from
# words that count how often it was drawn for one line: PS1 says
# nothing the first time and the mark after that, and PS2 the mark each
# time. Not yet drawn, no command of theirs can have begun; more than
# once drawn, the prompt is none for a command. The
# mark is between the two bytes that tell bash it takes no room, as
# bash reads `\[` in a prompt's own words and not in a variable's.
__flux_goes_on="133;S;flux=$__flux_nonce;"
__flux_goes_on="$__flux_goes_on${#__flux_goes_on}"
__flux_says=('' $'\001\e]'"$__flux_goes_on"$'\e\\\002')
__flux_goes_on="\[\e]$__flux_goes_on\e\\\\\]"
__flux_first='${__flux_says[__flux_shown++ > 0]}'
__flux_rest='${__flux_says[(__flux_shown += 2) > 0]}'

# In a function, as a REPLY of theirs is not Flux's to set.
__flux_begin() {
  local REPLY
  __flux_last_entry
  __flux_entry=${REPLY%%[!0-9]*}
}
__flux_begin
builtin unset -f __flux_begin

# The last of PROMPT_COMMAND, run as its own words and not in a
# function: bash shows a function no DEBUG trap, and puts back the one
# that was there when it returns. So the trap is looked at and set
# here, where Flux's was not called for this very line. That is so at
# the first prompt, as a file that is read is shown none either. The
# `\` before a name keeps an alias of theirs out, which bash would put
# in as it reads these words, each time.
__flux_hook_first='__flux_precmd "$_"'
__flux_hook_last='\eval "$__flux_last"'
__flux_runs_a_list=
if ((BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] >= 501)); then
  __flux_runs_a_list=1
fi
__flux_last='[[ -n $__flux_trapped ]] || { __flux_chain "$(\builtin trap -p DEBUG)"; \builtin trap -- "$__flux_trap" DEBUG; }; __flux_postcmd'
__flux_keep_hooks
