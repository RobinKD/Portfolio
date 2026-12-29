import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";

import App from "../src/App.svelte";
import type { FireEntries } from "../src/lib/api";
import { fire } from "../src/lib/fire.svelte";
import { en } from "../src/lib/messages/en";
import { fr } from "../src/lib/messages/fr";
import {
  readRisks,
  type RiskEntries,
  risks,
  saveRisks,
} from "../src/lib/risks.svelte";
import { settings } from "../src/lib/settings.svelte";
import { entities } from "../src/lib/state.svelte";

const DEFAULTS = {
  ...{ largest_asset: "25", largest_account: "60", other_currency: "60" },
  ...{ crypto: "10", fees: "1", reserve: "3", short_sales: "20" },
};
const measured = (value: string, side: string, respected: boolean) => ({
  ...{ state: "measured", value, side, respected },
});
const unknown = (reason: string, error: object | null = null) => ({
  ...{ state: "unknown", reason, error },
});

type Request = {
  account?: string;
  currency: string;
  entries: RiskEntries;
};
let asked: Request[];
let simulated: FireEntries[];
let outcomes: Record<keyof typeof DEFAULTS, object>;
let problems: object[];
let demo: boolean;
/** The error for entries that the core refuses. */
let refusal: object | null;
/** Whether the core is still computing. */
let isBusy: boolean;

/** Like the core: a check is off or has the outcome of the test. */
const answer = ({ entries }: Request) => ({
  findings: Object.entries(DEFAULTS).map(([check, defaultLimit]) => {
    const key = check as keyof typeof DEFAULTS;
    const isOff = entries.off.includes(key);
    return {
      ...{ check, defaultLimit, minimum: check === "reserve" },
      limit: entries.limits[key] ?? defaultLimit,
      outcome: isOff ? { state: "off" } : outcomes[key],
      assets: check === "largest_asset" ? ["s1"] : [],
      accounts: check === "largest_account" ? ["a1"] : [],
    };
  }),
  ...{ problems, old: [], oldOpening: [], oldRates: [] },
  ...{ estimated: false, uncertain: false },
});

beforeEach(() => {
  asked = [];
  simulated = [];
  problems = [];
  demo = false;
  refusal = null;
  isBusy = false;
  localStorage.clear();
  settings.language = "en";
  settings.currency = "EUR";
  settings.account = "";
  settings.index = "";
  Object.assign(risks, readRisks());
  const none = { start: "", saving: "", expenses: "" };
  fire.amounts = { EUR: { ...none }, USD: { ...none } };
  outcomes = {
    largest_asset: measured("50", "above", false),
    largest_account: measured("60", "at", true),
    other_currency: measured("12.5", "below", true),
    crypto: measured("10.0004", "above", false),
    fees: unknown("nothing_invested"),
    reserve: measured("2.99", "below", false),
    short_sales: measured("0", "below", true),
  };
});

async function open(section = "Analysis") {
  const asset = { symbol: null, kind: "etf", currency: "EUR" };
  const records: Record<string, unknown> = {
    accounts: ["a1", "a2"].map((id) => ({
      ...{ id, name: `Account ${id}`, currency: "EUR" },
    })),
    assets: ["s1", "s2"].map((id) => ({ ...asset, id, name: `Fund ${id}` })),
  };
  mockIPC((command, args) => {
    if (command === "app_info") return { name: "Test build", demo };
    if (command === "risks") {
      asked.push(args as Request);
      if (isBusy) return new Promise(() => undefined);
      return answer(args as Request);
    }
    if (command === "check_risk_entries") {
      if (refusal) throw Object.assign(new Error(), refusal);
      return null;
    }
    if (command === "simulate_fire") {
      simulated.push((args as { entries: FireEntries }).entries);
      const monthly = simulated.at(-1)?.monthlyExpenses;
      const fromMonthly = monthly ? { fromMonthly: "18000" } : {};
      return { monthly: null, target: null, outlook: null, ...fromMonthly };
    }
    // Shown elsewhere: they have tests of their own.
    if (["overview", "allocation", "ranking", "fire_start"].includes(command))
      return new Promise(() => undefined);
    return records[command] ?? [];
  });
  render(App);
  await userEvent.click(await screen.findByRole("button", { name: section }));
  await waitFor(() => {
    expect(document.querySelector(".risks > li")).not.toBeNull();
  });
}
const card = (name: string) =>
  within(
    screen.getByRole("heading", { level: 3, name }).closest("li") ??
      document.body,
  );
const last = () => asked.at(-1)?.entries;
async function edit() {
  await userEvent.click(
    screen.getByRole("button", { name: "Limits and expenses" }),
  );
  return within(screen.getByRole("dialog"));
}
async function type(field: HTMLElement, text: string) {
  await userEvent.clear(field);
  if (text) await userEvent.type(field, text);
}

it("tells each measure, its limit and its side in words", async () => {
  await open();
  const largest = card("Largest asset");
  largest.getByText("Above the limit");
  largest.getByText("50%");
  largest.getByText("Limit: at most 25%");
  largest.getByText(/^Assets concerned: .Fund s1/);
  largest.getByText(/hundreds of companies/);
  card("Largest account").getByText(/^Exactly at the limit/);
  card("Largest account").getByText(/^Accounts concerned: .Account a1/);
  card("Cryptocurrencies").getByText("10.0004%");
  const reserve = card("Emergency reserve");
  reserve.getByText("Below the limit, which is a minimum");
  reserve.getByText("2.99 months");
  reserve.getByText("Limit: at least 3 months");
  const fees = card("Fees over 12 months");
  fees.getByText("Not computable");
  fees.getByText(/nothing was held during the last 12 months/);
  expect(fees.queryByText(/limit$/)).toBeNull();
  // A mark of its own for each state, that a screen reader does not need.
  const marks = [...document.querySelectorAll(".risks .icon")];
  expect(new Set(marks.map(({ innerHTML }) => innerHTML)).size).toBe(3);
  expect(marks.every((mark) => mark.matches("[aria-hidden=true]"))).toBe(true);
  screen.getByText(/They are not a standard/);
});

it("saves limits typed with a comma, checks that are off, and expenses", async () => {
  settings.language = "fr";
  await open("Analyse");
  await userEvent.click(
    screen.getByRole("button", { name: "Limites et dépenses" }),
  );
  const dialog = within(screen.getByRole("dialog"));
  await type(dialog.getByLabelText("Limite (%) : Plus gros actif"), "12,5");
  await type(dialog.getByLabelText(/^Dépenses par mois/), "1 500,50");
  await userEvent.click(dialog.getByLabelText("Afficher « Cryptomonnaies »"));
  await userEvent.click(dialog.getByRole("button", { name: "Enregistrer" }));
  await waitFor(() => {
    expect(screen.queryByRole("dialog")).toBeNull();
  });
  const entries = {
    limits: { largest_asset: "12.5" },
    ...{ off: ["crypto"], excluded: [], monthlyExpenses: "1500.50" },
  };
  await waitFor(() => {
    expect(last()).toEqual(entries);
  });
  await screen.findByText("Désactivées : Cryptomonnaies");
  await screen.findByText("Limite : au plus 12,5 %");
  expect(readRisks()).toEqual({
    ...{ limits: entries.limits, off: ["crypto"], excluded: [] },
    expenses: { EUR: "1500.50", USD: "" },
  });
  // The simulator uses them, and says so, until it has its own.
  await screen.findByText(/^Dépenses par an : 18.000,00.€, soit douze fois/);
  expect(simulated.at(-1)).toMatchObject({
    ...{ expenses: null, monthlyExpenses: "1500.50" },
  });
  await userEvent.type(
    screen.getByLabelText(/^Dépenses par an une fois/),
    "20000",
  );
  await waitFor(() => {
    expect(simulated.at(-1)?.expenses).toBe("20000");
  });
  expect(simulated.at(-1)).not.toHaveProperty("monthlyExpenses");
  expect(screen.queryByText(/soit douze fois/)).toBeNull();
  // Those of the other currency are its own.
  settings.currency = "USD";
  await waitFor(() => {
    expect(last()?.monthlyExpenses).toBeNull();
  });
});

it.each([
  ["", null, "Largest asset: this is not a valid"],
  ["1.2.3", null, "Largest asset"],
  ["101", { code: "invalid", field: "largest_asset" }, "Largest asset"],
])("keeps the dialog open for a limit of %j", async (text, error, message) => {
  await open();
  refusal = error;
  const dialog = await edit();
  const field = dialog.getByLabelText("Limit (%): Largest asset");
  await type(field, text);
  await userEvent.click(dialog.getByRole("button", { name: "Save" }));
  const alert = await dialog.findByRole("alert");
  expect(alert.textContent).toContain(message.split(":")[0]);
  expect(field.getAttribute("aria-invalid")).toBe("true");
  expect(localStorage.getItem("risks")).toBeNull();
});

it("restores the defaults but keeps the expenses", async () => {
  saveRisks({
    ...{ limits: { fees: "2" }, off: ["crypto"], excluded: ["s1"] },
    expenses: { EUR: "1000", USD: "7" },
  });
  await open();
  const dialog = await edit();
  await userEvent.click(
    dialog.getByRole("button", { name: "Restore the defaults" }),
  );
  dialog.getByText(/The expenses stay/);
  await userEvent.click(dialog.getByRole("button", { name: "Save" }));
  await waitFor(() => {
    expect(last()).toEqual({
      ...{ limits: {}, off: [], excluded: [], monthlyExpenses: "1000" },
    });
  });
  expect(risks.expenses.USD).toBe("7");
});

it("opens with what was just saved, before the new measures are there", async () => {
  await open();
  isBusy = true;
  const first = await edit();
  await type(first.getByLabelText("Limit (%): Largest asset"), "40");
  await userEvent.click(first.getByLabelText("Show “Cryptocurrencies”"));
  await userEvent.click(first.getByRole("button", { name: "Save" }));
  await waitFor(() => {
    expect(screen.queryByRole("dialog")).toBeNull();
  });
  const again = await edit();
  const limit = again.getByLabelText<HTMLInputElement>(/Largest asset$/);
  expect(limit.value).toBe("40");
  const shown = again.getByLabelText<HTMLInputElement>(/Show “Crypto/);
  expect(shown.checked).toBe(false);
});

it("leaves an asset out and counts it again", async () => {
  await open();
  const largest = () => card("Largest asset");
  const list = () =>
    largest().getByLabelText<HTMLSelectElement>(/^Leave an asset out/);
  // Going through the list with the arrow keys changes nothing yet.
  await userEvent.selectOptions(list(), "s2");
  await userEvent.selectOptions(list(), "s1");
  expect(risks.excluded).toEqual([]);
  await userEvent.click(largest().getByRole("button", { name: "Leave out" }));
  await waitFor(() => {
    expect(last()?.excluded).toEqual(["s1"]);
  });
  largest().getByText("Assets left out (1)");
  expect(list().value).toBe("");
  expect([...list().options].map(({ value }) => value)).toEqual(["", "s2"]);
  await userEvent.click(
    largest().getByRole("button", { name: /Count .Fund s1. again/ }),
  );
  await waitFor(() => {
    expect(last()?.excluded).toEqual([]);
  });
  expect(document.activeElement).toBe(list());
});

it("offers what is missing: expenses, or a price", async () => {
  outcomes.reserve = unknown("no_expenses");
  const missing = [{ kind: "price", asset: "s2", date: "2025-03-31" }];
  const error = { code: "missing_data", missing };
  outcomes.fees = unknown("failed", error);
  outcomes.crypto = unknown("incomplete");
  outcomes.short_sales = unknown("failed", { code: "overflow" });
  problems = [error, { code: "overflow" }];
  await open();
  // Once, although two checks lack it.
  expect(screen.getAllByRole("button", { name: /^Enter: Price/ })).toHaveLength(
    1,
  );
  expect(document.querySelectorAll("section .error")).toHaveLength(1);
  card("Short sales").getByText(/^Reason: These numbers are too large/);
  await userEvent.click(
    screen.getByRole("button", { name: "Enter the monthly expenses" }),
  );
  const dialog = within(
    screen.getByRole("dialog", { name: "Limits and expenses" }),
  );
  outcomes.reserve = measured("4", "above", true);
  await userEvent.type(dialog.getByLabelText(/^Expenses per month/), "1500");
  await userEvent.click(dialog.getByRole("button", { name: "Save" }));
  await card("Emergency reserve").findByText("4 months");
  // The button that opened the dialog is gone.
  expect(document.activeElement?.textContent.trim()).toBe(
    "Limits and expenses",
  );
});

it("keeps the direction of a name to itself in the list of missing data", async () => {
  await open();
  entities.assets = entities.assets.map((asset) => ({
    ...asset,
    name: "Fund \u2069\u202eevil",
  }));
  const missing = [{ kind: "price", asset: "s1", date: "2025-03-31" }];
  problems = [{ code: "missing_data", missing }];
  settings.currency = "USD";
  const row = await waitFor(() => {
    const found = document.querySelector(".missing li");
    expect(found).not.toBeNull();
    return found;
  });
  expect(row?.textContent).toMatch(/Price of \u2068Fund evil\u2069 on/);
});

it("follows the chosen account and has an example in the demo", async () => {
  demo = true;
  settings.account = "a2";
  await open();
  screen.getByRole("heading", { name: /Risk analysis.*Account a2/ });
  expect(asked.at(-1)?.account).toBe("a2");
  await waitFor(() => {
    expect(last()?.monthlyExpenses).toBe("2000");
  });
});

it.each([
  "null",
  "[1]",
  "{",
  '{"limits":7,"off":{},"excluded":3,"expenses":"x"}',
  '{"limits":{"fees":2,"other":"1"},"off":["x",1],"excluded":[null],"expenses":{"EUR":5}}',
])("falls back to the defaults for %s", (stored) => {
  localStorage.setItem("risks", stored);
  expect(readRisks()).toEqual({
    ...{ limits: {}, off: [], excluded: [] },
    expenses: { EUR: "", USD: "" },
  });
});

it("describes and never advises", () => {
  const words = (value: unknown): string =>
    typeof value === "string"
      ? value
      : typeof value === "object" && value !== null
        ? Object.values(value).map(words).join(" ")
        : "";
  expect(words(en.risks)).not.toMatch(
    /should|must|recommend|too (much|high|low)|danger|safe|diversif|\b(buy|sell|reduce) /i,
  );
  expect(words(fr.risks)).not.toMatch(
    /devriez|devez|faut|recommand|\btrop\b|danger|diversif|vendez|achetez|réduisez/i,
  );
});
