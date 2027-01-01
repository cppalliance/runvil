#!/usr/bin/env sh
# Verifies the macOS or Linux Runvil Suite Qt IFW installer end-to-end:
# 1. Silent install into an isolated temp root and isolated HOME.
# 2. Checks expected binaries, app bundles or AppImages, Linux .desktop entries,
#    and zero speech files.
# 3. Smoke-tests installed binaries (--version / launcher check).
# 4. Runs a live CLI upgrade while `runvil serve` is active against a local HTTP server.
# 5. Runs a clean Qt IFW maintenancetool purge while preserving `$HOME/.runvil/keep-me`.
#
# Usage: suite-cell.sh <installer> <cli-archive> <install-sh>
# Environment:
#   HAS_TEACHPAD      1 if TeachPad is expected on this platform (default: 1)
#   HAS_ONNX_RUNTIME  1 if bundled ONNX Runtime is expected in bin/runvil-runtime/ (default: 0)
#   CELL_LOGS         directory for logs (default: a new temporary directory)
set -eu

fail() {
  printf '%s\n' "suite-cell: $*" >&2
  exit 1
}

[ "$#" -eq 3 ] || fail "usage: suite-cell.sh <installer> <cli-archive> <install-sh>"
INSTALLER="$1"
CLI_ARCHIVE="$2"
INSTALL_SCRIPT="$3"
HAS_TEACHPAD="${HAS_TEACHPAD:-1}"
HAS_ONNX_RUNTIME="${HAS_ONNX_RUNTIME:-0}"

[ -f "$INSTALLER" ] || fail "installer not found: $INSTALLER"
[ -f "$CLI_ARCHIVE" ] || fail "CLI archive not found: $CLI_ARCHIVE"
[ -f "$INSTALL_SCRIPT" ] || fail "install script not found: $INSTALL_SCRIPT"

abs_path() {
  d="$(cd "$(dirname "$1")" && pwd)"
  printf '%s/%s' "$d" "$(basename "$1")"
}

INSTALLER="$(abs_path "$INSTALLER")"
CLI_ARCHIVE="$(abs_path "$CLI_ARCHIVE")"
INSTALL_SCRIPT="$(abs_path "$INSTALL_SCRIPT")"

SYSTEM="$(uname -s)"
case "$SYSTEM" in
  Darwin|Linux) ;;
  *) fail "unsupported system: $SYSTEM" ;;
esac

LOGS="${CELL_LOGS:-$(mktemp -d)}"
mkdir -p "$LOGS"

CELL_TMP="$(mktemp -d)"
CELL_HOME="${CELL_TMP}/home"
CELL_ROOT="${CELL_TMP}/install"
RUN_DIR="${CELL_TMP}/run"
HTTP_ROOT="${CELL_TMP}/http"
IFW_TMP="${CELL_TMP}/tmp"
IFW_CACHE="${CELL_TMP}/ifw-cache"
mkdir -p "$CELL_HOME" "$RUN_DIR" "$HTTP_ROOT" "$IFW_TMP" "$IFW_CACHE"

export HOME="$CELL_HOME"
export XDG_DATA_HOME="${CELL_HOME}/.local/share"
export XDG_CACHE_HOME="${CELL_HOME}/.cache"
export TMPDIR="$IFW_TMP"
export RUNVIL_SKIP_SERVICE_INSTALL=1

DMG_MOUNT=""
DAEMON_PID=""
HTTP_PID=""

cleanup() {
  if [ -n "$DAEMON_PID" ]; then
    kill "$DAEMON_PID" 2>/dev/null || true
    wait "$DAEMON_PID" 2>/dev/null || true
  fi
  if [ -n "$HTTP_PID" ]; then
    kill "$HTTP_PID" 2>/dev/null || true
    wait "$HTTP_PID" 2>/dev/null || true
  fi
  if [ -n "$DMG_MOUNT" ]; then
    hdiutil detach "$DMG_MOUNT" -quiet 2>/dev/null || true
  fi
  rm -rf "$CELL_TMP"
}
trap cleanup EXIT

run_ifw() {
  exe="$1"
  log_file="$2"
  shift 2
  printf '%s\n' "suite-cell: running $exe $*"
  status=0
  "$exe" "$@" >"$log_file" 2>&1 || status=$?
  if [ "$status" -ne 0 ]; then
    tail -n 40 "$log_file" >&2 || true
    fail "$exe exited with status $status (log: $log_file)"
  fi
}

assert_exit() {
  expected="$1"
  label="$2"
  shift 2
  status=0
  out="$("$@" 2>&1)" || status=$?
  if [ "$status" -ne "$expected" ]; then
    fail "$label exited with $status (expected $expected): $out"
  fi
  printf '%s\n' "suite-cell: $label ok ($out)"
}

# 1. Silent Qt IFW install into isolated temp root.
if [ "$SYSTEM" = "Darwin" ]; then
  DMG_MOUNT="$(mktemp -d "${CELL_TMP}/dmg.XXXXXX")"
  hdiutil attach -nobrowse -readonly -mountpoint "$DMG_MOUNT" "$INSTALLER" >"${LOGS}/hdiutil.log" 2>&1 ||
    fail "hdiutil attach failed (see ${LOGS}/hdiutil.log)"
  SETUP_BIN="${DMG_MOUNT}/Runvil Suite Installer.app/Contents/MacOS/Runvil Suite Installer"
else
  chmod +x "$INSTALLER"
  SETUP_BIN="$INSTALLER"
fi
[ -x "$SETUP_BIN" ] || fail "installer executable missing: $SETUP_BIN"

run_ifw "$SETUP_BIN" "${LOGS}/install.log" \
  --cache-path "$IFW_CACHE" --accept-licenses --default-answer --confirm-command --root "$CELL_ROOT" install

if [ -n "$DMG_MOUNT" ]; then
  hdiutil detach "$DMG_MOUNT" -quiet 2>/dev/null || true
  DMG_MOUNT=""
fi

# 2. Assert expected binaries, bundles/AppImages, Linux .desktop entries, and zero speech files.
BIN_DIR="${CELL_ROOT}/bin"
RUNVIL_BIN="${BIN_DIR}/runvil"
SANDBOX_BIN="${BIN_DIR}/terminal-sandbox"
[ -x "$RUNVIL_BIN" ] || fail "missing executable: $RUNVIL_BIN"
[ -x "$SANDBOX_BIN" ] || fail "missing executable: $SANDBOX_BIN"

if [ "$HAS_ONNX_RUNTIME" = "1" ]; then
  if [ "$SYSTEM" = "Darwin" ]; then
    ONNX_LIB="libonnxruntime.dylib"
  else
    ONNX_LIB="libonnxruntime.so"
  fi
  RUNTIME_DIR="${BIN_DIR}/runvil-runtime"
  for rt_file in "$ONNX_LIB" onnxruntime-LICENSE onnxruntime-ThirdPartyNotices.txt; do
    rt_path="${RUNTIME_DIR}/${rt_file}"
    [ -f "$rt_path" ] && [ ! -L "$rt_path" ] || fail "missing regular ONNX Runtime file: $rt_path"
    [ -s "$rt_path" ] || fail "ONNX Runtime file is empty: $rt_path"
  done
fi

if [ "$SYSTEM" = "Darwin" ]; then
  WORKSHOP_BIN="${CELL_ROOT}/Runvil Workshop.app/Contents/MacOS/rv-workshop"
  ASSISTANT_BIN="${CELL_ROOT}/Runvil Assistant.app/Contents/MacOS/rv-assistant"
  TEACHPAD_BIN="${CELL_ROOT}/TeachPad.app/Contents/MacOS/teachpad"
  [ -d "${CELL_ROOT}/Runvil Workshop.app" ] || fail "missing Runvil Workshop.app"
  [ -d "${CELL_ROOT}/Runvil Assistant.app" ] || fail "missing Runvil Assistant.app"
  [ -x "$WORKSHOP_BIN" ] || fail "missing executable: $WORKSHOP_BIN"
  [ -x "$ASSISTANT_BIN" ] || fail "missing executable: $ASSISTANT_BIN"
  if [ "$HAS_TEACHPAD" = "1" ]; then
    [ -d "${CELL_ROOT}/TeachPad.app" ] || fail "missing TeachPad.app"
    [ -x "$TEACHPAD_BIN" ] || fail "missing executable: $TEACHPAD_BIN"
  fi
else
  WORKSHOP_BIN="${BIN_DIR}/Runvil-Workshop.AppImage"
  ASSISTANT_BIN="${BIN_DIR}/Runvil-Assistant.AppImage"
  TEACHPAD_BIN="${BIN_DIR}/TeachPad.AppImage"
  [ -x "$WORKSHOP_BIN" ] || fail "missing executable: $WORKSHOP_BIN"
  [ -x "$ASSISTANT_BIN" ] || fail "missing executable: $ASSISTANT_BIN"
  [ -f "${CELL_ROOT}/icons/runvil-workshop.png" ] || fail "missing runvil-workshop.png"
  [ -f "${CELL_ROOT}/icons/runvil-assistant.png" ] || fail "missing runvil-assistant.png"

  APPS_DIR="${XDG_DATA_HOME}/applications"
  for desktop_id in com.runvil.workshop.desktop com.runvil.assistant.desktop; do
    entry="${APPS_DIR}/${desktop_id}"
    [ -f "$entry" ] || fail "missing Linux desktop entry: $entry"
    desktop-file-validate "$entry" || fail "desktop-file-validate failed for $entry"
  done
  if [ "$HAS_TEACHPAD" = "1" ]; then
    [ -x "$TEACHPAD_BIN" ] || fail "missing executable: $TEACHPAD_BIN"
    [ -f "${CELL_ROOT}/icons/teachpad.png" ] || fail "missing teachpad.png"
    tp_entry="${APPS_DIR}/com.runvil.teachpad.desktop"
    [ -f "$tp_entry" ] || fail "missing Linux desktop entry: $tp_entry"
    desktop-file-validate "$tp_entry" || fail "desktop-file-validate failed for $tp_entry"
  fi
fi

SPEECH_FILES="$(find "${HOME}/.runvil/speech" -type f 2>/dev/null || true)"
[ -z "$SPEECH_FILES" ] || fail "install must not bundle speech files, found: $SPEECH_FILES"
printf '%s\n' "suite-cell: installed files and empty speech dir verified"

# 3. Smoke-test installed binaries without opening GUI windows.
assert_exit 0 "runvil --version" "$RUNVIL_BIN" --version
assert_exit 125 "terminal-sandbox launch guard" "$SANDBOX_BIN"
assert_exit 0 "rv-workshop --version" env APPIMAGE_EXTRACT_AND_RUN=1 "$WORKSHOP_BIN" --version
assert_exit 0 "rv-assistant --version" env APPIMAGE_EXTRACT_AND_RUN=1 "$ASSISTANT_BIN" --version

STOPPED_CARD="$(RUNVIL_RUN_DIR="$RUN_DIR" "$RUNVIL_BIN" 2>&1)" || fail "bare runvil (stopped) exited non-zero: $STOPPED_CARD"
case "$STOPPED_CARD" in
  *"# Runvil "*"## Daemon status"*"No local"*"### Connect over MCP"*) ;;
  *) fail "bare runvil (stopped) onboarding card missing expected sections: $STOPPED_CARD" ;;
esac
printf '%s\n' "suite-cell: runvil onboarding (stopped) ok"

# 4. Live upgrade test while `runvil serve` is running from installed bin/.
RUNVIL_RUN_DIR="$RUN_DIR" "$RUNVIL_BIN" serve --port 0 --no-keyring \
  >"${LOGS}/daemon.stdout.log" 2>"${LOGS}/daemon.stderr.log" &
DAEMON_PID=$!

DAEMON_JSON="${RUN_DIR}/daemon.json"
READY=0
i=0
while [ "$i" -lt 60 ]; do
  if ! kill -0 "$DAEMON_PID" 2>/dev/null; then
    tail -n 40 "${LOGS}/daemon.stdout.log" "${LOGS}/daemon.stderr.log" >&2 || true
    fail "runvil serve exited before becoming ready"
  fi
  if [ -f "$DAEMON_JSON" ]; then
    READY=1
    break
  fi
  i=$((i + 1))
  sleep 0.5
done
[ "$READY" = "1" ] || fail "runvil serve never wrote $DAEMON_JSON"
printf '%s\n' "suite-cell: runvil serve is live (pid $DAEMON_PID)"

DAEMON_PORT="$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1], encoding="utf-8"))["port"])' "$DAEMON_JSON")"
DAEMON_TOKEN="$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1], encoding="utf-8"))["token"])' "$DAEMON_JSON")"
[ -n "$DAEMON_PORT" ] && [ -n "$DAEMON_TOKEN" ] || fail "daemon.json missing port or token: $DAEMON_JSON"

LIVE_CARD="$(RUNVIL_RUN_DIR="$RUN_DIR" "$RUNVIL_BIN" 2>&1)" || fail "bare runvil (running) exited non-zero: $LIVE_CARD"
case "$LIVE_CARD" in
  *"http://127.0.0.1:${DAEMON_PORT}"*"### Connect over MCP"*) ;;
  *) fail "bare runvil (running) onboarding card missing daemon URL http://127.0.0.1:${DAEMON_PORT} or MCP section: $LIVE_CARD" ;;
esac
if printf '%s' "$LIVE_CARD" | grep -Fq -- "$DAEMON_TOKEN"; then
  fail "bare runvil (running) onboarding card leaked daemon bearer token"
fi
printf '%s\n' "suite-cell: runvil onboarding (running) ok"

DOWNLOAD_DIR="${HTTP_ROOT}/download/v0.0.1-test"
mkdir -p "$DOWNLOAD_DIR"
ARCHIVE_NAME="$(basename "$CLI_ARCHIVE")"
cp "$CLI_ARCHIVE" "${DOWNLOAD_DIR}/${ARCHIVE_NAME}"
if command -v sha256sum >/dev/null 2>&1; then
  ARCHIVE_HASH="$(sha256sum "${DOWNLOAD_DIR}/${ARCHIVE_NAME}" | awk '{ print tolower($1) }')"
else
  ARCHIVE_HASH="$(shasum -a 256 "${DOWNLOAD_DIR}/${ARCHIVE_NAME}" | awk '{ print tolower($1) }')"
fi
printf '%s  %s\n' "$ARCHIVE_HASH" "$ARCHIVE_NAME" >"${DOWNLOAD_DIR}/SHA256SUMS"

PORT_FILE="${CELL_TMP}/http-port.txt"
SERVER_SCRIPT="${CELL_TMP}/serve.py"
cat >"$SERVER_SCRIPT" <<'PY'
import functools, http.server, pathlib, sys
root, port_file = sys.argv[1], pathlib.Path(sys.argv[2])
handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=root)
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
port_file.write_text(str(server.server_address[1]), encoding="utf-8")
server.serve_forever()
PY

python3 "$SERVER_SCRIPT" "$HTTP_ROOT" "$PORT_FILE" \
  >"${LOGS}/http.stdout.log" 2>"${LOGS}/http.stderr.log" &
HTTP_PID=$!

HTTP_PORT=""
i=0
while [ "$i" -lt 40 ]; do
  if [ -s "$PORT_FILE" ]; then
    HTTP_PORT="$(tr -d ' \r\n' <"$PORT_FILE")"
    break
  fi
  i=$((i + 1))
  sleep 0.25
done
[ -n "$HTTP_PORT" ] || fail "local Python HTTP server did not report a port"

printf '%s\n' "suite-cell: running live upgrade via install.sh from http://127.0.0.1:${HTTP_PORT}"
RUNVIL_RELEASES_BASE_URL="http://127.0.0.1:${HTTP_PORT}" \
RUNVIL_AGENT_VERSION="v0.0.1-test" \
RUNVIL_INSTALL_DIR="$BIN_DIR" \
RUNVIL_NO_MODIFY_PATH=1 \
RUNVIL_RUN_DIR="$RUN_DIR" \
  sh "$INSTALL_SCRIPT"

STOPPED=0
i=0
while [ "$i" -lt 20 ]; do
  if ! kill -0 "$DAEMON_PID" 2>/dev/null; then
    wait "$DAEMON_PID" 2>/dev/null || true
    STOPPED=1
    DAEMON_PID=""
    break
  fi
  i=$((i + 1))
  sleep 0.25
done
[ "$STOPPED" = "1" ] || fail "prepare-upgrade did not stop live runvil serve (pid $DAEMON_PID)"
[ -x "$RUNVIL_BIN" ] || fail "runvil missing after upgrade"
[ -x "$SANDBOX_BIN" ] || fail "terminal-sandbox missing after upgrade"
assert_exit 0 "upgraded runvil --version" "$RUNVIL_BIN" --version
printf '%s\n' "suite-cell: live upgrade replaced runvil and terminal-sandbox cleanly"

kill "$HTTP_PID" 2>/dev/null || true
wait "$HTTP_PID" 2>/dev/null || true
HTTP_PID=""

# 5. Clean uninstall test while preserving user data sentinel.
SENTINEL="${HOME}/.runvil/keep-me"
mkdir -p "${HOME}/.runvil"
printf '%s' "runvil-suite-uninstall-sentinel" >"$SENTINEL"

if [ "$SYSTEM" = "Darwin" ] && [ -x "${CELL_ROOT}/maintenancetool.app/Contents/MacOS/maintenancetool" ]; then
  MAINT_BIN="${CELL_ROOT}/maintenancetool.app/Contents/MacOS/maintenancetool"
elif [ -x "${CELL_ROOT}/maintenancetool" ]; then
  MAINT_BIN="${CELL_ROOT}/maintenancetool"
else
  fail "missing Qt IFW maintenancetool under $CELL_ROOT"
fi

run_ifw "$MAINT_BIN" "${LOGS}/uninstall.log" \
  --cache-path "$IFW_CACHE" --accept-licenses --default-answer --confirm-command purge

[ ! -e "$RUNVIL_BIN" ] || fail "runvil survived uninstall purge"
[ ! -e "$SANDBOX_BIN" ] || fail "terminal-sandbox survived uninstall purge"
if [ "$SYSTEM" = "Darwin" ]; then
  [ ! -e "${CELL_ROOT}/Runvil Workshop.app" ] || fail "Runvil Workshop.app survived uninstall purge"
  [ ! -e "${CELL_ROOT}/Runvil Assistant.app" ] || fail "Runvil Assistant.app survived uninstall purge"
  [ ! -e "${CELL_ROOT}/TeachPad.app" ] || fail "TeachPad.app survived uninstall purge"
else
  [ ! -e "$WORKSHOP_BIN" ] || fail "Runvil-Workshop.AppImage survived uninstall purge"
  [ ! -e "$ASSISTANT_BIN" ] || fail "Runvil-Assistant.AppImage survived uninstall purge"
  [ ! -e "$TEACHPAD_BIN" ] || fail "TeachPad.AppImage survived uninstall purge"
fi

[ -f "$SENTINEL" ] || fail "user sentinel was deleted by uninstall: $SENTINEL"
ACTUAL_SENTINEL="$(cat "$SENTINEL")"
[ "$ACTUAL_SENTINEL" = "runvil-suite-uninstall-sentinel" ] || fail "user sentinel content changed: $ACTUAL_SENTINEL"
printf '%s\n' "suite-cell: clean uninstall removed binaries and preserved user data"
