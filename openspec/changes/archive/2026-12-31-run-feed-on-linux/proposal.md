## Why

The last job of a release, `feed`, tells installed copies about the new version. It asks for a Mac, and GitHub often has none free. Of the six release runs before 12/31/2026, two built and published their release and then lost this job, and a third never got a Mac for the build. Re-running it on 12/31/2026 failed the same way. Until a later run gets through, installed copies aren't offered the release.

Nothing in the job needs a Mac. It reads the published releases, signs two small files and uploads them.

## What Changes

- The `feed` job runs on `ubuntu-24.04`, the fixed version `pr.yml` uses.
- `Install minisign` takes the Linux build of the same release, 2.0.1, pinned by its own SHA-256 and checked before it is unpacked or run, as before.
- `feed.sh`, the signing key, the public keys and the feed's files stay as they are.

The `release` job stays on a Mac, because it builds and signs the Mac app. A run that gets no Mac for it still publishes nothing.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `release-delivery`: Signed Update Feed.

## Impact

- **Workflow:** `.github/workflows/release.yml`, the `feed` job.
- **Tests:** `scripts/release/test.sh`, the two tests of that job.
- **Docs:** `docs/operations.md`, `docs/development.md`, `docs/architecture/flows.md`, `docs/architecture/bindings/platform/macos.md`; `docs/roadmap.md` at archive.
- No change to the service, CLI, plugin, UI or schema.

The owner chose this on 12/31/2026 over leaving the job on a Mac.
