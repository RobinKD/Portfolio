# Portfolio

> **Source of truth for every AI coding agent on this repository** (Claude Code, Codex, Cursor, Copilot, Gemini, ...).
> The tool-specific files (`CLAUDE.md`, `GEMINI.md`, `.github/copilot-instructions.md`, `.claude/agents/`) only point here and to `docs/workflow/agents/`. Change rules here, not there.
>
> Keep this file current as the project evolves.

A personal, serverless portfolio tracker inspired by Ghostfolio (features only: its code is AGPL, never copy it). It runs on Linux and Android, stores everything locally, and syncs between the owner's devices over the same wifi network. The repository is public: test data is always fictitious.

## Instruction files

Read the file for a topic when the task touches it. Rules in this file always apply.

| Topic | File |
|---|---|
| Workflow roles | `docs/workflow/agents/implementer.md`, `reviewer.md`, `regression-tester.md` |
| Workflow templates | `docs/workflow/brief-template.md`, `approval-report.md` |
| Coding standards (dependencies, checks, tests, code, docs) | `docs/standards/coding.md` |
| Efficiency (tokens and time) | `docs/standards/efficiency.md` |
| Continuous integration | `docs/standards/ci.md`, template `.github/workflows/ci.yml` |
| Rust | `docs/languages/rust/README.md`, starter config `docs/languages/rust/starter/` |
| TypeScript and Svelte | `docs/languages/typescript/README.md` |
| Taking over the project, plan and briefs of M5 | `docs/plans/README.md` |
| Archived status and decisions | `docs/history.md` |

## Agreed decisions

| Topic | Decision |
|---|---|
| Language | Rust for all logic (`docs/languages/rust/README.md`), TypeScript for the interface, a little Kotlin for Android background work |
| Main frameworks / libraries | Tauri 2; exact versions are pinned in `Cargo.toml` |
| Storage | Local SQLite file on each device, no server |
| External services | Yahoo Finance and CoinGecko for prices (M2); no other service |
| Target platforms | Linux (including installation through `flake.nix`) and Android |
| First milestone | M1 |

## Owner decisions log

| Topic | Decision |
|---|---|
| Base features | Several accounts and assets, purchases with their own price and date, performance, wifi sync, configurable alerts |
| Extra features | Automatic prices, multi-currency, dividends and interest, splits, CSV/JSON import and export, cash balances, manual assets and debts, tags/notes/filters, evolution charts, allocation, benchmark, best/worst assets and streaks, treemap, X-ray, watchlist, market mood, dark theme, French and English |
| Left out | Public sharing, multi-user, public API, AI features, and every other Ghostfolio feature not listed above |
| FIRE simulator | Included, in M5 |
| MPL-2.0 dependencies | Accepted, because Tauri needs them |
| Builds | GitHub Actions build an APK and a Linux AppImage, and publish them as a pre-release on every push to `agent/dev`; the README warns that pre-releases are used at your own risk |
| Data between release and pre-release | The owner can import, export or sync the local database between the two. Plan: both install side by side with separate data, exchange a full backup file, and later sync like two devices |
| Currencies | Euro and US dollar |
| Return calculation | Net gain divided by the average invested capital over the days with an open position; weighted average cost (default chosen by the agent and announced to the owner) |
| Return since the purchase | Shown next to the unrealised gain whatever the period; the return of the period is named after its period. Both stay in the displayed currency, and a holding tells the effect of the exchange rate apart; in M2.8 |
| Days without a recent price | When the last known price is more than a week old, the charts of one asset or holding leave a gap; those of the portfolio or an account go on with a dashed line that names the assets concerned; in M2.8 |
| Listing without a history | Said when linking an asset, and for the assets already linked, with a way to choose another one; in M2.8 |
| Transactions | A calendar by default, with the operations of the chosen day below it; the list stays one button away; in M2.9 |
| Change blocked by later sales | The sales concerned are shown with a proposed quantity, always editable, and everything is saved together or not at all; also for a date and a deletion; in M2.9 |
| Short selling | Shares borrowed from a broker, no CFD or futures. Two operations of their own, *sell short* and *buy back*; an ordinary sale of more than what is held stays refused. The position counts for its gain or loss in the value of the portfolio; its return is the gain divided by the amount sold short. The broker of the owner does not count the money received from a short sale in the cash balance it shows, so a balance entered is without it; in M2.10 |
| Choice of the account | Made in the accounts tab, and from the other tabs with a small bubble at the top right; the overview and the transactions then show only that account; "all accounts" is the default, and not an account that is stored; in M2.11 |
| Invested capital | Always the purchase cost of the units held, never the value at the start of the period; no second capital amount is shown |
| Signing key | The owner created it and keeps it; the workflow reads it from four repository secrets |
| Back from a form with unsaved input | Ask for confirmation, in M3 |
| Asset search | By name, symbol or ISIN when creating an asset, in M2.1 with the automatic prices |
| Dividends | Those a source reports for units held are proposed; nothing counts before the owner confirms, corrects the tax withheld, or ignores; in M2.5 |
| Income in results | Dividends and interest, net of tax, count in the net gain and the return; in M2.5 |
| Cash | Optional for each account, from a known balance; without one, nothing changes; in M2.5 |
| Net worth | A separate total: holdings, cash and manual assets, minus debts. Net gain and return stay those of the holdings; in M2.5 and M2.6 |
| Import | A general CSV with a choice of columns that is remembered; no format of a particular broker; in M2.7 |
| Sync | Started with a button; devices paired once with a QR code or a written code; the latest change wins, after an automatic backup, with a summary of what was replaced; in M3 |
| Work without the owner (2026-12-28, this session only) | The owner is away for 10 hours: go on from M2.5 to M3 locally, each increment reviewed and tested. Copies go to the public branch `agent/wip`, which publishes nothing; `agent/dev` still waits for their approval |
| Alerts | Price above or below a threshold, value of the portfolio above or below a threshold, change of the day, gain since the purchase; in M4.1 |
| Repeated alerts | One notification when the condition becomes true; the alert arms itself again once it is no longer true; at most one notification a day; in M4.1 |
| Background checks | Android: every hour. Linux: an option, off by default, that checks without a window and shows a desktop notification; in M4.3 and M4.4 |
| Lang & Schwarz prices | Not wanted for now (offered on 2026-12-28); Xetra is available through Yahoo |
| Period of a chart | Chosen with buttons on the chart, not with a menu; in M2.4 |
| Zoom of a chart | Zooms the dates and shows more days when closer; the period and its figures do not change; in M2.4 |
| Correcting a price | From the chart of the asset; the list of prices per day is no longer the main way; in M2.4 |
| Proposed price | For the chosen date and optional time, as precise as the sources allow (minute, 5 minutes, hour, then daily close); marked as an estimate, always editable, and the price of that day, not adjusted for later splits; in M2.3 |
| Currency of a transaction | The price and the fee can each be in euros or dollars; the entered amount is kept exactly and only converted for results in the other currency; in M2.3 |
| Backup password | Optional, none by default (announced to the owner) |
| Start of M5 | M5.1 launched on 2026-12-28, with M5.3 and M5.6 in parallel because they touch other parts; approved by the owner on 2026-12-29 |
| Allocation | Of the holdings by default, with a switch to the net worth (default announced to the owner); always the portfolio of today, whatever the period of the overview; in M5.1 |
| Comparison with an index | None until the owner chooses one (default announced to the owner); in M5.3 |
| Starting wealth of the FIRE simulator | The whole net worth by default: the home, its mortgage and the savings entered as goods all count; the switch that leaves the goods out stays; in M5.6 |
| Rest of M5 | Started on 2026-12-29 at the owner's request, with the recommendations of the briefs announced to the owner: streaks count any purchase, with an optional goal (M5.2); tags on assets, transactions and income (M5.4); limits of the brief, all editable (M5.5) |
| Market mood | The owner asked for the Fear & Greed index of CNN. It has no official access, so the application shows the Fear & Greed of CoinGecko for cryptocurrencies and the VIX of Yahoo for shares, with a link that opens CNN's page in the browser; it never contacts CNN itself. Off by default; in M5.7 |
| Simpler interface | The owner saw mock-ups on 2026-12-30 and asked for all the steps (M6.1 to M6.3). No figure is removed: the most useful ones stay in view, the others are one tap away |
| Switching a figure | By touching the amount itself (percent to money, euro to dollar), never with a separate button; in M6.1 |
| Operations | Still open on the calendar (confirmed on 2026-12-30); the list stays one tap away; in M6.2 |
| Linux installation | A `flake.nix` is one of the supported ways to install |

## Status and next steps

- **Current milestone / increment:** M6, simpler interface, is complete: M6.1 to M6.3 implemented, reviewed and approved by the owner on 2026-12-30, without a change of the data (schema 8 stays frozen since 0.1.0-dev.16)
- **Done:** project setup; M1.1, calculation engine and storage; M1.2, Tauri application on Linux; M1.3, `flake.nix`, AppImage, APK and pre-releases; M1.4, backup, restore and exchange between release and pre-release; M2.1, automatic prices and asset search; M2.2, evolution charts; M2.3, entering purchases; M2.4, handier charts; M3.1, Android polish and unsaved input (ahead of the rest of M2); M2.5, dividends, interest, cash and net worth; M2.6, manual assets and debts; M2.7, import and export of data; M3.2, merging two portfolios; M3.3, pairing with a QR code or a written code and synchronising over the wifi; M3.4, covered by merging a backup, and by the direct merge on Linux; M4.1, alerts; M2.8, clearer returns; M2.9, calendar of the transactions and grouped changes; M4.3, alerts in the background on Android (to try on a phone); M4.4, alerts without a window on Linux; M2.10, short selling; M2.11, choice of the account; M4.2, watchlist; M4.5, hourly check while the window stays open; M5.1, allocation and treemap; M5.3, comparison with an index; M5.6, FIRE simulator; M5.2, best and worst assets and streaks; M5.5, risk analysis; M5.7, market mood; M5.4, tags, notes and filters; M6.1, home; M6.2, navigation and compact operations; M6.3, one page for each asset
- **Next:** what the owner reports from their devices; then the upgrade task of the milestone (dependencies and toolchain), to be agreed with them
- **To verify on the owner's machine:** date picker, look on a real desktop, following the system theme, keyboard use; AppImage on an older distribution; on a phone: time taken by the password check, migration to schemas 3 to 5 and to schema 8, entering tags with the touch keyboard, the interface of M6 (one-hand use of the bottom bar, amounts that switch when touched, hidden amounts after a restart, back from the page of an asset), proposed dividends, minus sign in a cash balance, importing a file, merging a backup, pairing (QR code, camera permission, written code), synchronising over a real wifi and through the firewall, proposed price and time field, zoom with two fingers, correcting a price from the chart, bottom bar, colours of the system bars, forms with the keyboard open, back with unsaved input, large system text, TalkBack (the owner confirmed on a phone: start, display, keyboard, back button and dates with 0.1.0-dev.1; data kept after an update and backups with 0.1.0-dev.2; charts, search and automatic prices with 0.1.0-dev.4)
- **Open follow-ups:**
  - Interface of M6: at 360 px and 200% text the bottom bar wraps, so the "+" is not in the middle; between 1088 and 1263 px holdings and operations are cards, although a table could fit; hidden amounts can still be worked out from a visible price and return; the dialogs of dividends and splits to confirm show amounts even when hidden
  - Page of an asset: after deleting an asset opened from the home, the focus can end on a row that then disappears; one of its forms closes without asking if a merge deletes the asset; the reason why the change of the day is unknown is only told on the home; with 10,000 transactions it takes about 0.4 s to open, because its chart waits for all its data
  - After a failed refresh, leaving a form still says that nothing was saved, although it was
  - Watching a listing creates a second asset if the one that exists has no link to it
  - Hourly check of an open window (Linux): two open windows each ask; a panic of its thread ends it until the next start; minimising and a real sleep are still to try on a desktop
  - Alerts: a form waits for the check after saving (about 45 ms with 10,000 transactions and one alert on the value of the portfolio, 140 ms with 42 of them); a split that the source reports days late can still fire a threshold entered in between
  - A split entered for a future day is already counted by the overview
  - Brent 3x short (3BRS): Yahoo does not adjust its prices from before the consolidation of 2026-04-20
  - Fetching what a change needs: a transaction, an import or another display currency starts an update, but an older dividend, cash entry or manual value in the other currency, and a synchronisation still wait for the next one
  - A second running instance empties the temporary folder of the first: an export or import under way there fails, without data loss; a lock file would fix it
  - Prices: a deleted automatic exchange rate never comes back, unlike a price, and the rates still are one long list; "back to the automatic price" marks the link (`fetched_since` empty) until the next full download, so the sync must keep an empty one even if the other device has a later value; an asset that changes during its 3 attempts is skipped silently; each pause in the search uses the small quota of CoinGecko; search results are not announced to screen readers
  - Several days given back to the automatic price in a row: only the outcome of the last one is shown; the dialog does not say that a day is older than the source can give
  - Dividends: one the source adds later for an old date, or a malformed one it corrects, waits for the next full download; one it moves by more than 3 days is proposed again
  - Cash: saving a transfer again after a failed refresh updates its two halves one after the other
  - Net worth: a value too large on a past day fails its whole chart; changing an asset into a debt changes the sign of its past values without a hint; ideas: loan schedule, items linked to an account
  - Import: two accounts of one broker give files with the same columns, so the second file proposes the account of the first; no month names in dates; one fee column; no button to erase the remembered choices
  - Merging: an account, asset or item renamed on one device and deleted later on the other comes back with its older name; a holding already oversold accepts more uncovered sales; each merge with a file whose prices are not complete asks for one whole download per asset
  - Never publish schema 5 without M3.2: it can add three digits to the change times, which the code before it calls damaged
  - Sync: two running instances on Linux can write back a forgotten device (the lock file above would fix it); a reinstalled phone leaves its old entry; a damaged `devices.json` counts as no pairing, without a message; from `targetSdk` 37, Android 17 asks for a permission for the local network, so it stays at 36
  - Scanning: if the page is still hidden 1 s after Android's question about the camera, the scan closes without a message; there is no torch and no choice of camera
  - Unsaved input: closing the window on Linux does not ask; changing the system text size on Android restarts the screen and loses it; at 200% text a focused field can end up behind the bottom bar
  - Charts: the series of 10,000 transactions takes about 350 ms on a computer and outdated requests are not cancelled; an ignored split can put earlier purchases far from the price line
  - Proposed price: a time after the close gives the last price of the session, not the official close; a typed price keeps its number when another asset changes the currency; without a readable time zone, a time counts as UTC
  - A backup with very many splits and accounts can keep its check busy for long
  - Analysis: the page is long on a phone (links to its sections would help); at 360 px and 200% text, the zoom bar of every chart is 1 px too wide, its button "See all" is squeezed and the labels of the axis are cut
  - Analysis: the return of an allocation leaves short positions out, unlike the overview of the account, and nothing on screen says so; the FIRE entries and the chosen index are neither backed up nor synchronised
  - Fragile tests on a busy machine: `zoom.test.ts` ("shows more days with the buttons") and `a_forgotten_device_is_told_to_pair_again` each failed once and passed when repeated
  - Risk analysis: one held asset without a price makes the fees "not computable", although they do not need it; the limits, the monthly expenses and the goal of the streaks are neither backed up nor synchronised
  - Missing data: with years of purchases in dollars and no rate, the list has one line per day
  - Tags: "oe" does not find "œ"; the filter of a tag that is joined into another is dropped; a tag stays deleted if one device deletes the target of a join knowing of it, another renames that target and a third deletes it again; unused tags are not in CSV or JSON; opening the list of transactions with 1,000 tags and 100 on every row takes over a second
  - Search in 10,000 transactions: 37 to 55 ms on a computer, about 0.2 s with a processor slowed down 4 times, up to 0.4 s when it was also busy
  - Market mood: the link to CNN is still to try on a phone and from the AppImage
  - Names typed by hand have no length limit, and direction characters in them are only isolated in some places; the focus is lost after cancelling a sale opened from the details of a holding
  - Before 2027-04-17: GitHub removes the `ubuntu-22.04` runner that builds the AppImage
  - Never rename `prerelease.yml`: its run number is Android's version code, which must only increase

## Milestones

### M1: Portfolio on Linux
- M1.1: Rust core: accounts, assets, transactions, splits, EUR/USD conversion, performance, SQLite storage
- M1.2: Tauri application (French/English, dark theme) to enter and view all of this
- M1.3: `flake.nix`, AppImage, first APK, and automatic pre-releases
- M1.4: pre-release installed next to the release with its own data, full backup export and import, direct copy from the release on Linux, automatic backup before a schema migration or an import

### M2: Data and charts
- M2.1: automatic prices and exchange rates, current and past (Yahoo Finance, CoinGecko), updated when the application opens or comes back to the front and on request; asset search by name, symbol or ISIN that fills in the name, symbol and currency; manual entry stays possible
- M2.2: evolution charts
- M2.3: entering purchases: a price proposed for the chosen date and time, and a price and a fee in euros or dollars whatever the currency of the asset
- M2.4: handier charts: the period chosen with buttons on the chart instead of a menu; prices of an asset viewed and corrected from its chart instead of a very long list, with a way back to the automatic price; zoom in and out
- M2.5: dividends and interest, cash balances
- M2.6: manual assets and debts
- M2.7: CSV/JSON import and export
- M2.8: clearer returns: return since the purchase, return named after its period, effect of the exchange rate, rates updated when the displayed currency changes, warning about an old rate, listings without a history, gaps in the charts
- M2.9: calendar of the transactions, changes of a purchase together with the sales that block it
- M2.10: short selling of borrowed shares, with borrowing fees and dividends owed
- M2.11: one chosen account, or all of them, for the overview and the transactions

### M3: Android and sync
- M3.1: Android interface polish, confirmation before leaving a form with unsaved input
- M3.2: merging two portfolios: the latest change of each record wins, deletions included
- M3.3: pairing two devices with a QR code or a written code, encrypted exchange over the same wifi, started with a button
- M3.4: the same between release and pre-release on one device: with a file (*Merge a backup*), or directly on Linux

### M4: Alerts
- M4.1: alerts on a price, the change of a day, the gain since the purchase and the value of the portfolio, checked after each update while the application is open
- M4.2: watchlist: assets followed without holding them
- M4.5: alerts checked every hour while the window stays open, on Linux
- M4.3: Android: check every hour in the background, with a notification
- M4.4: Linux: optional check without a window, with a desktop notification

### M5: Analysis
- M5.1: allocation by asset, type, account and currency, with a treemap
- M5.2: best and worst assets, investment streaks (months in a row with a purchase)
- M5.3: comparison with an index
- M5.4: tags, notes and filters
- M5.5: risk analysis (X-ray)
- M5.6: FIRE simulator
- M5.7: market mood

### M6: Simpler interface
- M6.1: home: value, gain, chart, then the holdings in short rows; amounts that switch when touched; hidden amounts
- M6.2: four sections and one button to add anything; menu on the left on a computer; compact operations
- M6.3: one page for each asset

## Layout

```
crates/core/    portfolio-core: domain types, calculations, SQLite storage, backups, merges; what market data to fetch
                and how to record it, but no interface or network code
crates/market/  portfolio-market: asks Yahoo Finance and CoinGecko; knows nothing of the storage
crates/sync/    portfolio-sync: pairing of two devices and encrypted exchange over the local network; knows nothing
                of the storage nor of what it carries
crates/app/     portfolio-app: Tauri application; thin commands around portfolio-core, database file, window,
                file dialogs, passwords of backups, paired devices and their synchronisation (sync/)
                tauri.dev*.conf.json: name and identifier of the pre-releases, "Portfolio Dev", and the
                installation they can copy data from
                gen/android/: Android project, generated once by `tauri android init`, then edited; its job
                checks the alerts through src/background.rs, without a window; on Linux, src/linux.rs does, as
                `portfolio --check-alerts`, started by a systemd timer of the user,
                and src/linux/open.rs while the window is open
.github/        checks (ci.yml), pre-release on every push to agent/dev (prerelease.yml), APK signing
flake.nix       Nix package, checks and development shell; details in nix/
ui/             interface (Svelte, TypeScript); no money arithmetic, amounts are decimal text
docs/           agent workflow, standards and language rules; sync.md: protocol and threat model of the sync
```

## Commands

| Task | Command |
|---|---|
| Format | `cargo fmt --all` |
| Lint | `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| Test | `cargo test --workspace --locked` |
| Audit | `cargo deny check` |
| Interface: install | `npm --prefix ui ci` |
| Interface: format | `npm --prefix ui run format` (CI: `format:check`) |
| Interface: lint | `npm --prefix ui run lint` |
| Interface: type check | `npm --prefix ui run check` |
| Interface: test | `npm --prefix ui test` |
| Interface: build | `npm --prefix ui run build` |
| Interface: audit | `npm --prefix ui run audit` |
| Run the application | `npm --prefix ui run tauri dev` |
| Build the application | `npm --prefix ui run tauri build` |
| Build the AppImage | `npm --prefix ui run tauri build -- --bundles appimage` |
| Build the APK (unsigned; SDK in the README) | `npm --prefix ui run tauri android build -- --apk --target aarch64 --config crates/app/tauri.dev-android.conf.json` |
| Check the workflows | `actionlint` |
| Nix: build, test and start it, also as Portfolio Dev | `nix flake check` |
| Nix: shell with the tools above, except the Android SDK and its JDK | `nix develop` |
| Try it on fictitious data | `target/release/portfolio --demo` |

## Git workflow

- **Never commit or push to `main`.** The owner merges into `main`, manually or through pull requests.
- All approved work goes to the integration branch **`agent/dev`**. If a session starts on another branch, base the work on `origin/agent/dev` (create it from `main` if it doesn't exist yet).
- Temporary work branches and worktrees stay local and are never pushed. Remove them when finished.
- Push only work the owner has explicitly approved, and only to the integration branch (the decisions log has one exception). Approval for one task doesn't carry over to the next.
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
5. **Regression check (Risky tier).** Run the Regression tester with the baseline (`origin/agent/dev`), the candidate and the intended behaviour changes. Fix any regression and repeat.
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
- **Usage limits:** pause when the 5-hour usage limit is close to 80% or the weekly limit close to 95%. Check it before launching agents and between workflow steps. When pausing, stop running agents, tell the owner, and schedule a resume just after the reset if your tool allows it.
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

Full rules: `docs/standards/coding.md`, language rules in `docs/languages/` (Rust), CI rules in `docs/standards/ci.md`. The essentials:
- **New dependencies:** latest stable release (never a pre-release), checked on the registry, not from memory. It must be maintained (a release in roughly the last 12 months), free of known advisories, and under a compatible license. Prefer the standard library or an existing dependency first.
- **Pinning:** pin versions and commit the lockfile. Pin the toolchain to the latest stable release (`rust-toolchain.toml`, `.nvmrc`, `.python-version`, ...).
- **Upgrades:** versions stay pinned during feature work. Once per milestone, a dedicated upgrade task moves dependencies and toolchain to the latest stable versions, runs the audit tool, and goes through the normal workflow.
- **Checks:** strictest reasonable lint and type-check settings, warnings as errors. Bug fixes start with a failing test. Tests are deterministic.
- **CI:** `.github/workflows/ci.yml` runs the same commands as the Commands table on every push, pull request and weekly. Never weaken CI to get green.
- **Code:** small functions with clear names; comments explain why, not what; no dead or commented-out code; explicit error handling; configuration instead of hardcoded values; docs updated with the code.
