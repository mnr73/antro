# Contributing

Issues and pull requests are welcome. Read [AGENTS.md](AGENTS.md) first: its hard rules (never
bypass an agent's permissions, never touch its credentials, the UI only consumes `AntroEvent`)
are not negotiable.

## Before a pull request

```sh
pnpm typecheck && pnpm lint && pnpm test && pnpm build
cd src-tauri
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo clippy --no-default-features --features server --bin antrod -- -D warnings
cargo test
```

Tests run against recorded fixtures and stand-in agents, so they need no account. Tests marked
`ignored` talk to a real CLI and use your quota.

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org). Record a
changed decision as an ADR in `docs/adr/`.

## Releasing

See [the releasing page](https://mnr73.github.io/antro/reference/releasing).
