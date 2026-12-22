#!/bin/sh
# Launch the installed Linux app headlessly and prove the Tauri shell reaches
# its sidecar, opens the 48 kHz output, and opens a CLAP editor at the plugin's
# size. Xvfb supplies the display; openbox gives the plugin frame a title bar
# and the window-manager close path a desktop has; PulseAudio gets a null sink,
# because the host opens the output before it serves the window. This is the
# installed-app test that the package check alone cannot do.
#
# The plugin is native/tests/fixtures/daruma-test-plugin.c, compiled against
# pinned CLAP headers by scripts/clap-fixture.sh and put on CLAP_PATH, so the
# scan finds it without writing to ~/.clap.
#
# Usage: sh scripts/smoke-linux-app.sh
#
# Needs /usr/bin/daruma and /usr/bin/edo-host from the .deb, plus Xvfb,
# openbox, PulseAudio, pactl, dbus-run-session, xdotool, xwininfo and a C
# compiler.
#
# Environment:
#   DARUMA_SMOKE_TIMEOUT=45   seconds to wait for the host connection
#   DARUMA_BIN=/usr/bin/daruma
#   EDO_HOST_BIN=/usr/bin/edo-host
#   CLAP_CACHE=<dir>          where the pinned CLAP headers are kept

set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
app=${DARUMA_BIN:-/usr/bin/daruma}
host=${EDO_HOST_BIN:-/usr/bin/edo-host}
timeout=${DARUMA_SMOKE_TIMEOUT:-45}

for tool in Xvfb openbox pulseaudio pactl dbus-run-session xdotool xwininfo cc; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "smoke-linux-app: $tool is required" >&2
    exit 1
  fi
done
[ -x "$app" ] || { echo "smoke-linux-app: $app is not installed" >&2; exit 1; }
[ -x "$host" ] || { echo "smoke-linux-app: $host is not installed" >&2; exit 1; }

# The plugin-editor checks, shared with the Flatpak smoke.
. "$here/plugin-editor-smoke.sh"

work=$(mktemp -d "${TMPDIR:-/tmp}/daruma-smoke.XXXXXX")
display=:98
pulse_dir=$work/pulse
home_dir=$work/home
xdg_dir=$work/xdg
plugins=$work/plugins
app_pid=
xvfb_pid=
openbox_pid=
failed=1

cleanup() {
  if [ -n "$app_pid" ]; then
    kill "$app_pid" 2>/dev/null || true
    wait "$app_pid" 2>/dev/null || true
  fi
  if [ -S "$pulse_dir/native" ]; then
    PULSE_SERVER="unix:$pulse_dir/native" pactl exit >/dev/null 2>&1 || true
  fi
  if [ -n "$openbox_pid" ]; then
    kill "$openbox_pid" 2>/dev/null || true
    wait "$openbox_pid" 2>/dev/null || true
  fi
  if [ -n "$xvfb_pid" ]; then
    kill "$xvfb_pid" 2>/dev/null || true
    wait "$xvfb_pid" 2>/dev/null || true
  fi
  if [ "$failed" -ne 0 ]; then
    echo "--- app log" >&2
    tail -30 "$work/app.log" 2>/dev/null >&2 || true
    echo "--- host log" >&2
    tail -30 "$home_dir/.local/state/daruma/host.log" 2>/dev/null >&2 || true
    echo "--- Xvfb log" >&2
    tail -10 "$work/xvfb.log" 2>/dev/null >&2 || true
    echo "--- openbox log" >&2
    tail -10 "$work/openbox.log" 2>/dev/null >&2 || true
    echo "--- PulseAudio log" >&2
    tail -10 "$work/pulse.log" 2>/dev/null >&2 || true
  fi
  rm -rf "$work"
}
trap cleanup EXIT HUP INT TERM

mkdir -p "$pulse_dir" "$home_dir" "$xdg_dir"
chmod 700 "$xdg_dir"

# The fixture: a 420x280 X11 CLAP instrument. It is on CLAP_PATH for this run
# only, so the test never depends on what the machine has in ~/.clap.
sh "$here/clap-fixture.sh" "$plugins"

cat >"$pulse_dir/default.pa" <<EOF
load-module module-native-protocol-unix socket=$pulse_dir/native auth-anonymous=1
load-module module-null-sink sink_name=daruma-smoke
EOF

PULSE_RUNTIME_PATH="$pulse_dir" \
  pulseaudio --daemonize=yes --exit-idle-time=-1 -n \
  -F "$pulse_dir/default.pa" --log-target=file:"$work/pulse.log"

i=0
while [ ! -S "$pulse_dir/native" ] && [ "$i" -lt 20 ]; do
  sleep 0.1
  i=$((i + 1))
done
PULSE_SERVER="unix:$pulse_dir/native" pactl info >/dev/null

Xvfb "$display" -screen 0 1600x1000x24 -nolisten tcp >"$work/xvfb.log" 2>&1 &
xvfb_pid=$!
i=0
while [ ! -S "/tmp/.X11-unix/X${display#:}" ] && [ "$i" -lt 20 ]; do
  sleep 0.1
  i=$((i + 1))
done
if ! kill -0 "$xvfb_pid" 2>/dev/null; then
  echo "smoke-linux-app: Xvfb did not start" >&2
  exit 1
fi
export DISPLAY="$display"

# The plugin frame is a normal X11 window: openbox supplies its title bar and
# turns the title-bar button into WM_DELETE_WINDOW, which is the close path the
# host reports.
openbox >"$work/openbox.log" 2>&1 &
openbox_pid=$!
sleep 1

HOME="$home_dir" \
XDG_RUNTIME_DIR="$xdg_dir" \
DISPLAY="$display" \
GDK_BACKEND=x11 \
PULSE_SERVER="unix:$pulse_dir/native" \
CLAP_PATH="$plugins" \
WEBKIT_DISABLE_COMPOSITING_MODE=1 \
WEBKIT_DISABLE_DMABUF_RENDERER=1 \
NO_AT_BRIDGE=1 \
dbus-run-session -- "$app" >"$work/app.log" 2>&1 &
app_pid=$!

host_log=$home_dir/.local/state/daruma/host.log
connected=0
i=0
while [ "$i" -lt "$timeout" ]; do
  if [ -f "$host_log" ] && grep -q 'client connected' "$host_log"; then
    connected=1
    break
  fi
  if ! kill -0 "$app_pid" 2>/dev/null; then
    break
  fi
  sleep 1
  i=$((i + 1))
done

window=
if [ "$connected" -eq 1 ]; then
  i=0
  while [ "$i" -lt 20 ]; do
    window=$(plugin_editor_window)
    [ -n "$window" ] && break
    sleep 0.25
    i=$((i + 1))
  done
fi

if [ "$connected" -ne 1 ]; then
  echo "smoke-linux-app: the app never logged 'client connected'" >&2
  exit 1
fi
window=$(plugin_editor_window)
if [ -z "$window" ]; then
  echo "smoke-linux-app: no Daruma window appeared" >&2
  exit 1
fi

sink_ok() {
  sink_inputs=$(PULSE_SERVER="unix:$pulse_dir/native" pactl list sink-inputs 2>/dev/null || true)
  printf '%s\n' "$sink_inputs" \
    | awk 'BEGIN { RS = "" } /application.name = "Daruma"/ && /48000Hz/ { found = 1 } END { exit !found }'
}

if ! sink_ok; then
  echo "smoke-linux-app: no 48 kHz Daruma sink input" >&2
  exit 1
fi

# The plugin editor: load the fixture through the real UI, open its window,
# confirm the size the plugin asked for, keep the audio running, then close it
# the way a user does.
plugin_editor_open "$display" "$host_log" 'Daruma Linux Test' 420 280
if ! sink_ok; then
  echo "smoke-linux-app: the 48 kHz sink input stopped while the editor was open" >&2
  exit 1
fi
plugin_editor_close "$display" "$host_log"

echo "smoke-linux-app: PASS (window $window, sidecar connected, 48 kHz output, 420x280 plugin editor)"
failed=0
