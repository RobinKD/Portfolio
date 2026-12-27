# <Project name>

> **Source of truth for every AI coding agent on this repository** (Claude Code, Codex, Cursor, Copilot, Gemini, ...).
> The tool-specific files (`CLAUDE.md`, `GEMINI.md`, `.github/copilot-instructions.md`, `.claude/agents/`) only point here and to `docs/workflow/agents/`. Change rules here, not there.
>
> This file starts as a skeleton. Replace every `<placeholder>`, delete what doesn't apply, and keep it current as the project evolves.

<One paragraph: what the project is, who uses it, where it runs (OS, devices, services it talks to).>

## Instruction files

Read the file for a topic when the task touches it. Rules in this file always apply.

| Topic | File |
|---|---|
| Workflow roles | `docs/workflow/agents/implementer.md`, `reviewer.md`, `regression-tester.md` |
| Workflow templates | `docs/workflow/brief-template.md`, `approval-report.md` |
| Coding standards (dependencies, checks, tests, code, docs) | `docs/standards/coding.md` |
| Efficiency (tokens and time) | `docs/standards/efficiency.md` |
| Continuous integration | `docs/standards/ci.md`, template `.github/workflows/ci.yml` |
| Python | `docs/languages/python/README.md`, starter config `docs/languages/python/starter/` |
| Rust | `docs/languages/rust/README.md`, starter config `docs/languages/rust/starter/` |
| Archived status and decisions | `docs/history.md` |

## Agreed decisions

| Topic | Decision |
|---|---|
| Language | <e.g. Rust (see docs/languages/rust/README.md), Python (see docs/languages/python/README.md)> |
| Main frameworks / libraries | <name and pinned version> |
| Storage | <e.g. SQLite, Postgres, files> |
| External services | <APIs, accounts, ports> |
| Target platforms | <...> |
| First milestone | <...> |

## Owner decisions log

Decisions taken during the work. They are binding like the table above. Add a row whenever the owner decides something, including answers to questions an agent asked.

| Topic | Decision |
|---|---|
| <topic> | <decision> |

## Status and next steps

- **Current milestone / increment:** <...>
- **Done:** <...>
- **Next:** <...>
- **To verify on the owner's machine:** <things agents can't test: hardware, external accounts, GUI look and feel>
- **Open follow-ups:** <small items to carry into a named later increment>

## Milestones

### M1: <name>
- <feature>

### M2: <name>
- <feature>

## Layout

```
<repository tree with one line per top-level folder or module, and what lives there>
```

## Commands

| Task | Command |
|---|---|
| Format | `<e.g. cargo fmt --all>` |
| Lint | `<e.g. cargo clippy --workspace --all-targets -- -D warnings>` |
| Test | `<e.g. cargo test --workspace>` |
| Run | `<...>` |
| Run without external services | `<e.g. --mock flag>` |
| Benchmarks | `<...>` |

## Git workflow

- **Never commit or push to `main`.** The owner merges into `main`, manually or through pull requests.
- All approved work goes to the integration branch **`<dev branch, e.g. agent/dev>`**. If a session starts on another branch, base the work on `origin/<dev branch>` (create it from `main` if it doesn't exist yet).
- Temporary work branches and worktrees stay local and are never pushed. Remove them when finished.
- Push only work the owner has explicitly approved, and only to the integration branch. Approval for one task doesn't carry over to the next.
- Open a pull request only when the owner asks for one.
- Never force-push, rewrite history on a shared branch, or skip hooks.
- Never commit secrets: `.env` files, credentials, tokens, local tool settings. Check `.gitignore` before committing, never force-add an ignored file (`git add -f`), and add new build output, caches or local data to `.gitignore` when a change creates them.
- Small, self-contained commits. Message: imperative summary line, a blank line, then what changed and why.

## Agent workflow (for every task that changes code)

The main session is the **Integrator**. It is the only agent that talks to the owner, because sub-agents can't ask the owner questions. Role instructions are in `docs/workflow/agents/`.

| Role | Instructions | Job |
|---|---|---|
| Implementer | `docs/workflow/agents/implementer.md` | Implements the task as well as possible, with tests |
| Reviewer | `docs/workflow/agents/reviewer.md` | Reviews the change for security and performance, and patches what it finds |
| Regression tester (Risky tier only) | `docs/workflow/agents/regression-tester.md` | Checks that no functionality disappeared and no behaviour changed unintentionally |
| Integrator | this file | Scopes the work, checks the results, asks the owner questions, gets approval |

Helper: read-only searches across many files may go to the **Explorer** (`.claude/agents/explorer.md`, smaller model).

**Tiers.** At step 1 the Integrator picks the tier, states it with a one-line reason, and the owner can override it. When unsure, pick the higher tier.

| Tier | Typical tasks | Roles |
|---|---|---|
| Trivial | Typos, comments, docs, formatting, config values | Integrator only: make the change, run the checks, report |
| Normal | Most features and fixes | Implementer, then Reviewer |
| Risky | Data formats or migrations, security-sensitive code, concurrency, changes across most of the code | Implementer, Reviewer, then Regression tester |

Every tier stops for the owner's approval before pushing. If the project outgrows this (several large features in flight, parallel reviewers needed), switch to the large-project template.

Steps:

1. **Scope.** Restate the task and pick the tier. Keep one increment under about 1,500 changed lines; split larger work. Ask the owner about everything ambiguous in one batch, with your recommendation first, and record the answers in the owner decisions log.
2. **Implement.** Write the brief from `docs/workflow/brief-template.md`: it is all the Implementer knows. The Implementer first pins the "must stay unchanged" behaviour with tests, then implements, and returns an acceptance checklist mapping every requirement to its code and test.
3. **Review.** Give the Reviewer the brief and the diff, not the Implementer's report, so its judgement stays independent. It returns one commit per fix, with the reason (and numbers for performance).
4. **Integrate.** Check every patch yourself and spot-check claims. Correctness wins over security, and security wins over speed. Run format, lint and the full test suite on the result.
5. **Regression check (Risky tier).** Run the Regression tester with the baseline (`origin/<dev branch>`), the candidate and the intended behaviour changes. Fix any regression and repeat.
6. **Approval.** Report to the owner using `docs/workflow/approval-report.md`, then wait for explicit approval or requested changes. Don't push unapproved work.
7. **Push and learn.** After approval, commit to the integration branch, push, and update "Status and next steps". If a type of finding came up that a role should have caught, add a one-line rule to that role's "Lessons learned". Offer to open a pull request to `main`.

**Every sub-agent report** ends with "Blocking questions": the questions it would have asked the owner, the choice it made, and how to reverse it.

**Tools without sub-agents:** run the roles yourself as separate passes, in order, each starting from its instruction file, and still stop for approval at step 6.

## Working rules

- **Decisions:** work milestone by milestone, in small, reviewable increments. Check with the owner before changing anything in "Agreed decisions" or the owner decisions log.
- **Questions:** when a choice is genuinely the owner's, ask it with your recommendation first and the trade-offs. For anything with a sensible default, pick it and mention it.
- **Definition of done:** format, lint (warnings as errors) and the full test suite pass. Run them yourself before calling anything done. Never claim something works without having run it; report failures as they are, with the output.
- **Dependencies:** pin versions. Check current APIs in the official docs instead of relying on memory, since libraries change often. Prefer maintained crates or packages; flag unmaintained ones.
- **What agents can't run** (hardware, external accounts, GUI look and feel): test the logic with unit tests, fakes or mocks, run the app in a headless or mock mode where possible, and give the owner a checklist to verify on their machine.
- **Destructive actions** (deleting data, overwriting files, dropping caches or schemas, migrations that old versions can't read): ask first, and tell the owner what to back up.
- **Privacy and secrets:** no secrets in code, logs or commits. Mask account ids and tokens in logs. Never send the owner's personal details to an external service without asking.
- **Usage limits:** pause when the 5-hour usage limit is close to <80>% or the weekly limit close to <95>%. Check it before launching agents and between workflow steps. When pausing, stop running agents, tell the owner, and schedule a resume just after the reset if your tool allows it.
- **Disk space:** each worktree builds its own artifacts. Delete build output of finished worktrees and remove the worktrees.
- **Keep this file current:** record every owner decision in the log, and update "Status and next steps" after each increment.

## Efficiency (token use)

Full rules: `docs/standards/efficiency.md`. The essentials:
- **Read less:** search before reading; read only the relevant lines; never re-read a file you just edited; filter command output to what matters (test summary and failures, last lines of a build).
- **Run less:** while iterating, run only the affected tests; run the full checks once at the end of each role.
- **Delegate carefully:** use a sub-agent only for parallel work or wide reading. Brief it with file paths instead of pasted content, say what is already ruled out, and ask for a short report (tables, no file dumps). Read-only search may use a smaller, faster model; all other roles use the main model.
- **Avoid rework:** ask all questions in one batch at the start. After 2 failed attempts at the same fix, stop, rethink, and ask if needed.
- **Keep this file lean:** under about 200 lines, because it is loaded into every session. Move details to `docs/` and archive finished decisions and old status to `docs/history.md`.

## Coding standards

Full rules: `docs/standards/coding.md`, language rules in `docs/languages/` (Python, Rust), CI rules in `docs/standards/ci.md`. The essentials:
- **New dependencies:** latest stable release (never a pre-release), checked on the registry, not from memory. It must be maintained (a release in roughly the last 12 months), free of known advisories, and under a compatible license. Prefer the standard library or an existing dependency first.
- **Pinning:** pin versions and commit the lockfile. Pin the toolchain to the latest stable release (`rust-toolchain.toml`, `.nvmrc`, `.python-version`, ...).
- **Upgrades:** versions stay pinned during feature work. Once per milestone, a dedicated upgrade task moves dependencies and toolchain to the latest stable versions, runs the audit tool, and goes through the normal workflow.
- **Checks:** strictest reasonable lint and type-check settings, warnings as errors. Bug fixes start with a failing test. Tests are deterministic.
- **CI:** `.github/workflows/ci.yml` runs the same commands as the Commands table on every push, pull request and weekly. Never weaken CI to get green.
- **Code:** small functions with clear names; comments explain why, not what; no dead or commented-out code; explicit error handling; configuration instead of hardcoded values; docs updated with the code.
