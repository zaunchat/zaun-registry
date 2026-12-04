#!/usr/bin/env bash
# shellcheck source-path=SCRIPTDIR
# publish-local.sh: runs the community registry's publish pipeline locally, the way the
# publish workflow runs it after a merge, and then tries to roll the catalog back.
#
# Steps, on a copy of the demo community registry with one newly merged release
# (Quick Poll 1.1.0-beta.1):
#   1. validate the default branch against the live catalog (--previous), as CI does;
#   2. stage: fetch and verify every release the live catalog does not hold, and write the
#      re-hosting plan. The publisher's download URLs are served from a local directory
#      (the hidden --packages-from option), so the real download rules still run;
#   3. re-host: copy the staged file to the registry's asset directory and check it again,
#      standing in for the GitHub release upload and re-download;
#   4. build against the live catalog (--previous), sign with the dev registry key passed
#      in ZREG_SIGNING_KEY as CI does, and verify with a stored serial (--seen);
#   5. rollbacks that must fail: an older catalog against the stored serial, a tampered
#      catalog, and a build of a default branch that lost a published release.
#
# No network is used: every zreg and zbot call runs in `unshare -rn`.
# Usage: scripts/publish-local.sh   (run scripts/demo-registry.sh first)

set -euo pipefail
# shellcheck source=lib/common.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/common.sh"

PUB="$ROOT/target/publish-local"
LIVE="$DEMO/community-catalog"
OFFICIAL_CATALOG="$DEMO/work/out/official/catalog.json"
REGISTRY_KEY="$KEYS/dev-community-registry.key"
APP=io.github.mira-okafor.quickpoll VERSION=1.1.0-beta.1
NOW="$(date -u +%s)"

started=$SECONDS
preflight
[[ -f "$LIVE/catalog.json" && -f "$OFFICIAL_CATALOG" ]] ||
  die "the demo is missing; run scripts/demo-registry.sh first"
(($(jq .expires "$OFFICIAL_CATALOG") > NOW)) ||
  die "the demo's official catalog has expired; run scripts/demo-registry.sh again"
build_tools
official=(--official "$OFFICIAL_CATALOG" --official-key "$KEYS/dev-official-registry.key.pub")

sha3() { python3 -I -c 'import hashlib,sys; print(hashlib.sha3_256(open(sys.argv[1],"rb").read()).hexdigest())' "$1"; }

# must_refuse CODE CMD...: CMD must exit 1 with an error finding CODE (JSON output).
must_refuse() {
  local code="$1" rc=0 out
  shift
  out="$("$@" 2>/dev/null)" || rc=$?
  [[ "$rc" == 1 ]] || die "expected a refusal (exit 1), got exit $rc: ${*##*/}"
  jq -e --arg c "$code" '[.diagnostics[] | select(.severity == "error") | .code] | index($c)' \
    <<<"$out" >/dev/null || die "expected $code, got: $(jq -c '[.diagnostics[].code]' <<<"$out")"
  note "refused with $code: $(jq -r --arg c "$code" 'first(.diagnostics[] | select(.code == $c)) | .message' <<<"$out")"
}

step "Merging a new release into a copy of the demo community registry"
rm -rf "$PUB"
mkdir -p "$PUB"/{uploads,hosted,src}
cp -a "$DEMO/community/." "$PUB/repo/"
cp "$DEMO/work/uploads/"*.zbot "$PUB/uploads/"
cp "$DEMO/work/hosted/community/"*.zbot "$PUB/hosted/"
src="$PUB/src/quickpoll"
mkdir -p "$src"
cat >"$src/zaun-bot.toml" <<EOF
app_id = "$APP"
version = "$VERSION"
name = "Quick Poll"
description = "Yes/no polls with live vote counts and one-click voting buttons. This beta adds polls that close on their own."
permissions = ["VIEW_CHANNEL", "SEND_MESSAGES", "EMBED_LINKS"]

[capabilities]
timers = true
EOF
"${MEDIA[@]}" component "$SAMPLES/rs-poll-buttons.zbot" "$src/component.wasm"
zbot release "$src" --component "$src/component.wasm" --key "$KEYS/dev-publisher-mira.key" \
  --source-repo mira-okafor/quickpoll --source-rev 2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e \
  --repo-id 701234890 -o "$src/dist" >/dev/null
pkg="$src/dist/$APP-$VERSION.zbot"
cp "$pkg" "$PUB/uploads/"
expect_rc 0 zbot submit --registry "$PUB/repo" --package "$pkg" --publisher mira "${official[@]}" \
  --url "https://github.com/mira-okafor/quickpoll/releases/download/v$VERSION/$APP-$VERSION.zbot" >/dev/null
note "added $APP $VERSION ($(stat -c %s "$pkg") bytes)"

step "1. Validate the default branch"
expect_rc 0 zreg validate --repo "$PUB/repo" --previous "$LIVE" "${official[@]}"

step "2. Stage the releases the live catalog does not hold"
expect_rc 0 zreg --format json stage --repo "$PUB/repo" --previous "$LIVE" --out "$PUB/stage" \
  --packages-from "$PUB/uploads" "${official[@]}" >"$PUB/stage.json"
plan="$PUB/stage/plan.json"
jq -e --arg app "$APP" --arg v "$VERSION" \
  '.releases | length == 1 and .[0].app_id == $app and .[0].version == $v and .[0].channel == "prerelease"' \
  "$plan" >/dev/null || die "the plan should hold exactly $APP $VERSION: $(jq -c '[.releases[].tag]' "$plan")"
asset="$(jq -r '.releases[0].asset' "$plan")"
[[ "$(sha3 "$PUB/stage/$asset")" == "$(jq -r '.releases[0].sha3' "$plan")" ]] ||
  die "the staged file does not match the plan's sha3"
note "plan: $(jq -c '[.releases[] | {tag, asset, size}]' "$plan")"

step "3. Re-host the staged file and check the copy"
cp "$PUB/stage/$asset" "$PUB/hosted/$asset"
[[ "$(sha3 "$PUB/hosted/$asset")" == "$(jq -r '.releases[0].sha3' "$plan")" ]] ||
  die "the re-hosted copy does not match the plan"
expect_rc 0 zbot verify "$PUB/hosted/$asset" >/dev/null
note "re-hosted as tag $(jq -r '.releases[0].tag' "$plan")"

step "4. Build against the live catalog, sign, verify with a stored serial"
expect_rc 0 zreg build --repo "$PUB/repo" --packages "$PUB/hosted" \
  --asset-base https://github.com/zaunchat/community-bots/releases/download \
  --previous "$LIVE" --out "$PUB/out" "${official[@]}"
sign_out="$(ZREG_SIGNING_KEY="$(<"$REGISTRY_KEY")" zreg sign "$PUB/out/catalog.json" 2>&1)" ||
  die "signing failed: $sign_out"
grep -qFf <(sed -n 4p "$REGISTRY_KEY") <<<"$sign_out" && die "zreg sign printed the secret key"
note "$sign_out"
seen="$PUB/seen.json"
old_serial="$(jq .serial "$LIVE/catalog.json")" new_serial="$(jq .serial "$PUB/out/catalog.json")"
((new_serial > old_serial)) || die "the serial did not rise: $old_serial then $new_serial"
expect_rc 0 zreg verify --key "$REGISTRY_KEY.pub" --seen "$seen" "$LIVE/catalog.json"
expect_rc 0 zreg verify --key "$REGISTRY_KEY.pub" --seen "$seen" --histories "$PUB/out/catalog.json"
jq -e --arg app "$APP" --arg v "$VERSION" \
  '.bots[] | select(.app_id == $app) | .latest.prerelease.version == $v and .latest.stable.version == "1.0.0"' \
  "$PUB/out/catalog.json" >/dev/null || die "the new catalog should offer $VERSION as the pre-release"
note "serial $old_serial -> $new_serial; stored state: $(jq -c . "$seen")"

step "5. Rollbacks that must fail"
note "the previous catalog, after a newer one was seen:"
must_refuse E-CATALOG-SERIAL zreg --format json verify --key "$REGISTRY_KEY.pub" --seen "$seen" "$LIVE/catalog.json"
note "the demo's first catalog:"
must_refuse E-CATALOG-SERIAL zreg --format json verify --key "$REGISTRY_KEY.pub" --seen "$seen" \
  "$DEMO/work/out/community-1/catalog.json"
mkdir -p "$PUB/tampered"
cp "$PUB/out/catalog.json.sig" "$PUB/tampered/"
sed 's/"Quick Poll"/"Quick Pol1"/' "$PUB/out/catalog.json" >"$PUB/tampered/catalog.json"
cmp -s "$PUB/out/catalog.json" "$PUB/tampered/catalog.json" && die "the tampering changed nothing"
note "a catalog edited after signing:"
must_refuse E-CATALOG-SIGNATURE zreg --format json verify --key "$REGISTRY_KEY.pub" "$PUB/tampered/catalog.json"
note "a build of the demo's default branch, which lacks the release the new catalog published:"
must_refuse E-APPEND-ONLY zreg --format json build --repo "$DEMO/community" --packages "$PUB/hosted" \
  --asset-base https://github.com/zaunchat/community-bots/releases/download \
  --previous "$PUB/out" --out "$PUB/rollback-build" "${official[@]}"
[[ ! -e "$PUB/rollback-build/catalog.json" ]] || die "the refused build wrote a catalog"
[[ "$(jq -r --arg id "$(jq -r .registry.id "$PUB/out/catalog.json")" '.registries[$id].serial' "$seen")" == "$new_serial" ]] ||
  die "the stored serial moved after the refusals"

sed -n 's/^/    /p' <<EOF

Published catalog: $PUB/out/catalog.json (serial $new_serial)
Re-hosting plan:   $plan
Stored state:      $seen
EOF
printf '%spublish-local: ok in %s%s\n' "$GREEN" "$(elapsed "$started")" "$RESET"
