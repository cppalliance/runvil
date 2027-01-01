#!/usr/bin/env sh
set -eu

REPO="cppalliance/runvil"
NIGHTLY="${RUNVIL_NIGHTLY:-0}"
USE_FORCE="${RUNVIL_FORCE:-0}"
SKIP_SERVICE_UPGRADE="${RUNVIL_SKIP_SERVICE_UPGRADE:-0}"
INSTALL_SERVICE="${RUNVIL_INSTALL_SERVICE:-0}"
VERSION="${RUNVIL_AGENT_VERSION:-latest}"
if [ "$NIGHTLY" = "1" ] && [ "$VERSION" = "latest" ]; then
  VERSION="suite-nightly"
fi
NO_MODIFY_PATH="${RUNVIL_NO_MODIFY_PATH:-0}"
RELEASES_BASE_URL="${RUNVIL_RELEASES_BASE_URL:-https://github.com/${REPO}/releases}"
RELEASES_BASE_URL="${RELEASES_BASE_URL%/}"

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
  Linux)
    DEFAULT_INSTALL_DIR="${HOME:-}/.local/share/runvil/bin"
    case "$ARCH" in
      x86_64|amd64) TARGET="x86_64-unknown-linux-gnu" ;;
      aarch64|arm64) TARGET="aarch64-unknown-linux-gnu" ;;
      *) printf '%s\n' "unsupported Linux architecture: $ARCH" >&2; exit 1 ;;
    esac
    ;;
  Darwin)
    DEFAULT_INSTALL_DIR="${HOME:-}/Applications/Runvil/bin"
    case "$ARCH" in
      arm64|aarch64) TARGET="aarch64-apple-darwin" ;;
      x86_64) TARGET="x86_64-apple-darwin" ;;
      *) printf '%s\n' "unsupported macOS architecture: $ARCH" >&2; exit 1 ;;
    esac
    ;;
  *)
    printf '%s\n' "unsupported operating system: $OS (use install.ps1 on Windows)" >&2
    exit 1
    ;;
esac

if [ -n "${RUNVIL_INSTALL_DIR:-}" ]; then
  INSTALL_DIR="$RUNVIL_INSTALL_DIR"
else
  if [ -z "${HOME:-}" ]; then
    printf '%s\n' "HOME is not set; set RUNVIL_INSTALL_DIR explicitly" >&2
    exit 1
  fi
  INSTALL_DIR="$DEFAULT_INSTALL_DIR"
fi

case "$INSTALL_DIR" in
  *'
'*)
    printf '%s\n' "install directory must not contain newlines" >&2
    exit 1
    ;;
  *:*)
    printf '%s\n' "install directory must not contain ':': ${INSTALL_DIR}" >&2
    exit 1
    ;;
esac

case "$VERSION" in
  latest) ;;
  *[!A-Za-z0-9._+-]*|*..*|/*|'')
    printf '%s\n' "invalid version: ${VERSION}" >&2
    exit 1
    ;;
  [0-9]*)
    VERSION="v${VERSION}"
    ;;
esac

case "$RELEASES_BASE_URL" in
  https://*)
    ALLOW_LOCAL_HTTP=0
    ;;
  http://127.0.0.1:*|http://localhost:*|http://127.0.0.1|http://localhost)
    ALLOW_LOCAL_HTTP=1
    ;;
  *)
    printf '%s\n' "unsupported releases base URL (HTTPS required): ${RELEASES_BASE_URL}" >&2
    exit 1
    ;;
esac

extract_tag_from_url() {
  case "$1" in
    */tag/*)
      tag="${1##*/tag/}"
      tag="${tag%%\?*}"
      tag="${tag%%#*}"
      tag="${tag%/}"
      case "$tag" in
        *[!A-Za-z0-9._+-]*|*..*|/*|'') ;;
        *) printf '%s' "$tag"; return 0 ;;
      esac
      ;;
  esac
  return 1
}

resolve_latest_tag() {
  latest_url="${RELEASES_BASE_URL}/latest"
  loc=""
  if command -v curl >/dev/null 2>&1; then
    if [ "$ALLOW_LOCAL_HTTP" = "1" ]; then
      headers="$(curl --proto '=http' -fsSI --retry 3 --retry-delay 2 "$latest_url" 2>/dev/null || true)"
    else
      headers="$(curl --proto '=https' --tlsv1.2 -fsSI --retry 3 --retry-delay 2 "$latest_url" 2>/dev/null || true)"
    fi
    loc="$(printf '%s\n' "$headers" | awk '{ if (tolower($0) ~ /^location:[ \t]*/) { sub(/^[^:]+:[ \t]*/, ""); sub(/\r$/, ""); print; exit } }')"
    if extract_tag_from_url "$loc"; then
      return 0
    fi
    if [ "$ALLOW_LOCAL_HTTP" = "1" ]; then
      headers="$(curl --proto '=http' -fsS -D - -o /dev/null --retry 3 --retry-delay 2 "$latest_url" 2>/dev/null || true)"
    else
      headers="$(curl --proto '=https' --tlsv1.2 -fsS -D - -o /dev/null --retry 3 --retry-delay 2 "$latest_url" 2>/dev/null || true)"
    fi
    loc="$(printf '%s\n' "$headers" | awk '{ if (tolower($0) ~ /^location:[ \t]*/) { sub(/^[^:]+:[ \t]*/, ""); sub(/\r$/, ""); print; exit } }')"
    if extract_tag_from_url "$loc"; then
      return 0
    fi
    if [ "$ALLOW_LOCAL_HTTP" = "1" ]; then
      eff="$(curl --proto '=http' -fsSL -o /dev/null -w '%{url_effective}' --retry 3 --retry-delay 2 "$latest_url" 2>/dev/null || true)"
    else
      eff="$(curl --proto '=https' --tlsv1.2 -fsSL -o /dev/null -w '%{url_effective}' --retry 3 --retry-delay 2 "$latest_url" 2>/dev/null || true)"
    fi
    if extract_tag_from_url "$eff"; then
      return 0
    fi
  elif command -v wget >/dev/null 2>&1; then
    headers="$(wget --max-redirect=0 -S --spider "$latest_url" 2>&1 || true)"
    loc="$(printf '%s\n' "$headers" | awk '{ if (tolower($0) ~ /^[ \t]*location:[ \t]*/) { sub(/^[ \t]*[^:]+:[ \t]*/, ""); sub(/\r$/, ""); print; exit } }')"
    if extract_tag_from_url "$loc"; then
      return 0
    fi
    headers="$(wget --max-redirect=0 -S -O /dev/null "$latest_url" 2>&1 || true)"
    loc="$(printf '%s\n' "$headers" | awk '{ if (tolower($0) ~ /^[ \t]*location:[ \t]*/) { sub(/^[ \t]*[^:]+:[ \t]*/, ""); sub(/\r$/, ""); print; exit } }')"
    if extract_tag_from_url "$loc"; then
      return 0
    fi
  fi
  return 1
}

ARCHIVE="runvil-${TARGET}.tar.gz"
if [ "$VERSION" = "latest" ]; then
  if RESOLVED_VERSION="$(resolve_latest_tag)" && [ -n "$RESOLVED_VERSION" ]; then
    case "$RESOLVED_VERSION" in
      v[0-9]*)
        VERSION="$RESOLVED_VERSION"
        ;;
      *)
        printf '%s\n' "Latest release tag '${RESOLVED_VERSION}' is not a Runvil Suite release (vX.Y.Z); falling back to suite-nightly."
        VERSION="suite-nightly"
        ;;
    esac
  else
    printf '%s\n' "Could not resolve a vX.Y.Z latest release tag; falling back to suite-nightly."
    VERSION="suite-nightly"
  fi
fi
BASE_URL="${RELEASES_BASE_URL}/download/${VERSION}"

TMP_DIR="$(mktemp -d)"
PROBE_BIN=""
PROFILE_TMP=""
cleanup() {
  rm -rf "$TMP_DIR"
  if [ -n "$PROBE_BIN" ]; then
    rm -f "$PROBE_BIN"
  fi
  if [ -n "$PROFILE_TMP" ]; then
    rm -f "$PROFILE_TMP"
  fi
}
trap cleanup EXIT
trap 'cleanup; exit 130' INT
trap 'cleanup; exit 143' TERM

download() {
  url="$1"
  dest="$2"
  if command -v curl >/dev/null 2>&1; then
    if [ "$ALLOW_LOCAL_HTTP" = "1" ]; then
      curl --proto '=http' -fsSL --retry 3 --retry-delay 2 "$url" -o "$dest"
    else
      curl --proto '=https' --tlsv1.2 -fsSL --retry 3 --retry-delay 2 "$url" -o "$dest"
    fi
  elif command -v wget >/dev/null 2>&1; then
    wget -q -O "$dest" "$url"
  else
    printf '%s\n' "neither curl nor wget is installed; cannot download ${url}" >&2
    exit 1
  fi
}

quote_posix() {
  printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"
}

quote_fish() {
  printf "'%s'" "$(printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e "s/'/\\\\'/g")"
}

install_staged_file() {
  src_file="$1"
  dst_dir="$2"
  file_name="$3"
  dst_file="${dst_dir}/${file_name}"
  if [ -d "$dst_file" ] && [ ! -L "$dst_file" ]; then
    printf '%s\n' "install destination is a directory: ${dst_file}" >&2
    exit 1
  fi
  if [ -L "$dst_file" ]; then
    printf '%s\n' "refusing to overwrite symlink ${dst_file}" >&2
    exit 1
  fi
  staged_file="$(mktemp "${dst_dir}/.runvil-install.XXXXXX")"
  if ! cp -p "$src_file" "$staged_file" || ! mv -f "$staged_file" "$dst_file"; then
    rm -f "$staged_file"
    exit 1
  fi
}

install_stage_dir() (
  src_dir="$1"
  dst_dir="$2"
  defer_name="${3:-}"
  if [ -L "$dst_dir" ]; then
    printf '%s\n' "refusing to install into symlink ${dst_dir}" >&2
    exit 1
  fi
  if [ -e "$dst_dir" ] && [ ! -d "$dst_dir" ]; then
    printf '%s\n' "install destination is not a directory: ${dst_dir}" >&2
    exit 1
  fi
  mkdir -p -- "$dst_dir"

  for entry in "$src_dir"/* "$src_dir"/.[!.]* "$src_dir"/..?*; do
    [ -e "$entry" ] || [ -L "$entry" ] || continue
    name="$(basename "$entry")"
    if [ -n "$defer_name" ] && [ "$name" = "$defer_name" ]; then
      continue
    fi
    if [ -d "$entry" ] && [ ! -L "$entry" ]; then
      install_stage_dir "$entry" "${dst_dir}/${name}" ""
    elif [ -f "$entry" ] && [ ! -L "$entry" ]; then
      install_staged_file "$entry" "$dst_dir" "$name"
    else
      printf '%s\n' "refusing to install unsupported archive entry: ${entry}" >&2
      exit 1
    fi
  done

  if [ -n "$defer_name" ] && [ -f "${src_dir}/${defer_name}" ]; then
    install_staged_file "${src_dir}/${defer_name}" "$dst_dir" "$defer_name"
  fi
)

MAX_PAIR_ATTEMPTS=1
if [ "$VERSION" = "suite-nightly" ]; then
  MAX_PAIR_ATTEMPTS=3
fi
PAIR_ATTEMPT=1
while :; do
  printf '%s\n' "Downloading ${ARCHIVE} from ${BASE_URL}..."
  download "${BASE_URL}/${ARCHIVE}" "${TMP_DIR}/${ARCHIVE}"
  download "${BASE_URL}/SHA256SUMS" "${TMP_DIR}/SHA256SUMS"

  EXPECTED="$(awk -v file="$ARCHIVE" '{ sub(/\r$/, ""); name = $2; sub(/^\*/, "", name); if (name == file) { print tolower($1); exit } }' "${TMP_DIR}/SHA256SUMS")"
  if [ -z "$EXPECTED" ]; then
    printf '%s\n' "SHA256SUMS does not contain an entry for ${ARCHIVE}" >&2
    exit 1
  fi

  if command -v sha256sum >/dev/null 2>&1; then
    ACTUAL="$(sha256sum "${TMP_DIR}/${ARCHIVE}" | awk '{ print tolower($1) }')"
  elif command -v shasum >/dev/null 2>&1; then
    ACTUAL="$(shasum -a 256 "${TMP_DIR}/${ARCHIVE}" | awk '{ print tolower($1) }')"
  else
    printf '%s\n' "neither sha256sum nor shasum is installed; cannot verify checksum" >&2
    exit 1
  fi

  if [ "$ACTUAL" = "$EXPECTED" ]; then
    break
  fi
  if [ "$PAIR_ATTEMPT" -ge "$MAX_PAIR_ATTEMPTS" ]; then
    printf '%s\n' "checksum mismatch for ${ARCHIVE}: expected ${EXPECTED}, got ${ACTUAL}" >&2
    exit 1
  fi
  PAIR_ATTEMPT=$((PAIR_ATTEMPT + 1))
done

STAGE_DIR="${TMP_DIR}/stage"
mkdir -p "$STAGE_DIR"
tar -xzf "${TMP_DIR}/${ARCHIVE}" -C "$STAGE_DIR"

STAGED_RUNVIL="${STAGE_DIR}/runvil"
if [ ! -f "$STAGED_RUNVIL" ] || [ -L "$STAGED_RUNVIL" ]; then
  printf '%s\n' "archive did not contain runvil" >&2
  exit 1
fi
chmod +x "$STAGED_RUNVIL"

ORIG_INSTALL_DIR="$INSTALL_DIR"
TRIMMED_ORIG="${ORIG_INSTALL_DIR%/}"
if [ -z "$TRIMMED_ORIG" ]; then
  TRIMMED_ORIG="/"
fi
if [ "$(basename "$TRIMMED_ORIG")" = "bin" ]; then
  RAW_PROGRAM_ROOT="$(dirname "$TRIMMED_ORIG")"
else
  RAW_PROGRAM_ROOT="$TRIMMED_ORIG"
fi
EXISTING_INSTALL=0
if [ -e "${TRIMMED_ORIG}/runvil" ] ||
   [ -e "${RAW_PROGRAM_ROOT}/bin/runvil" ] ||
   [ -e "${RAW_PROGRAM_ROOT}/maintenancetool" ] ||
   [ -d "${RAW_PROGRAM_ROOT}/maintenancetool.app" ]; then
  EXISTING_INSTALL=1
fi

if [ -L "$ORIG_INSTALL_DIR" ]; then
  printf '%s\n' "refusing to install into symlink ${ORIG_INSTALL_DIR}" >&2
  exit 1
fi
mkdir -p -- "$ORIG_INSTALL_DIR"
RAW_PHYS_DIR="$(CDPATH='' cd -P -- "$ORIG_INSTALL_DIR" && pwd -P && printf x)"
PHYS_DIR="${RAW_PHYS_DIR%
x}"
case "$PHYS_DIR" in
  *'
'*)
    printf '%s\n' "resolved install directory must not contain newlines" >&2
    exit 1
    ;;
  *:*)
    printf '%s\n' "install directory must not contain ':': ${PHYS_DIR}" >&2
    exit 1
    ;;
esac

PATH_DIR="$PHYS_DIR"
case "$ORIG_INSTALL_DIR" in
  /*) CANDIDATE_LOGICAL="$ORIG_INSTALL_DIR" ;;
  *) CANDIDATE_LOGICAL="${PWD%/}/${ORIG_INSTALL_DIR}" ;;
esac
while [ "$CANDIDATE_LOGICAL" != "/" ] && [ "${CANDIDATE_LOGICAL%/}" != "$CANDIDATE_LOGICAL" ]; do
  CANDIDATE_LOGICAL="${CANDIDATE_LOGICAL%/}"
done
case "${CANDIDATE_LOGICAL}/" in
  */../*|*/./*|*'
'*|*:*|*'//'*)
    ;;
  *)
    if [ "$(CDPATH='' cd -P -- "$CANDIDATE_LOGICAL" 2>/dev/null && pwd -P && printf x)" = "$RAW_PHYS_DIR" ]; then
      PATH_DIR="$CANDIDATE_LOGICAL"
    fi
    ;;
esac

INSTALL_DIR="$PATH_DIR"
DEST="${PHYS_DIR}/runvil"
if [ -d "$DEST" ]; then
  printf '%s\n' "install destination is a directory: ${DEST}" >&2
  exit 1
fi

TRIMMED_PHYS="${PHYS_DIR%/}"
if [ -z "$TRIMMED_PHYS" ]; then
  TRIMMED_PHYS="/"
fi
if [ "$(basename "$TRIMMED_PHYS")" = "bin" ]; then
  PROGRAM_ROOT="$(dirname "$TRIMMED_PHYS")"
else
  PROGRAM_ROOT="$TRIMMED_PHYS"
fi

PROBE_BIN="$(mktemp "${PHYS_DIR}/.runvil-probe.XXXXXX")"
cp -p "$STAGED_RUNVIL" "$PROBE_BIN"
chmod +x "$PROBE_BIN"

if ! "$PROBE_BIN" --help >/dev/null 2>&1; then
  if [ "$OS" = "Linux" ]; then
    printf '%s\n' "downloaded binary cannot execute on this system (prebuilt Linux binaries require glibc 2.35 or newer)" >&2
  else
    printf '%s\n' "downloaded binary cannot execute on this system" >&2
  fi
  exit 1
fi

STATE_FILE="${TMP_DIR}/upgrade-state.json"
RAN_PREPARE_UPGRADE=0
if [ "$EXISTING_INSTALL" = "1" ] && [ "$SKIP_SERVICE_UPGRADE" != "1" ]; then
  PREPARE_EXIT=0
  if [ "$USE_FORCE" = "1" ]; then
    "$PROBE_BIN" service prepare-upgrade --install-dir "$PROGRAM_ROOT" --state-file "$STATE_FILE" --force || PREPARE_EXIT=$?
  else
    "$PROBE_BIN" service prepare-upgrade --install-dir "$PROGRAM_ROOT" --state-file "$STATE_FILE" || PREPARE_EXIT=$?
  fi
  if [ "$PREPARE_EXIT" -eq 3 ]; then
    printf '%s\n' "Runvil daemon has active job(s). Wait for them to finish or re-run with RUNVIL_FORCE=1." >&2
    exit 3
  elif [ "$PREPARE_EXIT" -eq 4 ]; then
    printf '%s\n' "Runvil desktop apps are running under ${PROGRAM_ROOT}. Close them or re-run with RUNVIL_FORCE=1." >&2
    exit 4
  elif [ "$PREPARE_EXIT" -ne 0 ]; then
    printf '%s\n' "runvil service prepare-upgrade failed with exit code ${PREPARE_EXIT}" >&2
    exit "$PREPARE_EXIT"
  fi
  RAN_PREPARE_UPGRADE=1
fi

rm -f "$PROBE_BIN"
PROBE_BIN=""

install_stage_dir "$STAGE_DIR" "$PHYS_DIR" "runvil"

if [ ! -f "$DEST" ] || [ ! -x "$DEST" ]; then
  printf '%s\n' "failed to install executable at ${DEST}" >&2
  exit 1
fi

if [ "$RAN_PREPARE_UPGRADE" = "1" ] && [ -f "$STATE_FILE" ]; then
  FINISH_EXIT=0
  "$DEST" service finish-upgrade --state-file "$STATE_FILE" || FINISH_EXIT=$?
  if [ "$FINISH_EXIT" -ne 0 ]; then
    printf '%s\n' "runvil service finish-upgrade failed with exit code ${FINISH_EXIT}" >&2
    exit "$FINISH_EXIT"
  fi
fi

if [ "$RAN_PREPARE_UPGRADE" = "0" ] && [ "$INSTALL_SERVICE" = "1" ]; then
  SERVICE_INSTALL_EXIT=0
  "$DEST" service install || SERVICE_INSTALL_EXIT=$?
  if [ "$SERVICE_INSTALL_EXIT" -ne 0 ]; then
    printf '%s\n' "runvil service install failed with exit code ${SERVICE_INSTALL_EXIT}" >&2
    exit "$SERVICE_INSTALL_EXIT"
  fi
fi

printf '%s\n' "Installed runvil to ${DEST}"

resolve_profile_target() {
  t="$1"
  hops=0
  while [ -L "$t" ]; do
    hops=$((hops + 1))
    if [ "$hops" -gt 40 ] || ! command -v readlink >/dev/null 2>&1; then
      return 1
    fi
    raw_link="$(readlink -n -- "$t" && printf x)" || return 1
    link="${raw_link%x}"
    case "$link" in
      *'
'*) return 1 ;;
    esac
    case "$link" in
      /*) t="$link" ;;
      *) t="$(dirname -- "$t")/${link}" ;;
    esac
  done
  printf '%s' "$t"
}

add_path_profile() {
  profile="$1"
  line="$2"
  marker="$3"
  if [ -f "$profile" ]; then
    if ! target="$(resolve_profile_target "$profile")"; then
      printf '%s\n' "Warning: could not resolve symlink ${profile}." >&2
      return 0
    fi
    target_dir="$(dirname "$target")"
    nlink="$(ls -ld -- "$target" 2>/dev/null | awk '{ print $2 }')"
    case "$nlink" in
      ''|*[!0-9]*|1) ;;
      *)
        printf '%s\n' "Warning: skipping ${profile} (hard-linked file with ${nlink} links); add ${INSTALL_DIR} to PATH manually." >&2
        return 0
        ;;
    esac
    if [ ! -w "$target" ] || [ ! -w "$target_dir" ]; then
      printf '%s\n' "Warning: could not update ${profile} (not writable)." >&2
      return 0
    fi
    PROFILE_TMP="${target_dir}/.runvil-profile.tmp.$$"
    profile_snap="${TMP_DIR}/profile.snap"
    if ! cp -p "$target" "$PROFILE_TMP" 2>/dev/null || ! cp "$target" "$profile_snap" 2>/dev/null; then
      rm -f "$PROFILE_TMP" "$profile_snap"
      PROFILE_TMP=""
      printf '%s\n' "Warning: could not stage update for ${profile}." >&2
      return 0
    fi
    if ! RUNVIL_MARKER="$marker" RUNVIL_LINE="$line" awk 'index($0, ENVIRON["RUNVIL_MARKER"]) != 1 { print } END { print ENVIRON["RUNVIL_LINE"] }' "$profile_snap" > "$PROFILE_TMP" 2>/dev/null; then
      rm -f "$PROFILE_TMP" "$profile_snap"
      PROFILE_TMP=""
      printf '%s\n' "Warning: could not write update for ${profile}." >&2
      return 0
    fi
    if cmp -s "$profile_snap" "$PROFILE_TMP" 2>/dev/null; then
      rm -f "$PROFILE_TMP" "$profile_snap"
      PROFILE_TMP=""
      return 0
    fi
    if ! cmp -s "$target" "$profile_snap" 2>/dev/null; then
      rm -f "$PROFILE_TMP" "$profile_snap"
      PROFILE_TMP=""
      printf '%s\n' "Warning: ${profile} changed during installation; skipping update." >&2
      return 0
    fi
    rm -f "$profile_snap"
    if ! mv -f "$PROFILE_TMP" "$target" 2>/dev/null; then
      rm -f "$PROFILE_TMP"
      PROFILE_TMP=""
      printf '%s\n' "Warning: could not replace ${profile}." >&2
      return 0
    fi
    PROFILE_TMP=""
  elif [ -L "$profile" ]; then
    printf '%s\n' "Warning: could not update ${profile} (broken symlink)." >&2
    return 0
  elif [ -e "$profile" ]; then
    printf '%s\n' "Warning: could not update ${profile} (not a regular file)." >&2
    return 0
  else
    dir="$(dirname "$profile")"
    if ! mkdir -p -- "$dir" 2>/dev/null || [ ! -w "$dir" ]; then
      printf '%s\n' "Warning: could not update ${profile} (directory not writable)." >&2
      return 0
    fi
    PROFILE_TMP="${dir}/.runvil-profile.tmp.$$"
    if ! (printf '%s\n' "$line" > "$PROFILE_TMP" && mv -f "$PROFILE_TMP" "$profile") 2>/dev/null; then
      rm -f "$PROFILE_TMP"
      PROFILE_TMP=""
      printf '%s\n' "Warning: could not create ${profile}." >&2
      return 0
    fi
    PROFILE_TMP=""
  fi
  if [ -n "$UPDATED_PROFILES" ]; then
    UPDATED_PROFILES="${UPDATED_PROFILES}, ${profile}"
  else
    UPDATED_PROFILES="$profile"
  fi
}

SHELL_NAME="$(basename "${SHELL:-}")"
QUOTED_DIR="$(quote_posix "$INSTALL_DIR")"
MANUAL_PATH_LINE="export PATH=${QUOTED_DIR}:\"\$PATH\""
POSIX_MARKER=": runvil; "
PATH_LINE="${POSIX_MARKER}case \":\$PATH:\" in *:${QUOTED_DIR}:*) ;; *) ${MANUAL_PATH_LINE} ;; esac"
MANUAL_FISH_LINE="fish_add_path --path -- $(quote_fish "$INSTALL_DIR")"
FISH_MARKER="begin; true runvil; "
FISH_LINE="${FISH_MARKER}${MANUAL_FISH_LINE}; end"

if [ "$NO_MODIFY_PATH" != "1" ]; then
  UPDATED_PROFILES=""
  case "$SHELL_NAME" in
    zsh)
      ZSH_DIR="${ZDOTDIR:-${HOME:-}}"
      if [ -n "$ZSH_DIR" ]; then
        add_path_profile "${ZSH_DIR}/.zshrc" "$PATH_LINE" "$POSIX_MARKER"
      fi
      ;;
    bash)
      if [ -n "${HOME:-}" ]; then
        add_path_profile "${HOME}/.bashrc" "$PATH_LINE" "$POSIX_MARKER"
        if [ -f "${HOME}/.bash_profile" ]; then
          add_path_profile "${HOME}/.bash_profile" "$PATH_LINE" "$POSIX_MARKER"
        elif [ -f "${HOME}/.bash_login" ]; then
          add_path_profile "${HOME}/.bash_login" "$PATH_LINE" "$POSIX_MARKER"
        else
          add_path_profile "${HOME}/.profile" "$PATH_LINE" "$POSIX_MARKER"
        fi
      fi
      ;;
    fish)
      FISH_BASE="${XDG_CONFIG_HOME:-${HOME:+${HOME}/.config}}"
      if [ -n "$FISH_BASE" ]; then
        add_path_profile "${FISH_BASE}/fish/config.fish" "$FISH_LINE" "$FISH_MARKER"
      fi
      ;;
    *)
      if [ -n "${HOME:-}" ]; then
        add_path_profile "${HOME}/.profile" "$PATH_LINE" "$POSIX_MARKER"
      fi
      ;;
  esac
  if [ -n "$UPDATED_PROFILES" ]; then
    printf '%s\n' "Added ${INSTALL_DIR} to PATH in: ${UPDATED_PROFILES}"
  fi

  case ":${PATH}:" in
    *":${INSTALL_DIR}:"*) ;;
    *)
      printf '%s\n' "To use runvil in this shell, run:"
      if [ "$SHELL_NAME" = "fish" ]; then
        printf '  %s\n' "${MANUAL_FISH_LINE}"
      else
        printf '  %s\n' "${MANUAL_PATH_LINE}"
      fi
      ;;
  esac

  RESOLVED="$(command -v runvil 2>/dev/null || true)"
  if [ -n "$RESOLVED" ]; then
    RESOLVED_DIR="$(CDPATH='' cd -P -- "$(dirname "$RESOLVED")" && pwd -P)"
    RESOLVED_REAL="${RESOLVED_DIR}/$(basename "$RESOLVED")"
    DEST_REAL="${PHYS_DIR}/runvil"
    if [ "$RESOLVED_REAL" != "$DEST_REAL" ]; then
      printf '%s\n' "Warning: 'runvil' in your current PATH resolves to ${RESOLVED}, which shadows ${DEST}." >&2
      printf '%s\n' "Remove or update ${RESOLVED}, or place ${INSTALL_DIR} earlier in your PATH." >&2
    fi
  fi
fi

printf '%s\n' "Run 'runvil' to see connection status and MCP setup, or 'runvil login' to configure API keys."
