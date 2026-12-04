# shellcheck shell=bash
# Shared helpers for the demo and simulation scripts. Source it; do not run it.
#
# Every zreg and zbot call runs inside `unshare -rn`: a new network namespace with no
# interfaces, so nothing can reach the network even by mistake. Secret keys live only in
# target/demo/keys/ (ignored by Git) and are always passed with --key.

# shellcheck disable=SC2034 # the variables below are used by the scripts that source this file

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BOT_WORKTREE="${ZAUN_BOT_WORKTREE:-$ROOT/../zaun-bot-registry}"
SAMPLES="${ZAUN_BOT_SAMPLES:-$HOME/projects/zaun-bot/dist}"
DEMO="$ROOT/target/demo"
KEYS="$DEMO/keys"
ZREG_BIN="$ROOT/target/debug/zreg"
ZBOT_BIN="$BOT_WORKTREE/target/debug/zbot"
MEDIA=(python3 -I "$ROOT/scripts/lib/demo_media.py")

export PATH="$HOME/.cargo/bin:$PATH"

# Never let a tool fall back to a key from the environment or the user's config directory.
unset ZBOT_SIGNING_KEY ZREG_SIGNING_KEY GITHUB_TOKEN
export NO_COLOR=1

if [[ -t 1 ]]; then
  BOLD=$'\e[1m' RED=$'\e[31m' GREEN=$'\e[32m' DIM=$'\e[2m' RESET=$'\e[0m'
else
  BOLD='' RED='' GREEN='' DIM='' RESET=''
fi

step() { printf '\n%s==> %s%s\n' "$BOLD" "$*" "$RESET"; }
note() { printf '%s    %s%s\n' "$DIM" "$*" "$RESET"; }
die() {
  printf '%serror:%s %s\n' "$RED" "$RESET" "$*" >&2
  exit 1
}

need() {
  local tool
  for tool in "$@"; do
    command -v "$tool" >/dev/null 2>&1 || die "$tool is needed but not installed"
  done
}

# Checks the tools and that a network namespace can be made.
preflight() {
  need cargo python3 jq unshare cmp
  unshare -rn true 2>/dev/null ||
    die "unshare -rn failed: user namespaces are needed to run the tools without network"
}

# Builds zreg and zbot from their worktrees, offline, with a temp dir under target/.
build_tools() {
  mkdir -p "$ROOT/target/tmp" "$BOT_WORKTREE/target/tmp"
  step "Building zreg and zbot (offline)"
  (cd "$ROOT" && TMPDIR="$ROOT/target/tmp" cargo build --offline --quiet -p zreg)
  (cd "$BOT_WORKTREE" && TMPDIR="$BOT_WORKTREE/target/tmp" cargo build --offline --quiet -p zbot)
  note "zreg: $ZREG_BIN"
  note "zbot: $ZBOT_BIN"
}

# zreg and zbot without network.
zreg() { unshare -rn "$ZREG_BIN" "$@"; }
zbot() { unshare -rn "$ZBOT_BIN" "$@"; }

# expect_rc WANT CMD...: runs CMD, shows its output, and dies unless it exits with WANT.
# Exit status 2 (usage or I/O error) never counts as an expected refusal.
expect_rc() {
  local want="$1" rc=0
  shift
  "$@" || rc=$?
  if [[ "$rc" != "$want" ]]; then
    die "expected exit $want, got $rc: ${*##*/}"
  fi
}

# quietly WANT CMD...: like expect_rc, but shows only what was written and the findings, and
# the whole output when the exit status is not WANT.
quietly() {
  local want="$1" rc=0 out
  shift
  out="$("$@" 2>&1)" || rc=$?
  if [[ "$rc" != "$want" ]]; then
    printf '%s\n' "$out" >&2
    die "expected exit $want, got $rc: ${*##*/}"
  fi
  grep -E '^(created|updated|added|release|signed|wrote|warning|error|  hint)' <<<"$out" | sed 's/^/    /' || true
}

# The key id in a .pub file.
key_id() { sed -n 's/^id = "\(.*\)"$/\1/p' "$1"; }

# Makes a development key in $KEYS unless it is there. KIND is zreg (registry) or zbot.
dev_key() {
  local kind="$1" name="$2"
  mkdir -p "$KEYS"
  chmod 700 "$KEYS"
  [[ -f "$KEYS/$name.key" ]] && return 0
  if [[ "$kind" == zreg ]]; then
    zreg keygen "$KEYS/$name.key" >/dev/null 2>&1
  else
    zbot keygen -o "$KEYS/$name.key" >/dev/null 2>&1
  fi
  chmod 600 "$KEYS/$name.key"
}

# Seconds since `start` as "12.3s".
elapsed() { printf '%ss' "$((SECONDS - $1))"; }
