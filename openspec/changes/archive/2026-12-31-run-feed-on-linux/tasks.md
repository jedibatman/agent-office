Review tier: T3 (a release workflow, and the job that holds the update signing key).

## 1. Check the Linux Build of minisign

- [x] 1.1 Download `minisign-2.0.1-linux.tar.gz` and its `.minisig`, verify them against the publisher's release key, and confirm that the SHA-256 matches the one GitHub lists.
- [x] 1.2 In an Ubuntu 24.04 container (x86-64, no network), with a throwaway password-protected key made by the Mac build: run the signing and checking lines of `feed.sh`. The signature is prehashed and verifies there and on a Mac; a changed file and a wrong password are refused.

## 2. Move the Job

- [x] 2.1 `scripts/release/test.sh`: `workflow_feed_job_alone_holds_signing_secret` expects `ubuntu-24.04`; `workflow_feed_job_pins_minisign` expects the Linux archive, its x86-64 file, and the check before `tar` unpacks it.
- [x] 2.2 `.github/workflows/release.yml`: the `feed` job's runner, and the archive, SHA-256 and unpacking in `Install minisign`.
- [x] 2.3 Run that step's own text in the container, with stand-ins for `curl` and `shasum`: it installs minisign 2.0.1, and a wrong SHA-256 stops it before anything is unpacked.

## 3. Docs

- [x] 3.1 `docs/operations.md` (The pinned minisign, and re-running only the failed job), `docs/development.md` (Changing Mac code), `docs/architecture/flows.md`, `docs/architecture/bindings/platform/macos.md`.

## 4. Acceptance

- [x] 4.1 `sh scripts/release/test.sh`, `sh scripts/docs/check-links.sh` and `openspec validate --all --strict` pass.

The first release after the merge is the real test of the job on GitHub. If it fails before the upload, the published feed stays as it was. If the upload itself fails, a file can be missing until the job is re-run.
