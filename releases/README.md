# Tag-driven releases

Pushing `grammar-v<VERSION>` runs **Release grammar**. CI verifies and packages
the crates and prepares the matching native face bundle **before publishing**.
It publishes the crates and code release first, then creates and publishes the
corresponding face tag and GitHub release in the same workflow. This does not
rely on a second workflow being triggered by `GITHUB_TOKEN`'s tag creation.
When a locally published companion tag triggers **Release native faces**, the
workflow recognizes the default snapshot and exact code tag and skips the
standalone export.

`releases/oracle-source.json` pins the default original Scryfall source URL,
SHA-256, encoding, snapshot identity, export revision and allowed population.
Update this pin deliberately when adopting a new source snapshot. Code releases
reuse it; they never silently download whichever bulk snapshot is newest.
The default population uses the reviewed Oracle ID exclusions from the
coverage audit and requires a unique parse for every included face.
Each bundle includes the full original source bytes so downstream validation
can reproduce selection after the provider URL expires. See
[the Oracle scope policy](../docs/releases.md#oracle-scope-derived-from-mtgish).

For a data-only release, commit `releases/faces/<TAG>.json`, then push that exact
tag. It has the same fields as the default source specification, plus
`"grammar_tag": "grammar-v0.1.0"`. The checked-in 0.1.0 face specification is a
complete example. The tag must be
`faces-oracle-<snapshot_id>-s<schema>-g<grammar-version>-r<revision>`.
Change the snapshot ID for source changes; increment the revision for exporter
changes. Grammar changes require a new grammar crate version.

The coordinated release uses one build of the code tag for both bundles. It
prepares the face export alongside crate packaging while regular checks run in
a separate job. The independent data workflow builds the exact grammar tag in
a temporary worktree, so a packaging fix can export an older released grammar
with its original parser. The manifest
records both producer and exporter commits and all input hashes. Missing pins,
checksum mismatches, absent requested IDs and incomplete outcome coverage fail.

Both workflows support preparation without publishing. To backfill an existing
code release, dispatch **Release native faces** on main with
`grammar_tag=grammar-v0.1.0`, leave `tag` empty, and choose whether to publish.
For an explicit data specification, supply `tag` and leave `grammar_tag` empty.
Never move published tags or overwrite published assets.

Initial crate registration is done locally. CI uses the update-only repository
secret `CRATES_IO_PUBLISH_TOKEN`, or short-lived OIDC when no token is configured
and all three crates have Trusted Publishing set up for `release-grammar.yml`
and environment `crates-io`. Faces are GitHub assets, never Cargo packages. See
[the complete runbook](../docs/releases.md).
