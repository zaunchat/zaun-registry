//! Stable error codes. Each has a default hint that says what to do next.

/// Declares [`ErrorCode`] with its text and hint.
macro_rules! codes {
    ($($(#[$doc:meta])* $variant:ident = $text:literal, $hint:literal;)*) => {
        /// A stable, documented error code, like `E-NAMESPACE`.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum ErrorCode {
            $($(#[$doc])* $variant,)*
        }

        impl ErrorCode {
            /// Every code.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)*];

            /// The code as written in messages and docs.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)*
                }
            }

            /// What to do about it, when the message gives no better hint.
            #[must_use]
            pub const fn hint(self) -> &'static str {
                match self {
                    $(Self::$variant => $hint,)*
                }
            }
        }
    };
}

codes! {
    /// A file is not valid TOML or JSON, or does not match its format.
    Parse = "E-PARSE", "Fix the file so it matches its format: https://github.com/zaunchat/zaun-registry/tree/main/schemas";
    /// A text, list or file is over a limit.
    Limit = "E-LIMIT", "Shorten it; the limits table of the registry spec lists every limit.";
    /// The app id is not under one of the publisher's namespaces.
    Namespace = "E-NAMESPACE", "Use an app id under a namespace in your publisher file, or add and prove the namespace.";
    /// A namespace proof is missing or does not name the publisher's key.
    NamespaceProof = "E-NAMESPACE-PROOF", "Publish your key id at https://<domain>/.well-known/zaun-publisher.txt.";
    /// The namespace is already held by another publisher.
    NamespaceTaken = "E-NAMESPACE-TAKEN", "Choose another namespace, or ask the maintainers to settle a dispute.";
    /// The app id or namespace is reserved for the official registry.
    Reserved = "E-RESERVED", "chat.zaun and org.zaun belong to the official registry; choose your own namespace.";
    /// A name uses a word reserved for the Zaun project ("Zaun", "Official").
    ReservedWord = "E-RESERVED-WORD", "Leave \"Zaun\" and \"Official\" out of the name, or ask maintainers for an override.";
    /// The app id already exists in the official registry.
    OfficialConflict = "E-OFFICIAL-CONFLICT", "Choose an app id that the official registry does not use.";
    /// The pull request author may not change these files.
    Ownership = "E-OWNERSHIP", "Ask a maintainer listed in the publisher file to open the change.";
    /// The pull request changes more than one bot, or files outside it.
    PrShape = "E-PR-SHAPE", "Change exactly one bot directory (and its publisher file) per pull request.";
    /// The pull request changes or deletes a maintainer-only path.
    ProtectedPath = "E-PROTECTED-PATH", "Only registry maintainers change paths outside bots/ and publishers/, or delete anything.";
    /// A path in the change is a link, a submodule, an LFS pointer, not ASCII, or collides.
    Path = "E-PATH", "Commit plain files with lowercase ASCII names; no symlinks, submodules or LFS.";
    /// A gating label does not count: its actor is not a registry maintainer, is the author,
    /// has not approved the current commit, or could not be checked, or it predates the last push.
    LabelActor = "E-LABEL-ACTOR", "Ask another registry maintainer to approve the current commit, then apply the label again.";
    /// A maintainer row's login does not belong to its GitHub id, or was added without consent.
    Maintainer = "E-MAINTAINER", "Use each account's current login; the added person must approve the pull request.";
    /// A merged release row was edited or removed.
    AppendOnly = "E-APPEND-ONLY", "Never edit a merged release row; add a new release (only `yanked` may be set).";
    /// The version is not valid, or not the one in the package.
    Version = "E-VERSION", "Use SemVer without build metadata, equal to the package header's version.";
    /// The version is not higher than every earlier one of its channel, or repeats one.
    VersionOrder = "E-VERSION-ORDER", "Release a version higher than every earlier one.";
    /// `channel` is not the one the version implies.
    Channel = "E-CHANNEL", "Use `prerelease` for a version with a pre-release part, else `stable`.";
    /// The artifact URL is not allowed.
    ArtifactUrl = "E-ARTIFACT-URL", "Link a GitHub release asset of the listing's source repository.";
    /// A download was redirected to a host that is not allowed.
    Redirect = "E-REDIRECT", "Host the file where the registry policy allows.";
    /// A download failed.
    Fetch = "E-FETCH", "Check that the URL is public and the file exists, then retry.";
    /// The file's digest or size differs from the release row.
    Digest = "E-DIGEST", "Re-run `zbot submit` so the release row matches the uploaded file.";
    /// The package is malformed or its hashes do not match.
    Package = "E-PACKAGE", "Rebuild the package with `zbot release`.";
    /// The package is unsigned.
    Unsigned = "E-UNSIGNED", "Sign it with `zbot sign FILE` or build it with `zbot release`; registries refuse unsigned packages.";
    /// The package signature does not verify.
    Signature = "E-SIGNATURE", "Sign again with your registered key; the file may be damaged.";
    /// The signing key is not an active key of the publisher.
    KeyUnknown = "E-KEY-UNKNOWN", "Add the key id to your publisher file in an earlier, merged pull request.";
    /// The signing key is revoked.
    KeyRevoked = "E-KEY-REVOKED", "Sign with an active key; see the advisory that revoked this one.";
    /// The signing key differs from earlier releases.
    KeyChanged = "E-KEY-CHANGED", "Sign with the key of earlier releases, or ask maintainers for a key transition.";
    /// The key id is already a key of another publisher, or a registry key.
    KeyDuplicate = "E-KEY-DUPLICATE", "Generate a new key with `zbot keygen`; one key belongs to one publisher.";
    /// A key file or signing-key variable is malformed, fails its checksum, is the wrong
    /// kind, or is readable by others.
    KeyFile = "E-KEY-FILE", "Use the whole file `zbot keygen` or `zreg keygen` wrote, of the right kind, with mode 0600.";
    /// The source repository is not the one earlier releases came from.
    SourceRepo = "E-SOURCE-REPO", "Release from the same repository, or ask maintainers to confirm the move.";
    /// The world is not supported.
    World = "E-WORLD", "Build against a zaun:bot world that hosts support.";
    /// The manifest fails the host's validation.
    Manifest = "E-MANIFEST", "Run `zbot check` and fix what it reports.";
    /// The component is not valid WebAssembly.
    Wasm = "E-WASM", "Rebuild the component with `zbot build`.";
    /// A picture is not an accepted image.
    Media = "E-MEDIA", "Use a .webp or .png within the size limits (no SVG).";
    /// A link is not allowed.
    Link = "E-LINK", "Use an https:// link to a host name, with no port, user info or IP address.";
    /// A name looks like an existing one of another publisher.
    Confusable = "E-CONFUSABLE", "Choose a name that is easy to tell apart, or ask maintainers for an override.";
    /// A preview script is invalid.
    Preview = "E-PREVIEW", "Fix the preview so it matches https://github.com/zaunchat/zaun-registry/blob/main/schemas/preview.schema.json";
    /// The README is missing, too large, not UTF-8, or holds a bidirectional control.
    Readme = "E-README", "Add a README.md of plain UTF-8 text, at most 256 KiB, to the bot directory.";
    /// The licence is not a valid SPDX expression.
    License = "E-LICENSE", "Use an SPDX identifier or expression, like MIT or Apache-2.0.";
    /// The catalog signature does not verify against the pinned key.
    CatalogSignature = "E-CATALOG-SIGNATURE", "Check the pinned registry key; the catalog may have been tampered with.";
    /// The catalog serial is lower than one seen before, or equal with other bytes.
    CatalogSerial = "E-CATALOG-SERIAL", "Refuse it: this is an older catalog being replayed.";
    /// The catalog has expired.
    CatalogExpired = "E-CATALOG-EXPIRED", "Fetch a fresh catalog; the registry may have stopped re-signing.";
    /// The catalog's `issued_at` or `serial` is more than a day ahead of this clock.
    CatalogFuture = "E-CATALOG-FUTURE", "Check this computer's clock; otherwise the registry key may be misused.";
    /// The catalog's lifetime is empty or longer than 45 days.
    CatalogLifetime = "E-CATALOG-LIFETIME", "Refuse it; a registry never signs a catalog for longer than 45 days.";
    /// The catalog's `spec` is not one this client supports.
    CatalogSpec = "E-CATALOG-SPEC", "Update this client to read the newer catalog format.";
    /// The catalog is signed but inconsistent: duplicates, order or mismatched releases.
    CatalogInvalid = "E-CATALOG-INVALID", "Refuse it and report it to the registry's maintainers.";
    /// The catalog's registry id is not the pinned key's.
    CatalogRegistry = "E-CATALOG-REGISTRY", "Check which registry this catalog came from.";
    /// A history file does not match the hash in the catalog.
    HistoryHash = "E-HISTORY-HASH", "Fetch the history again from the same place as the catalog.";
    /// The release is yanked and was not named and confirmed.
    Yanked = "E-YANKED", "Install another version, or name this one and confirm.";
}
