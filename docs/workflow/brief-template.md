# Brief template

The brief is everything a sub-agent knows. Fill every section; write "none" rather than deleting one. Point to files instead of pasting their content.

```markdown
# <Role>: <increment name>

Read AGENTS.md first; every decision there is binding. Then follow docs/workflow/agents/<role>.md.

## Goal
<One or two sentences: what the owner wants, and why.>

## Base
- Start from: <branch or commit>. Work in your own worktree; commit on local branch `<role>/<increment>`. Do not push.
- For the Reviewer and the Regression tester: the commit to review, and the baseline to compare with.

## In scope
- <requirement 1>
- <requirement 2>

## Out of scope
- <things not to touch, and later increments>

## Must stay unchanged
- <behaviour, formats, defaults, looks, requests that must stay exactly as they are>

## Binding decisions
- <owner decisions that apply, with their rows in AGENTS.md; anything new from scoping>

## Files to read
- <paths, and the docs or APIs to check (with versions)>

## Acceptance criteria
- <observable result 1, and how it is tested>
- Format, lint and the full test suite pass.

## Budget
- <rough effort limit, e.g. "about 1 hour" or "stop after 3 failed approaches">. If you reach it, stop and report what is done, what is left, and why.

## Report
- <role-specific report from the role file>
- Acceptance checklist (Implementer): each requirement, then where it is implemented, then the test that covers it.
- Blocking questions: what you would have asked the owner, the choice you made, how to reverse it.
```
