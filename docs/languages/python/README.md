# Python

Extends `docs/standards/coding.md`. Applies to every Python project unless `AGENTS.md` says otherwise.

## Toolchain

| Job | Tool | Command |
|---|---|---|
| Python versions, virtualenv, dependencies, lockfile | [uv](https://docs.astral.sh/uv/) | `uv sync --locked` |
| Format | ruff | `uv run ruff format .` (CI: `--check`) |
| Lint | ruff | `uv run ruff check .` |
| Type check | mypy, strict mode | `uv run mypy src tests` |
| Tests | pytest | `uv run pytest -q` |
| Advisories | pip-audit | see "Audit" below |

- Don't use pip, venv, Poetry, black, isort or flake8 directly; uv and ruff replace them.
- Run everything through `uv run`, so the locked environment is used.
- Starter config: `docs/languages/python/starter/pyproject.toml`. Copy its `[tool.*]` sections into the project's `pyproject.toml`.

## Versions
- **Applications** pin the latest stable Python in `.python-version` (`uv python pin <version>`) and set `requires-python` to match.
- **Libraries** meant for others support every Python version still receiving security fixes (see python.org's release status page). CI tests each of them, and `requires-python` is the oldest one.
- The milestone upgrade task (see `docs/standards/coding.md`) moves applications to the new stable Python.

## Dependencies
- `uv add <package>` adds the latest stable release with a lower bound; `uv.lock` pins exact versions and hashes. Commit `uv.lock`.
- Development tools go in the dev group: `uv add --dev ruff mypy pytest`.
- Prefer packages that ship type hints (or have `types-*` stubs). Untyped imports need a narrow, commented mypy override, not a global `ignore_missing_imports`.
- Upgrades: `uv lock --upgrade` during the milestone upgrade task, then run all checks.

## Project layout
- `src/` layout: `src/<package>/`, tests in `tests/`. Create new projects with `uv init --package`.
- All configuration lives in `pyproject.toml`; no `setup.py`, `setup.cfg`, `requirements.txt` (except exported for audit), `tox.ini` or `.flake8`.
- Include a `py.typed` marker in libraries.

## Code
- Type hints on every function signature. `mypy --strict` passes with no unexplained `# type: ignore`; each ignore names the error code and the reason (`# type: ignore[attr-defined]  # stubs lag behind 2.x`).
- Data: `dataclasses` (or `pydantic` at untrusted boundaries such as JSON from the network, files or users). No bare dicts passed around as records.
- Paths with `pathlib`; time with timezone-aware `datetime` (`zoneinfo`), never naive datetimes for real times.
- Errors: raise specific exceptions (define project exception classes); never `except:` or `except Exception: pass`. Catch only what you can handle.
- `logging` (module-level `logger = logging.getLogger(__name__)`), not `print`, outside CLI output.
- No mutable default arguments, no `import *`, no global mutable state.
- Security (ruff's `S` rules): no `eval`/`exec`, no `pickle` or `yaml.load` on untrusted data (use `yaml.safe_load`), `subprocess` with argument lists and never `shell=True` on user input, parameterized SQL, timeouts on every network call.
- Async code: one event loop owner; no blocking calls inside async functions.

## Tests
- pytest with plain `assert`; fixtures instead of setup methods; `pytest.mark.parametrize` for tables of cases.
- Deterministic: fixed seeds, frozen time where it matters (e.g. pass a clock in), no network (mock at the boundary).
- `tmp_path` for files; never write into the repository from tests.

## Audit
```bash
uv export --frozen --format requirements-txt --no-emit-project -o requirements-audit.txt
uvx pip-audit --disable-pip --strict -r requirements-audit.txt
```
Don't commit `requirements-audit.txt` (add it to `.gitignore`).
