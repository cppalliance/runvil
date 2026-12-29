#!/usr/bin/env bash
# One install cell of installers.yml on macOS or Linux: installs Workshop
# with the Qt IFW installer and checks that it is present, loads its
# plugins, and serves its page.
#
# Usage: cell.sh <installer> <selection> <version>
#   <installer>  the .dmg on macOS, the .run on Linux
#   <selection>  workshop
#   <version>    the version Workshop must print
#
# Environment:
#   CELL_ROOT    install here (IFW --root) instead of the default location,
#                for local runs with a temporary HOME
#   CELL_LOGS    write the logs here (default: a new temporary directory)
#
# Written for bash 3.2, the bash macOS ships.
set -euo pipefail

fail() {
  echo "cell: $*" >&2
  exit 1
}

[ "$#" -eq 3 ] || fail "usage: cell.sh <installer> <workshop> <version>; got $# arguments"
installer=$1
selection=$2
version=$3
[ -f "$installer" ] || fail "installer $installer does not exist"
case "$installer" in
  /*) ;;
  *) installer="$PWD/$installer" ;;
esac

[ "$selection" = "workshop" ] || fail "selection must be workshop; got '$selection'"
ids="com.runvil.workshop"

system=$(uname -s)
profile="$HOME/.runvil"
applications="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
case "$system" in
  Darwin)
    root=${CELL_ROOT:-/Applications/Runvil}
    workshop_item="$root/Runvil.app"
    workshop_exe="$workshop_item/Contents/MacOS/runvil-workshop"
    # The libraries of the std Plugin, the bashkit Plugin, and the web
    # Plugin ride inside Workshop's bundle, so the updater, which replaces
    # the bundle, replaces them too.
    plugin_dir="$workshop_item/Contents/Resources/plugins"
    plugin_suffix=dylib
    ;;
  Linux)
    root=${CELL_ROOT:-$HOME/Runvil}
    workshop_item="$root/Runvil.AppImage"
    workshop_exe=$workshop_item
    # The Plugins' libraries ride inside the AppImage; step 5 looks for
    # them there.
    plugin_dir=""
    plugin_suffix=so
    ;;
  *) fail "cell.sh runs on macOS or Linux; uname -s printed $system" ;;
esac

logs=${CELL_LOGS:-$(mktemp -d)}
mkdir -p "$logs"
echo "cell: $selection on $system, logs in $logs"

mount=""
started=""
cleanup() {
  for pid in $started; do
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
  done
  if [ -n "$mount" ]; then
    hdiutil detach "$mount" -quiet 2>/dev/null || true
  fi
  if [ -d "$profile/logs" ]; then
    rm -rf "$logs/runvil-logs"
    cp -R "$profile/logs" "$logs/runvil-logs" 2>/dev/null || true
  fi
}
trap cleanup EXIT

# A process and all of its descendants, space separated. Workshop's
# listener may sit in a child: the AppImage runtime and xvfb-run both start
# the app below the process the cell launched.
process_tree() {
  local queue=$1 all="" pid children
  while [ -n "$queue" ]; do
    pid=${queue%% *}
    if [ "$queue" = "$pid" ]; then queue=""; else queue=${queue#* }; fi
    all="$all $pid"
    children=$(pgrep -P "$pid" 2>/dev/null | tr '\n' ' ' || true)
    queue=$(echo "$queue $children" | xargs)
  done
  echo "$all" | xargs
}

# The 127.0.0.1 ports any of the given processes listens on.
loopback_ports() {
  local pids
  pids=$(echo "$*" | tr ' ' ',')
  lsof -nP -a -p "$pids" -iTCP -sTCP:LISTEN -Fn 2>/dev/null |
    sed -n 's/^n127\.0\.0\.1:\([0-9][0-9]*\)$/\1/p' | sort -u || true
}

# 1. Install at the default location, or under CELL_ROOT.
case "$system" in
  Darwin)
    mount=$(mktemp -d)
    hdiutil attach -nobrowse -readonly -mountpoint "$mount" "$installer" >"$logs/hdiutil.log" 2>&1 ||
      fail "hdiutil attach $installer failed; see $logs/hdiutil.log"
    setup="$mount/Runvil Installer.app/Contents/MacOS/Runvil Installer"
    ;;
  Linux)
    chmod +x "$installer"
    setup=$installer
    ;;
esac
[ -x "$setup" ] || fail "the installer executable $setup is missing"
set -- --accept-licenses --default-answer --no-default-installations --confirm-command
if [ -n "${CELL_ROOT:-}" ]; then
  set -- --root "$CELL_ROOT" "$@"
fi
set -- "$@" install "$ids"
echo "cell: installing $ids into $root"
status=0
"$setup" "$@" >"$logs/installer.log" 2>&1 || status=$?
if [ "$status" -ne 0 ]; then
  tail -n 40 "$logs/installer.log" >&2
  fail "the installer exited $status, required 0; full output in $logs/installer.log"
fi
if [ -n "$mount" ]; then
  hdiutil detach "$mount" -quiet || true
  mount=""
fi

# 2. Workshop and its Plugins are present.
check_presence() {
  local name=$1 wanted=$2 path=$3
  if [ "$wanted" = 1 ] && [ ! -e "$path" ]; then
    fail "$name was selected, but $path is missing"
  fi
  if [ "$wanted" = 0 ] && [ -e "$path" ]; then
    fail "$name was not selected, but $path exists"
  fi
}
check_presence Workshop 1 "$workshop_item"
# The Plugins' libraries install with Workshop, inside its bundle, and
# nothing installs a Plugin directory beside it.
for plugin in std bashkit web; do
  [ -z "$plugin_dir" ] ||
    check_presence "Workshop's $plugin Plugin" 1 "$plugin_dir/libplugin_$plugin.$plugin_suffix"
done
check_presence "a Plugin directory beside Workshop" 0 "$root/plugins"
if [ "$system" = Linux ]; then
  check_presence "Workshop's desktop entry" 1 "$applications/com.runvil.workshop.desktop"
  for entry in "$applications"/com.runvil.*.desktop; do
    [ -e "$entry" ] || continue
    desktop-file-validate "$entry" || fail "$entry fails desktop-file-validate"
    exec_path=$(sed -n 's/^Exec="\([^"]*\)".*/\1/p' "$entry")
    [ -n "$exec_path" ] || fail "$entry has no quoted Exec path"
    [ -x "$exec_path" ] || fail "$entry runs $exec_path, which is not an executable file"
    icon=$(sed -n 's/^Icon=//p' "$entry")
    [ -f "$icon" ] || fail "$entry names the icon $icon, which does not exist"
  done
fi

model_files=$(find "$profile/models" -type f 2>/dev/null || true)
[ -z "$model_files" ] || fail "the install must download nothing, but $profile/models holds: $model_files"

# 3. Workshop prints the version and loads its Plugins.
check_version() {
  local exe=$1 expected=$2 output
  if ! output=$("$exe" --version 2>"$logs/version.stderr.log"); then
    tail -n 20 "$logs/version.stderr.log" >&2
    fail "$exe --version failed; full output in $logs/version.stderr.log"
  fi
  [ "$output" = "$expected" ] || fail "$exe --version printed '$output', required '$expected'"
}
check_version "$workshop_exe" "runvil-workshop $version"

check_plugins() {
  local output plugin
  if ! output=$("$workshop_exe" --plugins 2>"$logs/plugins.stderr.log"); then
    tail -n 20 "$logs/plugins.stderr.log" >&2
    fail "$workshop_exe --plugins failed; full output in $logs/plugins.stderr.log"
  fi
  for plugin in std bashkit web; do
    if ! echo "$output" | grep -Eq "^$plugin [0-9]"; then
      tail -n 20 "$logs/plugins.stderr.log" >&2
      fail "$workshop_exe --plugins must list the $plugin Plugin; it printed '$output'"
    fi
  done
  echo "cell: Workshop loads its Plugins ($(echo "$output" | tr '\n' ' '))"
}
check_plugins

# 4. Workshop serves its page.
mkdir -p "$profile"
if [ "$system" = Linux ]; then
  pid_file=$(mktemp)
  # shellcheck disable=SC2016 # the inner sh expands them
  xvfb-run -a sh -c 'echo $$ > "$1"; exec "$2"' sh "$pid_file" "$workshop_exe" \
    >"$logs/workshop.stdout.log" 2>"$logs/workshop.stderr.log" &
  started="$started $!"
  for _ in $(seq 1 30); do
    [ -s "$pid_file" ] && break
    sleep 1
  done
  workshop_pid=$(cat "$pid_file")
  [ -n "$workshop_pid" ] || fail "xvfb-run never started Workshop; see $logs/workshop.stderr.log"
else
  "$workshop_exe" >"$logs/workshop.stdout.log" 2>"$logs/workshop.stderr.log" &
  workshop_pid=$!
fi
started="$started $workshop_pid"
workshop_port=""
for _ in $(seq 1 120); do
  if ! kill -0 "$workshop_pid" 2>/dev/null; then
    tail -n 40 "$logs/workshop.stdout.log" "$logs/workshop.stderr.log" >&2
    fail "Workshop exited before serving its page"
  fi
  for port in $(loopback_ports "$(process_tree "$workshop_pid")"); do
    if curl -sf --max-time 2 "http://127.0.0.1:$port/" -o "$logs/workshop.html" &&
      grep -Fq "<title>Runvil</title>" "$logs/workshop.html"; then
      workshop_port=$port
      break
    fi
  done
  [ -z "$workshop_port" ] || break
  sleep 1
done
[ -n "$workshop_port" ] || fail "Workshop never served <title>Runvil</title> on a loopback port within 120 seconds"
curl -sf --max-time 30 "http://127.0.0.1:$workshop_port/app.js" -o "$logs/app.js" ||
  fail "http://127.0.0.1:$workshop_port/app.js did not answer"
size=$(wc -c <"$logs/app.js" | tr -d ' ')
# The minified workbench is about 2.5 MB.
[ "$size" -gt 0 ] && [ "$size" -lt 3000000 ] || fail "app.js must be under 3000000 bytes; it is $size"
echo "cell: Workshop serves its page on port $workshop_port"

# 5. Linux: the AppImage carries the GStreamer plugins Workshop's microphone
# needs, so dictation does not depend on the system's GStreamer.
if [ "$system" = Linux ]; then
  extracted=$(mktemp -d)
  (cd "$extracted" && "$workshop_exe" --appimage-extract >"$logs/appimage-extract.log" 2>&1) ||
    fail "$workshop_exe --appimage-extract failed; output in $logs/appimage-extract.log"
  for plugin in libgstpulseaudio.so libgstalsa.so libgstautodetect.so libgstaudioconvert.so; do
    [ -f "$extracted/squashfs-root/usr/lib/gstreamer-1.0/$plugin" ] ||
      fail "the AppImage lacks usr/lib/gstreamer-1.0/$plugin"
  done
  grep -rqs GST_PLUGIN_SYSTEM_PATH_1_0 "$extracted/squashfs-root/apprun-hooks" ||
    fail "no AppImage AppRun hook sets GST_PLUGIN_SYSTEM_PATH_1_0"
  # Workshop looks for its Plugin directory from usr/bin, where it runs.
  [ -f "$extracted/squashfs-root/usr/bin/runvil-workshop" ] ||
    fail "the AppImage lacks usr/bin/runvil-workshop, which the Plugin directory lookup starts from"
  for plugin in std bashkit web; do
    [ -f "$extracted/squashfs-root/usr/lib/runvil/plugins/libplugin_$plugin.$plugin_suffix" ] ||
      fail "the AppImage lacks usr/lib/runvil/plugins/libplugin_$plugin.$plugin_suffix"
  done
  rm -rf "$extracted"
  echo "cell: the AppImage carries its GStreamer audio plugins and Workshop's Plugins"
fi

echo "cell: $selection passed"
