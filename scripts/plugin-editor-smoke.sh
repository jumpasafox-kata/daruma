# shellcheck shell=sh
# The plugin-editor half of the Linux app smokes.
#
# Sourced by smoke-linux-app.sh and smoke-flatpak-app.sh once the app is up,
# the sidecar has connected and the 48 kHz sink check has passed. The flow is
# the one a user takes: dismiss the welcome sheet, open the plugin browser with
# Ctrl+P, filter to the fixture, press Enter to load it, click the right-hand
# Instrument inspector's Plugin window button on the Sound tab, and close the
# editor with its title-bar button.
#
# The fixture is a 420x280 X11 CLAP built by scripts/clap-fixture.sh onto
# CLAP_PATH. The click position is derived from the live Daruma window
# geometry in editor_dock_x/editor_dock_y below, so it follows openbox's
# placement instead of assuming a fixed screen point. The frame is always
# found through the host log, never by a guessed window id, and its size comes
# from xwininfo: the host's first report is the settled 760x520 frame that the
# plugin then resizes.

# The largest visible window named Daruma: the Tauri webview. xdotool's search
# also matches the 10x10 group leader and short-lived helpers, so a name match
# alone does not prove the app window exists. The Tauri window title is
# "Daruma Tauri"; accept the older bare "Daruma" title as well.
plugin_editor_window() {
  for w in $(xdotool search --onlyvisible --name '^Daruma( Tauri)?$' 2>/dev/null || true); do
    geometry=$(xdotool getwindowgeometry --shell "$w" 2>/dev/null || true)
    [ -n "$geometry" ] || continue
    eval "$geometry"
    if [ "$WIDTH" -ge 400 ] && [ "$HEIGHT" -ge 400 ]; then
      echo "$w"
      return 0
    fi
  done
  return 0
}

# Screen point of the Plugin window button, filled in from the live window
# geometry by plugin_editor_open. The right-hand Instrument inspector is
# anchored to the right edge (332 px rail, 24 px padding), and the button is
# 110 px wide, so its centre is 253 px from the client's right edge. On a
# fresh project there is no guided-sequence bar, and the Sound tab puts the
# button centre 409 px below the client's top edge (measured at 1600x978 in
# the web app with a live host). The defaults are the maximized 1600 px case.
editor_dock_x=1347
editor_dock_y=431

# Wait for one exact host-log line. Seconds are whole steps, so the caller can
# tell a slow load from a wrong click.
plugin_editor_wait() {
  line=$1
  seconds=$2
  i=0
  while [ "$i" -lt "$seconds" ]; do
    grep -Fq "$line" "$plugin_editor_log" && return 0
    sleep 1
    i=$((i + 1))
  done
  return 1
}

# Open the fixture's editor and prove it is the plugin's size. Sets
# plugin_editor_frame for plugin_editor_close.
plugin_editor_open() {
  display=$1
  plugin_editor_log=$2
  name=$3
  width=$4
  height=$5
  export DISPLAY=$display

  # Boot is two overlays. The launch splash covers the page until 3.33 s after
  # it is parsed; the welcome sheet is built after an asynchronous recovery
  # read. A sandboxed first run can take 20 s to parse, so press Escape for
  # 24 s: it closes the welcome whenever it lands, and the repeats are
  # harmless once both overlays are gone. Escape only: a header click can hit
  # the GTK menu bar on hosts with taller title bars, and the next Escape
  # would only close that menu.
  i=0
  while [ "$i" -lt 12 ]; do
    xdotool key --clearmodifiers Escape 2>/dev/null || true
    sleep 2
    i=$((i + 1))
  done
  sleep 1

  # The exact name leaves one row in the browser, and Enter loads the row on
  # top, which is the same handler a click calls. The loader focuses its search
  # field when it opens, so type straight in: a click would have to guess the
  # modal's height, which grows with the number of scanned plugins. A sandboxed
  # first run can still deliver the loader late, so the whole attempt is
  # repeated; the second attempt is harmless when the first one loaded.
  attempt=1
  while :; do
    xdotool key --clearmodifiers Escape 2>/dev/null || true
    xdotool key --clearmodifiers ctrl+p
    sleep 1
    xdotool type --delay 100 --clearmodifiers "$name"
    sleep 0.5
    xdotool key --clearmodifiers Return
    plugin_editor_wait "loaded '$name' into instrument 0" 20 && break
    if [ "$attempt" -ge 3 ]; then
      echo "plugin-editor: the host never loaded '$name'" >&2
      return 1
    fi
    attempt=$((attempt + 1))
    sleep 2
  done

  # The inspector redraws the loaded plugin's Sound card; the row under the
  # plugin note gains the Plugin window button.
  sleep 2
  win=$(plugin_editor_window)
  editor_geometry=
  if [ -n "$win" ]; then
    editor_geometry=$(xdotool getwindowgeometry --shell "$win" 2>/dev/null || true)
    if [ -n "$editor_geometry" ]; then
      eval "$editor_geometry"
      if [ "${WIDTH:-0}" -ge 400 ] && [ "${HEIGHT:-0}" -ge 400 ]; then
        editor_dock_x=$((WIDTH - 253))
        editor_dock_y=$((Y + 409))
      fi
    fi
  fi
  opened=0
  # Font metric differences can wrap the plugin note one line more or less,
  # which moves the button by one 22.5 px line. Try the measured point first,
  # then one line up and one line down. A first click can also be taken by
  # the window manager as the focus click, so the measured point is tried
  # twice.
  for dy in 0 0 -23 23; do
    xdotool mousemove "$editor_dock_x" $((editor_dock_y + dy)) click 1
    if plugin_editor_wait "editor open: '$name' on instrument 0" 8; then
      opened=1
      break
    fi
  done
  if [ "$opened" -ne 1 ]; then
    echo "plugin-editor: the Plugin window button did not open the editor (clicked ${editor_dock_x},${editor_dock_y}; window geometry: ${editor_geometry:-unknown})" >&2
    return 1
  fi

  plugin_editor_frame=$(sed -n \
    's/.*editor view: x11 window \(0x[0-9a-fA-F]*\), client .*/\1/p' \
    "$plugin_editor_log" | tail -n 1)
  if [ -z "$plugin_editor_frame" ]; then
    echo "plugin-editor: the host log has no editor window id" >&2
    return 1
  fi

  # The frame is created at 760x520 and resized once it maps, so poll until it
  # is the plugin's size and viewable. This is the same check the manual run
  # made with xwininfo on the parent and the plugin's child.
  got_w=
  got_h=
  mapped=
  i=0
  while [ "$i" -lt 15 ]; do
    geometry=$(xwininfo -id "$plugin_editor_frame" 2>/dev/null || true)
    got_w=$(printf '%s\n' "$geometry" | sed -n 's/^ *Width: *//p')
    got_h=$(printf '%s\n' "$geometry" | sed -n 's/^ *Height: *//p')
    mapped=$(printf '%s\n' "$geometry" | sed -n 's/^ *Map State: *//p')
    if [ "$got_w" = "$width" ] && [ "$got_h" = "$height" ] && [ "$mapped" = "IsViewable" ]; then
      break
    fi
    sleep 1
    i=$((i + 1))
  done
  if [ "$got_w" != "$width" ] || [ "$got_h" != "$height" ] || [ "$mapped" != "IsViewable" ]; then
    echo "plugin-editor: editor is ${got_w:-?}x${got_h:-?} (${mapped:-?}), expected ${width}x${height} viewable" >&2
    return 1
  fi
  echo "plugin-editor: $name open at ${width}x${height} ($plugin_editor_frame)"
}

# Close the editor with the title-bar button, which is the user's close path and
# the only one the host reports as "editor closed by user".
plugin_editor_close() {
  display=$1
  plugin_editor_log=$2
  export DISPLAY=$display
  geometry=$(xwininfo -id "$plugin_editor_frame")
  x=$(printf '%s\n' "$geometry" | sed -n 's/^ *Absolute upper-left X: *//p')
  y=$(printf '%s\n' "$geometry" | sed -n 's/^ *Absolute upper-left Y: *//p')
  w=$(printf '%s\n' "$geometry" | sed -n 's/^ *Width: *//p')
  if [ -z "$x" ] || [ -z "$y" ] || [ -z "$w" ]; then
    echo "plugin-editor: could not read the editor frame geometry" >&2
    return 1
  fi
  if [ "$y" -lt 10 ]; then
    echo "plugin-editor: the editor has no title bar to close (is openbox running?)" >&2
    return 1
  fi
  # openbox draws the title bar above the client area, with its close button
  # inset at the right end.
  xdotool mousemove $((x + w - 15)) $((y - 10)) click 1
  if ! plugin_editor_wait "editor closed by user: instrument 0" 15; then
    echo "plugin-editor: the host did not report the editor close" >&2
    return 1
  fi
  echo "plugin-editor: $plugin_editor_frame closed"
}
