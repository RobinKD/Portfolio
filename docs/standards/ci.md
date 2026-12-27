# Continuous integration

CI runs the same checks the agents run locally (the "Commands" table in `AGENTS.md`), so "done" means the same thing on every machine. The template is `.github/workflows/ci.yml` (GitHub Actions, Linux), with one job per language.

## Rules (all languages)
- **When:** on every push and pull request, weekly on a schedule (new advisories and toolchain drift show up even when nobody pushes), and on demand.
- **What, in this order:** install from the lockfile → format check → lint (warnings as errors) → type check (if the language has one) → tests → dependency audit. Fail fast: a failing format check doesn't need a test run.
- **Locked installs:** CI never resolves new versions. It installs exactly what the lockfile says (`uv sync --locked`, `cargo … --locked`, `npm ci`), and fails if the lockfile is out of date.
- **Same commands as local:** if a CI step differs from the `AGENTS.md` command, fix one of them. No CI-only flags that hide problems.
- **Never weaken CI to get green:** no skipping, disabling or quarantining tests, no lowering lint levels, no `continue-on-error`. Fix the cause, or ask the owner.
- **Security:**
  - least privilege: `permissions: contents: read` unless a job needs more;
  - `persist-credentials: false` on checkout;
  - third-party actions pinned to a full commit SHA, with the version in a comment;
  - secrets only through the CI's secret store, never in the workflow or logs;
  - workflows triggered by pull requests from forks get no secrets.
- **Speed:** cache dependencies and build output (the template does this for uv and cargo), cancel superseded runs on the same branch, and set a timeout on every job.
- **Platforms:** Linux by default. Add macOS or Windows to a matrix only when the project ships there, ideally just for the test step.
- **Upgrades:** the milestone upgrade task (see `docs/standards/coding.md`) also updates the pinned action versions and the toolchains used in CI.
- **Agents and CI:** an agent may read CI results and fix failures in its own branch's code. It never edits the workflow to make a failure go away without the owner's approval.

## Adapting the template to a language

Each language job keeps the same steps; only the commands change.

| Step | Python | Rust | Other languages (examples) |
|---|---|---|---|
| Set up | `astral-sh/setup-uv` | `rustup` + `rust-toolchain.toml` | `actions/setup-node` + `.nvmrc`; `actions/setup-go` + `go.mod` |
| Cache | setup-uv `enable-cache` | `Swatinem/rust-cache` | setup-node `cache: npm`; setup-go built-in |
| Install | `uv sync --locked` | (cargo fetches with `--locked`) | `npm ci`; `go mod download` |
| Format | `ruff format --check .` | `cargo fmt --all --check` | `prettier --check .`; `gofmt -l .` (fail if output) |
| Lint | `ruff check .` | `cargo clippy … -- -D warnings` | `eslint --max-warnings 0 .`; `golangci-lint run` |
| Type check | `mypy src tests` | (compiler) | `tsc --noEmit`; (compiler) |
| Tests | `pytest -q` | `cargo test --workspace --locked` | `npm test`; `go test ./...` |
| Audit | `pip-audit` on `uv export` | `cargo deny check` | `npm audit --audit-level=high`; `govulncheck ./...` |

For a new language: add a `docs/languages/<language>/` folder (rules in `README.md`, starter config in `starter/`), add a job with these steps, and put the same commands in the `AGENTS.md` Commands table.
