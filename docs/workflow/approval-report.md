# Approval report template

The Integrator's report to the owner before anything is pushed. Lead with what the owner must do or decide. Use tables, and skip the story of how the work went.

```markdown
## <Increment name>: ready for approval

<One or two sentences: what was built, check results (format, lint, number of tests passing), nothing pushed yet.>

### What's new and how to try it
- <feature, and the command or clicks to see it>

### Review changes
| Change | Role | Decision | Reason |
|---|---|---|---|
| <finding and fix> | Security / Performance | Accepted / Rejected | <why> |

### Regression check (Risky tier)
<Verdict and deviations, or "not run (Normal tier)".>

### Questions for you
1. <question, with the recommended answer first>

### To check on your machine
- <what only the owner can verify: hardware, accounts, looks>

<Next step: "Reply 'approved' to push to <dev branch>, or tell me what to change.">
```
