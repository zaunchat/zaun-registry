#!/usr/bin/env bash
# dry-run.sh: runs the marketplace deploy's data and build steps locally, as
# .github/workflows/deploy-site.yml runs them, against the demo registries (scripts/demo-registry.sh)
# instead of the live ones. Nothing is deployed and nothing leaves this machine.
#
# It checks, in order:
#   1. a production config (a copy of deploy/registries.json) is refused while it holds a placeholder,
#      and a production config with a local catalog is refused;
#   2. a run with no live state is refused without --first-deploy;
#   3. a first deploy: zreg aggregate, then the site built and tested in an isolated copy
#      (target/perf/deploy-dry, REQUIRE_VERIFIER=1), then the deploy state added to dist/;
#   4. the next run: "unchanged" for the same commit, "changed" for another, and the same
#      catalogs accepted again against the state the first deploy published;
#   5. rollback: a live state with a higher serial, or the same serial with another hash,
#      makes zreg aggregate refuse, so nothing would be deployed;
#   6. the expiry watch: quiet with 20 days of margin, an alert with 40.
#
# Usage: site/deploy/dry-run.sh        (run scripts/demo-registry.sh first)
# Output: target/deploy-dry/ (state, data) and target/perf/deploy-dry/site/dist (the site).

set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SITE="$ROOT/site"
DEMO="$ROOT/target/demo"
W="$ROOT/target/deploy-dry"
export PATH="$HOME/.cargo/bin:$PATH"
export TMPDIR="$ROOT/target/tmp"
mkdir -p "$TMPDIR"
DD=(node "$SITE/deploy/deploy-data.mjs")
fails=0

step() { printf '\n== %s\n' "$*"; }
ok() { printf 'ok   %s\n' "$*"; }
bad() { printf 'FAIL %s\n' "$*"; fails=$((fails + 1)); }
# expect_refusal NAME PATTERN CMD...: CMD must exit non-zero and print PATTERN.
expect_refusal() {
  local name="$1" pattern="$2" log
  shift 2
  log="$W/$name.log"
  if "$@" > "$log" 2>&1; then
    bad "$name: was accepted"
  elif grep -qE "$pattern" "$log"; then
    ok "$name: refused ($(grep -m1 -oE "$pattern" "$log"))"
  else
    bad "$name: refused, but without \"$pattern\" (see $log)"
  fi
}

for f in official-catalog/catalog.json community-catalog/catalog.json \
    keys/dev-official-registry.key.pub keys/dev-community-registry.key.pub; do
  [[ -f "$DEMO/$f" ]] || { echo "dry-run: $DEMO/$f is missing; run scripts/demo-registry.sh first." >&2; exit 1; }
done

step "zreg (release build, as the workflow builds it)"
cargo build --release --offline --quiet -p zreg --manifest-path "$ROOT/Cargo.toml"
ZREG="$ROOT/target/release/zreg"

rm -rf "$W"
mkdir -p "$W/live" "$W/empty"
id_of() { sed -n 's/^id = "\(.*\)"$/\1/p' "$1"; }
cat > "$W/registries.demo.json" <<EOF
{
  "spec": 1,
  "production": false,
  "site": "https://zaunchat.github.io/zaun-registry/",
  "sources": [
    {"name": "official", "kind": "official", "catalog": "$DEMO/official-catalog/catalog.json",
     "id": "$(id_of "$DEMO/keys/dev-official-registry.key.pub")", "key": "$DEMO/keys/dev-official-registry.key.pub"},
    {"name": "community", "kind": "community", "catalog": "$DEMO/community-catalog/catalog.json",
     "id": "$(id_of "$DEMO/keys/dev-community-registry.key.pub")", "key": "$DEMO/keys/dev-community-registry.key.pub"}
  ]
}
EOF
CONFIG="$W/registries.demo.json"
agg() { "${DD[@]}" aggregate --config "$1" --state "$2" --out "$W/data" --work "$W/work" --zreg "$ZREG" "${@:3}"; }

step "1. Config refusals"
jq '.sources[0].key = "REPLACE-WITH-OFFICIAL-REGISTRY-PUBLIC-KEY"' "$SITE/deploy/registries.json" > "$W/registries.placeholder.json"
expect_refusal placeholder 'still a placeholder' agg "$W/registries.placeholder.json" "$W/empty" --first-deploy
jq '.production = true' "$CONFIG" > "$W/registries.prod-local.json"
expect_refusal production-local 'must be an https URL' agg "$W/registries.prod-local.json" "$W/empty" --first-deploy
jq '.sources[0].id = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"' "$CONFIG" > "$W/registries.wrong-id.json"
expect_refusal wrong-id 'the key gives registry id' agg "$W/registries.wrong-id.json" "$W/empty" --first-deploy

step "2. No live state"
expect_refusal no-state 'has no seen.json' agg "$CONFIG" "$W/empty"

step "3. First deploy: aggregate, build, test, state"
agg "$CONFIG" "$W/empty" --first-deploy
COMMIT="$(git -C "$ROOT" rev-parse HEAD 2>/dev/null || echo dry-run)"
if REQUIRE_VERIFIER=1 node "$SITE/scripts/perf-build.mjs" --label deploy-dry --data "$W/data" --no-check; then
  ok "npm run build && npm test in target/perf/deploy-dry/site (REQUIRE_VERIFIER=1)"
else
  bad "site build or test failed"
fi
DIST="$ROOT/target/perf/deploy-dry/site/dist"
"${DD[@]}" state --work "$W/work" --dist "$DIST" --commit "$COMMIT"
cp "$DIST/deploy-state/"*.json "$W/live/"
mode="$(stat -c '%a' "$DIST/deploy-state/seen.json")"
if [[ "$mode" == 644 ]]; then ok "deploy-state/seen.json is world-readable (644), so Pages serves it"; else bad "deploy-state/seen.json mode $mode"; fi
bytes="$(du -sb "$DIST" | cut -f1)"
ok "site: $(find "$DIST" -type f | wc -l) files, $bytes bytes"

step "4. The next run"
got="$("${DD[@]}" check --config "$CONFIG" --state "$W/live" --commit "$COMMIT")"
if grep -qx 'changed=false' <<< "$got"; then ok "same commit, same catalogs: $(tr '\n' ' ' <<< "$got")"; else bad "check said: $got"; fi
got="$("${DD[@]}" check --config "$CONFIG" --state "$W/live" --commit other)"
if grep -qx 'changed=true' <<< "$got"; then ok "new commit: $(tr '\n' ' ' <<< "$got")"; else bad "check said: $got"; fi
if agg "$CONFIG" "$W/live" > "$W/rerun.log" 2>&1; then ok "same catalogs accepted against the live state"; else bad "rerun refused (see $W/rerun.log)"; fi

step "5. Rollback refusals"
official_id="$(id_of "$DEMO/keys/dev-official-registry.key.pub")"
mkdir -p "$W/ahead" "$W/forked"
jq --arg id "$official_id" '.registries[$id].serial += 1' "$W/live/seen.json" > "$W/ahead/seen.json"
cp "$W/live/state.json" "$W/ahead/"
expect_refusal rollback 'E-CATALOG-SERIAL|older' agg "$CONFIG" "$W/ahead"
jq --arg id "$official_id" '.registries[$id].sha3 = ("0" * 64)' "$W/live/seen.json" > "$W/forked/seen.json"
cp "$W/live/state.json" "$W/forked/"
expect_refusal same-serial 'E-CATALOG-SERIAL|different catalog' agg "$CONFIG" "$W/forked"

step "6. Expiry watch"
if "${DD[@]}" watch --state "$W/live" --alert-days 20; then ok "20 days of margin: quiet"; else bad "20 days: alerted"; fi
set +e
"${DD[@]}" watch --state "$W/live" --alert-days 40 > "$W/watch.log" 2>&1
code=$?
set -e
if [[ "$code" == 2 ]]; then ok "40 days of margin: alert (exit 2)"; else bad "40 days: exit $code (see $W/watch.log)"; fi

printf '\n'
if [[ "$fails" != 0 ]]; then
  echo "dry-run: $fails check(s) failed."
  exit 1
fi
echo "dry-run: every check passed. Nothing was deployed."
