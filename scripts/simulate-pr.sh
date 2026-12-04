#!/usr/bin/env bash
# shellcheck source-path=SCRIPTDIR
# simulate-pr.sh: runs `zreg validate --pr` on synthetic pull requests against the demo
# community registry, and checks each outcome and its error codes.
#
# For every scenario it makes a base and a head checkout (plain copies under target/sim/),
# a pull_request_target event payload and a GitHub fixture (the answers `--github api` would
# get: registry maintainers, logins by numeric id, repository ids and label events). Packages
# are served from a local directory with the hidden `--packages-from` option, so the real
# download rules still run. No network is used: every zreg and zbot call runs in
# `unshare -rn`.
#
# The expected codes come from the registry specification, not from what zreg prints. A
# scenario passes when the exit status matches, every required code is present, and no
# other error code appears beyond those the scenario allows.
#
# The official catalog used here is the demo's official registry plus one extra bot,
# io.github.mira-okafor.translate, built and signed with the demo's official key. That gives
# an app id outside the reserved namespaces that the official catalog lists.
#
# Usage: scripts/simulate-pr.sh   (run scripts/demo-registry.sh first)
# Exit status: 0 when every scenario matches, 1 otherwise.

set -euo pipefail
# shellcheck source=lib/common.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/common.sh"

SIM="$ROOT/target/sim"
DEMO_COMMUNITY="$DEMO/community"
DEMO_OFFICIAL="$DEMO/official"
OFFICIAL_KEY="$KEYS/dev-official-registry.key.pub"

# The GitHub accounts of the simulation (ids are invented).
MIRA=4100231 TOMAS=5200417 ADA=5200988 JUNIPER=6300112 MALLORY=6666601 SAM=9000001
NOW="$(date -u +%s)"
PUSHED=$((NOW - 3600))         # when the head last changed (pull_request.updated_at)
FRESH=$((PUSHED + 1800))       # a label applied after that
STALE=$((PUSHED - 1800))       # a label applied before it
TODAY="$(date -u +%Y-%m-%d)"

started=$SECONDS
preflight
[[ -f "$DEMO_COMMUNITY/registry.toml" && -f "$DEMO/work/out/official/catalog.json" ]] ||
  die "the demo is missing; run scripts/demo-registry.sh first"
expires="$(jq .expires "$DEMO/work/out/official/catalog.json")"
((expires > NOW)) || die "the demo's official catalog has expired; run scripts/demo-registry.sh again"
build_tools

step "Preparing $SIM"
rm -rf "$SIM"
rm -f "$KEYS"/dev-sim-*
mkdir -p "$SIM"/{uploads,sources,cases}
cp "$DEMO/work/uploads/"*.zbot "$SIM/uploads/"
dev_key zbot dev-sim-juniper
dev_key zbot dev-sim-mira-2
note "new publisher key dev-sim-juniper: $(key_id "$KEYS/dev-sim-juniper.key.pub")"
note "Mira's second key dev-sim-mira-2: $(key_id "$KEYS/dev-sim-mira-2.key.pub")"

# package NAME APP_ID VERSION KEY OWNER/REPO REPO_ID SAMPLE [BOT_NAME [MANIFEST_TAIL]]: packs a release with `zbot release`
# into $SIM/uploads (named as its URL's last segment) and saves its releases.toml row in
# $SIM/rows/NAME.
mkdir -p "$SIM/rows"
package() {
  local name="$1" app_id="$2" version="$3" key="$4" repo="$5" repo_id="$6" sample="$7"
  local src="$SIM/sources/$name" json
  mkdir -p "$src"
  cat >"$src/zaun-bot.toml" <<EOF
app_id = "$app_id"
version = "$version"
name = "${8:-Pingback}"
description = "A bot made for the pull request simulation."
permissions = ["VIEW_CHANNEL", "SEND_MESSAGES"]
${9:-}
EOF
  "${MEDIA[@]}" component "$SAMPLES/$sample.zbot" "$src/component.wasm"
  json="$(zbot release "$src" --component "$src/component.wasm" --key "$KEYS/$key.key" \
    --source-repo "$repo" --source-rev 0123456789abcdef0123456789abcdef01234567 \
    --repo-id "$repo_id" -o "$src/dist" --format json)"
  cp "$src/dist/$app_id-$version.zbot" "$SIM/uploads/"
  printf '\n%s\n' "$(jq -r .row <<<"$json")" >"$SIM/rows/$name"
}

step "Packing the releases the pull requests add"
package pingback-1.1.0 io.github.mira-okafor.pingback 1.1.0 dev-publisher-mira mira-okafor/pingback 701234567 rs-ping \
  Pingback $'\n[capabilities]\nnetwork = ["status.pingback.example"]'
package feedback-1.2.0 example.harborlabs.feedback 1.2.0 dev-publisher-harbor harbor-labs/feedback-desk 702345678 rs-feedback-modal "Feedback Desk" \
  $'\n[capabilities]\nnetwork = ["relay.harborlabs.example"]\n\n[config.relay_token]\ndescription = "Token for your Harbor relay"\nsecret = true'
package pingback-0.9.0 io.github.mira-okafor.pingback 0.9.0 dev-publisher-mira mira-okafor/pingback 701234567 rs-ping
package standup io.github.juniper-lee.standup 1.0.0 dev-sim-juniper juniper-lee/standup 703456789 rs-poll-buttons "Standup"
package helper chat.zaun.helper 1.0.0 dev-publisher-mira mira-okafor/zaun-helper 701235000 rs-ping "Helper"
package dice io.github.mira-okafor.dice 1.0.0 dev-sim-mira-2 mira-okafor/dice 701235222 rs-ping "Dice"
package translate io.github.mira-okafor.translate 1.0.0 dev-publisher-mira mira-okafor/translate 701235111 rs-ping "Translate"
note "$(find "$SIM/uploads" -name '*.zbot' | wc -l) packages in $SIM/uploads"

# minimal_bot DIR PUBLISHER REPO SUMMARY ROW: a listing, a README and one release row.
minimal_bot() {
  mkdir -p "$1"
  cat >"$1/listing.toml" <<EOF
publisher = "$2"
summary = "$4"
categories = ["utility"]
license = "MIT"

[source]
repo = "https://github.com/$3"
EOF
  printf '# %s\n\n%s\n' "$(basename "$1")" "$4" >"$1/README.md"
  cp "$SIM/rows/$5" "$1/releases.toml"
}

step "An official catalog that also lists io.github.mira-okafor.translate"
official_tree="$SIM/official-tree"
cp -a "$DEMO_OFFICIAL/." "$official_tree/"
cp "$DEMO_COMMUNITY/publishers/mira.toml" "$official_tree/publishers/"
minimal_bot "$official_tree/bots/io.github.mira-okafor.translate" mira mira-okafor/translate \
  "Translates messages between languages." translate
mkdir -p "$SIM/official-assets"
cp "$DEMO/work/hosted/official/"*.zbot "$SIM/uploads/io.github.mira-okafor.translate-1.0.0.zbot" \
  "$SIM/official-assets/"
expect_rc 0 zreg validate --repo "$official_tree"
# --live-catalog (testing only) points the first-build check at a file that does not
# exist, instead of the real catalog_url, so nothing reaches the network.
expect_rc 0 zreg build --repo "$official_tree" --packages "$SIM/official-assets" --first-build \
  --live-catalog "$SIM/no-live-catalog.json" \
  --asset-base https://github.com/zaunchat/official-bots/releases/download --out "$SIM/official" >/dev/null 2>&1
expect_rc 0 zreg sign --key "$KEYS/dev-official-registry.key" "$SIM/official/catalog.json" >/dev/null
note "signed $SIM/official/catalog.json"

# --- the scenarios ---------------------------------------------------------------------

publisher_juniper() {
  cat >"$1/publishers/juniper.toml" <<EOF
name = "Juniper Lee"
description = "Bots that keep remote teams in sync."

[[maintainers]]
login = "juniper-lee"
github_id = $JUNIPER

[[namespaces]]
name = "io.github.juniper-lee"
github_id = $JUNIPER

[[keys]]
id = "$(key_id "$KEYS/dev-sim-juniper.key.pub")"
added = "$TODAY"
status = "active"
EOF
}
bot_standup() {
  minimal_bot "$1/bots/io.github.juniper-lee.standup" juniper juniper-lee/standup \
    "Runs a daily standup poll in your team channel." standup
}
PINGBACK="bots/io.github.mira-okafor.pingback"

m_new_publisher() { publisher_juniper "$1"; }
m_new_bot() { bot_standup "$1"; }
m_publisher_and_bot() { publisher_juniper "$1" && bot_standup "$1"; }
m_update() {
  cat "$SIM/rows/pingback-1.1.0" >>"$1/$PINGBACK/releases.toml"
  echo 'changelog = "Shows the round-trip time in milliseconds."' >>"$1/$PINGBACK/releases.toml"
}
m_listing() { sed -i 's/^summary = .*/summary = "Now maintained by someone else."/' "$1/$PINGBACK/listing.toml"; }
m_two_bots() {
  echo "Thanks for using it." >>"$1/$PINGBACK/README.md"
  echo "Thanks for using it." >>"$1/bots/io.github.mira-okafor.quickpoll/README.md"
}
m_github() { echo "# tweak" >>"$1/.github/workflows/validate.yml"; }
m_publisher() { sed -i 's/^description = .*/description = "Bots for everyone."/' "$1/publishers/mira.toml"; }
m_reserved() {
  minimal_bot "$1/bots/chat.zaun.helper" mira mira-okafor/zaun-helper "Answers questions about the server." helper
}
m_official() {
  minimal_bot "$1/bots/io.github.mira-okafor.translate" mira mira-okafor/translate \
    "Translates messages between languages." translate
}
m_new_key_and_release() {
  cat >>"$1/publishers/mira.toml" <<EOF

[[keys]]
id = "$(key_id "$KEYS/dev-sim-mira-2.key.pub")"
added = "$TODAY"
status = "active"
EOF
  minimal_bot "$1/bots/io.github.mira-okafor.dice" mira mira-okafor/dice "Rolls dice for tabletop games." dice
}
m_domain_release() { cat "$SIM/rows/feedback-1.2.0" >>"$1/bots/example.harborlabs.feedback/releases.toml"; }
m_lower() { cat "$SIM/rows/pingback-0.9.0" >>"$1/$PINGBACK/releases.toml"; }
m_edit_row() {
  sed -i '0,/^source_rev = "./s//source_rev = "f/' "$1/$PINGBACK/releases.toml"
}
# A right-to-left override that makes a link's host read backwards.
m_readme_bidi() { printf 'Status page: \xe2\x80\xaemoc.elpmaxe.sutats\xe2\x80\xac\n' >>"$1/$PINGBACK/README.md"; }
m_readme_ip() { echo "See [the status page](https://203.0.113.7/status)." >>"$1/$PINGBACK/README.md"; }
# The base holds a publisher file that does not parse; the head restores it.
b_broken_publisher() { echo 'name = [' >"$1/publishers/mira.toml"; }
m_repair_publisher() { cp "$DEMO_COMMUNITY/publishers/mira.toml" "$1/publishers/mira.toml"; }

LABEL_NONE='[]'
label() { printf '[{"name": "maintainer-override", "actor": %s, "applied_at": %s}]' "$1" "$2"; }

# The answers GitHub would give. Every demo account and repository is known. Whoever
# applied a label after the last push also approved the head commit first (a maintainer
# approves, then labels); a label from before the push goes with an approval of an older
# commit, which no longer counts.
fixture() { # FILE LABELS_JSON
  jq -n --argjson labels "$2" --argjson pushed "$PUSHED" \
    --argjson mira "$MIRA" --argjson tomas "$TOMAS" --argjson ada "$ADA" \
    --argjson juniper "$JUNIPER" --argjson mallory "$MALLORY" --argjson sam "$SAM" '{
    maintainers: [$sam],
    accounts: [
      {id: $mira, login: "mira-okafor"}, {id: $tomas, login: "tomas-lindqvist"},
      {id: $ada, login: "ada-reyes"}, {id: $juniper, login: "juniper-lee"},
      {id: $mallory, login: "mallory-k"}, {id: $sam, login: "sam-ito"}],
    repos: [
      {name: "mira-okafor/pingback", id: 701234567}, {name: "mira-okafor/quickpoll", id: 701234890},
      {name: "mira-okafor/zaun-helper", id: 701235000}, {name: "mira-okafor/translate", id: 701235111},
      {name: "harbor-labs/feedback-desk", id: 702345678}, {name: "harbor-labs/harbor-welcome", id: 702346012},
      {name: "mira-okafor/dice", id: 701235222}, {name: "juniper-lee/standup", id: 703456789}],
    approvals: [$labels[] | select(.applied_at > $pushed) | .actor],
    labels: $labels
  }' >"$1"
}

event() { # FILE NUMBER AUTHOR_ID AUTHOR_LOGIN ACTION LABEL_NAMES_JSON
  jq -n --argjson number "$2" --argjson id "$3" --arg login "$4" --arg action "$5" \
    --argjson labels "$6" --arg updated "$(date -u -d "@$PUSHED" +%Y-%m-%dT%H:%M:%SZ)" '{
    action: $action,
    number: $number,
    pull_request: {
      number: $number, user: {id: $id, login: $login},
      head: {sha: "5f0c3d2e1b4a69788796a5b4c3d2e1f0a9b8c7d6", ref: "submission"},
      base: {sha: "0d1c2b3a49586776655443322110ffeeddccbbaa", ref: "main"},
      updated_at: $updated, labels: [$labels[] | {name: .}]
    },
    repository: {full_name: "zaunchat/community-bots"}
  }' >"$1"
}

RESULTS=()
FAILED=0
KNOWN=0
number=100

# scenario NAME AUTHOR_ID LOGIN ACTION EXPECT REQUIRED ALLOWED LABELS MUTATE [BASE_MUTATE [GAP]]
# EXPECT is pass or refuse. REQUIRED and ALLOWED are space-separated error codes. GAP names
# a known, reported difference from the specification: a mismatch is then listed as a known
# gap and does not fail the run (a match is still "ok").
scenario() {
  local name="$1" id="$2" login="$3" action="$4" expect="$5" required="$6" allowed="$7"
  local labels="$8" mutate="$9" base_mutate="${10:-}" gap="${11:-}"
  local dir="$SIM/cases/$name" rc=0 got verdict missing extra code want_rc
  number=$((number + 1))
  mkdir -p "$dir"
  cp -a "$DEMO_COMMUNITY/." "$dir/base/"
  [[ -n "$base_mutate" ]] && "$base_mutate" "$dir/base"
  cp -a "$dir/base/." "$dir/head/"
  "$mutate" "$dir/head"
  diff -rq "$dir/base" "$dir/head" >/dev/null && die "$name: the change $mutate changed nothing"
  fixture "$dir/github.json" "$labels"
  event "$dir/event.json" "$number" "$id" "$login" "$action" "$(jq -c '[.[].name]' <<<"$labels")"
  zreg --format json validate --pr --base "$dir/base" --head "$dir/head" --event "$dir/event.json" \
    --github "$dir/github.json" --official "$SIM/official/catalog.json" --official-key "$OFFICIAL_KEY" \
    --packages-from "$SIM/uploads" --report-out "$dir/report.json" >"$dir/out.json" 2>"$dir/err.txt" || rc=$?
  if [[ "$rc" == 2 ]] || ! jq -e . "$dir/out.json" >/dev/null 2>&1; then
    got="usage error: $(head -c 200 "$dir/err.txt")"
  else
    got="$(jq -r '[.diagnostics[] | select(.severity == "error") | .code] | unique | join(" ")' "$dir/out.json")"
  fi
  want_rc=0
  [[ "$expect" == refuse ]] && want_rc=1
  missing="" extra=""
  for code in $required; do
    [[ " $got " == *" $code "* ]] || missing+=" $code"
  done
  for code in $got; do
    [[ " $required $allowed " == *" $code "* ]] || extra+=" $code"
  done
  if [[ "$rc" == "$want_rc" && -z "$missing" && -z "$extra" ]]; then
    verdict="ok"
  elif [[ -n "$gap" ]]; then
    verdict="KNOWN GAP (exit $rc): $gap"
    KNOWN=$((KNOWN + 1))
  else
    verdict="MISMATCH"
    FAILED=$((FAILED + 1))
    [[ "$rc" != "$want_rc" ]] && verdict+=" (exit $rc, want $want_rc)"
    [[ -n "$missing" ]] && verdict+=" missing:$missing"
    [[ -n "$extra" ]] && verdict+=" unexpected:$extra"
  fi
  RESULTS+=("$name|$expect ${required:-}|${got:--}|$verdict")
}

step "Running the scenarios"
scenario new-publisher-file "$JUNIPER" juniper-lee opened pass "" "" "$LABEL_NONE" m_new_publisher
scenario new-bot-new-publisher "$JUNIPER" juniper-lee opened pass "" "" "$LABEL_NONE" m_new_bot m_new_publisher
scenario update-by-maintainer "$MIRA" mira-okafor synchronize pass "" "" "$LABEL_NONE" m_update
scenario other-publishers-bot "$MALLORY" mallory-k opened refuse "E-OWNERSHIP" "" "$LABEL_NONE" m_listing
scenario two-bots "$MIRA" mira-okafor opened refuse "E-PR-SHAPE" "" "$LABEL_NONE" m_two_bots
scenario github-dir-edit "$MIRA" mira-okafor opened refuse "E-PROTECTED-PATH" "" "$LABEL_NONE" m_github
scenario publisher-edit "$MALLORY" mallory-k opened refuse "E-OWNERSHIP" "" "$LABEL_NONE" m_publisher
scenario publisher-edit-override "$MALLORY" mallory-k synchronize pass "" "" "$(label "$SAM" "$FRESH")" m_publisher
scenario publisher-edit-stale-override "$MALLORY" mallory-k synchronize refuse "E-LABEL-ACTOR" "E-OWNERSHIP" "$(label "$SAM" "$STALE")" m_publisher
scenario publisher-edit-override-by-author "$MALLORY" mallory-k synchronize refuse "E-LABEL-ACTOR" "E-OWNERSHIP" "$(label "$MALLORY" "$FRESH")" m_publisher
scenario reserved-namespace "$MIRA" mira-okafor opened refuse "E-RESERVED" "E-NAMESPACE" "$LABEL_NONE" m_reserved
scenario official-app-id "$MIRA" mira-okafor opened refuse "E-OFFICIAL-CONFLICT" "" "$LABEL_NONE" m_official
scenario new-publisher-and-release "$JUNIPER" juniper-lee opened refuse "E-OWNERSHIP" "E-KEY-UNKNOWN" "$LABEL_NONE" m_publisher_and_bot
scenario key-added-in-same-pr "$MIRA" mira-okafor opened refuse "E-KEY-UNKNOWN" "" "$LABEL_NONE" m_new_key_and_release
scenario lowered-version "$MIRA" mira-okafor synchronize refuse "E-VERSION-ORDER" "" "$LABEL_NONE" m_lower
scenario domain-release-no-proof "$TOMAS" tomas-lindqvist opened refuse "E-NAMESPACE-PROOF" "" "$LABEL_NONE" m_domain_release
scenario domain-release-proof-override "$ADA" ada-reyes synchronize pass "" "" "$(label "$SAM" "$FRESH")" m_domain_release
scenario stale-override-on-labeled-event "$MALLORY" mallory-k labeled refuse "E-LABEL-ACTOR" "E-OWNERSHIP" "$(label "$SAM" "$STALE")" m_publisher
scenario edited-release-row "$MIRA" mira-okafor synchronize refuse "E-APPEND-ONLY" "" "$LABEL_NONE" m_edit_row
scenario readme-bidi-control "$MIRA" mira-okafor synchronize refuse "E-README" "" "$LABEL_NONE" m_readme_bidi
scenario readme-ip-link "$MIRA" mira-okafor synchronize refuse "E-LINK" "" "$LABEL_NONE" m_readme_ip
# Only a registry maintainer repairs a publisher file that does not parse on base: the
# publisher's own maintainer is refused even with another maintainer's fresh override.
scenario override-repair "$MIRA" mira-okafor synchronize refuse "E-PARSE" "E-OWNERSHIP" "$(label "$SAM" "$FRESH")" m_repair_publisher b_broken_publisher

step "zreg review on the update's report"
review="$SIM/cases/update-by-maintainer/review.json"
expect_rc 0 zreg --format json review --report "$SIM/cases/update-by-maintainer/report.json" >"$review"
jq -e '.labels == ["expands-permissions"]' "$review" >/dev/null ||
  die "the review should label the update expands-permissions: $(jq -c .labels "$review")"
jq -e '.comment | contains("status.pingback.example")' "$review" >/dev/null ||
  die "the review comment should name the new host status.pingback.example"
note "labels $(jq -c .labels "$review"); comment in $review"

printf '\n%-34s %-28s %-36s %s\n' "SCENARIO" "EXPECTED" "GOT (error codes)" "RESULT"
for row in "${RESULTS[@]}"; do
  IFS='|' read -r name want got verdict <<<"$row"
  case "$verdict" in
    ok) colour="$GREEN" ;;
    KNOWN*) colour="$BOLD" ;;
    *) colour="$RED" ;;
  esac
  printf '%-34s %-28s %-36s %s%s%s\n' "$name" "$want" "$got" "$colour" "$verdict" "$RESET"
done
note "Each case's checkouts, event, fixture and report are in $SIM/cases/<scenario>/."
if ((FAILED > 0)); then
  printf '%ssimulate-pr: %s of %s scenarios did not match (%s)%s\n' "$RED" "$FAILED" "${#RESULTS[@]}" "$(elapsed "$started")" "$RESET"
  exit 1
fi
printf '%ssimulate-pr: %s scenarios match, %s known gaps, in %s%s\n' "$GREEN" "$((${#RESULTS[@]} - KNOWN))" "$KNOWN" "$(elapsed "$started")" "$RESET"
