# Project instructions template: small projects

A starting set of instructions for AI coding agents, to copy into every new project.

`AGENTS.md` is the **source of truth**. The other tool files only point to it, so every agent reads the same rules.

## Layout

```
.gitignore                        secrets, AI tools' local files, Rust and Python build output and caches
AGENTS.md                         source of truth: project skeleton, git, workflow, working rules, index of all files below
CLAUDE.md                         Claude Code: imports AGENTS.md
GEMINI.md                         Gemini CLI: imports AGENTS.md
.github/
  copilot-instructions.md         GitHub Copilot: points to AGENTS.md
  workflows/ci.yml                CI template (GitHub requires this location)
.claude/agents/                   Claude Code sub-agents (Claude requires this location): the roles, plus a read-only explorer on a smaller model
docs/
  workflow/
    agents/                       roles: implementer, reviewer (security + performance), regression-tester (Risky tier)
    brief-template.md             what every sub-agent brief contains
    approval-report.md            the report to the owner before pushing
  standards/
    coding.md                     dependencies (latest stable, pinning, upgrades), checks, tests, code, docs
    efficiency.md                 saving tokens and time
    ci.md                         CI rules for every language, and how to adapt the template
  languages/
    python/README.md              Python rules (uv, ruff, mypy, pytest, pip-audit)
    python/starter/               pyproject.toml tool sections
    rust/README.md                Rust rules (clippy, cargo-deny, error handling)
    rust/starter/                 rust-toolchain.toml, clippy.toml, deny.toml, Cargo.lints.toml
  history.md                      archive of finished status and old decisions
```

`AGENTS.md` is read automatically by Codex, Cursor, the Copilot coding agent, Zed, Jules and other tools that support the AGENTS.md convention. Files outside `docs/` sit where their tool requires them.

## Starting a new project

1. Copy everything in this folder, hidden folders included, into the new repository's root:
   ```bash
   cp -r /path/to/project-template/. /path/to/new-project/
   ```
2. Delete this `README.md` from the copy, or replace it with the project's own README.
3. Fill in `AGENTS.md`: replace every `<placeholder>`, set the integration branch name, and fill the Commands table. An agent can do this with you in the first session: ask it to "fill in AGENTS.md with me".
4. Delete the files for tools and languages you don't use (including the matching job in `.github/workflows/ci.yml` and the matching section of `.gitignore`).
5. Copy the starter config from `docs/languages/<language>/starter/` into place (`pyproject.toml` sections; `rust-toolchain.toml`, `clippy.toml` and `deny.toml` at the repository root, the lint table into `Cargo.toml`) and set the pinned versions to the latest stable releases. Delete the `docs/languages/` folders you don't use.
6. Commit.

## During the project

- Change rules only in `AGENTS.md` and `docs/`. The tool files never need editing.
- The agents add the owner's decisions to the "Owner decisions log" and update "Status and next steps" after each increment.
- When a rule proves useful in one project, copy it back into this template.
