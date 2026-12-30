#!/bin/sh
# Daruma in Blood launcher for the macOS app bundle.
#
# Blood is a command-line tool, so the launcher opens Terminal on a generated
# run script that prints the CLI's usage and leaves a login shell for trying
# commands. Each launch gets its own temp directory for the run script and a
# done marker; the launcher waits until the shell exits so the bundle keeps
# its red Blood icon in the Dock while you test.
set -eu

HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
BIN="$HERE/daruma-blood"
RUN_DIR=$(mktemp -d "${TMPDIR:-/tmp}/daruma-in-blood.XXXXXX")
RUN="$RUN_DIR/launch.command"
DONE="$RUN_DIR/done"
trap 'rm -rf "$RUN_DIR"' EXIT HUP INT TERM

quote() {
  printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"
}

ARGS=""
for a in "$@"; do
  ARGS="$ARGS $(quote "$a")"
done

: > "$DONE"
{
  printf '#!/bin/sh\n'
  printf '%s\n' 'DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)'
  printf '%s\n' "trap 'rm -rf \"\$DIR\"' EXIT HUP INT TERM"
  printf '%s\n' 'rm -f "$DIR/launch.command"'
  printf '%s\n' 'export PATH="$HOME/.local/bin:/usr/local/bin:/opt/homebrew/bin:$PATH"'
  printf '%s\n' 'cd "$HOME"'
  printf '%s\n' 'clear'
  printf '%s\n' "printf 'Daruma in Blood\\n\\n'"
  printf '%s%s\n' "$(quote "$BIN")" "$ARGS"
  printf '%s\n' "printf '\\nTry: daruma-blood chords --edo 31 --root 124  ·  daruma-blood tune 31  ·  daruma-blood spiral 12 --keys\\n\\n'"
  printf '%s\n' '"${SHELL:-/bin/zsh}" -l'
} > "$RUN"
chmod +x "$RUN"

open -a Terminal "$RUN" || exit 1
# Wait for Terminal to start the run script, which removes itself, so a
# .command that never runs cannot leave this app stuck in the Dock forever.
i=0
while [ -e "$RUN" ] && [ "$i" -lt 15 ]; do
  sleep 1
  i=$((i + 1))
done
if [ -e "$RUN" ]; then
  echo "daruma-blood-launcher: Terminal did not start the run script" >&2
  exit 1
fi
while [ -e "$DONE" ]; do sleep 1; done
