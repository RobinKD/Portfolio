# TypeScript and Svelte

Extends `docs/standards/coding.md`. Applies to `ui/`. All tools and their options are in `ui/package.json` and the configuration files next to it.

## Toolchain

| Job | Tool | Command |
|---|---|---|
| Runtime | Node.js, pinned in `.nvmrc` | `npm --prefix ui ci` |
| Format | Prettier, default settings | `npm --prefix ui run format` (CI: `format:check`) |
| Lint | ESLint, typescript-eslint `strictTypeChecked`, warnings as errors | `npm --prefix ui run lint` |
| Type check | svelte-check, TypeScript `strict` and more, warnings as errors | `npm --prefix ui run check` |
| Tests | Vitest, Testing Library, jsdom | `npm --prefix ui test` |
| Advisories | npm audit | `npm --prefix ui run audit` |

## Versions
- `package.json` holds exact versions (`save-exact`), and `package-lock.json` is committed. CI installs with `npm ci`.
- TypeScript stays at the newest version typescript-eslint supports (6.0 while it requires `<6.1`).
- `@tauri-apps/api` and `@tauri-apps/cli` move together with the `tauri` crate.

## Rules
- **No money arithmetic.** Amounts, quantities and rates are decimal text from the Rust side to the screen. Never convert one with `Number`, `parseFloat` or unary `+`: `lib/format.ts` reads and formats them exactly. The one exception is `lib/chart.ts`, for positions on the screen: what is shown as text still comes from the decimal text.
- Every command is called through `lib/api.ts`. Errors arrive as `{ code, ...data }` and are translated in `lib/errors.ts`.
- Every visible text comes from `lib/messages/`. `en.ts` defines the type, so a key missing in another language fails the type check.
- The application's name comes from the Tauri configuration (`app_info` command), never from a text.
- Svelte 5 runes only; shared state lives in `*.svelte.ts` modules.
- No inline styles or scripts: the content security policy blocks them. No remote content.
- Every field has a label, every row action names its row, and a colour never carries a meaning alone.

## Tests
- Test logic directly, and forms through what the user sees: labels, buttons and messages.
- `mockIPC` from `@tauri-apps/api/mocks` replaces the commands. Test data is fictitious.
