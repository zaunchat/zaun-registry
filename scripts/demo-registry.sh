#!/usr/bin/env bash
# shellcheck source-path=SCRIPTDIR
# demo-registry.sh: rebuilds a demo registry ecosystem from scratch in target/demo/.
#
# It makes an official registry with one bot (Music, the SDK sample signed as is) and a
# community registry with two publishers and four bots, then builds, signs and verifies both
# catalogs. Finally it ships Feedback Desk 1.1.0, which reaches a new internet host, and a
# Harbor Welcome pre-release, adds an advisory, and rebuilds the community catalog against
# the previous one: the new catalog has a higher serial and Feedback Desk 1.1.0 shows a
# permission delta. The Phase 3 marketplace renders this.
#
# Read this before trusting the output:
# - Everything here is a development fixture. Keys are throwaway keys named dev-* in
#   target/demo/keys/ (ignored by Git). People, companies, GitHub ids and repositories are
#   invented. Domains use the reserved .example top-level domain.
# - Release URLs point at plausible GitHub release downloads that do not exist. Nothing is
#   downloaded: `zreg build --packages` reads the packages from a local directory
#   (DirSource), standing in for the registry's re-hosted release assets.
# - No network is used. Every zreg and zbot call runs in `unshare -rn` (no network
#   interfaces). So the domain proof of example.harborlabs cannot be fetched, and the build
#   reports it as an E-NAMESPACE-PROOF warning; that namespace is not shown as verified.
# - The SDK samples in ~/projects/zaun-bot/dist are unsigned and use reserved
#   org.zaun.examples.* app ids. Music keeps its id and is signed as is for the official
#   registry. The community bots reuse the samples' WebAssembly components, repacked by
#   `zbot release` under new app ids, names and versions; zbot has no command to unpack a
#   package, so scripts/lib/demo_media.py copies the component out.
# - Those components were built against zaun:bot@0.1.0. `zbot release` reads the world from
#   the component's imports, so their headers say zaun:bot/bot@0.1.0; the script checks this
#   for every package. Music, signed as is, says 0.1.0 too.
#
# Usage: scripts/demo-registry.sh
# Needs: cargo, python3, jq, unshare (user namespaces), the zaun-bot-registry worktree.

set -euo pipefail
# shellcheck source=lib/common.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/common.sh"
# shellcheck source=lib/demo_content.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/demo_content.sh"

OFFICIAL="$DEMO/official"
COMMUNITY="$DEMO/community"
WORK="$DEMO/work"
OFFICIAL_BASE="https://zaunchat.github.io/official-bots"
COMMUNITY_BASE="https://zaunchat.github.io/community-bots"
OFFICIAL_ASSETS="https://github.com/zaunchat/official-bots/releases/download"
COMMUNITY_ASSETS="https://github.com/zaunchat/community-bots/releases/download"
TODAY="$(date -u +%Y-%m-%d)"

started=$SECONDS
preflight
[[ -d "$SAMPLES" ]] || die "the SDK samples are missing: $SAMPLES"
build_tools

step "Starting from scratch in $DEMO"
rm -rf "$OFFICIAL" "$COMMUNITY" "$WORK"
rm -f "$KEYS"/dev-*
mkdir -p "$WORK"/{sources,dist,uploads,hosted/official,hosted/community,out}

step "Development keys in $KEYS"
dev_key zreg dev-official-registry
dev_key zreg dev-community-registry
dev_key zbot dev-publisher-zaun
dev_key zbot dev-publisher-mira
dev_key zbot dev-publisher-harbor
for k in "$KEYS"/dev-*.key; do note "$(basename "$k"): $(key_id "$k.pub")"; done

# make_source DIR APP_ID VERSION NAME DESCRIPTION SAMPLE BODY: a bot project for `zbot release`
# (zaun-bot.toml plus the sample's component). BODY is the manifest after the description.
make_source() {
  local dir="$1" app_id="$2" version="$3" name="$4" description="$5" sample="$6" body="$7"
  mkdir -p "$dir"
  cat >"$dir/zaun-bot.toml" <<EOF
app_id = "$app_id"
version = "$version"
name = "$name"
description = "$description"
$body
EOF
  "${MEDIA[@]}" component "$SAMPLES/$sample.zbot" "$dir/component.wasm"
  "${MEDIA[@]}" world "$dir/component.wasm" >"$dir/.imports"
}

# release DIR KEY OWNER/REPO REPO_ID REV: `zbot release`; prints the package path.
release() {
  local dir="$1" key="$2" repo="$3" repo_id="$4" rev="$5" out
  out="$WORK/dist/$(basename "$dir")"
  mkdir -p "$WORK/logs"
  zbot release "$dir" --component "$dir/component.wasm" --key "$KEYS/$key.key" \
    --source-repo "$repo" --source-rev "$rev" --repo-id "$repo_id" -o "$out" \
    >"$WORK/logs/release-$(basename "$dir").log" 2>&1 ||
    die "zbot release failed; see $WORK/logs/release-$(basename "$dir").log"
  note "$(head -n 1 "$WORK/logs/release-$(basename "$dir").log")" >&2
  local pkg world
  pkg="$(ls "$out"/*.zbot)"
  world="$(zbot verify --format json "$pkg" | jq -r .world)"
  [[ "$world" == "zaun:bot/bot@$(cat "$dir/.imports")" ]] ||
    die "$pkg says world $world, but its component imports zaun:bot@$(cat "$dir/.imports")"
  echo "$pkg"
}

# upload PACKAGE: the publisher's upload and the registry's re-hosted copy, by asset name.
upload() {
  cp "$1" "$WORK/uploads/"
  cp "$1" "$WORK/hosted/$2/"
}

# submit_starter ARGS...: the first `zbot submit` of a bot writes starter files with
# TODO marks and must refuse (exit 1) until they are filled in.
submit_starter() {
  local out rc=0
  out="$(zbot submit "$@" 2>&1)" || rc=$?
  grep -E '^(created|updated|added|error|  hint)' <<<"$out" | sed 's/^/    /' || true
  [[ "$rc" == 1 ]] || die "the first submit should refuse while TODO(zbot) marks remain (exit $rc)"
  grep -q 'TODO(zbot)' <<<"$out" || die "the first submit refused for another reason"
}

# ---------------------------------------------------------------------------------------
step "Official registry: zreg init"
zreg init "$OFFICIAL" --profile official --name "Zaun Official Bots" \
  --url "$OFFICIAL_BASE" --key "$KEYS/dev-official-registry.key.pub" --source-owner zaunchat
# zreg init names the homepage after the directory; the demo's repository is official-bots.
sed -i 's|^homepage = .*|homepage = "https://github.com/zaunchat/official-bots"|' "$OFFICIAL/registry.toml"

step "Official: sign the Music sample as is and submit it"
music="$WORK/dist/org.zaun.examples.music-0.1.0.zbot"
zbot sign "$SAMPLES/rs-music.zbot" --key "$KEYS/dev-publisher-zaun.key" -o "$music"
zbot verify "$music"
upload "$music" official
music_url="https://github.com/zaunchat/zaun-bot/releases/download/v0.1.0/org.zaun.examples.music-0.1.0.zbot"
music_args=(--registry "$OFFICIAL" --package "$music" --url "$music_url" --publisher zaun
  --source-repo zaunchat/zaun-bot --source-rev 3f1c9a7e52b04d8c6a1e9f0b2d7c4e8a5b6f9d01
  --repo-id 812300001)
submit_starter "${music_args[@]}" --github-login zaun-release-team --github-id 140000001
publisher_zaun "$OFFICIAL/publishers/zaun.toml" "$(key_id "$KEYS/dev-publisher-zaun.key.pub")" "$TODAY"
bot_music "$OFFICIAL/bots/org.zaun.examples.music"
quietly 0 zbot submit "${music_args[@]}"

step "Official: validate, build (first build), sign, verify"
expect_rc 0 zreg validate --repo "$OFFICIAL"
expect_rc 0 zreg build --repo "$OFFICIAL" --packages "$WORK/hosted/official" \
  --asset-base "$OFFICIAL_ASSETS" --first-build --live-catalog "$WORK/no-live-catalog.json" \
  --out "$WORK/out/official"
expect_rc 0 zreg sign --key "$KEYS/dev-official-registry.key" "$WORK/out/official/catalog.json"
expect_rc 0 zreg verify --key "$KEYS/dev-official-registry.key.pub" --histories \
  "$WORK/out/official/catalog.json"
OFFICIAL_CATALOG="$WORK/out/official/catalog.json"
official_flags=(--official "$OFFICIAL_CATALOG" --official-key "$KEYS/dev-official-registry.key.pub")

# ---------------------------------------------------------------------------------------
step "Community registry: zreg init"
zreg init "$COMMUNITY" --profile community --name "Zaun Community Bots" \
  --url "$COMMUNITY_BASE" --key "$KEYS/dev-community-registry.key.pub" --source-owner zaunchat \
  --official-key "$KEYS/dev-official-registry.key.pub" --official-url "$OFFICIAL_BASE/catalog.json"
sed -i 's|^homepage = .*|homepage = "https://github.com/zaunchat/community-bots"|' "$COMMUNITY/registry.toml"

# community_bot ID VERSION NAME DESCRIPTION SAMPLE BODY KEY REPO REPO_ID REV HANDLE CONTENT [LOGIN GHID]
community_bot() {
  local app_id="$1" version="$2" name="$3" description="$4" sample="$5" body="$6" key="$7"
  local repo="$8" repo_id="$9" rev="${10}" handle="${11}" content="${12}"
  local src="$WORK/sources/$app_id-$version" pkg url
  step "Community: $name $version ($app_id) by $handle"
  make_source "$src" "$app_id" "$version" "$name" "$description" "$sample" "$body"
  pkg="$(release "$src" "$key" "$repo" "$repo_id" "$rev")"
  upload "$pkg" community
  url="https://github.com/$repo/releases/download/v$version/$(basename "$pkg")"
  local args=(--registry "$COMMUNITY" --package "$pkg" --url "$url" --publisher "$handle" "${official_flags[@]}")
  if [[ -d "$COMMUNITY/bots/$app_id" ]]; then
    quietly 0 zbot submit "${args[@]}"
    return
  fi
  if [[ -n "${13:-}" ]]; then
    submit_starter "${args[@]}" --github-login "${13}" --github-id "${14}"
  else
    submit_starter "${args[@]}"
  fi
  "$content" "$COMMUNITY/bots/$app_id"
  quietly 0 zbot submit "${args[@]}"
}

PERMS_BASIC='permissions = ["VIEW_CHANNEL", "SEND_MESSAGES"]'
PERMS_EMBED='permissions = ["VIEW_CHANNEL", "SEND_MESSAGES", "EMBED_LINKS"]'

community_bot io.github.mira-okafor.pingback 1.0.0 "Pingback" \
  "Answers /ping with pong, so you can see at a glance that your bot host is running." \
  rs-ping "$PERMS_BASIC" dev-publisher-mira mira-okafor/pingback 701234567 \
  9d4e1f2a3b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e mira bot_pingback mira-okafor 4100231
publisher_mira "$COMMUNITY/publishers/mira.toml" "$(key_id "$KEYS/dev-publisher-mira.key.pub")" "$TODAY"

community_bot io.github.mira-okafor.quickpoll 1.0.0 "Quick Poll" \
  "Yes/no polls with live vote counts and one-click voting buttons." \
  rs-poll-buttons "$PERMS_EMBED" dev-publisher-mira mira-okafor/quickpoll 701234890 \
  1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d mira bot_quickpoll

community_bot example.harborlabs.feedback 1.0.0 "Feedback Desk" \
  "A /feedback form that posts each submission as a card for your moderators." \
  rs-feedback-modal "$PERMS_EMBED" dev-publisher-harbor harbor-labs/feedback-desk 702345678 \
  5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f7081 harbor-labs bot_feedback tomas-lindqvist 5200417
publisher_harbor "$COMMUNITY/publishers/harbor-labs.toml" "$(key_id "$KEYS/dev-publisher-harbor.key.pub")" "$TODAY"

community_bot example.harborlabs.welcome 1.0.0 "Harbor Welcome" \
  "Greets new members by direct message and answers their replies." \
  rs-welcome-dm "$PERMS_BASIC
events = [\"members\", \"dms\", \"messages\"]

[capabilities]
members = true
dms = true" dev-publisher-harbor harbor-labs/harbor-welcome 702346012 \
  c0ffee0123456789abcdef0123456789abcdef01 harbor-labs bot_welcome

step "Community: a collection, written by the registry's maintainers"
collection_starters "$COMMUNITY/collections/starter-kit.toml"

step "Community: validate, build (first build), sign, verify"
expect_rc 0 zreg validate --repo "$COMMUNITY" "${official_flags[@]}"
expect_rc 0 zreg build --repo "$COMMUNITY" --packages "$WORK/hosted/community" \
  --asset-base "$COMMUNITY_ASSETS" --first-build --live-catalog "$WORK/no-live-catalog.json" \
  --out "$WORK/out/community-1" "${official_flags[@]}"
expect_rc 0 zreg sign --key "$KEYS/dev-community-registry.key" "$WORK/out/community-1/catalog.json"
expect_rc 0 zreg verify --key "$KEYS/dev-community-registry.key.pub" --histories \
  --seen "$WORK/seen.json" "$WORK/out/community-1/catalog.json"

# ---------------------------------------------------------------------------------------
community_bot example.harborlabs.feedback 1.1.0 "Feedback Desk" \
  "A /feedback form that posts each submission as a card for your moderators, and can forward it to your help desk." \
  rs-feedback-modal "$PERMS_EMBED

[capabilities]
network = [\"relay.harborlabs.example\"]

[config.relay_token]
description = \"Token for your Harbor relay; forwarding stays off without it\"
secret = true" dev-publisher-harbor harbor-labs/feedback-desk 702345678 \
  7081a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3 harbor-labs bot_feedback
bot_feedback_v11 "$COMMUNITY/bots/example.harborlabs.feedback"

community_bot example.harborlabs.welcome 1.1.0-beta.1 "Harbor Welcome" \
  "Greets new members by direct message, answers their replies, and sends a gentle reminder of the rules a day later." \
  rs-welcome-dm "$PERMS_BASIC
events = [\"members\", \"dms\", \"messages\"]

[capabilities]
members = true
dms = true
timers = true" dev-publisher-harbor harbor-labs/harbor-welcome 702346012 \
  d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0 harbor-labs bot_welcome
advisory_feedback "$COMMUNITY/advisories/ZBA-2026-0001.toml" "$TODAY"

step "Community: rebuild against the previous catalog, sign, verify"
expect_rc 0 zreg validate --repo "$COMMUNITY" "${official_flags[@]}"
expect_rc 0 zreg build --repo "$COMMUNITY" --packages "$WORK/hosted/community" \
  --asset-base "$COMMUNITY_ASSETS" --previous "$WORK/out/community-1" \
  --out "$WORK/out/community-2" "${official_flags[@]}"
expect_rc 0 zreg sign --key "$KEYS/dev-community-registry.key" "$WORK/out/community-2/catalog.json"
expect_rc 0 zreg verify --key "$KEYS/dev-community-registry.key.pub" --histories \
  --seen "$WORK/seen.json" "$WORK/out/community-2/catalog.json"

step "Checking the outputs"
c1="$WORK/out/community-1/catalog.json" c2="$WORK/out/community-2/catalog.json"
s1="$(jq .serial "$c1")" s2="$(jq .serial "$c2")"
((s2 > s1)) || die "the serial did not rise: $s1 then $s2"
note "serial $s1 -> $s2"
delta="$(jq -c '.bots[] | select(.app_id == "example.harborlabs.feedback") | .latest.stable.delta' "$c2")"
jq -e '.from == "1.0.0" and .network_added == ["relay.harborlabs.example"]' <<<"$delta" >/dev/null ||
  die "unexpected delta for Feedback Desk 1.1.0: $delta"
note "Feedback Desk 1.1.0 delta: $delta"
jq -e '.bots | length == 4' "$c2" >/dev/null || die "expected 4 community bots"
jq -e '.bots[] | select(.app_id == "example.harborlabs.welcome") | .latest.prerelease.version == "1.1.0-beta.1"' \
  "$c2" >/dev/null || die "Harbor Welcome should offer 1.1.0-beta.1 as its pre-release"
jq -e '.bots | length == 1' "$OFFICIAL_CATALOG" >/dev/null || die "expected 1 official bot"
releases="$(jq '[.bots[].history.releases] | add' "$c2")"
[[ "$releases" == 6 ]] || die "expected 6 community releases in the histories, got $releases"

# A stable path to the latest outputs for the marketplace.
ln -sfn "work/out/official" "$DEMO/official-catalog"
ln -sfn "work/out/community-2" "$DEMO/community-catalog"
sed -n 's/^/    /p' <<EOF

Official registry:   $OFFICIAL
Community registry:  $COMMUNITY
Official catalog:    $DEMO/official-catalog/catalog.json (+ .sig, history/, bots/)
Community catalog:   $DEMO/community-catalog/catalog.json (serial $s2; the first build is in $WORK/out/community-1)
Registry keys:       $KEYS/dev-official-registry.key.pub, $KEYS/dev-community-registry.key.pub
EOF
printf '%sdemo-registry: ok in %s%s\n' "$GREEN" "$(elapsed "$started")" "$RESET"
