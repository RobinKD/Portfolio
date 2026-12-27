# Rust

Extends `docs/standards/coding.md`. Applies to every Rust project unless `AGENTS.md` says otherwise.

## Toolchain

| Job | Tool | Command |
|---|---|---|
| Toolchain | rustup + `rust-toolchain.toml` | pinned to the latest stable release |
| Format | rustfmt | `cargo fmt --all` (CI: `--check`) |
| Lint | clippy | `cargo clippy --workspace --all-targets -- -D warnings` |
| Tests | cargo test | `cargo test --workspace` |
| Advisories, licenses, duplicates | cargo-deny | `cargo deny check` |
| Benchmarks | criterion | `cargo bench` |

Starter files: `docs/languages/rust/starter/` (`rust-toolchain.toml`, `clippy.toml`, `deny.toml`, lint table for `Cargo.toml`). Install cargo-deny with `cargo install --locked cargo-deny`.

## Versions
- Edition 2024. `rust-toolchain.toml` pins the latest stable release (exact version, e.g. `1.xx.0`) with the `rustfmt` and `clippy` components; set `rust-version` in `Cargo.toml` to the same version.
- The milestone upgrade task moves the toolchain to the new stable release and fixes any new clippy findings.

## Dependencies
- Add with `cargo add <crate>`, which takes the latest stable version. Check it on crates.io and docs.rs first (health check in `docs/standards/coding.md`).
- Workspaces: declare every version once in `[workspace.dependencies]`; crates use `<crate>.workspace = true`.
- Disable default features you don't need (`default-features = false`) to keep build time and attack surface small.
- Commit `Cargo.lock` (applications and libraries alike). Upgrades: `cargo update` (and `cargo upgrade` from cargo-edit for major versions) in the milestone upgrade task.
- Before a push, also run `cargo deny check` with `CARGO_HOME` set to an empty folder: with a cached index, it misses a crate version withdrawn since, and GitHub then refuses to publish.
- `cargo deny check` must pass: no known advisories, only allowed licenses, no unknown registries or git sources. Duplicate crate versions are warnings to reduce, not errors. The project's own crates that aren't published get `publish = false`, so cargo-deny skips their license check; published crates need a `license` field.

## Lints
- The lint table in `docs/languages/rust/starter/Cargo.lints.toml` goes into the workspace `Cargo.toml` (`[workspace.lints]`), and every crate gets `[lints] workspace = true` (`cargo new` inside a workspace adds it automatically).
- Denied outside tests (`clippy.toml` allows them in tests): `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `dbg_macro`. `unsafe_code` is forbidden.
- If one of them is genuinely right in one spot (e.g. an invariant the type system can't express), use `#[expect(clippy::expect_used, reason = "...")]` on the smallest scope, never a crate-wide allow.

## Code
- Errors: `thiserror` enums in libraries, `anyhow` (with `.context(...)`) only in binaries. Return `Result`; never panic on data from the network, files, external services or the user.
- Arithmetic on external values: `checked_*`/`saturating_*` or a documented reason why overflow can't happen. Casts with `try_from`, not `as`, when values can be out of range.
- Prefer borrowing and slices over clones; `Arc` for shared data across threads; no `Rc<RefCell<…>>` webs.
- Make invalid states unrepresentable: enums over boolean flags, newtypes for ids and units.
- `#[must_use]` on functions whose result must not be ignored. `#[non_exhaustive]` on public enums/structs that may grow.
- Async: one runtime (Tokio unless decided otherwise); no blocking calls in async code (use `spawn_blocking`); timeouts on every network call.
- Logging with `tracing`, not `println!`, outside CLI output.
- Public items have doc comments; examples in docs compile (`cargo test` runs doctests).

## Tests
- Unit tests in a `#[cfg(test)] mod tests` next to the code; integration tests in `tests/`.
- Deterministic: fixed seeds, injected clocks, no network. Tokio tests use `#[tokio::test(start_paused = true)]` for time-dependent logic.
- `unwrap`/`expect`/`panic!` are fine in tests.
