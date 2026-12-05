# Zaun bot registry: threat model

<!-- SPDX-License-Identifier: CC-BY-4.0 -->

Status: design. Nothing described here is implemented yet. Each mitigation says whether it
comes from the registry design itself ("Design") or is added by this document ("SEC-n"). The
`SEC-n` requirements at the end are normative: every component they name must meet them, and
each one names the test that shows it.

Related documents: `registry-spec.md` (formats), `trust-signals.md` (badges),
`governance.md` (people and policy), `integration.md` (host and app changes).

## 1. Scope

This document covers the bot registry ecosystem:

- the two bot repositories, `official-bots` and `community-bots`, and their CI;
- the signed catalogs those repositories publish, and the re-hosted `.zbot` release assets;
- the `zreg` and `zbot` tools;
- the static marketplace site and its browser-side verifier;
- the parts of `zaun-host` and the Zaun app that search, install, update and badge bots
  through a registry.

It does not cover the bot sandbox, the permission engine or the community protocol. Those
have their own threat model in the community protocol documents. A bot that passes every
check here still runs inside that sandbox with only the grants its owner gives it.

## 2. Assets

| ID | Asset | Why it matters |
|---|---|---|
| A1 | The registry signing key of each registry | Whoever holds it decides what every client believes the registry says |
| A2 | Publisher signing keys | Hosts pin them. Whoever holds one can sign updates hosts accept |
| A3 | The integrity of each `.zbot` that a catalog lists | A host runs it |
| A4 | The freshness of each catalog | Stale catalogs hide advisories, yanks and revoked keys |
| A5 | Ownership records: publisher files, maintainers, namespaces, keys | They decide who may publish what |
| A6 | The bot repositories' `main` branch and workflows | They produce A3, A4 and A5 |
| A7 | The meaning of trust signals (Official, Community, provenance, and so on) | Users decide what to install from them |
| A8 | Marketplace visitors' browsers and privacy | The site renders publisher text and links |
| A9 | Host operators' network position and privacy | Update checks and downloads leave the host |
| A10 | Availability of catalogs, packages and the marketplace | Installs and updates depend on them |

## 3. Actors

| Actor | Capabilities assumed | Main threats |
|---|---|---|
| Publisher (honest) | Owns a GitHub account, a publisher key and a source repository. Can make mistakes, lose keys, abandon bots | RG-8, RG-11 |
| Malicious publisher | Writes any bot, listing, README, preview or link. Opens any PR. Can register many GitHub accounts | RG-1, RG-2, RG-3, RG-16, RG-17, RG-30, RG-31, RG-32 |
| Compromised publisher GitHub account | Acts as the publisher on GitHub: opens PRs, edits their source repo and its releases. Does not hold the publisher key | RG-6, RG-10, RG-19 |
| Compromised publisher key | Signs any package as the publisher. Does not control the GitHub account | RG-7 |
| Registry maintainer | Reviews and merges PRs, applies labels, writes advisories and collections | RG-14, RG-20, RG-40 |
| Compromised registry CI or signing key | Runs code in the publish workflow, or holds the registry key | RG-23, RG-24, RG-37 |
| GitHub platform | Hosts repos, Actions, Releases and Pages. Authenticates accounts and enforces rulesets | RG-38 (outage), assumption 1 |
| Mirror or CDN | Serves catalog and package bytes. Can drop, delay, replay or change them, and sees who fetches | RG-21, RG-22, RG-25, RG-34 |
| Network attacker | Same as a mirror, on the path between a client and any server | RG-21, RG-22, RG-26 |
| Malicious PR author | Anyone with a GitHub account. Opens PRs from forks with any file content, including workflows, symlinks and huge files | RG-5, RG-12, RG-13, RG-15, RG-16, RG-17, RG-18 |
| Community operator | Runs `zaun-host`, configures registries and installs bots. Can be careless or rushed | RG-27, RG-28, RG-39, RG-41 |
| Community member | Uses a community where a bot runs. Cannot install bots. Sees bot cards and badges | RG-29, RG-32, RG-41 |
| Marketplace visitor | Browses the site, searches, follows install links. Runs a normal browser | RG-30, RG-31, RG-32, RG-33, RG-34 |

## 4. Trust boundaries

```text
 publisher machine                 publisher source repo (GitHub)
 [publisher key] --zbot release--> [release asset .zbot]   <- untrusted, mutable
        |                                     |
        | fork + PR (listing, releases row)   | fetched by URL, capped, allowlisted redirects
        v                                     v
 ===== boundary 1: untrusted PR data =====================================================
 bot repo, pull_request_target job (base-branch tooling, PR head as data only)
   zreg validate --pr: path allowlist, ownership from base, parse_package + verify_package,
   key binding, Manifest::validate, wasmparser, media, text, links, preview limits
        |  commit status on head SHA
        v
 ===== boundary 2: human review ===========================================================
 registry maintainers: approve after last push, merge to main (ruleset)
        |
        v
 ===== boundary 3: publish (trusted code on main) =========================================
 verify job (no secrets) -> release job (contents: write, immutable release)
   -> catalog job (Environment "publish", registry key) -> Pages
        |  catalog.json + catalog.json.sig, history/*.json, release assets
        v
 ===== boundary 4: untrusted transport (Pages, mirrors, CDN, network) =====================
        |
   +----+-------------------------+------------------------------+
   v                              v                              v
 marketplace build           zaun-host                       Zaun app (zaun-web)
 zreg aggregate:             verify catalog with pinned      verify catalog with pinned
 pinned keys, serial,        key, serial, expiry; digest;    key; take URL, sha3, perms
 expiry; sanitise text       verify_package; TOFU pin        from catalog only
   |                              |                              |
   v                              v                              v
 ===== boundary 5: visitor browser =====  boundary 6: operator grant review (pending_approval)
```

What crosses each boundary:

1. **Boundary 1.** Everything in a PR is attacker data until the base-branch tooling has
   checked it. No PR content is executed.
2. **Boundary 2.** A green check is necessary but never sufficient. A maintainer must
   approve.
3. **Boundary 3.** Only code on `main` runs with write access or the registry key.
4. **Boundary 4.** Integrity and authenticity come from signatures and digests, never from
   TLS or the hosting provider. Freshness comes from `serial` and `expires`.
5. **Boundary 5.** The site renders only data that `zreg aggregate` verified, and renders it
   as escaped text or sanitised markup.
6. **Boundary 6.** The host re-verifies everything. The operator grants permissions. The
   registry never grants anything.

## 5. Threats

Columns: **Impact** is what happens if the threat succeeds unmitigated. **Mitigation** lists
the design's own measures and the `SEC-n` requirements this document adds. **Residual** is what
remains after both.

### 5.1 Publishing and identity

| ID | Threat | Impact | Mitigation | Residual |
|---|---|---|---|---|
| RG-1 | A malicious package: a bot that abuses its grants (copies messages to its network hosts, spams, exhausts quotas) | Data leaves the community within the bot's grants | Design: sandbox and grants on the host; maintainer review with the source compare link; permission delta and new network hosts called out in the review summary; advisories and delisting. SEC-29: capability data comes only from the verified manifest | Review is not an audit. A bot can behave well in review and badly later within the same grants. The component is not proven to be built from the reviewed source (section 6) |
| RG-2 | Typosquatting and confusable names (`rn` vs `m`, Cyrillic letters, invisible characters) | Users install the wrong bot | Design: confusable-name warning. SEC-30: NFC, reject control, bidi and zero-width characters; UTS #39 skeleton collisions with another publisher's name or app ID fail unless a maintainer overrides; `app_id` is ASCII by protocol rule | Visually similar but distinct ASCII names (`mod-bot`, `modbot`) still pass. Review must catch them |
| RG-3 | Namespace squatting: claiming `io.github.<someone>` or a domain the claimant does not own, or racing the real owner; copying the owner's key id from their proof file | Impersonation; the real owner cannot publish under their name | Design: first-come namespaces with proof; `io.github.<login>` automatic; domain proof through `/.well-known/zaun-publisher.txt`; a key counts only once proven by a release it signed, and one key id belongs to one publisher; a claim that is not held reserves nothing. SEC-9: one owner per namespace across the base branch, automatic namespace only for the login that matches the author's numeric ID. SEC-10: domain proof rules and recheck | A domain that changes hands keeps its old proof until the next recheck. A GitHub login freed by a rename can be taken by someone else for new namespaces |
| RG-4 | Impersonation of Official: a community or third-party listing that looks official (name, icon, "Official" in the summary), or a third-party catalog that calls itself "Zaun Official" | Users trust a bot more than they should | Design: Official comes only from the pinned official key, never from manifest or listing fields; third-party registries show name plus key fingerprint. SEC-11: reserved namespaces and words. SEC-22: identity is the pinned key. SEC-41: badge rules | A convincing icon and wording can still mislead a careless reader |
| RG-5 | Unauthorized update of another publisher's bot: a PR that adds a release, edits the listing, adds a maintainer or key, or changes namespaces | Takeover of an existing bot on every host that auto-updates | Design: one bot per PR; ownership by numeric account ID from the event payload; maintainers and keys read from the base branch; a key added in the PR cannot sign it; the publisher key must match previous releases. SEC-2, SEC-3, SEC-6, SEC-8, SEC-13 | A maintainer who approves without reading. Mitigated by the review summary flagging `new-publisher` and ownership edits |
| RG-6 | Compromised publisher GitHub account | Listing edits, new maintainers, new keys | Design: a new key cannot sign the PR that adds it; a key change needs `key-transition`. SEC-12: key transitions are shown on the catalog, the site and the host; the host treats them as a new install | Listing text, links and screenshots can be changed in a reviewed PR. An attacker with both the account and the key can ship an update that maintainers might approve |
| RG-7 | Compromised publisher key | Packages signed as the publisher | Design: the attacker still needs a PR from a listed maintainer account and a maintainer approval; `revoked_keys` and advisories; a revocation applies only within its own registry, and only for a proven key, so a revoked row in someone else's file cannot yank a victim's releases. SEC-3, SEC-26: revoked keys refused by the registry and the host. SEC-42: key file hygiene | Packages signed with the stolen key outside the registry (direct file installs) are accepted by hosts that pinned that key until the operator acts |
| RG-8 | Lost publisher key | The publisher cannot ship updates hosts accept | Design: `key-transition` path; documented reinstall. SEC-12 | Every host must reinstall. Until key transition objects exist, there is no cryptographic link between old and new key |
| RG-9 | Unsigned-package update hijack. The host's update check compares `p.publisher != row.publisher` on optional values, so an unsigned package passes it for a bot that was installed unsigned (`None == None`). This needs a host running with `allow_unsigned = true` and a bot installed unsigned | Anyone who can deliver a file (third-party registry, `update_url`, network attacker on an unpinned path) replaces that bot | Design: the registry refuses unsigned packages. SEC-1: refused at every registry stage. SEC-24: remote install and update paths refuse unsigned packages whatever `allow_unsigned` says | Local file installs of unsigned packages remain possible for development, by design |
| RG-10 | Source repository takeover: the publisher's repo is renamed, transferred or deleted and its name re-registered by someone else | Future artifact URLs and compare links point at the attacker's repo; reviewers read the wrong source | Design: artifacts are re-hosted on the bot repo once published; packages must be signed by the pinned key. SEC-40: the numeric repository ID is recorded and must not change silently | A takeover between two releases misleads the next review if the ID check is skipped by override |
| RG-11 | Abandoned package: the publisher stops answering; the bot has a known bug; the account or repo disappears | Hosts run an unmaintained bot | Design: governance abandonment policy, advisories, delisting. SEC-39: advisories and yanks shown at install, update and check | The registry cannot update the bot. Hosts keep running it until the operator acts |

### 5.2 CI and repository

| ID | Threat | Impact | Mitigation | Residual |
|---|---|---|---|---|
| RG-12 | Pwn request: `pull_request_target` runs code or actions from the PR head, restores a cache the PR poisoned, or leaks the token through a checkout | Write access to the bot repo; theft of secrets; forged statuses | Design: base-branch tooling, `zreg` pinned by SHA-256, PR head checked out as data only, `contents: read` plus `statuses: write`, actions pinned by SHA, actionlint and zizmor. SEC-14: exact rules for the job. SEC-38: supply chain | A memory-safety bug in a parser could run code inside the job (Rust without `unsafe` makes this unlikely). The job holds no secrets beyond its short-lived token |
| RG-13 | Review-summary abuse: the review job trusts a report or PR number the attacker controls, or posts unescaped text (mentions, HTML, phishing links) | A comment with write token on the wrong PR; spam mentions; misleading review summary | Design: a second job in the same `pull_request_target` workflow, with only `pull-requests: write`, no checkout, and escaped output. SEC-15 | The summary still quotes publisher text. Maintainers must read it as untrusted |
| RG-14 | Label abuse: someone without maintainer rights applies `maintainer-override` or `key-transition` | Bypass of ownership or key-change checks | Design: labels described as maintainer-only. SEC-13: labels only count when a registry maintainer applied them | A compromised maintainer account (RG-40) |
| RG-15 | Status spoofing and merge skew: another workflow or app posts a green `zaun-registry/validate`; the base moves after validation so the merged tree differs from the checked one | Unchecked content reaches `main` | Design: required status, approval after last push, stale reviews dismissed. SEC-16: required check source and up-to-date branches. SEC-17: publish re-validates the whole tree | Confirmed only once rulesets exist on GitHub (section 9) |
| RG-16 | Validator exploits through malformed input: crafted `.zbot` container, TOML, JSON, WASM, images (decompression bombs, polyglots) or preview JSON that crashes, hangs or exhausts the validator, or slips past it | CI denial of service, or invalid content accepted | Design: `parse_package` and `verify_package` with protocol limits; `Manifest::validate`; wasmparser; magic-byte sniffing; schema validation. SEC-32, SEC-36: size caps before parsing, pixel caps before decoding, no panics, fuzz targets | A bug in wasmparser, an image decoder or a TOML parser. Keep them current |
| RG-17 | Path tricks in the data-only checkout: symlinks to `/proc/self/environ` or base files, submodules, `..` in media references, case-colliding or Unicode-confusable file names | Secrets or runner files quoted in the review summary; wrong file validated; site build reads outside the bot directory | SEC-7 | — |
| RG-18 | SSRF and redirect abuse through the artifact URL or the domain-proof fetch | The runner or host fetches internal addresses, or a file from a host the registry does not allow | Design: artifact URL must be a GitHub release download of `source.repo`; redirects only to allowlisted GitHub asset hosts; 65 MiB cap; same logic in the host fetcher. SEC-5, SEC-10, SEC-43 | GitHub-hosted runners have little to reach. Self-hosted runners are not allowed (SEC-14). Through a host's `http_proxy` the host resolves nothing, so the private-address check is left to the proxy; the host and redirect lists still apply |
| RG-19 | Artifact substitution after review: the publisher replaces the release asset in their own repo after CI checked it and before publish fetches it | Hosts get a file nobody reviewed | Design: re-hosting as an immutable release; only re-downloaded and re-verified assets are listed; digests in the signed catalog. SEC-4: publish refuses any file whose SHA3 differs from the reviewed `releases.toml` row | — |
| RG-20 | Tampering with `main` outside review: an admin bypass, a direct push, a force push or a history rewrite that removes or changes release rows | Unreviewed releases; changed digests; silently dropped advisories | Design: rulesets forbid force push and deletion; `releases.toml` append-only in PR checks. SEC-16: no bypass actors. SEC-17: publish compares against the previously published catalog and history | An organisation owner can still change rulesets. That action is logged by GitHub |

### 5.3 Catalogs and keys

| ID | Threat | Impact | Mitigation | Residual |
|---|---|---|---|---|
| RG-21 | Freeze: a mirror, CDN or network attacker keeps serving an old but valid catalog | Clients miss new advisories, yanks and revoked keys | Design: `expires` about 30 days; weekly re-sign. SEC-19: lifetime cap. SEC-20: install and update refuse expired catalogs | Up to one catalog lifetime of staleness for a client that never saw a newer serial |
| RG-22 | Rollback and replay: an attacker serves an older signed catalog after a client has seen a newer one, or swaps two valid catalogs with equal serials | Clients reinstall a yanked version or miss an advisory | Design: clients reject a lower serial. SEC-19: equal serial with different bytes is refused. SEC-21: every verifier keeps serial state, including the marketplace build | A client with no stored state (first run, cleared storage) accepts any unexpired catalog |
| RG-23 | Registry key compromise: the key leaks from the Environment secret, a runner or a workflow step | The attacker signs catalogs that list any digest. Hosts still require the pinned publisher key for updates, so existing installs are safe; fresh installs are not | Design: key held only in the `publish` Environment restricted to `main`; one key per registry; rotation through client config. SEC-18: signing job isolation. The host's publisher pin (and SEC-24) means a catalog alone never changes an installed bot | Recovery needs new client and host releases or config changes. Until then, the attacker can sign catalogs for one lifetime past the last legitimate one, and indefinitely for clients that never update their config |
| RG-24 | Serial exhaustion: a holder of the registry key signs a catalog with a huge serial or far-future `expires` | Every client that sees it rejects all later honest catalogs | SEC-19: serial and `issued_at` must not be more than one day ahead of the client clock; lifetime capped. SEC-21: documented operator reset | A client with a badly wrong clock |
| RG-25 | Mirror tampering: a mirror changes catalog bytes, package bytes or history files | Wrong packages or wrong data | Design: catalog signature over exact bytes; SHA3 of each package and history file in the signed catalog; mirrors are only URLs. SEC-19: history files verified by hash | Mirrors can withhold (RG-21) and observe (RG-34) |
| RG-26 | Network attacker on catalog, package or marketplace fetches | Same as a mirror | All fetches over HTTPS; integrity from signatures and digests, never TLS | Traffic analysis reveals which files are fetched |
| RG-27 | `update_url` misuse: a manifest points `update_url` at a catalog the publisher controls, at an internal address, or at a third-party registry with a key the operator never chose | The host fetches internal URLs; the host trusts an unchosen catalog; the publisher learns every host's address | Protocol: `update_url` must be `https://` with a host. SEC-23: the host uses `update_url` only when it equals a configured registry's catalog URL and verifies it with that registry's key; any other value is shown, never fetched | — |
| RG-28 | Cross-registry app ID confusion: the same `app_id` in official, community and a third-party registry, with different publishers | `bot install <app_id>` picks the attacker's copy | Design: community rejects app IDs that exist in the official catalog; publisher pin protects updates. SEC-11, SEC-25 | Two third-party registries can still disagree. The operator must choose |
| RG-29 | Forged badge: the app passes a catalog to the host as the badge source, and the catalog is old, expired, from another registry or does not list the package | A member sees Official or Community on a bot that is not, or no longer is, listed | Design: host verifies the catalog offline against its own keys and checks the package digest is listed. SEC-27: freshness, size and yank rules; badge re-evaluated on update checks | A badge reflects the state when it was last checked, not now |

### 5.4 Marketplace and clients

| ID | Threat | Impact | Mitigation | Residual |
|---|---|---|---|---|
| RG-30 | XSS and markup injection through the README, listing fields, changelogs, preview JSON, file names or search index | Script runs on the marketplace origin; fake UI; defacement | Design: remark then rehype-sanitize, no raw HTML; bidirectional controls removed; preview rendered at build; strict CSP meta tag with Trusted Types (not on `/verify/`, which also allows `'wasm-unsafe-eval'`); registry CI refuses READMEs with bidirectional controls or bad `https://` links. SEC-33, SEC-34, SEC-35 | A CSP in a meta tag cannot set `frame-ancestors`, so the site can be framed. The site holds no secrets or sessions, which limits the value of clickjacking |
| RG-31 | Malicious links: `javascript:`, `data:`, IP literals, credentials in URLs, look-alike domains, redirects through shorteners | Phishing; script execution; tracking | Design: https-only links; `rel="noopener nofollow ugc"`. SEC-31: link rules and visible destination host | A publisher can still link to a phishing page on a normal domain |
| RG-32 | Misleading trust indicators: a single "verified" reading of several signals; a preview that shows behaviour the bot does not have; "why" texts that understate a permission; listed commands that differ from the real ones | Users and operators grant more than they would | Design: separate signals; every badge links to `/trust/`; preview labelled as scripted; commands shown as declared by the publisher; no download counts. SEC-29, SEC-30, SEC-41 | Publisher-declared text can be false. Only the manifest's permissions and capabilities are checked |
| RG-33 | Install-link tampering: a link with a changed registry, version or digest, or one that names a registry URL the app never trusted | The app installs an unexpected package or trusts a new registry | Design: link parameters are hints; registry must be pinned in app config; URL, SHA3 and permissions come from the verified catalog; host verifies again; grant review. SEC-28 | A user who adds an attacker's registry on request |
| RG-34 | Tracking and privacy leakage: catalog and package fetches reveal the host's or user's IP address to GitHub or a mirror; per-bot fetches reveal which bots a host runs; image metadata reveals a publisher's location; third-party requests on the site | Operator and visitor metadata exposed | Design: no analytics or third-party requests; self-hosted fonts; update checks off by default; `http_proxy`, through which no host name is resolved locally. SEC-32: metadata stripped. SEC-35. SEC-37: only the whole catalog is fetched on checks, with no identifying headers | GitHub (or the mirror) sees the IP address of every fetch, and which package a host downloads |
| RG-35 | Resource exhaustion: PR spam, huge files, catalog growth, very large catalogs or histories served to clients, slow-drip responses | CI minutes, Pages bandwidth, client memory and time | Design: one bot per PR; 65 MiB fetch cap; size bound on the catalog; stale PR policy. SEC-36: every untrusted input has a byte and count cap before parsing, and every fetch a timeout | GitHub's own limits on Actions and Pages apply. A determined spammer costs maintainer time |

### 5.5 Platform, tooling and governance

| ID | Threat | Impact | Mitigation | Residual |
|---|---|---|---|---|
| RG-36 | Tooling supply chain: a compromised action, crate, npm package, or `zreg` binary | Arbitrary code in CI, possibly in the signing job | Design: actions pinned by SHA; `zreg` pinned by SHA-256; exact npm pins; Dependabot; `cargo deny`. SEC-38 | A malicious update that passes review of a Dependabot PR |
| RG-37 | Compromised registry CI: a workflow change that exfiltrates the key or signs an unreviewed catalog | Same as RG-23 | Design: workflow files code-owned by the core team. SEC-16, SEC-18 | A compromised core-team account. The sign job signs whatever catalog the secret-free build job uploaded: the split keeps the key away from the code that parses packages and pictures, not the catalog's contents. A bug or compromise in the build job yields a signed catalog |
| RG-38 | GitHub dependence and outage: Pages, Releases or Actions down; an account suspended; a policy change; schedules disabled after inactivity | No new releases, no re-sign, catalogs expire | Design: formats are portable; mirrors allowed; heartbeat keeps the schedule alive; manual dispatch fallback. SEC-20: expired catalogs still show advisories | Long outages make catalogs expire and block installs from them. Installed bots keep running |
| RG-39 | Delisting versus remote kill: users expect the registry to stop a malicious bot everywhere | False sense of safety | Design: the registry cannot disable a bot on any host; delisting plus advisory; hosts surface advisories on update checks; the operator decides. SEC-39 | Hosts with update checks off (the default) learn about advisories only when the operator runs a check or opens the app's bot screens |
| RG-40 | Compromised or careless registry maintainer account | Malicious merge, label abuse, false advisories or collections | Design: one approval from the maintainers team; approval after the last push; workflows code-owned by the core team. SEC-16 | One compromised maintainer plus one PR from an accomplice account can merge. A second required approval for `new-publisher` and `key-transition` PRs is recommended |
| RG-41 | A community operator installs a harmful bot, and members are exposed | Member data within the bot's grants | Out of scope for the registry. Host grant review, public bot cards, audit and announcements | The registry can only inform |

## 6. What automated validation does not prove

A green `zaun-registry/validate` check and a catalog listing prove only this: the file is a
well-formed `.zbot`, its signature verifies, the signing key is one the publisher registered,
the manifest passes the host's rules, and the listing passes format limits. They do **not**
prove:

1. **That the bot is safe or honest.** CI never runs the bot.
2. **That the component was built from the linked source.** `source_rev` is a claim. Only
   optional build provenance links a component to a workflow run in `source.repo`, and even
   that proves where it was built, not what the source does.
3. **That `verify_package` identifies the publisher.** It checks the signature against the
   key inside the header. That only shows the file is self-consistent. The link to a
   registered publisher is the separate check of SEC-2.
4. **That declared commands, previews, screenshots or "why" texts match behaviour.** They are
   publisher text.
5. **That the publisher is who they say.** A GitHub link proves control of an account. A
   verified namespace proves control of a domain or login at the time of the check.
6. **That a later version behaves like the reviewed one.** Each release is reviewed on its
   own diff.
7. **That the bot respects its network hosts' terms or the law.**
8. **That the bot is maintained.** Recency is shown; maintenance is not checked.
9. **That a host is running the listed version.** The registry never sees hosts.

## 7. Assumptions

1. GitHub authenticates accounts correctly, reports the true numeric account ID in event
   payloads, enforces rulesets and Environment rules, and keeps immutable releases
   immutable.
2. SHA3-256, ML-DSA-65 and Ed25519 are secure as used. The composite needs both parts to be
   broken.
3. Registry maintainers act in good faith, use two-factor authentication, and read the
   review summary.
4. Client and host configuration files (pinned registry keys) are not writable by an
   attacker. Whoever can change them already controls the host or app.
5. Client clocks are correct to within one day.
6. The host's sandbox and permission engine work as their own threat model describes.
7. Operators read the grant review before approving permissions.
8. GitHub-hosted runners are fresh for every job.

## 8. Requirements

Each requirement has one owner and one test. "Fixture" means a case in `fixtures/` run by
`cargo test`. "Simulate" means `scripts/simulate-pr.sh`.

### Packages and keys

- **SEC-1** The registry refuses unsigned packages at PR validation, at publish and at catalog
  build: every call is `verify_package(parsed, false)`. Owner: `crates/zaun-registry`.
  Test: unsigned-package fixture refused at each stage.
- **SEC-2** The publisher key in the package header must equal a key with status `active` in
  the publisher's file on the base branch, and the same key as every earlier release of that
  `app_id` (unless SEC-12 applies). Owner: `crates/zaun-registry`. Test: wrong-key and
  key-change fixtures.
- **SEC-3** A key added or changed in the same PR, a key with status `revoked`, and a key in
  the registry's `revoked_keys` can never sign an accepted release. Owner:
  `crates/zaun-registry`. Test: same-PR key fixture; revoked-key fixture.
- **SEC-4** The validate job fetches the artifact and checks that its SHA3 and header hash
  equal the `releases.toml` row. The publish workflow fetches it again and refuses any
  mismatch with the merged row. The re-hosted asset is downloaded once more and must match
  the same SHA3 before the catalog lists it. Owner: `crates/zaun-registry`, publish
  workflow. Test: stubbed fetcher that serves a different file at publish time.
- **SEC-5** Artifact fetches use `https://` only. The URL must start with
  `https://github.com/<source.repo>/releases/download/`. At most 3 redirects, each only to
  a host on the registry's allowlist (GitHub's asset hosts by default, names confirmed when
  pushed). The cap is 65 MiB of received bytes after any content decoding. Connect and
  total timeouts apply. No credentials are sent. The host fetcher applies the same rules,
  and refuses private, loopback and link-local addresses unless the registry is configured
  as private. Owner: `crates/zaun-registry`, zaun-community host. Test: redirect-to-other-
  host, oversize and non-https fixtures.

### Pull requests and workflows

- **SEC-6** A PR from a non-maintainer may only add or change files under exactly one
  `bots/<app_id>/` directory and the matching `publishers/<handle>.toml`. Every other path is
  refused (allowlist, not denylist). Deleting a bot directory, a publisher file or a release
  row is maintainer-only. Owner: `crates/zaun-registry`. Test: `.github` edit, two-bot,
  stray top-level file and deletion cases in simulate.
- **SEC-7** When reading the PR head, `zreg` refuses symlinks, submodules, non-regular
  files and Git LFS pointers. It refuses paths that are absolute, contain `..`, are not
  ASCII, or collide with another path when lower-cased. It never follows links. Media and
  preview references resolve only inside the bot's own directory. Owner:
  `crates/zaun-registry`. Test: fixture with a symlink to `/proc/self/environ` and a
  `../` media reference.
- **SEC-8** The PR author is the numeric `pull_request.user.id` from the event payload.
  Maintainers, keys and namespaces are read from the base branch only. A new publisher file
  must list the author. An edit to an existing publisher file needs an author who is a
  maintainer of it on the base branch, or SEC-13's override. Logins are for display only.
  Owner: `crates/zaun-registry`. Test: unauthorized-author fixture; renamed-login case in
  simulate.
- **SEC-9** Each namespace is held by at most one publisher across the base branch. A claim
  that is not held (no recorded GitHub id, or no merged release under a domain namespace)
  reserves nothing and blocks no one.
  `io.github.<login>` is granted automatically only when `<login>` (lower-cased) is the
  current login of the PR author's numeric ID and no publisher already holds it. Owner:
  `crates/zaun-registry`. Test: two publishers claiming one namespace; login of another
  account.
- **SEC-10** Domain proof: `https://<domain>/.well-known/zaun-publisher.txt` must list the
  exact `PublisherId` of a proven key of the publisher (one that signed a release the
  registry accepted for it), or of the key that signs the release in the same change. A key
  id copied from another proof file proves nothing. The fetch sends no credentials, follows
  no redirect to another host, reads at most 4 KiB, and times out. The proof is checked
  again for every release under that namespace; a failed recheck blocks the release until
  fixed or overridden. When the catalog is built, a failed recheck only drops the
  "Namespace verified" signal. Owner: `crates/zaun-registry`. Test: stubbed fetcher with wrong ID, redirect
  and oversize body.
- **SEC-11** On community, `chat.zaun.*` and `org.zaun.*` app IDs are refused, and so is any
  `app_id` present in the current verified official catalog. If the official catalog cannot
  be fetched and verified, validation fails. Listing names and publisher names containing
  "Zaun" or "Official" (case-insensitive, after skeleton mapping) need a maintainer override.
  Owner: `crates/zaun-registry`. Test: official-namespace-on-community fixture; official
  catalog unavailable.
- **SEC-12** A changed publisher key is accepted only when the PR author is a base-branch
  maintainer of that publisher and SEC-13's `key-transition` label is present. The catalog
  marks that release `key_changed`. The marketplace and the host's update check show it.
  The host treats it as a new install, never an update. Owner: `crates/zaun-registry`,
  site, zaun-community host. Test: key-change fixture with and without the label.
- **SEC-13** `maintainer-override` and `key-transition` count only when the account that
  last applied them is a registry maintainer, is not the PR author, has approved the head
  commit, and applied the label after the last push when that time is known. `zreg` checks
  this through the API at validation time, and fails closed if it cannot. Only maintainers
  hold triage rights or higher. Owner: `crates/zaun-registry`, governance. Test: simulate with a label applied
  by a non-maintainer.
- **SEC-14** The `pull_request_target` job checks out the base by SHA and the PR head by
  `pull_request.head.sha` into a separate directory with `persist-credentials: false`. It
  never runs scripts, package managers, actions or configuration from the head. It uses no
  caches. It runs on GitHub-hosted runners only. Its permissions are
  `contents: read`, `statuses: write`, and read access to issues and pull requests (for
  label events and reviews); nothing else. It posts the status on the SHA it validated. The
  publish workflow uses no caches either. Owner: reusable workflows. Test: zizmor with no
  findings; a repo test that fails on `actions/cache`, `self-hosted`, or any `run:` step
  that uses the head directory as a working directory.
- **SEC-15** The review-summary job is a second job of the same `pull_request_target`
  workflow as the validate job, and runs after it. Its only permission is
  `pull-requests: write`, and it checks out nothing: neither the base nor the PR head. It
  reads the report the validate job uploaded and takes the PR number and head SHA from the
  event, not from the report. It posts nothing unless the report names that PR and head
  commit and the PR's head has not moved since. It renders every PR-derived string as
  escaped inline code with backticks and `@` neutralised, with no HTML and a length cap. It
  derives the labels again from the summary and adds or removes only
  `expands-permissions`, `new-publisher` and `new-bot`. Owner: reusable workflows,
  `crates/zaun-registry`. Test: unit tests escaping `@org/team`, `<img>`, backticks and
  `](javascript:`.
- **SEC-16** On `main`: the required `zaun-registry/validate` status is pinned to GitHub
  Actions as its source; no other workflow has `statuses: write`; branches must be up to
  date (or a merge queue is used); the bypass list is empty; one approval from the
  maintainers team after the last push; workflow files code-owned by the core team. Owner:
  templates, governance. Test: unverified until pushed (section 9). **Deviation, December
  2026:** the official and community registries have one maintainer, who cannot approve their
  own pull requests, so their rulesets let organisation admins bypass when merging a pull
  request (never on a direct push). Every change still goes through a pull request and the
  required check runs, but the review is the author's own. RG-20 is open until a second
  maintainer exists and the bypass is removed.
- **SEC-17** The publish `verify` job runs full validation of `main` (not PR mode). It
  compares against the previously published catalog and history files: no release row may
  disappear or change except to become yanked. It refuses to continue otherwise. Owner:
  `crates/zaun-registry`, publish workflow. Test: fixture where main drops a release row.

### Catalogs and registry keys

- **SEC-18** The registry key lives only in the `publish` Environment restricted to `main`.
  The signing job runs only the checksum-pinned `zreg` and SHA-pinned first-party actions.
  The key is passed through the environment or stdin, never on a command line, and never
  logged. The key signs only with the `zaun/v1/registry-catalog` context and is never used
  as a publisher key. The signing job does not rebuild or re-validate the catalog: it checks
  only that the uploaded catalog is this registry's and verifies as a client would, then
  signs it. The job split protects the key, not the catalog's contents (RG-37). Owner:
  publish workflow, `crates/zaun-registry`. Test: workflow assertion test; `zreg sign`
  refuses a key file that is also a registered publisher key.
- **SEC-19** A catalog carries `issued_at`, `serial`, `expires` and the registry key ID. A
  verifier refuses a catalog when: the signature fails under the pinned key; `issued_at` or
  `serial` (in seconds) is more than one day ahead of its clock; `expires - issued_at` is
  more than 45 days; or the serial equals the stored one but the bytes differ. History files
  are accepted only when their SHA3 equals the one in a verified catalog. Owner:
  `crates/zaun-registry`, zaun-community host, zaun-client. Test: expired, rollback,
  future-serial, long-lifetime and equal-serial fixtures.
- **SEC-20** Installs and updates from an expired catalog are refused. The host CLI may
  offer an explicit override that prints the catalog's age. Browsing and advisory display
  still work, with a visible warning. Owner: zaun-community host, zaun-web, site. Test:
  expired-catalog fixture on install.
- **SEC-21** Every verifier keeps the highest serial seen per registry key ID: the host (in
  its data directory), the app, and `zreg aggregate`, which reads the serials of the
  currently deployed site and refuses lower ones. The host documents an operator command to
  reset this state. Owner: all verifiers. Test: rollback fixture against each.
- **SEC-22** A registry's identity is its pinned public key (or its hash). Name and URL are
  local configuration. A catalog's self-declared name is shown as a claim, always with the
  key fingerprint. Only the pinned official key produces Official, and only the pinned
  community key produces Community. Owner: zaun-community host, zaun-web, site. Test:
  wrong-key-claiming-Official fixture.
- **SEC-23** The host uses a manifest's `update_url` only when it equals a configured
  registry's catalog URL, and verifies that catalog with that registry's key. Any other
  value is shown to the operator and never fetched. Owner: zaun-community host. Test: host
  test with an unknown `update_url` records no request.
- **SEC-24** Install and update from a registry, a URL or the app refuse unsigned packages,
  whatever `allow_unsigned` says. An update is accepted only when both packages are signed
  by the same key, or both are unsigned and the update is a local file with
  `allow_unsigned = true`. Owner: zaun-community engine and host. Test: an unsigned update
  over an unsigned install through the registry path is refused.
- **SEC-25** Installing by `app_id` that exists in more than one configured registry fails
  and asks for `--registry`. An installed bot records its source registry key ID, and update
  checks consult only that registry. Owner: zaun-community host, zaun-web. Test: two local
  registries listing one `app_id`.
- **SEC-26** The host refuses to install or update a package signed by a key in the
  `revoked_keys` of the verified catalog of the registry it comes from, and flags installed
  bots from that registry signed by such a key on every check. A key in another configured
  registry's `revoked_keys` is shown to the operator as a warning, so one registry cannot
  disable another registry's publishers. A catalog lists only proven keys of its own
  publishers there. Owner: zaun-community host. Test: revoked-key catalog fixture.
- **SEC-27** For a badge, the host accepts a client-supplied catalog only when it is at most
  8 MiB, verifies under a configured key, is not expired, has a serial no lower than the
  host's stored one for that registry, and lists the package's SHA3 as not yanked.
  Otherwise the kind is `direct`. The badge is re-evaluated on every update check and
  dropped when the bot is delisted. Owner: zaun-community host. Test: old-serial, expired
  and unlisted-digest catalogs give `direct`.

### Marketplace and app

- **SEC-28** The app's `/install-bot` route treats its parameters as hints. `registry` must
  name a configured registry. An unknown registry causes no fetch; the app offers an "add
  registry" step that shows the key fingerprint for the user to confirm. URL, SHA3 and
  expected permissions come only from the verified catalog. The file-chooser fallback
  checks the same SHA3. Owner: zaun-web. Test: tampered link and wrong-file cases.
- **SEC-29** In the catalog, permissions, capabilities, network hosts, world, size and
  digests come only from the verified package. The permission delta is computed by `zreg`
  from verified manifests. Listing text sits in a separate object, and no renderer derives
  capability information from it. Owner: `crates/zaun-registry`, site, zaun-web. Test: a
  listing that claims "no network" for a bot whose manifest has network hosts.
- **SEC-30** Every short publisher text (names, summaries, tags, handles, changelog lines)
  is NFC, within its length cap, and free of control characters, bidi controls and
  invisible characters. Prose may keep ZWNJ, ZWJ and emoji variation selectors, which some
  scripts and emoji need; names may not. A bot name, publisher name or handle whose UTS #39 skeleton equals
  that of another publisher's entry in the official or community catalog is refused unless
  a maintainer overrides. Owner: `crates/zaun-registry`. Test: fixtures with U+202E,
  U+200B and a Cyrillic look-alike of an existing name.
- **SEC-31** Links are absolute `https://` URLs with a DNS host name: no IP literals, no
  userinfo, no `javascript:` or `data:`. The site renders them with
  `rel="noopener nofollow ugc"` and shows the destination host next to the link text.
  Owner: `crates/zaun-registry`, site. Test: `javascript:`, `https://user@host`,
  `https://127.0.0.1` fixtures.
- **SEC-32** Media is WebP or PNG only. Magic bytes must match the extension. Dimensions are
  read from the header and capped before decoding. Animated images are refused, since frames
  multiply the pixels beyond the header. Markup in any chunk that holds no pixels is refused.
  Byte caps apply. The site build
  re-encodes every image and strips metadata, so it never serves publisher bytes. SVG is
  never accepted. Owner: `crates/zaun-registry`, site. Test: SVG, polyglot,
  decompression-bomb and EXIF-location fixtures.
- **SEC-33** README rendering uses remark and rehype-sanitize with an allowlist and no raw
  HTML. Images load only from files in the bot's directory, rewritten to site paths.
  Remote images are dropped. Heading IDs get a fixed prefix. Links follow SEC-31. Owner:
  site. Test: an XSS corpus renders inert.
- **SEC-34** Preview JSON is schema-validated with size and step caps. It is rendered at
  build as escaped text into fixed templates, uses only the listing's own media, can never
  draw badges or site chrome, and is always labelled as scripted by the publisher. Owner:
  `crates/zaun-registry`, site. Test: preview fixtures with markup and remote URLs.
- **SEC-35** Every page carries a CSP in a `<meta>` tag placed straight after
  `<meta charset>`, so it governs everything after it: `default-src 'self'; script-src
  'self'` plus the SHA-256 of each inline script; `style-src 'self'; img-src 'self' data:;
  font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; form-action
  'self'; worker-src 'self'; manifest-src 'self'`, and Trusted Types with no policy at all
  (`require-trusted-types-for 'script'; trusted-types 'none'`): no page writes HTML from a
  string. `img-src data:` is for small icons in the site's own stylesheet (publisher pictures are
  always files it re-encoded); `form-action 'self'` lets the search forms submit to the
  site. The verifier page (`/verify/`) alone
  differs: it adds `'wasm-unsafe-eval'` to `script-src` to run the verifier, widens
  `connect-src` to `'self' https:` to fetch the catalog a person names, and has no Trusted
  Types, because it starts its worker from a script URL. There are no third-party requests
  on any other page. Owner: site. Test: a build check that every HTML file has the CSP
  first, every inline script hashed, Trusted Types everywhere but `/verify/`,
  `'wasm-unsafe-eval'` and a wider `connect-src` only there, and no external `src` or
  stylesheet URLs.
- **SEC-36** Every untrusted input is capped before parsing: catalog (16 MiB),
  history file (16 MiB), TOML files (64 KiB), preview JSON (64 KiB), README (256 KiB),
  JSON nesting depth (32), and counts of bots, releases and media. Every fetch has a
  timeout. Parsers never panic. Owner: `crates/zaun-registry`, host, zaun-client. Test:
  oversize fixtures and fuzz targets for each parser.
- **SEC-37** A host update check fetches only `catalog.json` for each configured registry.
  It never fetches per-bot files, sends no community or host identifiers, uses a generic
  User-Agent and honours `http_proxy`. Packages are downloaded only on an operator action
  (or the opted-in auto-update). Owner: zaun-community host. Test: host test that records
  requests during a check.
- **SEC-38** Workflow actions are pinned by full commit SHA. The `zreg` binary is pinned by
  SHA-256 and built by zaun-registry CI with an attestation. `Cargo.lock` is committed and
  builds use `--locked`; `cargo deny` runs in CI. The site uses `npm ci` with exact pins.
  The site build job has no secrets; the deploy job has only Pages permissions. Owner:
  `.github/workflows`, site. Test: a repo test over workflow files; `cargo deny check`.
- **SEC-39** Yanked releases are never "latest". A host installs a yanked version only when
  the version is named and the operator confirms. Advisories that affect a bot are shown at
  install, at update and on every check. Owner: zaun-community host, zaun-web, site. Test:
  yanked-version fixture.
- **SEC-40** At first submission `zreg` records the numeric GitHub repository ID of
  `source.repo`. Later releases must resolve to the same ID, or need a maintainer override.
  Owner: `crates/zaun-registry`. Test: simulate with a changed repository ID.
- **SEC-41** No badge or signal is merged into one "verified" mark. Every badge links to
  `/trust/`. "Community reviewed" says it is not an audit. Previews, commands and "why" texts
  are labelled as declared by the publisher. No download counts are shown. Owner: site,
  zaun-web. Test: site tests on the detail page.
- **SEC-42** `zbot keygen` writes the key with mode 0600 and never overwrites an existing
  key. `zbot` refuses to load a key file readable by group or others, and never prints or
  logs `ZBOT_SIGNING_KEY`. Owner: zaun-bot `zbot`. Test: unit tests on file mode and
  overwrite.
- **SEC-43** Any failure or timeout of a network step in validation (artifact, official
  catalog, domain proof, label actor, repository ID) gives a failing status, never a
  passing one. Owner: `crates/zaun-registry`. Test: stubbed fetcher returning errors for
  each step.

## 9. Unverified until pushed

These mitigations depend on GitHub behaviour that cannot be tested locally. They stay listed
as unverified until checked on real repositories:

- rulesets, required reviews, required-check source pinning and an empty bypass list
  (SEC-16). Seen live in December 2026: the ruleset blocks a pull request until a code owner
  approves, and the `zaun-registry/validate` status from `pull_request_target` attaches to
  the pull request. The bypass list is not empty yet (SEC-16's deviation);
- how commit statuses from `pull_request_target` attach to PRs (SEC-14);
- that the review job of a `pull_request_target` run for a fork's pull request gets
  `pull-requests: write` and the validate job's report artifact (SEC-15);
- immutable-release locking (RG-19, SEC-4);
- Environment-scoped secrets restricted to `main` (SEC-18);
- the current names of GitHub's release asset hosts (SEC-5);
- the label actor visible through the API (SEC-13);
- schedule keep-alive for the weekly re-sign (RG-38);
- CORS on release downloads for the app (SEC-28).

The registry workflows and `zreg --github api` add these. None of them has run on GitHub.

**Pull request check**

- The ruleset pins the `zaun-registry/validate` status to the GitHub Actions app as its
  source; the repository's default workflow permissions are read-only; "Allow GitHub Actions
  to create and approve pull requests" is off.
- The commit status posted from `pull_request_target` attaches to the pull request, and a
  run cancelled by job-level concurrency inside a reusable workflow leaves it pending (which
  fails closed).
- `actions/checkout` fetches a fork's `pull_request.head.sha` from the base repository.
- The workflow token with `contents: read`, `issues: read`, `pull-requests: read` and
  `statuses: write` can read `collaborators/{login}/permission`, issue events, reviews and
  changed files. A 403 there fails every pull request.
- What `role_name` returns for custom roles and for organisation base permissions, and that
  each registry organisation's base repository permission is none or read.
- `pull_request.updated_at` in an `opened`, `synchronize` or `reopened` payload is at or
  after the push or reopen.
- A review's `commit_id` is the commit it approved, so a gating label counts only with an
  approval of the current head.
- Outputs of a failed `validate` job reach the `review` job, and `pull-requests: write` alone
  allows issue comments and labels on a pull request.
- Re-running an old `pull_request_target` run reads the current labels and reviews.
- A pull request whose base changes to `main` triggers the `edited` event.

**Publishing**

- A reusable workflow's job with `environment: publish` (or `zbot-release`) reads that
  Environment's secret when the caller passes none, and the Environment is restricted to
  `main`.
- The `github-pages` environment allows deployments only from `main`.
- `github.event.repository.default_branch` is set inside the reusable workflow on `push`,
  `schedule` and `workflow_dispatch` runs. The publish workflow refuses to run when it is
  empty, so a missing value would stop the weekly re-sign.
- Draft, upload through `upload_url`, re-download with the token, then `PATCH draft=false`
  publishes a release; asset downloads from drafts work with the token.
- A published release exposes `immutable: true` when immutable releases are on. The publish
  workflow refuses to continue otherwise, so a different field name would stop publishing
  until it is fixed.
- `.../releases/download/<app_id>%40<version>/<asset>` resolves for a tag that contains `@`.
- `gh release create <tag> <files>` creates a draft, uploads, then publishes.
- `PUT .../actions/workflows/<file>/enable` resets the 60-day schedule timer, and
  `github.workflow_ref` names the caller's file.
- Job-level concurrency on the sign and deploy jobs of a reusable workflow keeps two
  signers apart.
- Uploading the unsigned site as an artifact in the build job and downloading it in the
  sign job keeps every file byte for byte.
- `zreg build --first-build` refuses unless `catalog_url` answers 404: GitHub Pages answers
  404 for a site or file that does not exist yet.

**Tag rulesets**

- `zreg-v*` in zaun-registry, `*@*` in each registry (who may create, move or delete the
  re-host tags, and whether GitHub Actions can be the only actor), and `v*` in bot
  repositories (the `zbot-release` Environment only matches the tag pattern).

**Builds and releases**

- `actions/attest-build-provenance` on the component and the package, and
  `gh attestation verify` on them (`build-bot.yml`).
- musl builds on `ubuntu-24.04-arm` and the x86_64-apple-darwin build on `macos-15`.
- The release job refuses a `[patch]` table and a tag that is not on `main`; this needs the
  full history from `actions/checkout` with `fetch-depth: 0`.
- `--locked` builds and `cargo deny` on CI, once zaun-community's `registry` branch is
  pushed and `Cargo.lock` is re-resolved against GitHub. Until then CI checks out that
  branch unpinned, for CI only; releases refuse to build that way.
- Dependabot accepts `cooldown` and updates SHA-pinned reusable-workflow refs that carry a
  tag comment (zaun-registry itself; bot registries have no Dependabot file).

**GitHub API client (`zreg --github api`)**

- The request code and the retry loop (network errors, 403, 429 and 5xx) against the real
  API. Paging, `Link` parsing and answer parsing are tested on saved answers only.

**Marketplace deploy (`deploy-site.yml`)**

- `cargo build --locked` of zreg on the runner, once zaun-community's `registry` branch is
  pushed and `Cargo.lock` is re-resolved.
- The first deploy with `first-deploy`, and later runs reading the live deploy state
  (`deploy-state/seen.json` and `state.json`) back from Pages.
- Whether re-enabling the workflow through the API resets the 60-day schedule timer, and
  that the daily schedule is never dropped by concurrency or skipped under load.
- That a failed expiry watch run reaches someone.
- Whether the `site` job's outputs reach the `watch` job when a later `site` step fails.
- The full run time, and the Pages deployment staying under 10 minutes at a few thousand
  bots.
- Pages caching between the change check and zreg's own catalog fetch (see
  [hosting and costs](hosting-and-costs.md#checked-only-once-the-repositories-are-live)).
- The dispatch token's permissions, Pages set to deploy from Actions, and the `github-pages`
  Environment restricted to `main`.
