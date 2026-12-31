# Repository Guidelines

## Project Structure & Module Organization
Core code lives in `src/`:
- `src/bin/sjmb.rs`: binary entrypoint, CLI parsing, reconnect loop, command registration.
- `src/ircbot.rs`: main bot runtime, config loading/reload, IRC message routing, URL handling, channel-mode tracking, and throttled op/message queues.
- `src/config.rs`: shared CLI options, default config paths, and tracing setup.
- `src/db_util.rs`: PostgreSQL URL logging and duplicate-check queries.
- `src/http_fetch.rs`: HTTP client with the public-address policy, redirect handling, and size and time limits.
- `src/html_title.rs`: bounded page title extraction.
- `src/irc_case.rs`: IRC `CASEMAPPING` comparison and per-channel map lookup with the `*` fallback.
- `src/util.rs`: reusable helpers (regex ACL/mutation wrappers, wildcard masks, IRC text cleanup, timestamp formatting).
- `src/lib.rs`: module exports and shared re-exports.

Configuration examples are in `config/` (`irc.toml`, `sjmb.json`). Build metadata is injected by `build.rs`. Helper scripts live at the repo root (`build-mips`, `install.sh`). User documentation is in `README.md` and release history in `CHANGELOG.md`. The crate uses Rust 2024 edition.

## Build, Test, and Development Commands
- `cargo build`: debug build for local development.
- `cargo build --release`: optimized release build.
- `cargo build --profile minsize`: size-optimized build profile.
- `cargo run --bin sjmb -- --help`: view CLI flags (`--bot-config`, `--irc-config`, log level flags).
- `cargo check`: fast compile checks before committing.
- `cargo clippy --all-targets --all-features`: lint pass.
- `cargo test`: run the committed unit tests and verify test targets still build.
- `cargo fmt`: format code (`rustfmt.toml` enforces `max_width = 120`).
- `cargo outdated --root-deps-only`: check whether direct dependency updates are available.

Optional cross-build: `./build-mips` (uses `cross` for `mipsel-unknown-linux-musl`).

## Coding Style & Naming Conventions
Use standard Rust style (4-space indentation, snake_case for functions/variables, PascalCase for types, SCREAMING_SNAKE_CASE for constants). Prefer explicit error propagation with `anyhow::Result` and `?`. Keep modules focused; place IRC-domain logic in `ircbot.rs`, CLI/logging in `config.rs`, DB access in `db_util.rs`, and HTTP access in `http_fetch.rs`.

Run `cargo fmt` before opening a PR. Use `cargo clippy` to catch correctness/style issues early.

## Testing Guidelines
There is currently no `tests/` directory. Unit tests live next to the code they cover, for example the channel-mode tracking and URL-template compatibility tests in `src/ircbot.rs` and the address policy tests in `src/http_fetch.rs`. For new logic, add focused unit tests near the module (`mod tests`) or integration tests under `tests/` when behavior crosses modules. Validate at minimum with:
- `cargo check`
- `cargo clippy --all-targets --all-features`
- `cargo test`

## Documentation & Changelog
Keep `README.md` in step with the code: features, commands, settings, CLI options, and limits. Update its table of contents when headings change.

Keep `CHANGELOG.md` up to date in the same commit as the change it describes:
- Add changes that users notice under `## Unreleased`: features, fixes, and changes to behavior, configuration, database, or build requirements. Leave out internal refactoring and tests.
- Write one bullet per change, starting with `Added:`, `Changed:`, `Fixed:`, `Removed:`, or `Security:`. Describe the effect on the user, and name any setting that must be added or changed.
- A release is a change of `version` in `Cargo.toml`. In that commit, move the entries from `Unreleased` to a new `### X.Y.Z - YYYY-MM-DD` at the top of its `## X.Y` section, and leave the `Unreleased` heading in place. For a new `X.Y`, add the section and its link in the table of contents.

## Commit & Pull Request Guidelines
Recent history favors short, imperative commit subjects (for example, `cargo update`, `Refactoring`). Follow that pattern:
- Keep subject lines concise and action-oriented.
- Group related changes in one commit.
- Explain non-obvious config/runtime impacts in the body.

PRs should include:
- What changed and why.
- Any config/schema/runtime implications (especially PostgreSQL or IRC behavior).
- Exact verification commands you ran.
