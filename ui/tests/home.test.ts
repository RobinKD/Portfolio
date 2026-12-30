import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import { settings } from "../src/lib/settings.svelte";
import { NO_SHORT } from "./short";
import { openFigures } from "./asset";

const ACCOUNTS = ["PEA", "Broker"].map((name, index) => ({
  id: `a${String(index + 1)}`,
  name,
  currency: "EUR",
}));
const ASSETS = ["Small", "World"].map((name, index) => ({
  id: `s${String(index + 1)}`,
  name,
  symbol: null,
  kind: "etf",
  currency: "EUR",
}));
const result = (marketValue: string, gain: string, percent: string) => ({
  performance: {
    ...{ marketValue, unrealisedGain: gain, unrealisedPercent: percent },
    ...{ investedCapital: "100", netGain: "12", returnPercent: "3" },
    ...{ realisedGain: "0", fees: "0", income: "0", incomeTax: "0" },
    ...{ averageUnitCost: "7.25", short: NO_SHORT, oldRates: [] },
  },
});
const held = (account: string, asset: string, outcome: object) => ({
  ...{ account, asset, outcome, quantity: "2", short: false, parts: null },
  ...{ price: { date: "2024-06-28", old: false }, oldOpening: null },
});
const HOLDINGS = [
  held("a1", "s1", result("50", "5", "10")),
  held("a1", "s2", result("300", "30", "11")),
  held("a2", "s2", result("700", "-20", "-3")),
];
const TOTAL = {
  ...{ asset: "s2", held: "4", owed: "0" },
  outcome: result("1000", "10", "1.01"),
};
const OVERVIEW = {
  ...{ start: "2024-01-02", end: "2024-06-30", netWorth: null },
  portfolio: result("1050", "15", "1.45"),
  accounts: [],
  holdings: HOLDINGS,
  assets: [TOTAL],
  ...{ oldItems: [], splits: [], dividends: [] },
};
const missing = (date: string) => ({
  error: { code: "missing_data", missing: [{ kind: "exchange_rate", date }] },
});

/** Shows the home, on a phone unless told otherwise. */
async function open(overview: object = OVERVIEW, isPhone = true) {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: isPhone && query.includes("width <"),
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  }));
  mockIPC((command) => {
    const answers: Record<string, unknown> = {
      app_info: { name: "Test", demo: true },
      accounts: ACCOUNTS,
      assets: ASSETS,
      overview,
      links: {},
      evolution: { step: 1, points: [], old: [], oldRates: [], oldOpening: [] },
    };
    return answers[command] ?? [];
  });
  render(App);
  return within(await screen.findByRole(isPhone ? "list" : "table", HELD));
}
const HELD = { name: "Holdings" };
const click = (name: string | RegExp) =>
  userEvent.click(screen.getByRole("button", { name }));

beforeEach(() => {
  localStorage.clear();
  Object.assign(settings, { language: "en", currency: "EUR", gains: "" });
  Object.assign(settings, { account: "", period: "all" });
});

it("starts with the value and the gains, and opens the rest", async () => {
  await open();
  const head = screen.getByRole("heading", { name: "Portfolio" }).parentElement;
  const words = head?.textContent.replaceAll(/\s+/g, " ").trim();
  expect(words).toBe(
    "Portfolio €1,050.00 +€15.00 · +1.45% since purchase Net gain over the whole history +€12.00 · Return over the whole history +3.00%",
  );
  await click("See all the figures");
  const dialog = within(screen.getByRole("dialog"));
  dialog.getByText("From Jan 2, 2024 to Jun 30, 2024");
  dialog.getByText("Realised gain");
});

it("switches the currency when the value is touched, also without a result", async () => {
  await open({ ...OVERVIEW, portfolio: missing("2024-06-30") });
  await click("EUR. Show in dollars");
  expect(settings.currency).toBe("USD");
  expect(localStorage.getItem("settings")).toContain('"currency":"USD"');
  await screen.findByRole("button", { name: "USD. Show in euros" });
});

it("switches the gains of all rows and remembers it", async () => {
  const list = await open();
  const amounts = () =>
    list.getAllByRole("button", { name: /Show the gains/ }).map((button) => {
      expect(button.querySelector("button")).toBeNull();
      return button.textContent.trim().split(/\s+/);
    });
  const hint = /^Touch an amount/;
  screen.getByText(hint);
  // The largest first, and one row for the asset of two accounts.
  expect(amounts()).toEqual([
    ["€1,000.00", "+1.01%"],
    ["€50.00", "+10.00%"],
  ]);
  await click(
    "Small: €50.00, Return since purchase +10.00%. Show the gains in money",
  );
  expect(amounts().map(([, gain]) => gain)).toEqual(["+€10.00", "+€5.00"]);
  expect(screen.queryByText(hint)).toBeNull();
  expect(localStorage.getItem("settings")).toContain('"gains":"money"');
});

it("lets the user choose the account of a shared asset", async () => {
  await open();
  await click("Details: World, 2 accounts, 4");
  const page = within(await openFigures());
  // Its total, whose average is of both accounts.
  expect(page.getAllByText("€1,000.00").length).toBeGreaterThan(1);
  const list = screen.getByRole("list", { name: "By account" });
  const names = within(list).getAllByRole("button", { name: /^Details/ });
  expect(names.map((name) => name.ariaLabel)).toEqual([
    "Details: Broker, 2",
    "Details: PEA, 2",
  ]);
  await click("Details: PEA, 2");
  const details = page.getByRole("region", { name: "World, PEA" });
  within(details).getByText("Price of Jun 28, 2024");
  within(details).getByRole("button", { name: "Sell all" });
  await click("Back");
  await waitFor(() => {
    expect(document.activeElement?.ariaLabel).toBe(
      "Details: World, 2 accounts, 4",
    );
  });
});

it("names the account that misses something, and both sides of an asset", async () => {
  const [small, first, second] = HOLDINGS;
  const list = await open({
    ...OVERVIEW,
    holdings: [
      small,
      { ...first, outcome: missing("2024-02-01") },
      { ...second, short: true },
    ],
    assets: [{ ...TOTAL, outcome: missing("2024-02-01"), held: null }],
  });
  list.getByText(/^PEA: EUR\/USD exchange rate on Feb 1, 2024/);
  // Without a result, it is last.
  expect(list.getAllByRole("listitem")[1]?.textContent).toContain("World");
  document.body.innerHTML = "";
  const both = { ...OVERVIEW, assets: [{ ...TOTAL, held: "3", owed: "1" }] };
  (await open(both)).getByText("2 accounts, 3, 1 to buy back");
});

it("shows a table of the holdings on a computer", async () => {
  const table = await open(OVERVIEW, false);
  const rows = table.getAllByRole("row").slice(1);
  expect(
    rows.map((row) =>
      within(row)
        .getAllByRole("cell")
        .map((cell) => cell.textContent.trim()),
    ),
  ).toEqual([
    ["€1,000.00", "€100.00", "+€10.00", "+1.01%"],
    ["€50.00", "€100.00", "+€5.00", "+10.00%"],
  ]);
});

it("counts only the accounts that still hold an asset", async () => {
  const [small, first, second] = HOLDINGS;
  const closed = { ...first, quantity: "0" };
  const one = { ...OVERVIEW, holdings: [small, closed, second] };
  await open(one);
  await click("Details: World, Broker, 4");
  await openFigures();
  // The closed one stays there.
  const list = screen.getByRole("list", { name: "By account" });
  within(list).getByRole("button", { name: "Details: PEA, 0" });
  document.body.innerHTML = "";
  const none = [small, closed, { ...second, quantity: "0" }];
  const total = { ...TOTAL, held: "0" };
  await open({ ...OVERVIEW, holdings: none, assets: [total] });
  screen.getByRole("button", { name: "Details: World" });
});

it("tells what waits for an answer in one row, and what opens it", async () => {
  const dividend = {
    ...{ account: "a1", asset: "s2", exDate: "2024-05-06", quantity: "2" },
    ...{ adjusted: false, amount: "2", gross: "4", currency: "EUR" },
    ...{ usualTax: "0", entered: null, owed: false },
  };
  await open({ ...OVERVIEW, dividends: [dividend] });
  expect(screen.queryByText(/ex-dividend/)).toBeNull();
  await click("1 dividend to confirm");
  const dialog = within(screen.getByRole("dialog"));
  dialog.getByText(/ex-dividend date May 6, 2024/);
  await click("Close");
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(document.activeElement?.textContent).toContain("1 dividend");
});
