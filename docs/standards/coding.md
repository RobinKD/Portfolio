# Coding standards

These rules extend the "Coding standards" section of `AGENTS.md`. Language-specific rules are in `docs/languages/<language>/README.md` (Python, Rust, TypeScript), with starter config in each language's `starter/` folder; add a folder there for each new language. CI rules are in `docs/standards/ci.md`.

## Dependencies
- **Before adding one,** check whether the standard library or an existing dependency already covers the need. Every dependency is code you maintain and audit.
- **Version:** the latest stable release, looked up on the registry (crates.io, npm, PyPI, ...) at the time of adding, never from memory. No pre-releases (alpha, beta, rc, `0.0.x` experiments) unless the owner approves.
- **Health check before adding:**
  - maintained: a release in roughly the last 12 months, issues answered;
  - no open security advisories (run the ecosystem's audit tool);
  - a license compatible with the project;
  - reasonable size and transitive dependencies;
  - widely used, or the owner agreed.
- **Pinning:** pin versions in the manifest and commit the lockfile so builds are reproducible.
- **Toolchain:** pin the compiler or runtime to the latest stable release (`rust-toolchain.toml`, `.nvmrc`, `.python-version`, `go.mod`'s `go` line, ...).
- **Upgrades:** versions stay pinned during feature work. Once per milestone, run a dedicated upgrade task through the normal workflow:
  1. Move dependencies and the toolchain to their latest stable versions.
  2. Read the changelogs for breaking changes.
  3. Run the audit tool and the full checks.
  4. Report what changed.

  Security advisories are the exception: fix them as soon as they are found.
- Record notable dependency choices (and rejected alternatives) in the owner decisions log.

## Checks
- Use the ecosystem's standard formatter, with default settings unless the project decides otherwise.
- Strictest reasonable lint and type-check settings, with warnings as errors (`clippy -D warnings`, TypeScript `strict`, `mypy --strict` or equivalent, ...).
- Run format, lint, tests and the audit tool before calling anything done. Set up CI to run the same commands when the project has CI.

## Tests
- Test all logic: computations against known reference values, parsing, state transitions, edge cases and error paths.
- A bug fix starts with a test that fails before the fix.
- Tests are deterministic: fixed seeds, fixed clocks, no dependence on the network or on test order.
- External services are replaced by fakes or mocks in tests. The app should also run against them (a mock mode) so it can be tried without the real service.
- Pin important approved behaviour with golden tests.

## Code
- Small functions and modules with one clear job. Names that say what things are.
- Comments explain why, not what. No dead code, no commented-out code, no stray debug output.
- Explicit error handling with useful messages. Never crash on data from the network, files, external services or the user.
- Configuration (hosts, ports, paths, limits) comes from settings or arguments, not hardcoded values. Defaults are safe (e.g. localhost only).
- Keep public APIs minimal. Changing a saved-file format or public API needs a migration path and the owner's agreement.
- No unsafe or unchecked constructs without a documented reason.
- Logging: meaningful levels, no secrets or personal data, account ids masked.

## Documentation
- Update the README (setup, run, test) and `AGENTS.md` (layout, commands, status) in the same change as the code.
- Every user-visible change that needs checking on the owner's machine goes into a checklist.
