# Test keys

**TEST ONLY.** These keys are derived from public strings, so anyone can sign with them.
Never trust them outside this repository's tests.

The 64-byte secret key named `<name>` is

```
SHA3-256("zaun-registry/fixtures/<name>/mldsa") ‖ SHA3-256("zaun-registry/fixtures/<name>/ed25519")
```

(the ML-DSA-65 seed, then the Ed25519 secret key). `tests/support/zbot.rs` derives it with
`zbot::key("<name>")`. Only the public halves are committed:

- `<name>.pub`: the 1985-byte composite public key, base64url without padding;
- `<name>.id`: its key id (`PublisherId`).

Names: `publisher-a`, `publisher-b`.
