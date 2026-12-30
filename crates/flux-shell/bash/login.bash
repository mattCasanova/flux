# How Flux starts a bash that is to be a login shell: this file is run
# by that bash, in POSIX mode, where it reads no file of anyone's, and
# becomes the shell itself. $1 is Flux's `bashrc`, $2 the name a login
# shell goes by (`-bash`), and $3 the bash.
#
# A login bash reads no `--rcfile`. One since 4 that is started in
# POSIX mode reads the file `ENV` names and nothing else, login shell
# or not: so it is a true login shell, and Flux's file turns the mode
# off before it reads the person's. Kitty and Ghostty start bash so. A
# Mac's own bash, 3.2, reads no `ENV` in that mode, login shell or not,
# and would be left in it: an older bash is started as no login shell,
# and Flux's file reads what one reads.
#
# bash reads `ENV` as words of its own, so a path with one of the three
# characters it would take for more goes the older way too.

unset FLUX_BASH_ENV
case $1 in
  *[\$\`\\]*) ;;
  *)
    if [ "${BASH_VERSINFO:-0}" -ge 4 ]; then
      # Theirs, for the `sh` they start, is given back by Flux's file.
      if [ -n "${ENV+set}" ]; then
        FLUX_BASH_ENV=$ENV
        export FLUX_BASH_ENV
      fi
      ENV=$1
      FLUX_BASH_LOGIN=env
      export ENV FLUX_BASH_LOGIN
      exec -a "$2" "$3" --posix
    fi
    ;;
esac
FLUX_BASH_LOGIN=read
export FLUX_BASH_LOGIN
exec "$3" --rcfile "$1"
