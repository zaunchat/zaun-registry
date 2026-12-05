#!/usr/bin/env bash
# smoke-bots.sh: runs signed bot packages on a real host library and drives them like a member.
#
# It starts the e2e-host driver (the host library on an in-memory SimpleX relay, see
# lib/e2e-host), installs each .zbot given from its file with every grant, then runs the
# request lines of a script file against the owner: `run NAME [OPTIONS-JSON]`,
# `click MESSAGE CUSTOM-ID [VALUES-JSON]` and `await SECONDS`. In a request, {msg} is the id of
# the last message an answer carried, {channel} its channel, and {cid:PREFIX} the first
# button or select custom_id on it that starts with PREFIX. Each line may end with
# `=> PATTERN`: the answer's JSON must match that extended regular expression. Two more
# steps: `host SUBCOMMAND ARGS…` runs `zaun-host bot SUBCOMMAND --community … ARGS…` (to
# disable, enable or update a bot), and `sleep SECONDS`.
#
# Build first: scripts/e2e.sh builds zaun-host and the driver (or run its s_build commands).
# Usage: scripts/smoke-bots.sh SCRIPT FILE.zbot...
# shellcheck source-path=SCRIPTDIR
set -uo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/lib/common.sh"
source "$(dirname "${BASH_SOURCE[0]}")/lib/e2e.sh"

SCRIPT="$1"
shift
E2E="$ROOT/target/smoke"
STATE="$E2E/state"
DATA="$E2E/h"
rm -rf "$E2E"
mkdir -p "$E2E/logs" "$STATE"
trap stop_driver EXIT
fails=0

host init --data-dir "$DATA" --smp 'smp://AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=@127.0.0.1:1' >/dev/null
sed -i 's/^community_creation = .*/community_creation = "open"/' "$DATA/zaun-host.toml"
printf '\n[bots]\nenabled = true\nallow_network = false\ndefault_registries = false\n' >>"$DATA/zaun-host.toml"
start_driver
community="$(cat "$STATE/driver/community")"

for file in "$@"; do
  if host_bot install --community "$community" --grant-all --yes "$file" >"$E2E/logs/install.json" 2>&1; then
    echo "ok   install $(basename "$file")"
  else
    echo "FAIL install $(basename "$file"): $(tail -c 300 "$E2E/logs/install.json")"
    fails=$((fails + 1))
  fi
done

last='{}'
while IFS= read -r line || [[ -n "$line" ]]; do
  [[ -z "${line// /}" || "$line" == \#* ]] && continue
  request="${line%%=>*}"
  pattern=""
  if [[ "$line" == *"=>"* ]]; then
    pattern="${line#*=>}"
    pattern="${pattern#"${pattern%%[! ]*}"}"
  fi
  msg="$(jq -r '.answer.message.message.message_id // .answer.message.message_id // .message.message_id // empty' <<<"$last")"
  channel="$(jq -r '[.. | objects | .channel_id? // empty | strings][0] // empty' <<<"$last")"
  request="${request//\{msg\}/$msg}"
  request="${request//\{channel\}/$channel}"
  while [[ "$request" =~ \{cid:([^}]*)\} ]]; do
    prefix="${BASH_REMATCH[1]}"
    cid="$(jq -r --arg p "$prefix" '[.. | objects | .custom_id? // empty | select(startswith($p))][0] // empty' <<<"$last")"
    request="${request//\{cid:$prefix\}/$cid}"
  done
  request="${request%"${request##*[! ]}"}"
  if [[ "$request" == sleep\ * ]]; then
    sleep "${request#sleep }"
    echo "ok   $request"
    continue
  fi
  if [[ "$request" == host\ * ]]; then
    read -ra words <<<"${request#host }"
    if host_bot "${words[0]}" --community "$community" "${words[@]:1}" >"$E2E/logs/host.out" 2>&1; then
      echo "ok   $request"
    else
      echo "FAIL $request: $(tail -c 300 "$E2E/logs/host.out")"
      fails=$((fails + 1))
    fi
    continue
  fi
  answer="$( (ask "$request") 2>&1)"
  if ! jq -e . >/dev/null 2>&1 <<<"$answer"; then
    echo "FAIL $request: $answer"
    fails=$((fails + 1))
    continue
  fi
  # A message-bearing answer becomes the context for {msg}, {channel} and {cid:…}.
  if jq -e '.answer.message // .message' >/dev/null 2>&1 <<<"$answer"; then last="$answer"; fi
  shown="$(jq -c '[.. | objects | (.content?, .title?, .description?, .label?) | strings] | unique' <<<"$answer" | cut -c1-260)"
  if [[ -n "$pattern" ]] && ! grep -qE "$pattern" <<<"$(jq -c . <<<"$answer")"; then
    echo "FAIL $request"
    echo "     wanted /$pattern/, got $shown"
    fails=$((fails + 1))
  else
    echo "ok   $request"
    echo "     $shown"
  fi
done <"$SCRIPT"

echo "smoke-bots: $fails failed"
exit $((fails > 0))
