<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Definition of done

Status: draft. Part of the [registry specification](registry-spec.md).

This page maps each requirement of the bot registry to the local check that proves it. A
requirement that only GitHub can prove is marked **unverified until pushed**. A requirement
that no check proves yet is marked **open**. Open items that affect users are explained in
[known limitations](limitations.md).

The checks were last run on 5 December 2026, on the local branches of every repository, with
nothing pushed. Test names are written `suite :: test`. A suite is a file in
`crates/*/tests/` of zaun-registry. `zreg ::` names a unit test inside the zreg crate, and
`zaun-host ::` a test of the host in zaun-community.

## The gates

Every command below passed. Counts are from that run.

| Repository | Command | Result |
|---|---|---|
| zaun-registry | `cargo fmt --all --check` | passes |
| | `cargo clippy --workspace --all-targets -- -D warnings`, and `-p zaun-registry --no-default-features` | no warnings |
| | `cargo test --workspace --offline` | 250 passed, 1 ignored, 52 suites |
| | `cargo build -p zaun-registry-wasm --target wasm32-unknown-unknown --release` | builds |
| | `cargo deny --offline check` | advisories, bans, licences and sources ok |
| | `actionlint` on `.github/workflows` and `templates/bot-repo/.github/workflows` | no findings |
| | `zizmor --offline`, default and `--persona pedantic`, on the same files | no findings (1 documented ignore: `pull_request_target` in the bot-repo `validate.yml`) |
| | CI's "Workflow rules" step, run locally | passes |
| | `scripts/demo-registry.sh` | ok |
| | `scripts/simulate-pr.sh` | 19 scenarios match, 0 known gaps |
| | `scripts/publish-local.sh` | ok |
| | `scripts/e2e.sh` | 19 steps ok, 1 skipped (TypeScript build, see below) |
| | `site/deploy/dry-run.sh` | 16 of 16 checks |
| site, demo data | `npm run data:demo && npm run build && REQUIRE_VERIFIER=1 npm test && npm run check` | 35 pages; 107 of 107 tests; 1,649 links and 302 anchors resolve; 0 errors |
| | `node scripts/wasm-smoke.mjs` | every verifier check passes, no console errors or CSP violations |
| site, no data | `npm run data:clean && npm run build && npm test && npm run check` | 21 pages; 107 of 107 tests; 909 links and 149 anchors resolve; 0 errors |
| official-bots, community-bots | `zreg validate` | official passes with its real key; community needs the live official catalog (`E-FETCH` until the official registry publishes) |
| | actionlint and zizmor (default and pedantic) | no findings |
| | a fresh `zreg init` with the same names | identical to the repository apart from `registry.toml` |
| zaun-community (`registry` branch) | fmt, clippy (also with `--features test-registry-keys`), `cargo deny --offline check` | pass |
| | `ZAUN_BOT_GUEST_TESTS=1 cargo test --workspace --offline` | 882 passed, 5 ignored |
| | `cargo test -p zaun-host --features test-registry-keys --lib registry` | 37 passed |
| zaun-bot (`registry` branch) | fmt, clippy (zbot native; SDK and examples for `wasm32-wasip2`), release build of the examples, `zbot pack` and `zbot inspect`, `cargo deny --offline check` | pass |
| | `cargo test -p zbot` | 20 passed |
| | `npm ci`, `types:check`, `typecheck`, `npm test`, `ZAUN_TS_COMPONENT_TESTS=1 npm test`, `zbot build examples/ts/ping` | pass; 48 of 48 tests with components |
| zaun-client (`registry` branch) | fmt, clippy (native, `testing`, wasm32), `cargo deny --offline --workspace check` | pass |
| | `cargo test` / `--features testing --test in_memory` / wasm32 tests | 1,348 passed (44 ignored) / 4 passed / 304 passed |
| | `cargo test -p zaun-client`, the JS build and `npm test` in `zaun/` | 93 passed (22 ignored); 32 of 32 JS tests |
| zaun-web (`registry` branch) | `bun run typecheck && bun run build && bun test` | pass; 14 of 14 tests |
| docs (`registry` branch) | `npm run build` | 348,847 internal links, 0 broken |
| eight repositories: zaun-registry, official-bots, community-bots, and the `registry` branches of zaun-bot, zaun-community, zaun-client, zaun-web and docs | search every tracked and untracked file outside `target/` and `.git/` for an armored secret key with a real `Checksum` line | none found (the only matches are the format description in the spec and test code) |

## Publishing and pull request checks

| Requirement | Proven by | Status |
|---|---|---|
| Validation runs from trusted base code; the head is data only | `simulate-pr.sh` (separate base and head checkouts, a synthetic `pull_request_target` event); CI "Workflow rules" step | passes; how the status attaches to the pull request is unverified until pushed |
| Exactly one bot per change | `validate_pr :: one_bot_per_change`; `adversarial_pr :: a_stray_path_is_a_shape_error` | passes |
| No `.github/`, `registry.toml`, `collections/` or `advisories/` edits unless a maintainer | `validate_pr :: protected_paths_need_a_registry_maintainer`; `adversarial_pr :: the_path_allowlist_holds_for_non_maintainers` | passes |
| Identity is the numeric account id, read from base | `adversarial_pr :: identity_is_the_numeric_author_id_never_the_login`; `zreg :: github::api::tests::a_login_that_now_names_another_account_fails` | passes |
| A stranger cannot edit another publisher's bot | `validate_pr :: a_stranger_cannot_edit_a_bot`; `pr :: a_stranger_is_refused` | passes |
| Publisher files: new ones list the author; edits need a base maintainer or the override | `validate_pr_publishers :: a_new_publisher_file_lists_its_author`, `only_maintainers_on_base_edit_a_publisher_file` | passes |
| A broken file on base is repaired only by a registry maintainer | `validate_pr_edges :: the_override_label_does_not_let_a_publisher_repair_an_unreadable_bot_file`; `regress_broken_base :: only_a_registry_maintainer_repairs_an_unreadable_publisher_file`; `simulate-pr.sh` scenario `override-repair` | passes |
| Gating labels count only from a maintainer, after the last push | `pr :: gating_labels_count_only_from_maintainers_and_after_the_last_push`; `zreg :: github::api::tests::approvals_count_only_on_the_head_commit_and_when_latest` | passes on saved answers; the real API is unverified until pushed |
| A key added in the same change cannot sign its release | `adversarial_packages :: a_key_added_in_the_same_change_never_signs_even_with_the_label` | passes |
| Namespaces: `io.github.<login>` automatic, domains need a proof | `validate_pr_packages :: a_domain_namespace_needs_a_proof_listing_the_signing_key`; `regress_pr :: an_unheld_domain_claim_blocks_no_one` | passes |
| `chat.zaun.*` and `org.zaun.*` are official only; community refuses official app ids | `repo_load :: reserved_namespaces_are_official_only`; `validate_pr_packages :: a_community_registry_refuses_official_app_ids`; `adversarial_pr :: a_community_registry_keeps_out_of_official_names` | passes |
| SemVer, no duplicate or lower version, `releases.toml` append-only except `yanked` | `adversarial_packages :: versions_only_go_up`; `validate_pr :: a_duplicate_version_is_a_version_order_error`, `merged_rows_are_append_only_except_yanking` | passes |
| Artifact URL is the source repository's release download; 65 MiB cap; redirects only to the asset hosts | `validate_pr_packages :: a_url_outside_the_source_repo_is_refused_before_any_fetch`; `adversarial_fetch :: a_body_over_the_policy_cap_is_refused`, `artifact_downloads_follow_the_redirect_rules`; `fetch_rules :: redirects_go_only_to_redirect_hosts`, `at_most_three_redirects` | passes; the asset host names are unverified until pushed |
| Full package parse and verify, unsigned refused | `package_inspect :: unsigned_is_refused_even_when_otherwise_valid`; `build :: unsigned_packages_never_reach_the_catalog` | passes |
| The key is an active key of the publisher; a key change needs `key-transition` | `adversarial_packages :: a_key_outside_the_publisher_file_never_signs`, `a_key_change_needs_a_maintainer_label_and_is_marked_in_the_catalog`; `validate_pr :: a_key_change_needs_the_label_from_a_maintainer` | passes |
| Supported world, `Manifest::validate` and wasm validation | `adversarial :: adversarial_packages_are_refused_with_their_code` (fixtures `unsupported-world`, `invalid-manifest`, `malformed-wasm`) | passes |
| Policy limits | `package_inspect :: a_policy_memory_cap_is_applied`; `registry :: registry_policy_is_bounded` | passes |
| Media: WebP and PNG only, sniffed, capped | `adversarial :: adversarial_media_are_refused_with_their_code`; `media_inspect :: role_limits_are_the_spec_limits` | passes |
| Text and links: caps, https only, no `javascript:` or `data:`, confusable names | `adversarial_listing :: links_are_https_host_names_only`, `text_with_hidden_characters_is_refused`, `a_look_alike_of_a_published_bot_name_is_refused`; `confusable :: look_alikes_share_a_skeleton` | passes |
| README checks (UTF-8, no direction controls, link rules) | `readme :: bidi_controls_and_non_utf8_are_errors_but_rtl_marks_are_not`, `https_links_follow_the_link_rules_and_others_are_shown_as_text`; `simulate-pr.sh` scenarios `readme-bidi-control`, `readme-ip-link` | passes in `zreg validate`; the rules are a library API (`validate::readme`), but `zbot submit` does not call it yet (open) |
| A README published unchanged does not block the publish run | `validate :: a_published_readme_does_not_block_publishing` | passes; the workflow passes `--previous` (unverified until pushed) |
| Previews are validated data | `preview :: previews_refuse_bad_flags_spec_and_depth`; `adversarial_listing :: previews_hold_data_never_remote_content` | passes |
| Review summary: permission delta, labels, escaped | `validate_pr :: update_reports_the_permission_delta`, `the_review_comment_escapes_what_the_change_wrote`; `adversarial_fetch :: the_review_comment_neutralises_what_an_attacker_wrote`; `delta :: every_field_of_the_delta` | passes; posting from the `workflow_run` job is unverified until pushed |
| Every network failure fails closed | `adversarial_pr :: every_network_step_fails_closed`; `pr :: github_being_down_fails_closed`; `validate_pr :: network_failures_fail_the_change` | passes |

## Adversarial suite

Each case is a fixture in `fixtures/adversarial/` or a test that builds one. Each is refused
with its own error code and a hint.

| Case | Proven by | Status |
|---|---|---|
| Package: a flipped byte (header, signature, component) | `adversarial :: adversarial_packages_are_refused_with_their_code`; `adversarial_packages :: every_package_fixture_is_refused_at_every_stage` (fixtures `flipped-header-byte`, `flipped-signature-byte`, `flipped-component-byte`) | passes |
| Package: unsigned | the same tests (fixture `unsigned`); `package_inspect :: unsigned_is_refused_even_when_otherwise_valid` | passes |
| Package: wrong or revoked key | fixture `signed-by-other-key`; `adversarial_packages :: a_key_outside_the_publisher_file_never_signs`, `a_revoked_key_never_signs_and_is_published_as_revoked` | passes |
| Package: a key change | `adversarial_packages :: a_key_change_needs_a_maintainer_label_and_is_marked_in_the_catalog` | passes |
| Package: a duplicate or lower version | `adversarial_packages :: versions_only_go_up`; `validate_pr :: a_duplicate_version_is_a_version_order_error` | passes |
| Package: an unsupported world | fixture `unsupported-world` | passes |
| Manifest and wasm: invalid manifest, malformed wasm, a core module, threads | fixtures `invalid-manifest`, `malformed-wasm`, `not-wasm`, `core-module`, `wasm-threads`, `manifest-*` | passes |
| Container: trailing bytes, oversized, truncated, bad magic | fixtures `trailing-bytes`, `oversized`, `truncated`, `bad-magic`; `package_inspect :: the_size_cap_applies_before_parsing` | passes |
| Pull request: an unauthorised author edits another publisher's bot | `validate_pr :: a_stranger_cannot_edit_a_bot`; `simulate-pr.sh` | passes |
| Pull request: two bots in one change | `validate_pr :: one_bot_per_change`; `simulate-pr.sh` | passes |
| Pull request: a `.github` edit | `validate_pr :: protected_paths_need_a_registry_maintainer`; `simulate-pr.sh` | passes |
| Pull request: an official namespace on community | `repo_load :: reserved_namespaces_are_official_only`; `adversarial_pr :: a_community_registry_keeps_out_of_official_names` | passes |
| Media: SVG, polyglot images, decompression bomb, animation | `adversarial :: adversarial_media_are_refused_with_their_code` (fixtures `svg-icon`, `svg-named-png`, `polyglot-png-html`, `polyglot-png-zip`, `decompression-bomb`, `animated-png`, `animated-webp`); `adversarial_listing :: every_media_fixture_is_refused_in_a_listing` | passes |
| Links: `javascript:`, user info, IP addresses | `adversarial_listing :: links_are_https_host_names_only`, `a_refused_link_uses_its_own_code`; `links :: links_refuse_what_the_review_probes_found` | passes |
| Links: a link that redirects elsewhere | none: links are never fetched, so a redirect is not seen. The site shows each link's host next to it. | **open** |
| Text: a confusable name | `adversarial_listing :: a_look_alike_of_a_published_bot_name_is_refused`; `confusable :: look_alikes_share_a_skeleton` | passes |
| Catalog: expired, rollback serial | `adversarial_catalog :: freshness_and_format_attacks_on_a_real_catalog`, `a_stored_serial_refuses_rollback_and_equal_serial_replays_across_restarts` | passes |
| Catalog: signed by the wrong key, claiming Official | `adversarial_catalog :: a_catalog_signed_by_another_key_is_never_official` | passes |

## Catalogs, signing and publishing

| Requirement | Proven by | Status |
|---|---|---|
| Signature over the exact bytes with the registry context | `catalog_sig :: sign_then_verify_over_exact_bytes`, `tampering_and_wrong_keys_are_refused` | passes |
| Serial and expiry; rollback refused; expired refused | `catalog_sig :: serial_rollback_is_refused_on_disk_and_a_corrupt_store_fails_closed`; `freshness :: freshness_bounds_clock_lifetime_and_serial`; `build :: the_serial_rule`; `publish :: verify_refuses_tampering_rollback_expiry_and_bad_histories` | passes |
| The catalog holds the latest release per channel and history hashes | `catalog :: history_matches_its_catalog_entry`; `regress_build :: a_history_file_is_trusted_only_through_the_verified_catalog` | passes |
| Catalog size at scale | `build_scale :: four_thousand_bots_build_deterministically_and_warn_over_8_mib`; [hosting and costs](hosting-and-costs.md#measured-sizes) | passes |
| Only re-hosted, re-verified releases are listed | `adversarial_catalog :: a_rehosted_file_that_differs_from_the_merged_row_never_reaches_the_catalog`; `stage :: every_row_not_yet_published_is_fetched_from_its_url_and_verified` | passes locally (`publish-local.sh`); immutable releases are unverified until pushed |
| Published rows never disappear | `adversarial_catalog :: published_history_is_append_only_on_main`; `build :: published_rows_never_disappear_but_may_be_yanked` | passes |
| A published release keeps its `url` | `build :: a_published_release_keeps_its_url` | passes |
| A broken upload does not stop the others | `publish :: stage_fetches_only_what_the_last_catalog_does_not_hold`; the typed `left_out` list in `zreg stage` output | passes |
| Revoked keys and delisting | `build :: revoked_keys_and_delisting`; `adversarial_packages :: a_revoked_key_never_signs_and_is_published_as_revoked` | passes |
| The registry key is never a publisher key | `adversarial_catalog :: the_registry_key_is_never_a_publisher_key` | passes |
| Key files are private, never overwritten | `keys :: files_are_private_never_overwritten_and_of_the_right_kind`, `group_or_world_access_is_refused` | passes |
| The local publish pipeline (release stubbed, test key, served from disk) | `scripts/publish-local.sh` | passes |
| Weekly re-sign and its schedule keep-alive | workflow code only | unverified until pushed |
| Signing key only in the `publish` environment on `main` | workflow code; zizmor | unverified until pushed |

## End to end

`scripts/e2e.sh` runs every step of the end-to-end requirement, without network.

| Step | Result |
|---|---|
| `zbot new` (Rust), build, keygen, release | ok |
| `zbot new` (TypeScript) and build | **open**: the scaffold works, but `@zaun/bot` is not on npm, so the build is skipped. The TypeScript build itself passes in the zaun-bot gate against the local SDK. |
| `zreg init`, `zbot submit`, `zreg validate --pr` | ok, with labels `expands-permissions` and `new-bot` |
| `zreg build` and sign, served locally | ok (read through `mirror_dir`) |
| Host with `[[bots.registry]]`: `bot search`, `bot install`, the bot answers `/ping` | ok |
| 1.1.0 with a new network host: `bot update --check` shows the delta; the update waits in `pending_approval` | ok |
| Rollback, tampered package and expired catalog are refused | ok |

The network fetch rules run in unit tests only: `zaun-host :: registry::tests::fetch::private_addresses_and_foreign_redirects_are_refused`, `a_registry_over_https_installs_through_allowed_redirects`, `a_private_registry_installs_packages_from_its_own_host`, `a_proxied_network_client_looks_up_no_name_locally`.

## Developer tools and protocol additions

| Requirement | Proven by | Status |
|---|---|---|
| `zbot keygen`: a private key file, a `.pub` with the publisher id, never overwritten | zbot `keygen_writes_a_private_key_and_its_pub_and_never_overwrites`, `keygen_defaults_to_the_config_dir_and_signing_finds_it_there` | passes |
| `zbot sign`, `pack --key` and `verify` | zbot `sign_round_trip_on_an_unsigned_package`, `pack_with_a_key_then_verify`, `pack_without_any_key_is_refused_with_a_hint` | passes |
| `zbot check` runs the host's manifest rules | zbot `check_accepts_a_valid_manifest_and_refuses_an_invalid_one` | passes |
| `zbot release` and `zbot submit` | zbot `release_writes_the_package_and_prints_its_row`, `submit_new_publisher_then_a_second_release_then_refuse_a_lower_version`, `submit_refuses_a_key_the_publisher_does_not_list` | passes; `zbot submit` does not yet call the library's README rules (**open**) |
| `ZBOT_SIGNING_KEY` for CI, never printed | zbot `the_env_var_key_signs_and_a_damaged_one_is_refused_without_echo`, `no_command_prints_key_text` | passes |
| `zreg` commands | `keys_init`, `pr`, `publish`, `validate` and `aggregate` suites | passes |
| The catalog signing context | zaun-community `every_context_round_trips_and_is_bound_to_its_context`, `golden_vectors_cover_every_v1_context`, `crypto::tests::contexts_are_distinct_short_and_classified` | passes |
| `BotCard.source`, optional and skipped when absent | zaun-community `card_source_round_trips`, `old_card_without_source_reads_and_writes_unchanged`, `unknown_source_kind_reads_as_direct` | passes |
| Migration 0013 (`bots.source_*`) | zaun-community `db::migrate::tests::bots_from_before_0013_keep_running_and_have_no_source` | passes |
| Build provenance from a GitHub attestation | none: the catalog field exists, but no build fills it | **open** |

## Host and app

| Requirement | Proven by | Status |
|---|---|---|
| Official and Community come only from the built-in keys | `zaun-host :: registry::tests::kind::official_and_community_come_only_from_the_built_in_keys`; `adversarial_catalog :: a_catalog_signed_by_another_key_is_never_official` | passes; the real keys do not exist yet |
| Built-in registries without a key are skipped | `zaun-host :: registry::tests::kind::built_in_registries_without_a_real_key_are_skipped_with_a_note` | passes |
| Install policy (`any`, `registries`, `publishers`) | `zaun-host :: runtime::registry_e2e_tests::install_policy_registries_refuses_files_and_urls`, `publishers_policy_lets_in_only_trusted_keys` | passes |
| Updates need the same key and a higher version | `zaun-host :: registry::tests::resolve::updates_need_the_same_key_a_higher_version_and_no_key_change`, `a_key_change_is_never_an_update` | passes |
| Two registries listing one app id need a choice | `zaun-host :: registry::tests::resolve::two_registries_listing_one_app_need_a_choice` | passes |
| Yanked, revoked and unsupported releases are refused | `zaun-host :: registry::tests::resolve::yanked_revoked_and_unsupported_releases_are_refused` | passes |
| `allow_update_checks` and `auto_update` stay off by default | `zaun-host :: config::registry_tests::registry_settings_default_to_todays_behaviour` | passes |
| Nothing updates by itself unless opted in; wider permissions wait | `zaun-host :: bots::control::updates::tests::only_the_registry_a_bot_came_from_updates_it_automatically`; e2e step 5 | passes |
| `update_url` is used only when it names a configured registry | `zaun-host :: registry::tests::resolve::updates_need_the_same_key_a_higher_version_and_no_key_change` | passes |
| `bot install https://… --sha3` under the same fetch rules | `zaun-host :: registry::tests::fetch::a_bare_url_follows_the_same_rules` | passes in unit tests; refused on the released host until this branch ships |
| The badge from the app is verified offline and cannot be forged | `zaun-host :: registry::tests::offline::forged_badges_are_direct`, `a_rolled_back_catalog_is_direct`, `a_revoked_key_is_direct`; `runtime::registry_app_tests::app_installs_and_updates_carry_a_verified_source` | passes |
| `verifyCatalog` and `inspectPackage` in the client bindings | zaun-client `npm test` in `zaun/` (32 tests); zaun-web `registry.test.ts`: "verifies the catalog, stores the serial, and checks the listed package" | passes |
| The app's `/install-bot` link takes everything from the verified catalog | zaun-web `registry.test.ts`: "install link parameters are only shape-checked", "an unconfigured registry fetches nothing", "another package than the listed one is refused", "a refused catalog stops the install with no package uploaded"; a one-off browser run with the demo registry reached the community picker | tests pass; the steps after choosing a community are **open** (they need an owned community on a live host) |
| `capabilitiesOf` keeps `voice` and `dms` | zaun-web `registry.test.ts`: "capabilitiesOf keeps voice, dms and local network" | passes |
| The app shows Official and Community only for its own pinned keys | zaun-web `registry.test.ts`: "Official and Community marks need the app's own pinned key" | passes |
| CORS on release downloads for the app | the app falls back to a file chooser and checks the SHA3 | unverified until pushed |

## Marketplace

| Requirement | Proven by | Status |
|---|---|---|
| The site trusts only verified catalogs | `aggregate :: a_wrong_key_is_refused`, `a_tampered_file_refuses_the_run_and_writes_nothing`, `an_expired_catalog_is_refused_unless_allowed`, `path_traversal_in_a_signed_catalog_is_refused` | passes |
| Strict CSP, no third-party requests, no inline handlers | site `npm test` (`check-dist.mjs`: "CSP present, no remote resources") | passes |
| README sanitized, links https only with `rel="noopener nofollow ugc"` | site `npm test` (unit groups `links`, `hostile nesting and size`, `bidirectional controls`) | passes |
| Trust signals kept separate; every state has its own meaning | site `npm test` (`check-trust.mjs`: 7 row signals) | passes |
| Pages: home, browse, detail, versions, publishers, categories, collections, publish, verify, registries, trust, advisories, `llms.txt` | site `npm run build` (35 pages with demo data, 21 with none); `check-links.mjs` | passes |
| Search: scorer, index, intent chips, filters | site `npm test` (unit groups `scorer`, `index`, `intent parser`, `filters`) | passes |
| Preview player, labelled as scripted by the publisher | rendered at build from the demo previews; checked in the one-off browser review | passes; no automated test drives it |
| No broken internal links | site `npm test` (`check-links.mjs`) | passes |
| Contrast (WCAG 2.2 AA colours) | site `npm test` (`contrast.mjs`) | passes |
| Browser verifier works | `node scripts/wasm-smoke.mjs` | passes |
| 5,000 synthetic bots: index size and search latency | `site/scripts/perf-build.mjs` and `perf-run.mjs`; results in `site/PERFORMANCE.md` (index 266 KiB; first results about 2.9 s on slow 4G) | measured |
| JS at most 40 KB on content pages | site `npm test` (`check-dist.mjs` budget): 7,594 to 9,263 bytes on content pages, 20,738 on `/verify/` and 33,567 on `/bots/`, uncompressed | passes |
| LCP under 1.5 s on slow 4G | `perf-run.mjs`; `site/PERFORMANCE.md` | passes: home at 5,000 bots 772–780 ms (was 1,428–1,512), browse 1,388 ms; detail pages stay close to the line (about 1,490 ms) |
| axe accessibility, screenshots at 375 and 1440 px, light and dark, keyboard-only search to install | a one-off browser review in Chromium with axe, with demo, empty and 5,000-bot data; its scripts and screenshots are under `target/`, not a repeatable command | no axe violations, no overflow; real screen readers, Firefox and Safari are **open** |
| Smaller picture variants (64, 128, 160 px) | none | **open** |
| Lighthouse before and after | `perf-run.mjs` measures LCP, CLS and TBT before and after each change, with Lighthouse's slow-4G profile in headless Chromium; Lighthouse itself was not run | measured |

## Workflows and supply chain

| Requirement | Proven by | Status |
|---|---|---|
| Every action pinned by full SHA with its tag | CI "Workflow rules" step; zizmor | passes; the `@0000…` callers wait for the first zreg release |
| `zreg` pinned by SHA-256 in the bot repositories | `validate-submission.yml`, `publish-registry.yml` refuse a missing or all-zero hash | the real hash is set at release (see AGENTS.md) |
| actionlint and zizmor clean | the gate above | passes |
| `cargo deny` clean | the gate above, in every Rust repository | passes offline; `--locked` on CI is unverified until pushed |
| zreg releases carry an attested SBOM | `release-zreg.yml` `sbom` job (cargo-cyclonedx, `actions/attest-sbom`) | unverified until a `zreg-v*` tag runs |
| Rulesets, required reviews, environments, immutable releases, attestations | [threat model, "Unverified until pushed"](threat-model.md#9-unverified-until-pushed) | unverified until pushed |

## Hosting

| Requirement | Proven by | Status |
|---|---|---|
| Costs and limits, with a measured estimate for 1,000 bots | [hosting and costs](hosting-and-costs.md) | written; 1,000 bots measured at 91.2 MB of site |
| Marketplace deploy refuses placeholders, rollback and missing state | `site/deploy/dry-run.sh` (16 checks) | passes |
| Deploy on push, on dispatch and hourly, rebuilding only when a catalog changed | `site/deploy/dry-run.sh` ("unchanged" for the same commit and catalogs, "changed" for a new commit); the triggers themselves | the decision passes locally; the triggers are unverified until pushed |
| The deploy publishes its state readable by the next run | `site/deploy/dry-run.sh` ("deploy-state/seen.json is world-readable") | passes |
| Pages limits, schedule keep-alive, first deploy | [hosting and costs, "Checked only once the repositories are live"](hosting-and-costs.md#checked-only-once-the-repositories-are-live) | unverified until pushed |

## Known limits

[Known limitations](limitations.md) covers key rotation, rollback, publisher-declared commands
and previews, reproducible builds, the CORS result and the dependence on GitHub, as required.
