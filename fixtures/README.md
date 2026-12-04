# Fixtures

Test inputs for `cargo test`. Nothing here is a real bot or a real key.

The layout is planned; later phases fill it.

```
fixtures/
  keys/                     deterministic test keys (seeded, never used outside tests)
  valid/
    registry/               a small bot repo that passes `zreg validate`
    packages/               signed .zbot files built from zaun-bot's examples
    catalogs/               signed catalog.json + catalog.json.sig + history/
  adversarial/
    packages/               flipped byte, unsigned, wrong or revoked key, key change,
                            duplicate or lower version, unsupported world, invalid manifest,
                            unknown manifest member, malformed wasm, trailing bytes,
                            oversized container
    pr/                     base/ and head/ trees plus an event payload: unauthorised author,
                            two bots in one change, .github edit, stray top-level file,
                            deletion, official namespace on community, symlink to
                            /proc/self/environ, submodule, LFS pointer, case collision,
                            copied key id, login of another account, maintainer added without
                            consent, label applied by a non-maintainer, changed repository id,
                            transfer by a publisher, key signing its own PR
    media/                  SVG, polyglot image, oversized picture, decompression bomb
    listings/               javascript:, IP-literal and redirecting links, bidi and invisible
                            characters, confusable names, reserved words
    previews/               remote picture URLs, unknown component types, over-limit text,
                            clicks on missing buttons, nesting deeper than 32
    catalogs/               expired, rollback serial, equal serial with other bytes, future
                            issued_at or serial, lifetime over 45 days, wrong key claiming
                            Official, history hash mismatch, history differing from latest
```

Each adversarial case has a `case.toml` next to it:

```toml
expect = "E-UNSIGNED"   # the error code the check must report
why = "Registries refuse unsigned packages."
```

A test walks `adversarial/`, runs the matching check, and fails unless that exact code is
reported. A case without `case.toml` fails the test, so none is silently skipped.
