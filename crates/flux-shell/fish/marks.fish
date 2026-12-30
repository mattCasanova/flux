# The marks Flux reads from fish: see `flux-marks`, `read.rs`, for what
# each one says. fish reads this after the person's own config, by
# the command Flux starts it with.

# What it does not do, or shows:
# - The nonce is in the environment while the person's config runs,
#   and is seen by any program that config starts. After that it is in
#   a variable of the shell's, which `set` lists: fish hides none. It
#   keeps out text sent to the screen, and not the person's own
#   programs.
# - Flux starts fish with `--features no-query-term`: it does not ask
#   its terminal for the background, where the cursor is, or what the
#   terminal is, so it does not fit its colors to a light or a dark
#   screen by itself. A fish that asks waits for the answer at each
#   prompt, and a paste that comes meanwhile is played back out of its
#   place (4.9.3): the line Flux hands over would be typed in as text.
# - A fish older than 4 sends no mark, and its pane is a plain
#   terminal: it reads a paste one key at a time, and Flux's line would
#   be typed in. Nothing older than 4.9 has been tried.
# - What the person's own `fish_postexec` handlers print comes before
#   the mark that ends the command, and what their `fish_prompt`
#   handlers print before the prompt's start: fish calls each event's
#   handlers in the order they were made, and theirs were made first.
# - After output that ends no line fish writes its own sign of that
#   and goes to the next row. That is after the command's end and
#   before the prompt's start, and cannot be turned off.
# - `fish_prompt`, `fish_right_prompt` and `fish_mode_prompt` are
#   Flux's, and draw nothing, as Flux draws its own header above the
#   prompt. The person's are gone for as long as the shell runs. One
#   they define at the prompt after that is drawn.
# - A prompt that is drawn again (Ctrl+L, a new width, `commandline -f
#   repaint`) sends nothing: fish tells of a new prompt by an event,
#   and of one drawn again by none.
# - A line typed at fish itself that does not parse: fish writes what
#   is wrong under it and draws the line again lower down, with no
#   mark. A line Flux submits is looked at first, and one that does not
#   parse or is not whole is put on fish's own line and not run: the
#   mark for a line that goes on is sent, and the person ends it there.
# - Two keys that no keyboard has are bound in every mode, and fish's
#   own function for a paste has Flux's in front of it. A paste that
#   comes after neither key goes to theirs as it came.
# - Inside fish's own `read` both keys are bound as at a prompt. The
#   line there is the person's answer to a program: it is left as it
#   is, and Flux is told this is no prompt.
# - The line is said to be handed back a moment before fish has drawn
#   its row empty: a function cannot have fish draw before it returns.
# - Where the end of what Flux sent is lost on the way, fish takes all
#   that is typed after it for more of the paste, until the next one
#   ends. That is fish's own, and those keys are lost.

set -g __flux_nonce $FLUX_NONCE
set -e FLUX_NONCE

if not status is-interactive
    or test -z "$__flux_nonce"
    or test (string split -f1 . -- $version) -lt 4 2>/dev/null
    or not functions -q __fish_paste
    set -e __flux_nonce
    return 0
end

# How a mark leaves: whole, in one write, to the terminal itself, as
# a person may have sent the shell's own output to a file. What is
# before the signature is $argv[1], and what is after it, `;` and all,
# $argv[2]. Every part is ASCII by now, so its characters are its
# bytes.
function __flux_send
    set -l mark "133;$argv[1];flux=$__flux_nonce;$argv[2]"
    printf '\e]%s%s\e\\' $mark (string length -- $mark) >/dev/tty 2>/dev/null
end

# How many bytes what was escaped is of: each `%` stands with its two
# digits for one.
function __flux_bytes
    set -l escapes (string split '%' -- $argv[1])
    math (string length -- "$argv[1]") - 2 x \( (count $escapes) - 1 \)
end

function __flux_say_folder
    if test "$PWD" != "$__flux_folder"
        set -g __flux_folder $PWD
        __flux_send F "folder=$(string escape --style=url -- $PWD);"
    end
end

# Every name this shell can run, for the colors of what is typed: said
# at the first prompt, and again where one is new or gone. Names alone,
# and never what an abbreviation stands for. Listing them takes some
# twenty milliseconds, so it is done only where a folder on PATH has
# changed, or the functions or abbreviations have. A name with a blank
# or a quote in it is typed by nobody as it is.
function __flux_say_names
    set -l now "$PATH" (path mtime -- $PATH 2>/dev/null) (functions -n) (abbr --list)
    if test "$now" != "$__flux_names"
        set -g __flux_names "$now"
        set -l files $PATH/*
        set -l names (path filter -x -t file -- $files 2>/dev/null | path basename)
        set -a names (builtin -n) (functions -n) (abbr --list)
        set names (string match -r -- '^[A-Za-z0-9._+:@,/%=!?\[\]{}~^-]+$' $names | path sort -u)
        __flux_send N "names=$(string escape --style=url -- "$names");"
    end
end

# The two keys only Flux sends (`flux-shell`, `line_keys.rs`), in
# every mode, as a line may begin in any. Bound before each prompt, as
# a change of key bindings takes every one away. Each says what the
# paste that comes next is.
function __flux_bind_keys
    for mode in default insert visual replace replace_one (bind --list-modes)
        bind -M $mode \e\[983345u '__flux_expect submit'
        bind -M $mode \e\[983346u '__flux_expect hand_back'
    end
end

function __flux_expect
    set -g __flux_expects $argv[1]
end

# After the person's own handlers, as it was made after theirs.
function __flux_before_command --on-event fish_preexec
    set -l line $argv[1]
    set -l said
    if test -n "$line"
        set -l escaped (string escape --style=url -- $line)
        # The bound is `MOST_BYTES` of `flux-marks`.
        if test (__flux_bytes "$escaped") -gt 65536
            set said 'line-too-long;'
        else
            set said "line=$escaped;"
        end
    end
    __flux_send C "$said"
    set -g __flux_runs 1
end

function __flux_after_command --on-event fish_postexec
    set -l code $status
    if test -n "$__flux_runs"
        set -g __flux_runs
        __flux_send "D;$code" "ms=$CMD_DURATION;"
    end
end

# fish sends this once for each new prompt, and not for one drawn
# again. Its own prompt comes after, and is empty, so typing starts
# where the prompt does.
function __flux_before_prompt --on-event fish_prompt
    set -g __flux_expects
    set -g __flux_stayed
    __flux_say_folder
    __flux_say_names
    __flux_bind_keys
    __flux_send A
    __flux_send B
end

function fish_prompt
end

function fish_right_prompt
end

function fish_mode_prompt
end

# Each says which submit was taken last, as the word of that one may
# have been broken on its way by what a job printed.
function __flux_reply
    __flux_send R "to=$argv[1];last=$__flux_taken;$argv[2];"
end

# What lies on fish's line, escaped as a mark's part is. fish writes
# it out a row to a line, and an end of line after the last.
function __flux_line
    commandline | string escape --style=url | string join '%0A'
end

# What was handed back is kept until it is known to have come, over
# any number of prompts, escaped as it was sent. $argv[1] is the first
# ask whose text has not, if one has not: what was handed to those
# before it is let go.
function __flux_let_go
    while set -q __flux_asks[1]
        if test -n "$argv[1]"; and test $__flux_asks[1] -ge $argv[1]
            break
        end
        set -e __flux_asks[1]
        set -e __flux_handed[1]
    end
end

# What came with a key is not whole. The number it came with is said
# where it can be read.
function __flux_refuse
    set -l number (string match -r -- '^\d+(?=;)' $argv[2])
    __flux_reply "$number" $argv[1]
end

# The line is set and run by fish itself. It is said to be taken once
# it is set: fish runs it when this returns.
function __flux_submit
    set -l text $argv[1]
    if not string match -rq -- '^(?<parts>(?<number>\d+);(?<awaited>\d*);(?<line>[^;]*);)(?<count>\d+)$' $text
        or test $count -ne (string length -- $parts)
        __flux_refuse cut $text
        return
    end
    if status is-interactive-read
        __flux_reply $number not-at-a-prompt
        return
    end
    __flux_let_go $awaited
    set -l all (string join '' -- $__flux_handed)
    if test -n "$awaited"; and test -n "$__flux_stayed"
        set all "$all$(__flux_line)"
    end
    set all "$all$line"
    set -l whole
    if test -n "$all"
        set whole (string unescape --style=url -- $all | string collect)
    end
    commandline -r -- "$whole"
    __flux_let_go ''
    set -g __flux_stayed
    set -g __flux_taken $number
    __flux_reply $number taken
    # Run from here, a line that does not parse is told of with this
    # function's name and what it was sent: so fish is not asked to.
    if test -z "$whole"; or commandline --is-valid
        commandline -f execute
    else
        __flux_send S
    end
end

# One that would be past `MOST_BYTES` of `flux-marks` with what was
# kept stays where it is, as does one whose ask was cut: a submit that
# names an ask then runs it from there.
function __flux_hand_back
    set -l text $argv[1]
    if not string match -rq -- '^(?<parts>(?<number>\d+);(?<awaited>\d*);)(?<count>\d+)$' $text
        or test $count -ne (string length -- $parts)
        set -g __flux_stayed 1
        __flux_refuse cut $text
        return
    end
    if status is-interactive-read
        __flux_reply $number not-at-a-prompt
        return
    end
    __flux_let_go $awaited
    set -l lies (__flux_line)
    set -l line "$(string join '' -- $__flux_handed)$lies"
    if test (__flux_bytes "$line") -gt 65536
        set -g __flux_stayed 1
        __flux_reply $number line-too-long
        return
    end
    set -g __flux_stayed
    if test -n "$lies"
        set -a __flux_asks $number
        set -a __flux_handed $lies
        commandline -r -- ''
    end
    __flux_reply $number "line=$line"
end

# fish hands a whole paste to this function of its own. Theirs is kept
# under another name, and is handed every paste that is not Flux's.
if not functions -q __flux_their_paste
    functions -c __fish_paste __flux_their_paste
end

function __fish_paste
    if test -n "$__flux_expects"
        set -l what $__flux_expects
        set -g __flux_expects
        __flux_$what $argv[1]
        return
    end
    __flux_their_paste $argv
end

set -g __flux_folder
set -g __flux_names
set -g __flux_runs
set -g __flux_taken
set -g __flux_stayed
set -g __flux_expects
set -g __flux_asks
set -g __flux_handed
