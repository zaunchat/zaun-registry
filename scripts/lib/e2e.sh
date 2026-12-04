# shellcheck shell=bash
# Helpers for scripts/e2e.sh: the step runner and its results table, the e2e-host driver, the
# zaun-host CLI, and the registry content the test publisher writes. Source it after
# common.sh; do not run it.
#
# Each step runs in a subshell with errexit on, so a step stops at its first failure and the
# run goes on to the next step. Steps share state through files in $STATE only.

# shellcheck disable=SC2034 # the variables below are used by e2e.sh

E2E="$ROOT/target/e2e"
STATE="$E2E/state"
# Fixed: the driver's Cargo.toml names the same worktree by relative path.
HOST_WORKTREE="$ROOT/../zaun-community-registry"
HOST_BIN="$HOST_WORKTREE/target/debug/zaun-host"
DRIVER_SRC="$ROOT/scripts/lib/e2e-host"
DRIVER_TARGET="$ROOT/target/e2e-host"
DRIVER_BIN="$DRIVER_TARGET/debug/e2e-host"
# Short, because the control socket path must fit in a sockaddr_un.
DATA="$E2E/h"

# Never let the host CLI pick up the user's own host.
unset ZAUN_HOST_CONFIG ZAUN_HOST_DATA_DIR ZAUN_HOST_PASSPHRASE ZAUN_HOST_TEST_REGISTRY_KEYS
export CARGO_NET_OFFLINE=true
# /tmp is a small tmpfs: every tool (cargo through zbot, zaun-host, the driver) uses target/.
export TMPDIR="$ROOT/target/tmp"
mkdir -p "$TMPDIR"

RESULTS=()
FAILED=0

# fail MESSAGE: ends the current step as failed, with MESSAGE in the table.
fail() {
  printf '%s\n' "$*" >"$STATE/.detail"
  printf '%s    FAIL: %s%s\n' "$RED" "$*" "$RESET" >&2
  exit 1
}

# detail TEXT: what a passing step shows in the table.
detail() { printf '%s\n' "$*" >"$STATE/.detail"; }

# run_step NAME FUNCTION: runs FUNCTION in a subshell with errexit, times it and records
# the row. A step that fails without calling `fail` is recorded with its exit status.
run_step() {
  local name="$1" fn="$2" start=$SECONDS rc=0 verdict text
  step "$name"
  rm -f "$STATE/.detail"
  set +e
  (
    set -euo pipefail
    "$fn"
  )
  rc=$?
  set -e
  text="$(cat "$STATE/.detail" 2>/dev/null || true)"
  if [[ "$rc" == 0 ]]; then
    verdict=ok
  elif [[ "$rc" == 77 ]]; then
    verdict=SKIP
  else
    verdict=FAIL
    FAILED=$((FAILED + 1))
    [[ -n "$text" ]] || text="exit $rc (see the output above)"
  fi
  RESULTS+=("$name|$verdict|$((SECONDS - start))|$text")
}

# skip MESSAGE: ends the current step as skipped.
skip() {
  printf '%s\n' "$*" >"$STATE/.detail"
  note "SKIP: $*"
  exit 77
}

print_table() {
  local row name verdict secs text colour
  printf '\n%-24s %-6s %6s  %s\n' STEP RESULT SECONDS DETAIL
  for row in "${RESULTS[@]}"; do
    IFS='|' read -r name verdict secs text <<<"$row"
    case "$verdict" in
      ok) colour="$GREEN" ;;
      SKIP) colour="$BOLD" ;;
      *) colour="$RED" ;;
    esac
    printf '%-24s %s%-6s%s %6s  %s\n' "$name" "$colour" "$verdict" "$RESET" "$secs" "$text"
  done
}

# put NAME VALUE / get NAME: step state.
put() { printf '%s\n' "$2" >"$STATE/$1"; }
get() {
  [[ -f "$STATE/$1" ]] || fail "blocked: $1 is missing (an earlier step failed)"
  cat "$STATE/$1"
}

# --- the host -------------------------------------------------------------------------------

# host ARGS...: the real zaun-host binary, without network.
host() { unshare -rn "$HOST_BIN" "$@"; }

# host_bot SUBCOMMAND ARGS...: `zaun-host bot SUBCOMMAND --data-dir $DATA ARGS...`.
host_bot() {
  local sub="$1"
  shift
  host bot "$sub" --data-dir "$DATA" "$@"
}

# host_json OUT SUBCOMMAND ARGS...: host_bot, which must succeed and print JSON, saved to OUT.
host_json() {
  local out="$1" rc=0
  shift
  host_bot "$@" >"$out" 2>"$out.err" || rc=$?
  ((rc == 0)) || fail "zaun-host bot $1 exited $rc: $(tail -c 300 "$out.err")"
  jq -e . "$out" >/dev/null 2>&1 || fail "zaun-host bot $1 did not print JSON: $(tail -c 300 "$out")"
}

# host_refuses PATTERN OUT SUBCOMMAND ARGS...: host_bot must fail with PATTERN in its output.
host_refuses() {
  local pattern="$1" out="$2" rc=0
  shift 2
  host_bot "$@" >"$out" 2>&1 || rc=$?
  ((rc != 0)) || fail "zaun-host bot $1 should have been refused: $(tail -c 300 "$out")"
  grep -qiE "$pattern" "$out" || fail "zaun-host bot $1 was refused for another reason: $(tail -c 300 "$out")"
  note "refused: $(tail -n 1 "$out")"
}

start_driver() {
  rm -rf "$STATE/driver"
  mkdir -p "$STATE/driver"
  unshare -rn "$DRIVER_BIN" --config "$DATA/zaun-host.toml" --state "$STATE/driver" \
    >"$E2E/logs/driver.log" 2>&1 &
  echo $! >"$E2E/driver.pid"
  local _
  for _ in $(seq 1 120); do
    [[ -f "$STATE/driver/community" ]] && return 0
    kill -0 "$(cat "$E2E/driver.pid")" 2>/dev/null || break
    sleep 0.5
  done
  fail "the e2e-host driver did not create a community; see $E2E/logs/driver.log"
}

stop_driver() {
  local pid
  [[ -f "$E2E/driver.pid" ]] || return 0
  pid="$(cat "$E2E/driver.pid")"
  if kill -0 "$pid" 2>/dev/null; then
    printf 'quit\n' >"$STATE/driver/request" 2>/dev/null || true
    sleep 1
    kill "$pid" 2>/dev/null || true
  fi
  rm -f "$E2E/driver.pid"
}

# ask REQUEST: asks the driver's owner (`bots` or `run NAME`); prints the answer's JSON.
ask() {
  local d="$STATE/driver" _
  rm -f "$d/answer"
  printf '%s\n' "$1" >"$d/request.tmp"
  mv "$d/request.tmp" "$d/request"
  for _ in $(seq 1 180); do
    if [[ -f "$d/answer" ]]; then
      jq -e .ok "$d/answer" >/dev/null || fail "the owner's $1 failed: $(jq -r .error "$d/answer")"
      jq .answer "$d/answer"
      return 0
    fi
    sleep 0.5
  done
  fail "no answer from the driver to $1 within 90 s; see $E2E/logs/driver.log"
}

# --- registry content -------------------------------------------------------------------------

# fill_listing BOT_DIR SUMMARY TEXT: answers the TODO(zbot) marks of a starter listing and README.
fill_listing() {
  sed -i '/TODO(zbot)/d; /^# productivity/d; s/^license = .*/license = "MIT"/' "$1/listing.toml"
  sed -i "s|^summary = .*|summary = \"$2\"|" "$1/listing.toml"
  sed -i '/TODO(zbot)/d' "$1/README.md"
  printf '%s\n' "$3" >>"$1/README.md"
}

# github_fixture FILE: the answers `--github api` would give (logins, repository ids).
github_fixture() {
  jq -n '{maintainers: [7700099],
    accounts: [{id: 7700001, login: "e2e-tester"}, {id: 7700099, login: "e2e-maintainer"}],
    repos: [{name: "e2e-tester/pingbot", id: 900000001}, {name: "e2e-tester/pongbot", id: 900000002}],
    approvals: [], labels: []}' >"$1"
}

# pr_event FILE NUMBER ACTION: a pull_request_target event by e2e-tester.
pr_event() {
  jq -n --argjson n "$2" --arg action "$3" \
    --arg updated "$(date -u -d "@$(($(date -u +%s) - 600))" +%Y-%m-%dT%H:%M:%SZ)" '{
    action: $action, number: $n,
    pull_request: {number: $n, user: {id: 7700001, login: "e2e-tester"},
      head: {sha: "5f0c3d2e1b4a69788796a5b4c3d2e1f0a9b8c7d6", ref: "submission"},
      base: {sha: "0d1c2b3a49586776655443322110ffeeddccbbaa", ref: "main"},
      updated_at: $updated, labels: []},
    repository: {full_name: "e2e-org/community"}}' >"$1"
}

# serve OUT_DIR: makes OUT_DIR's catalog (with every package) what the host's mirror_dir holds.
serve() {
  local m="$E2E/mirror"
  rm -rf "$m"
  mkdir -p "$m/packages"
  cp -a "$1/." "$m/"
  cp "$E2E/hosted/"*.zbot "$m/packages/"
  note "serving $(basename "$1"): serial $(jq .serial "$m/catalog.json"), expires $(jq .expires "$m/catalog.json")"
}

sha3() { python3 -I -c 'import hashlib,sys; print(hashlib.sha3_256(open(sys.argv[1],"rb").read()).hexdigest())' "$1"; }
