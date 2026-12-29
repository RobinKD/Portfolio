# Plans: taking over the project

For the next session, on any account or tool. `AGENTS.md` stays the source of truth; this file adds what a session cannot see in the code. Update or delete it once M5 is done.

## Start here

1. Read `AGENTS.md`, then this file, then the brief of the increment in [`m5/`](m5/).
2. Fetch `agent/dev` and check that "Status and next steps" matches its last commits. M1 to M4 are complete.
3. Ask the owner the open questions of the increment (table below) in one batch, record the answers in the decisions log, and wait for a clear go. M5.1, M5.3 and M5.6 are implemented (see "Status and next steps" in `AGENTS.md`); the others are not started.
4. Follow the workflow: Implementer, Reviewer, then Regression tester if Risky. Ask before every push.

The owner writes French and wants answers in French, with « tu », in plain words.

## Order of M5

| Increment | Brief | Tier | Data format | Depends on |
|---|---|---|---|---|
| M5.1 Allocation and treemap | [m5.1](m5/m5.1-allocation.md) | Normal | Unchanged | – |
| M5.2 Best and worst assets, investment streaks | [m5.2](m5/m5.2-best-and-streaks.md) | Normal | Unchanged | M5.1 for the section *Analyse* |
| M5.3 Comparison with an index | [m5.3](m5/m5.3-benchmark.md) | Normal | Unchanged | – |
| M5.4 Tags, notes, filters | [m5.4](m5/m5.4-tags-notes-filters.md) | **Risky** | **Schema 8** | M5.1 for the allocation by tag |
| M5.5 Risk analysis (X-ray) | [m5.5](m5/m5.5-risk-analysis.md) | Normal | Unchanged | M5.1 |
| M5.6 FIRE simulator | [m5.6](m5/m5.6-fire.md) | Normal | Unchanged | – |
| M5.7 Market mood | [m5.7](m5/m5.7-market-mood.md) | Normal | Unchanged | Owner's choice of source |

M5.1, M5.3 and M5.6 touch different parts and can be implemented in parallel once M5.1 has created the section *Analyse*. M5.4 should be pushed alone or last in a batch: both devices then need the new version to synchronise.

## Questions to ask the owner

Each brief gives the reasons. The recommendation is what to do without another answer, after telling the owner.

| Increment | Question | Recommendation |
|---|---|---|
| M5.1 | Does the allocation start with the holdings only, or with the whole net worth? | Holdings, with a switch to the net worth |
| M5.2 | Investment streak: a month counts from which amount? | Any purchase; an optional monthly goal |
| M5.3 | Which index by default? | None until chosen; suggest an accumulating MSCI World ETF |
| M5.4 | Tags on what? | Assets, transactions and income |
| M5.5 | Which limits? | Those of the brief, all editable |
| M5.6 | Do goods such as a home count in the starting wealth? | Decided: yes, with the mortgage and the savings; a switch leaves the goods out |
| M5.7 | VIX from Yahoo only, or also a new service for cryptocurrencies? | Decided: VIX, Fear & Greed of CoinGecko, and a link to CNN's page; no new service |

## Rules shared by all briefs

- Work in a worktree under `.claude/worktrees/`, on a local branch `<role>/<increment>`. Small commits. Never push from a sub-agent.
- At most 1,500 changed lines per increment, tests included. If it will not fit, propose a split before going on.
- **Money:** every amount and percentage comes from `crates/core` as exact decimals. The interface only formats. Drawing sizes (bars, treemap) may use JavaScript numbers, like `Plot.svelte`.
- **Existing figures stay digit for digit the same**, for portfolios with and without short sales. An allocation or a comparison must agree to the cent with the overview on the same day.
- **One bad record hides only its own figure**, never a page. What is missing is named, and every total it belongs to says it is incomplete.
- **Short sales:** `Performance::market_value` of a short holding is its unrealised gain, possibly negative. Never put it in a share or a pie without thinking: see the briefs.
- **Choice of the account** (M2.11, `ui/src/lib/settings.svelte.ts`): every new view follows it, or says that it does not.
- **Interface:** French and English, both themes, 360 and 1100 px, 200 % text, keyboard, screen reader, targets of 44 px, dialogs through `FormDialog`, Android back button. The content security policy forbids inline styles: size things with SVG attributes or classes. Colours: `--series-1` to `--series-3` exist; validate any addition for colour blindness and contrast, and never rely on colour alone.
- **Privacy:** no new host and no new request unless the brief says so and the owner agreed. None in the demo, which gets fictitious examples of each new function.
- Not investment advice: describe, never recommend buying or selling. No Ghostfolio code (AGPL).
- README in French, updated in the same increment: what the user sees, what leaves the device, the progress table.
- Tests: cases computed by hand, a property test against an independent calculation wherever there are figures, interface tests. Try the real application with a temporary `XDG_DATA_HOME`, under xvfb if there is no screen, and look at the screenshots.

## Environment of a cloud session

A new container starts with a fresh clone: anything not pushed is lost.

| Need | How |
|---|---|
| Push access | The GitHub account linked to the session must be able to write to the repository |
| Network | Besides the package registries: `query1.finance.yahoo.com`, `api.coingecko.com` (prices), `dl.google.com` (Android SDK) |
| Nix | Not always installed. `nix flake check` takes long and about 12 GB of disk: once per batch, in the background. It also tests Portfolio Dev, built with `TAURI_CONFIG` |
| APK | SDK versions in the README, *Application Android*. Building needs no key; signing happens on GitHub only |
| Disk | A `target/` reaches 10 to 15 GB per worktree: delete it when a role ends, keep 6 GB free |
| `cargo deny` | Also with `CARGO_HOME` set to a new empty folder: a warm cache once hid a failure of the CI |
| Secrets | Never print the environment of the session. The signing key and its password belong to the owner alone |

## Publishing

A push to `agent/dev` runs `prerelease.yml`, which publishes `0.1.0-dev.<run number>`. Before it: all commands of `AGENTS.md`, `nix flake check`, one APK build, and the regression test if Risky. After it: wait for the jobs, fetch the release **by its tag** (GitHub does not always list the newest first), check `SHA256SUMS.txt`, start the AppImage, and check that the certificate of the APK is still `bf61677cb2ee2b33affe1a3ef918796239a4850b3e4e8439e795af0562cb9a9d` (SHA-256). Then tell the owner what to back up and what to try.

Schemas released so far: 1 to 7. Never change their files; pin schema 7 in `released_schemas_never_change` if it is not there yet.

## Waiting for the owner's feedback

- 0.1.0-dev.11: notifications on a real phone (delay, restart, tap), desktop notification on Linux, grouped changes.
- 0.1.0-dev.12: a short sale compared with the broker, figures of each account, following a real asset.
- The version after it (M4.5): on Linux, a notification while the window is minimised, and one check after a real sleep.
- The list "To verify on the owner's machine" in `AGENTS.md`.
