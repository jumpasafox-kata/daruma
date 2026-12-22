#!/bin/sh
# Install the built Flatpak and prove the sandboxed app reaches its sidecar,
# opens the 48 kHz output, and opens a CLAP editor at the plugin's size. Xvfb
# supplies the display; openbox gives the plugin frame a title bar and the
# window-manager close path. Audio gets a null sink on a private PulseAudio
# daemon when the pulseaudio command exists (containers, CI), or on the
# existing PipeWire-Pulse server otherwise; Flatpak exposes the socket through
# --socket=pulseaudio. The manifest shares the host home, so the host sidecar's
# log stays in ~/.local/state/daruma.
#
# The plugin is native/tests/fixtures/daruma-test-plugin.c, compiled against
# pinned CLAP headers by scripts/clap-fixture.sh. It is put in the home cache
# and named on CLAP_PATH inside the sandbox, because the sandbox has its own
# /tmp and only the home directory is shared.
#
# Usage: sh scripts/smoke-flatpak-app.sh
#
# Environment:
#   FLATPAK_BUNDLE=flatpak/Daruma-0.1.0-<arch>.flatpak
#   FLATPAK_REF=com.roseaudio.daruma
#   DARUMA_SMOKE_TIMEOUT=60
#   CLAP_CACHE=<dir>          where the pinned CLAP headers are kept

set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ref=${FLATPAK_REF:-com.roseaudio.daruma}
timeout=${DARUMA_SMOKE_TIMEOUT:-60}
version=$(sed -n 's/^  "version": "\(.*\)",$/\1/p' package.json | head -n 1)
arch=$(flatpak --default-arch)
bundle=${FLATPAK_BUNDLE:-flatpak/Daruma-${version}-${arch}.flatpak}

for tool in flatpak Xvfb openbox pactl xdotool xwininfo cc; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "smoke-flatpak-app: $tool is required" >&2
    exit 1
  fi
done

# A private PulseAudio daemon gives a clean test server, but desktops where
# PipeWire provides the PulseAudio socket have no pulseaudio command. There the
# existing server answers pactl and gets a null sink for the test instead.
if command -v pulseaudio >/dev/null 2>&1; then
  pulse_mode=private
elif pactl info >/dev/null 2>&1; then
  pulse_mode=host
else
  echo "smoke-flatpak-app: no pulseaudio command and no PulseAudio socket answers pactl info" >&2
  exit 1
fi

# The plugin-editor checks, shared with the .deb smoke.
. "$here/plugin-editor-smoke.sh"

if [ -f "$bundle" ]; then
  flatpak --user uninstall -y --noninteractive "$ref" >/dev/null 2>&1 || true
  if ! flatpak --user install -y --noninteractive "$bundle" >/tmp/daruma-flatpak-install.log 2>&1; then
    echo "smoke-flatpak-app: install failed" >&2
    tail -20 /tmp/daruma-flatpak-install.log >&2
    exit 1
  fi
fi
if ! flatpak info --user "$ref" >/dev/null 2>&1; then
  echo "smoke-flatpak-app: $ref is not installed; build and install it first" >&2
  exit 1
fi
# Flatpak 1.17 and later sort the permission lists, so compare single tokens
# rather than the order in the metadata (shared=ipc;network; vs network;ipc).
permissions=$(flatpak info --user --show-permissions "$ref")
has_permission() {
  printf '%s\n' "$permissions" \
    | sed -n "s/^$1=//p" \
    | tr ';' '\n' \
    | grep -Fxq "$2"
}
for want in 'shared network' 'shared ipc' 'sockets x11' 'sockets pulseaudio' 'devices dri' 'filesystems home'; do
  key=${want%% *}
  value=${want#* }
  if ! has_permission "$key" "$value"; then
    echo "smoke-flatpak-app: missing permission $key=$value" >&2
    exit 1
  fi
done

# Flatpak starts every app through bwrap. A normal desktop and GitHub's runners
# allow its namespaces; a rootful container without CAP_SYS_ADMIN does not, and
# the app then exits before it writes a log. Start a harmless command in the
# sandbox first, so that failure names its cause instead of an empty app log.
if ! sandbox_error=$(flatpak run --command=sh "$ref" -c true 2>&1); then
  echo "smoke-flatpak-app: the Flatpak sandbox did not start: $sandbox_error" >&2
  case "$sandbox_error" in
    *bwrap*|*namespace*)
      echo "smoke-flatpak-app: bwrap needs CAP_SYS_ADMIN here (for example, run the container with podman exec --privileged)" >&2
      ;;
  esac
  exit 1
fi

work=$(mktemp -d "${TMPDIR:-/tmp}/daruma-flatpak-smoke.XXXXXX")
display=:98
xdg_dir=$work/xdg
pulse_dir=$xdg_dir/pulse
plugins=${XDG_CACHE_HOME:-$HOME/.cache}/daruma-smoke/plugins
app_pid=
xvfb_pid=
openbox_pid=
pulse_module=
pulse_old_sink=
failed=1

run_pactl() {
  if [ "$pulse_mode" = private ]; then
    PULSE_SERVER="unix:$pulse_dir/native" pactl "$@"
  else
    pactl "$@"
  fi
}

cleanup() {
  if [ -n "$app_pid" ]; then
    flatpak kill "$ref" >/dev/null 2>&1 || true
    kill "$app_pid" 2>/dev/null || true
    wait "$app_pid" 2>/dev/null || true
  fi
  if [ "$pulse_mode" = private ]; then
    if [ -S "$pulse_dir/native" ]; then
      run_pactl exit >/dev/null 2>&1 || true
    fi
  elif [ -n "$pulse_module" ]; then
    if [ -n "$pulse_old_sink" ]; then
      run_pactl set-default-sink "$pulse_old_sink" >/dev/null 2>&1 || true
    fi
    run_pactl unload-module "$pulse_module" >/dev/null 2>&1 || true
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
    tail -30 "$HOME/.local/state/daruma/host.log" 2>/dev/null >&2 || true
    echo "--- Xvfb log" >&2
    tail -10 "$work/xvfb.log" 2>/dev/null >&2 || true
    echo "--- openbox log" >&2
    tail -10 "$work/openbox.log" 2>/dev/null >&2 || true
    if [ "$pulse_mode" = private ]; then
      echo "--- PulseAudio log" >&2
      tail -10 "$work/pulse.log" 2>/dev/null >&2 || true
    fi
  fi
  rm -rf "$work"
  rm -rf "$(dirname "$plugins")"
}
trap cleanup EXIT HUP INT TERM

mkdir -p "$pulse_dir" "$xdg_dir"
chmod 700 "$xdg_dir"

# The fixture lives under the home directory: --filesystem=home shares it with
# the sandbox, and CLAP_PATH reaches it through flatpak run --env.
sh "$here/clap-fixture.sh" "$plugins"

if [ "$pulse_mode" = private ]; then
  cat >"$pulse_dir/default.pa" <<EOF
load-module module-native-protocol-unix socket=$pulse_dir/native auth-anonymous=1
load-module module-null-sink sink_name=daruma-flatpak-smoke
EOF

  PULSE_RUNTIME_PATH="$pulse_dir" \
    pulseaudio --daemonize=yes --exit-idle-time=-1 -n \
    -F "$pulse_dir/default.pa" --log-target=file:"$work/pulse.log"

  i=0
  while [ ! -S "$pulse_dir/native" ] && [ "$i" -lt 20 ]; do
    sleep 0.1
    i=$((i + 1))
  done
  run_pactl info >/dev/null
else
  # A null sink keeps the test off the real speakers. Remember the current
  # default so cleanup can restore it before the sink is unloaded.
  if ! pulse_module=$(run_pactl load-module module-null-sink sink_name=daruma-flatpak-smoke); then
    echo "smoke-flatpak-app: could not create a null sink on the PulseAudio server" >&2
    exit 1
  fi
  sink_ready=0
  i=0
  while [ "$i" -lt 20 ]; do
    if run_pactl list short sinks 2>/dev/null | grep -Fq daruma-flatpak-smoke; then
      sink_ready=1
      break
    fi
    sleep 0.1
    i=$((i + 1))
  done
  if [ "$sink_ready" -ne 1 ]; then
    echo "smoke-flatpak-app: the null sink did not appear on the PulseAudio server" >&2
    exit 1
  fi
  pulse_old_sink=$(run_pactl get-default-sink 2>/dev/null || true)
  if [ -z "$pulse_old_sink" ]; then
    pulse_old_sink=$(run_pactl info 2>/dev/null | sed -n 's/^Default Sink: //p' || true)
  fi
  if ! run_pactl set-default-sink daruma-flatpak-smoke >/dev/null 2>&1; then
    echo "smoke-flatpak-app: could not make the null sink the default" >&2
    exit 1
  fi
fi

Xvfb "$display" -screen 0 1600x1000x24 -nolisten tcp >"$work/xvfb.log" 2>&1 &
xvfb_pid=$!
i=0
while [ ! -S "/tmp/.X11-unix/X${display#:}" ] && [ "$i" -lt 20 ]; do
  sleep 0.1
  i=$((i + 1))
done
if ! kill -0 "$xvfb_pid" 2>/dev/null; then
  echo "smoke-flatpak-app: Xvfb did not start" >&2
  exit 1
fi
export DISPLAY="$display"

openbox >"$work/openbox.log" 2>&1 &
openbox_pid=$!
sleep 1

host_log=$HOME/.local/state/daruma/host.log
rm -f "$host_log"

# Flatpak's --socket=pulseaudio exposes $XDG_RUNTIME_DIR/pulse/native from the
# launching environment. The private daemon lives under the temp xdg_dir; the
# host server needs the real runtime dir, so leave those two vars unset there.
if [ "$pulse_mode" = private ]; then
  XDG_RUNTIME_DIR="$xdg_dir"
  PULSE_SERVER="unix:$pulse_dir/native"
  export XDG_RUNTIME_DIR PULSE_SERVER
fi

export GDK_BACKEND=x11
export WEBKIT_DISABLE_COMPOSITING_MODE=1
export WEBKIT_DISABLE_DMABUF_RENDERER=1
export NO_AT_BRIDGE=1

# A private session bus keeps the run away from the desktop's D-Bus services
# and gives containers and CI the bus they lack. A host whose dbus-daemon
# cannot start (or has no dbus-run-session) still has the desktop bus, so run
# without the wrapper there instead of failing before the app can start.
if command -v dbus-run-session >/dev/null 2>&1 && dbus-run-session -- true >/dev/null 2>&1; then
  dbus-run-session -- flatpak run --env=CLAP_PATH="$plugins" "$ref" >"$work/app.log" 2>&1 &
else
  echo "smoke-flatpak-app: dbus-run-session is not usable; launching without a private session bus" >&2
  flatpak run --env=CLAP_PATH="$plugins" "$ref" >"$work/app.log" 2>&1 &
fi
app_pid=$!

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
  echo "smoke-flatpak-app: the app never logged 'client connected'" >&2
  exit 1
fi
window=$(plugin_editor_window)
if [ -z "$window" ]; then
  echo "smoke-flatpak-app: no Daruma window appeared" >&2
  exit 1
fi

sink_ok() {
  sink_inputs=$(run_pactl list sink-inputs 2>/dev/null || true)
  printf '%s\n' "$sink_inputs" \
    | awk 'BEGIN { RS = "" } /application.name = "Daruma"/ && /48000Hz/ { found = 1 } END { exit !found }'
}

if ! sink_ok; then
  echo "smoke-flatpak-app: no 48 kHz Daruma sink input" >&2
  exit 1
fi

# The plugin editor: load the fixture through the real UI, open its window,
# confirm the size the plugin asked for, keep the audio running, then close it
# the way a user does.
plugin_editor_open "$display" "$host_log" 'Daruma Linux Test' 420 280
if ! sink_ok; then
  echo "smoke-flatpak-app: the 48 kHz sink input stopped while the editor was open" >&2
  exit 1
fi
plugin_editor_close "$display" "$host_log"

echo "smoke-flatpak-app: PASS (window $window, sidecar connected, 48 kHz output, 420x280 plugin editor)"
failed=0
