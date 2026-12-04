# Agent Office

A personal, local tool where coding agents put decisions in front of you as pages in your browser, and your answers flow back to the session that asked, even hours later.

Status: M1 (core service) done; its specs are in [openspec/specs/](openspec/specs/). See the [roadmap](docs/roadmap.md).

- Design: [docs/specs/2026-12-03-agent-office-design.md](docs/specs/2026-12-03-agent-office-design.md)
- Reference (how It works, in plain language): [docs/reference/](docs/reference/)
- Plans: OpenSpec changes in [openspec/changes/](openspec/changes/), mapped to milestones in [docs/roadmap.md](docs/roadmap.md)

## Build

Needs Rust, Node 24 and pnpm. The UI is built first, because the release binary embeds `web/dist`:

```sh
pnpm --dir web install --frozen-lockfile
pnpm --dir web build
cargo build --release
```

## Use

```sh
target/release/agent-office service install
agent-office open
```

`service install` copies the binary into Agent Office's home, links `agent-office` into `~/.local/bin`, and starts the service as a LaunchAgent; it is safe to repeat after a rebuild. `agent-office open` opens the page list in your default browser and pairs that browser with the service, which the first use needs; pass a page id to open that page instead. A paired browser stays paired for 30 days after its last use. If a browser shows Not Paired, run `agent-office open` again.
