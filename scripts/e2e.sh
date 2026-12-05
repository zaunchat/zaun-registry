#!/usr/bin/env bash
# shellcheck source-path=SCRIPTDIR
# e2e.sh: the end-to-end check of the registry, from a new bot to an installed, updated bot
# on a real Zaun host, and the refusals a host owes its operator.
#
#   1. zbot new (Rust), build, keygen, release 1.0.0. A TypeScript bot is skipped: its SDK is
#      not published, so it cannot be built offline.
#   2. zreg init a temporary community registry (and an empty official one it points at),
#      zbot submit, then zreg validate --pr with a synthetic event and a GitHub fixture.
#   3. zreg build and sign with a temporary registry key; the host reads it from mirror_dir.
#   4. zaun-host with [[bots.registry]] for it: bot search, bot install APP_ID, and the bot
#      answers /ping in a channel.
#   5. 1.1.0 reaches a new internet host: bot update --check shows the delta, and applying
#      the update gives pending_approval.
#   6. A higher serial, then the old catalog again: the host refuses the rollback. A tampered
#      package and an expired catalog are refused too.
#
# How the host runs. `zaun-host run` needs a reachable SMP relay, and a community exists
# only after an owner creates it over SimpleX; there is no smp-server here and no network.
# So scripts/lib/e2e-host is a small driver that runs the zaun-host library exactly as
# `zaun-host run` does, but on simplex-client's in-memory SMP server, with a community owner
# on the same server. Every `bot …` command goes through the real `zaun-host` binary and the
# host's control socket. The owner runs /ping as the host's own bot test does.
#
# No network is used: zreg, zbot, zaun-host and the driver run in `unshare -rn`, and cargo
# runs offline. The bot project's git dependency on the zaun-bot crate is rewritten to the
# local zaun-bot worktree, because it cannot be fetched offline.
#
# Usage: scripts/e2e.sh
# Needs: cargo (offline, wasm32-wasip2), python3, jq, unshare, and the worktrees
#   ../zaun-bot-registry (zbot, zaun-bot) and ../zaun-community-registry (zaun-host).
# Exit status: 0 when every step passes, 1 otherwise. Everything is in target/e2e/.

set -euo pipefail
# shellcheck source=lib/common.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/common.sh"
# shellcheck source=lib/e2e.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/e2e.sh"

APP=io.github.e2e-tester.pingbot
APP2=io.github.e2e-tester.pongbot
NEW_HOST=api.pingbot.example
REGISTRY_URL=https://community.e2e.example
ASSETS=https://github.com/e2e-org/community/releases/download
REV=0123456789abcdef0123456789abcdef01234567

started=$SECONDS
preflight
need cmp sed
[[ -f "$HOST_WORKTREE/Cargo.toml" ]] ||
  die "the zaun-community worktree is missing: $HOST_WORKTREE"
stop_driver 2>/dev/null || true
rm -rf "$E2E"
mkdir -p "$STATE" "$E2E/logs" "$E2E/hosted" "$E2E/uploads" "$E2E/keys"
chmod 700 "$E2E/keys"
# E2E_ALLOW_NETWORK=false runs the host with the default [bots] allow_network = false.
# E2E_KEEP=1 leaves the host running at the end, for a look with `zaun-host bot … --data-dir`.
[[ -n "${E2E_KEEP:-}" ]] || trap stop_driver EXIT

official=(--official "$E2E/official-out/catalog.json" --official-key "$E2E/keys/official.key.pub")

# --- 0. tools ---------------------------------------------------------------------------------

s_build() {
  build_tools
  mkdir -p "$HOST_WORKTREE/target/tmp"
  (cd "$HOST_WORKTREE" && TMPDIR="$HOST_WORKTREE/target/tmp" cargo build --offline --quiet -p zaun-host)
  note "zaun-host: $HOST_BIN"
  # The driver builds the host's exact crate versions: its lock starts from the host's.
  cp "$HOST_WORKTREE/Cargo.lock" "$DRIVER_SRC/Cargo.lock"
  (cd "$DRIVER_SRC" && TMPDIR="$ROOT/target/tmp" cargo build --offline --quiet --target-dir "$DRIVER_TARGET")
  note "e2e-host: $DRIVER_BIN"
  detail "zreg, zbot, zaun-host and the e2e-host driver built offline"
}

# --- 1. a bot -----------------------------------------------------------------------------------

s_bot_new() {
  cd "$E2E"
  zbot new pingbot --app-id "$APP" >"$E2E/logs/new.log" 2>&1
  [[ -f pingbot/Cargo.toml && -f pingbot/zaun-bot.toml ]] || fail "zbot new wrote no project"
  grep -q '^zaun-bot = { git = ' pingbot/Cargo.toml || fail "unexpected zaun-bot dependency in Cargo.toml"
  sed -i "s|^zaun-bot = .*|zaun-bot = { path = \"$BOT_WORKTREE/crates/zaun-bot\" }|" pingbot/Cargo.toml
  sed -i 's/^version = .*/version = "1.0.0"/' pingbot/zaun-bot.toml
  (cd pingbot && TMPDIR="$ROOT/target/tmp" zbot build >"$E2E/logs/build.log" 2>&1) ||
    fail "zbot build failed; see $E2E/logs/build.log"
  local wasm
  wasm="$(ls pingbot/target/wasm32-wasip2/release/*.wasm)"
  detail "zbot new + build: $(basename "$wasm") ($(stat -c %s "$wasm") bytes); zaun-bot dep rewritten to a path"
}

s_bot_new_ts() {
  cd "$E2E"
  zbot new tsbot --lang ts --app-id io.github.e2e-tester.tsbot >"$E2E/logs/new-ts.log" 2>&1 ||
    fail "zbot new --lang ts failed"
  [[ -f tsbot/package.json ]] || fail "zbot new --lang ts wrote no package.json"
  skip "scaffold ok; build not run: @zaun/bot is not on npm, so npm install cannot work offline"
}

s_release() {
  cd "$E2E"
  zbot keygen -o "$E2E/keys/publisher.key" >/dev/null 2>&1
  put publisher_key "$(key_id "$E2E/keys/publisher.key.pub")"
  zbot release pingbot --key "$E2E/keys/publisher.key" --source-repo e2e-tester/pingbot \
    --source-rev "$REV" --repo-id 900000001 -o "$E2E/dist" >"$E2E/logs/release-1.0.0.log" 2>&1 ||
    fail "zbot release failed; see $E2E/logs/release-1.0.0.log"
  local pkg="$E2E/dist/$APP-1.0.0.zbot" world
  [[ -f "$pkg" ]] || fail "zbot release wrote no $APP-1.0.0.zbot"
  world="$(zbot verify --format json "$pkg" | jq -r .world)"
  cp "$pkg" "$E2E/uploads/"
  detail "keygen $(get publisher_key | cut -c1-8)…, release 1.0.0 ($(stat -c %s "$pkg") bytes, $world)"
}

# --- 2. registry and pull request ---------------------------------------------------------------

s_registry_init() {
  cd "$E2E"
  zreg keygen "$E2E/keys/official.key" >/dev/null 2>&1
  zreg keygen "$E2E/keys/community.key" >/dev/null 2>&1
  zreg init official --profile official --name "E2E Official" --url https://official.e2e.example \
    --key "$E2E/keys/official.key.pub" --source-owner e2e-org >/dev/null
  zreg build --repo official --first-build --live-catalog "$E2E/none.json" --out official-out \
    >"$E2E/logs/official-build.log" 2>&1 || fail "official build failed; see $E2E/logs/official-build.log"
  zreg sign --key "$E2E/keys/official.key" official-out/catalog.json >/dev/null
  zreg init community --profile community --name "E2E Community" --url "$REGISTRY_URL" \
    --key "$E2E/keys/community.key.pub" --source-owner e2e-org \
    --official-key "$E2E/keys/official.key.pub" --official-url https://official.e2e.example/catalog.json >/dev/null
  zreg validate --repo community "${official[@]}" >/dev/null || fail "the new registry does not validate"
  put registry_id "$(key_id "$E2E/keys/community.key.pub")"
  detail "community registry $(get registry_id | cut -c1-8)… (and an empty official one it names)"
}

URL1="https://github.com/e2e-tester/pingbot/releases/download/v1.0.0/$APP-1.0.0.zbot"

s_submit() {
  cd "$E2E"
  local out rc=0
  cp -a community head
  out="$(zbot submit --registry head --package "dist/$APP-1.0.0.zbot" --url "$URL1" \
    --publisher e2e-tester --github-login e2e-tester --github-id 7700001 "${official[@]}" 2>&1)" || rc=$?
  if ((rc != 1)) || ! grep -q 'TODO(zbot)' <<<"$out"; then
    fail "the first submit should stop at the starter files' TODO marks (exit $rc)"
  fi
  fill_listing "head/bots/$APP" "Answers /ping with pong." \
    "It answers /ping with pong. It needs SEND_MESSAGES to answer."
  zbot submit --registry head --package "dist/$APP-1.0.0.zbot" --url "$URL1" \
    --publisher e2e-tester "${official[@]}" >"$E2E/logs/submit-1.0.0.log" 2>&1 ||
    fail "zbot submit refused; see $E2E/logs/submit-1.0.0.log"
  # The publisher file goes in a pull request of its own first (zbot submit says so): a key
  # cannot sign a release in the pull request that adds it.
  cp -a community pub-head
  cp head/publishers/e2e-tester.toml pub-head/publishers/
  detail "starter files filled, submit ok; publisher and bot split into two pull requests"
}

# validate_pr NAME BASE HEAD ACTION: zreg validate --pr; saves report and review in $E2E/pr-NAME.
validate_pr() {
  local d="$E2E/pr-$1" rc=0
  mkdir -p "$d"
  github_fixture "$d/github.json"
  pr_event "$d/event.json" "$2" "$5"
  zreg --format json validate --pr --base "$3" --head "$4" --event "$d/event.json" \
    --github "$d/github.json" --packages-from "$E2E/uploads" --report-out "$d/report.json" \
    "${official[@]}" >"$d/out.json" 2>"$d/err.txt" || rc=$?
  ((rc == 0)) || fail "zreg validate --pr refused ($rc): $(jq -c '[.diagnostics[]? | select(.severity == "error") | .code]' "$d/out.json" 2>/dev/null || head -c 200 "$d/err.txt")"
  zreg --format json review --report "$d/report.json" >"$d/review.json"
}

s_validate_pr() {
  cd "$E2E"
  validate_pr publisher 1 community pub-head opened
  rm -rf community && mv pub-head community
  validate_pr bot 2 community head opened
  jq -e '.labels | index("new-bot")' pr-bot/review.json >/dev/null ||
    fail "the review should label it new-bot: $(jq -c .labels pr-bot/review.json)"
  # The pull request merges.
  rm -rf community && mv head community
  zreg validate --repo community "${official[@]}" >/dev/null || fail "the merged registry does not validate"
  detail "publisher PR and bot PR passed; bot PR labels $(jq -c .labels pr-bot/review.json)"
}

# --- 3. build, sign, serve ----------------------------------------------------------------------

# build_catalog OUT [ZREG BUILD ARGS...]: build, sign and verify the community catalog.
build_catalog() {
  local out="$1"
  shift
  cp "$E2E/uploads/"*.zbot "$E2E/hosted/"
  zreg build --repo "$E2E/community" --packages "$E2E/hosted" --asset-base "$ASSETS" \
    --out "$E2E/$out" "${official[@]}" "$@" >"$E2E/logs/build-$out.log" 2>&1 ||
    fail "zreg build failed; see $E2E/logs/build-$out.log"
  zreg sign --key "$E2E/keys/community.key" "$E2E/$out/catalog.json" >/dev/null
  zreg verify --key "$E2E/keys/community.key.pub" --histories "$E2E/$out/catalog.json" >/dev/null ||
    fail "zreg verify refused $out"
}

s_build_sign() {
  build_catalog out-1 --first-build --live-catalog "$E2E/none.json"
  serve "$E2E/out-1"
  put serial1 "$(jq .serial "$E2E/out-1/catalog.json")"
  detail "serial $(get serial1), $(jq '.bots | length' "$E2E/out-1/catalog.json") bot; served from mirror_dir"
}

# --- 4. host: search, install, run --------------------------------------------------------------

s_host() {
  local key out="$E2E/logs/registry-list.txt"
  host init --data-dir "$DATA" --smp 'smp://AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=@127.0.0.1:1' >/dev/null
  key="$(sed -n 's/^key = "\(.*\)"$/\1/p' "$E2E/keys/community.key.pub")"
  sed -i 's/^community_creation = .*/community_creation = "open"/' "$DATA/zaun-host.toml"
  cat >>"$DATA/zaun-host.toml" <<EOF

[bots]
enabled = true
allow_network = ${E2E_ALLOW_NETWORK:-true}

[[bots.registry]]
name = "e2e"
url = "$REGISTRY_URL/catalog.json"
key = "$key"
mirror_dir = "$E2E/mirror"
EOF
  host bot registry list --data-dir "$DATA" >"$out" 2>&1 || fail "bot registry list failed: $(tail -c 300 "$out")"
  # The built-in registries are listed with their compiled-in keys and marks (their catalogs
  # may not be reachable from here; that is reported per registry, not as a failure).
  grep -q '  mark official$' "$out" && grep -q '  mark community$' "$out" \
    || fail "the built-in official and community registries should be listed with their marks: $(head -c 400 "$out")"
  grep -q "key $(get registry_id)  mark third_party" "$out" || fail "bot registry list: $(cat "$out")"
  start_driver
  put community "$(cat "$STATE/driver/community")"
  detail "registry list: e2e third_party, built-ins official and community; community $(get community | cut -c1-8)…"
}

s_search() {
  host_json "$E2E/logs/search.json" search ping
  jq -e --arg app "$APP" '.bots[] | select(.app_id == $app and .registry == "e2e" and .version == "1.0.0" and .mark == "third_party")' \
    "$E2E/logs/search.json" >/dev/null || fail "bot search: $(jq -c .bots "$E2E/logs/search.json")"
  detail "found $APP 1.0.0 in e2e (third_party)"
}

s_install() {
  local card="$E2E/logs/install.json"
  host_json "$card" install --community "$(get community)" --registry e2e --yes "$APP"
  jq -e '.version == "1.0.0" and .state == "enabled" and .source.kind == "third_party" and .source.registry_name == "e2e"' \
    "$card" >/dev/null || fail "install card: $(jq -c '{version, state, source}' "$card")"
  [[ "$(jq -r .source.registry_id "$card")" == "$(get registry_id)" ]] || fail "the card names another registry id"
  [[ "$(jq -r .sha3_hex "$card")" == "$(sha3 "$E2E/uploads/$APP-1.0.0.zbot")" ]] || fail "the installed SHA3-256 is not the release's"
  put bot_member "$(jq -r .member_id "$card")"
  detail "installed 1.0.0, enabled, source third_party/e2e"
}

s_bot_runs() {
  local answer bots
  answer="$(ask "run ping")"
  [[ "$(jq -r .content <<<"$answer")" == pong ]] || fail "/ping got $(jq -c . <<<"$answer")"
  [[ "$(jq -r .author_id <<<"$answer")" == "$(get bot_member)" ]] || fail "someone else answered /ping"
  bots="$(ask bots)"
  jq -e --arg app "$APP" '.bots[] | select(.app_id == $app) | .source.kind == "third_party"' <<<"$bots" >/dev/null ||
    fail "members see no registry source on the card: $(jq -c '.bots[0].source' <<<"$bots")"
  detail "/ping -> pong from the bot; members' card shows source third_party"
}

# --- 5. 1.1.0 ---------------------------------------------------------------------------------

URL2="https://github.com/e2e-tester/pingbot/releases/download/v1.1.0/$APP-1.1.0.zbot"

s_release_v11() {
  cd "$E2E"
  sed -i 's/^version = .*/version = "1.1.0"/' pingbot/zaun-bot.toml
  sed -i "s|^# network = .*|network = [\"$NEW_HOST\"]|" pingbot/zaun-bot.toml
  grep -q "^network = \[\"$NEW_HOST\"\]" pingbot/zaun-bot.toml || fail "could not add the network host"
  (cd pingbot && TMPDIR="$ROOT/target/tmp" zbot build >>"$E2E/logs/build.log" 2>&1) || fail "zbot build 1.1.0 failed"
  zbot release pingbot --key "$E2E/keys/publisher.key" --source-repo e2e-tester/pingbot \
    --source-rev "${REV/0/1}" --repo-id 900000001 -o "$E2E/dist" >"$E2E/logs/release-1.1.0.log" 2>&1 ||
    fail "zbot release 1.1.0 failed"
  cp "dist/$APP-1.1.0.zbot" uploads/
  cp -a community head
  zbot submit --registry head --package "dist/$APP-1.1.0.zbot" --url "$URL2" \
    --publisher e2e-tester "${official[@]}" >"$E2E/logs/submit-1.1.0.log" 2>&1 || fail "zbot submit 1.1.0 refused"
  validate_pr update 3 community head opened
  jq -e '.labels | index("expands-permissions")' pr-update/review.json >/dev/null ||
    fail "the review should label it expands-permissions: $(jq -c .labels pr-update/review.json)"
  jq -e --arg h "$NEW_HOST" '.comment | contains($h)' pr-update/review.json >/dev/null ||
    fail "the review comment should name $NEW_HOST"
  rm -rf community && mv head community
  build_catalog out-2 --previous "$E2E/out-1"
  jq -e --arg app "$APP" --arg h "$NEW_HOST" \
    '.bots[] | select(.app_id == $app) | .latest.stable | .version == "1.1.0" and .delta.network_added == [$h]' \
    out-2/catalog.json >/dev/null || fail "catalog 2 should offer 1.1.0 with network_added [$NEW_HOST]"
  serve "$E2E/out-2"
  put serial2 "$(jq .serial out-2/catalog.json)"
  detail "1.1.0 released, PR labelled expands-permissions, catalog serial $(get serial2) with the delta"
}

s_update_check() {
  local r="$E2E/logs/update-check.json"
  host_json "$r" update --community "$(get community)" --check "$APP"
  jq -e '.bots[0].update.version == "1.1.0"' "$r" >/dev/null || fail "--check found no 1.1.0: $(jq -c . "$r")"
  jq -e --arg h "network:$NEW_HOST" '.bots[0].update.beyond_grants | index($h)' "$r" >/dev/null ||
    fail "--check should show network:$NEW_HOST beyond the grants: $(jq -c .bots[0].update "$r")"
  host_json "$E2E/logs/info-after-check.json" info --community "$(get community)" "$APP"
  jq -e '.version == "1.0.0"' "$E2E/logs/info-after-check.json" >/dev/null || fail "a check changed the bot"
  detail "1.1.0 asks beyond grants: $(jq -c .bots[0].update.beyond_grants "$r"); bot unchanged"
}

# The daily check's round with auto_update = "within-grants": a release that asks for more is
# not applied, it waits for the owner (integration.md section 2, "Automatic updates").
s_auto_round() {
  local r="$E2E/logs/auto-round.json" c
  c="$(get community)"
  ask "round" >"$r"
  host_json "$E2E/logs/info-auto.json" info --community "$c" "$APP"
  jq -e '.state == "pending_approval" and .version == "1.0.0"' "$E2E/logs/info-auto.json" >/dev/null ||
    fail "the automatic round should leave 1.1.0 waiting: $(jq -c '{state, version}' "$E2E/logs/info-auto.json")"
  detail "1.1.0 asks for more: the round sends it to pending_approval, 1.0.0 stays"
}

s_update_apply() {
  local r="$E2E/logs/update.json"
  host_json "$r" update --community "$(get community)" "$APP"
  jq -e '.state == "pending_approval" and .version == "1.0.0"' "$r" >/dev/null ||
    fail "the update should wait in pending_approval: $(jq -c '{state, version}' "$r")"
  jq -e --arg h "$NEW_HOST" '.requested.capabilities.network | index($h)' "$r" >/dev/null ||
    fail "the waiting update should request $NEW_HOST: $(jq -c .requested "$r")"
  detail "state pending_approval, version 1.0.0, requests network $NEW_HOST"
}

# integration.md: while an update waits, "the bot keeps running its current version".
s_still_runs() {
  local answer c
  c="$(get community)"
  host_json "$E2E/logs/info-pending.json" info --community "$c" "$APP"
  answer="$(ask "run ping")"
  printf '%s\n' "$answer" >"$E2E/logs/ping-pending.json"
  if [[ "$(jq -r .content <<<"$answer")" != pong || "$(jq -r .listed <<<"$answer")" != true ]]; then
    fail "HOST BUG: while 1.1.0 waits (state $(jq -r .state "$E2E/logs/info-pending.json")), 1.0.0 does not serve: /ping listed=$(jq -r .listed <<<"$answer"), answer: $(jq -r '.content // .error' <<<"$answer")"
  fi
  detail "1.0.0 answers /ping while 1.1.0 waits for the owner"
}

# --- 6. refusals --------------------------------------------------------------------------------

s_rollback() {
  local c
  c="$(get community)"
  # A second bot arrives (merged without a pull request; its PR is covered above): it gives
  # the tamper and expiry checks below an install to refuse.
  cd "$E2E"
  mkdir -p pongbot
  cp pingbot/zaun-bot.toml pongbot/
  sed -i "s/^app_id = .*/app_id = \"$APP2\"/; s/^name = .*/name = \"pongbot\"/; s/^version = .*/version = \"1.0.0\"/; /^network = /d" pongbot/zaun-bot.toml
  zbot release pongbot --component pingbot/target/wasm32-wasip2/release/pingbot.wasm \
    --key "$E2E/keys/publisher.key" --source-repo e2e-tester/pongbot --source-rev "$REV" \
    --repo-id 900000002 -o "$E2E/dist" >"$E2E/logs/release-pongbot.log" 2>&1 || fail "pongbot release failed"
  cp "dist/$APP2-1.0.0.zbot" uploads/
  local url="https://github.com/e2e-tester/pongbot/releases/download/v1.0.0/$APP2-1.0.0.zbot" rc=0
  zbot submit --registry community --package "dist/$APP2-1.0.0.zbot" --url "$url" \
    --publisher e2e-tester "${official[@]}" >/dev/null 2>&1 || rc=$?
  ((rc == 1)) || fail "the first pongbot submit should stop at its TODO marks"
  fill_listing "community/bots/$APP2" "Answers /ping with pong, too." "It answers /ping."
  zbot submit --registry community --package "dist/$APP2-1.0.0.zbot" --url "$url" \
    --publisher e2e-tester "${official[@]}" >/dev/null 2>&1 || fail "pongbot submit refused"
  build_catalog out-3 --previous "$E2E/out-2"
  put serial3 "$(jq .serial out-3/catalog.json)"
  (($(get serial3) > $(get serial2))) || fail "the serial did not rise"
  serve "$E2E/out-3"
  host_json "$E2E/logs/check-3.json" update --community "$c" --check "$APP"
  # The registry, or a mirror, serves the older catalog again.
  serve "$E2E/out-2"
  # --check reports per bot and exits 0; the note must name the serial.
  host_json "$E2E/logs/rollback-check.json" update --community "$c" --check "$APP"
  jq -e '.bots[0].notes | any(test("serial"))' "$E2E/logs/rollback-check.json" >/dev/null ||
    fail "--check on the old catalog should report the rollback: $(jq -c .bots[0] "$E2E/logs/rollback-check.json")"
  jq -e '.bots[0].update == null' "$E2E/logs/rollback-check.json" >/dev/null ||
    fail "--check offered an update from the old catalog"
  host_refuses 'serial' "$E2E/logs/rollback.txt" install --community "$c" --yes "$APP2"
  # Search browses: it lists nothing from the old catalog and warns.
  host_json "$E2E/logs/rollback-search.json" search pong
  jq -e '(.bots | length == 0) and (.warnings | any(test("serial")))' "$E2E/logs/rollback-search.json" >/dev/null ||
    fail "search on the old catalog: $(jq -c . "$E2E/logs/rollback-search.json")"
  host_json "$E2E/logs/info-after-rollback.json" info --community "$c" "$APP"
  jq -e '.version == "1.0.0"' "$E2E/logs/info-after-rollback.json" >/dev/null || fail "the rollback changed the bot"
  serve "$E2E/out-3"
  detail "serial $(get serial2) after $(get serial3): install refused; --check and search warn, offer nothing"
}

s_tampered() {
  local c pkg="$E2E/mirror/packages/$APP2-1.0.0.zbot" r="$E2E/logs/install-pongbot.json"
  c="$(get community)"
  [[ -f "$pkg" ]] || fail "blocked: pongbot is not in the mirror"
  # Flip one byte in the middle of the package.
  python3 -I -c 'import sys; p=sys.argv[1]; b=bytearray(open(p,"rb").read()); b[len(b)//2]^=1; open(p,"wb").write(b)' "$pkg"
  cmp -s "$pkg" "$E2E/uploads/$APP2-1.0.0.zbot" && fail "the tampering changed nothing"
  host_refuses 'SHA3-256' "$E2E/logs/tampered.txt" install --community "$c" --yes "$APP2"
  host_json "$E2E/logs/list-after-tamper.json" list --community "$c"
  jq -e --arg app "$APP2" '[.. | objects | select(.app_id? == $app)] | length == 0' \
    "$E2E/logs/list-after-tamper.json" >/dev/null || fail "the tampered package was installed"
  # The untouched package installs: the refusal was the tampering.
  cp "$E2E/uploads/$APP2-1.0.0.zbot" "$pkg"
  host_json "$r" install --community "$c" --yes "$APP2"
  jq -e '.version == "1.0.0" and .source.kind == "third_party"' "$r" >/dev/null || fail "pongbot did not install"
  host_json "$E2E/logs/remove-pongbot.json" remove --community "$c" "$APP2"
  detail "one flipped byte: refused, the package does not match the catalog's SHA3-256; the intact one installs"
}

s_expired() {
  local c now past expires
  c="$(get community)"
  # A registry that stopped re-signing: a catalog with a one-day lifetime, built to expire 20
  # seconds from now. zreg signs only a catalog that has not expired, so it is signed now
  # and served once it has. Its serial is higher than any the host stored.
  now="$(date -u +%s)"
  past=$((now - 86400 + 20))
  cp -a "$E2E/community" "$E2E/community-then"
  sed -i '/^\[policy\]/a catalog_lifetime_days = 1' "$E2E/community-then/registry.toml"
  cp "$E2E/uploads/"*.zbot "$E2E/hosted/"
  zreg build --repo "$E2E/community-then" --packages "$E2E/hosted" --asset-base "$ASSETS" \
    --previous "$E2E/out-3" --now "$past" --out "$E2E/out-expired" "${official[@]}" \
    >"$E2E/logs/build-expired.log" 2>&1 || fail "the expiring build failed; see $E2E/logs/build-expired.log"
  zreg sign --key "$E2E/keys/community.key" "$E2E/out-expired/catalog.json" >/dev/null 2>&1 ||
    fail "zreg sign refused the expiring catalog"
  expires="$(jq .expires "$E2E/out-expired/catalog.json")"
  (($(jq .serial "$E2E/out-expired/catalog.json") > $(get serial3))) || fail "its serial is not higher"
  zreg verify --key "$E2E/keys/community.key.pub" "$E2E/out-expired/catalog.json" >/dev/null ||
    fail "zreg verify refused the catalog before it expired"
  while (($(date -u +%s) <= expires)); do sleep 1; done
  serve "$E2E/out-expired"
  host_refuses 'expired' "$E2E/logs/expired-install.txt" install --community "$c" --yes "$APP2"
  host_refuses 'expired' "$E2E/logs/expired-update.txt" update --community "$c" "$APP"
  host_json "$E2E/logs/info-after-expired.json" info --community "$c" "$APP"
  jq -e '.version == "1.0.0"' "$E2E/logs/info-after-expired.json" >/dev/null || fail "the expired catalog changed the bot"
  detail "serial $(jq .serial "$E2E/out-expired/catalog.json"), expired: install and update refused"
}

run_step "build tools" s_build
run_step "1 zbot new (Rust)" s_bot_new
run_step "1 zbot new (TS)" s_bot_new_ts
run_step "1 keygen + release" s_release
run_step "2 zreg init" s_registry_init
run_step "2 zbot submit" s_submit
run_step "2 validate --pr" s_validate_pr
run_step "3 build + sign" s_build_sign
run_step "4 host + registry" s_host
run_step "4 bot search" s_search
run_step "4 bot install" s_install
run_step "4 bot runs (/ping)" s_bot_runs
run_step "5 release 1.1.0" s_release_v11
run_step "5 update --check" s_update_check
run_step "5 auto round" s_auto_round
run_step "5 update -> pending" s_update_apply
run_step "5 1.0.0 still runs" s_still_runs
run_step "6 rollback refused" s_rollback
run_step "6 tampered refused" s_tampered
run_step "6 expired refused" s_expired
[[ -n "${E2E_KEEP:-}" ]] || stop_driver

print_table
note "Logs and every intermediate file are in $E2E."
if ((FAILED > 0)); then
  printf '%se2e: %s of %s steps failed (%s)%s\n' "$RED" "$FAILED" "${#RESULTS[@]}" "$(elapsed "$started")" "$RESET"
  exit 1
fi
printf '%se2e: ok in %s%s\n' "$GREEN" "$(elapsed "$started")" "$RESET"
