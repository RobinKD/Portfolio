# Efficiency: saving tokens and time

These rules extend the "Efficiency" section of `AGENTS.md`. They apply to the Integrator and to every role.

## Context
- `AGENTS.md` is loaded into every session, so every line costs tokens on every task. Keep it under about 200 lines.
- Archive rather than accumulate: when a milestone is done, move its finished status items and decisions that no longer guide daily work to `docs/history.md`. Keep binding decisions in `AGENTS.md`.
- Put detail that only some tasks need (setup steps, checklists, protocol notes) in `docs/` and link to it.

## Reading
- Search (grep, glob, symbol search) before opening files. Read the matching line ranges, not whole files.
- Don't re-read a file you just edited to check the edit; the edit tool reports failures.
- Don't re-derive facts already established in the session or recorded in `AGENTS.md`.
- Filter output before it enters the context:
  - tests: summary line plus failures only;
  - builds: errors and the last lines;
  - logs: grep for the relevant entries;
  - prefer quiet flags (`-q`, `--quiet`, `--message-format short`).

## Running
- While iterating, run the tests of the module you changed. Run format, lint and the full suite once, at the end of each role.
- Build once, and reuse build output where the tooling allows (shared caches, incremental builds).
- **Worktrees:** delete a worktree's build output and the worktree when the agent is done.
- Run independent commands and tool calls in parallel, in one step.

## Sub-agents
- Spawn one only for independent parallel work, or for reading across many files where only the conclusion matters. Do a handful of lookups yourself.
- The brief is all the sub-agent knows:
  - give the goal and the files to read (paths, not pasted content);
  - say what is already decided or ruled out, and the expected report format.
- Ask for compact reports: tables, commit hashes, numbers, no file dumps, no restating the brief.
- Continue an existing agent for follow-ups instead of starting a fresh one with a new brief.
- **Models:** read-only search and exploration may use a smaller, faster model. The Implementer, the reviewers and the Regression tester use the main model; their mistakes are expensive.
- Don't have the Integrator redo a sub-agent's work. Check its results by spot-checking and running the checks.

## Budgets
- Every brief carries an effort budget. An agent that reaches it stops and reports what is done, what is left, and why, instead of continuing open-ended.
- Check usage limits before launching agents (see "Usage limits" in `AGENTS.md`).

## Avoiding rework
- Keep increments under about 1,500 changed lines; split larger work.
- Scope first: ask all open questions in one batch, with your recommendation first, before work starts.
- Pick the workflow tier deliberately (see `AGENTS.md`); the full workflow is for large or risky tasks.
- After 2 failed attempts at the same fix, stop, write down what you know, form a new hypothesis, and ask if needed.
- Fix root causes, not symptoms. A workaround that will need undoing later costs twice.

## Reporting to the owner
- Lead with the outcome and what the owner must do or decide.
- Use tables for lists of findings. Skip the narrative of how you got there.
