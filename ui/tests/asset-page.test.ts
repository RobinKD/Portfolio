import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import { settings } from "../src/lib/settings.svelte";
import { assetPage, openFigures, openSettings } from "./asset";
import { NO_SHORT } from "./short";

const ACCOUNTS = ["PEA", "Broker"].map((name, index) => {
  return { id: `a${String(index + 1)}`, name, currency: "EUR" };
});
const WORLD = {
  ...{ id: "s1", name: "World", symbol: "WRLD" },
  ...{ kind: "etf", currency: "EUR" },
};
const trade = (id: string, account: string, date: string, more = {}) => ({
  ...{ id, account, date, asset: "s1", kind: "buy", time: null, note: null },
  ...{ quantity: "2", unitPrice: "50", priceCurrency: "EUR", total: "100" },
  ...{ fee: "0", feeCurrency: "EUR", ...more },
});
const DIVIDEND = {
  ...{ id: "i1", account: "a2", asset: "s1", kind: "dividend", tax: "0" },
  ...{ date: "2024-03-01", gross: "7", currency: "EUR", note: null },
};
const result = (marketValue: string, more = {}) => ({
  performance: {
    ...{ marketValue, unrealisedGain: "30", unrealisedPercent: "11" },
    ...{ investedCapital: "100", netGain: "12", returnPercent: "3" },
    ...{ realisedGain: "0", fees: "0", income: "0", incomeTax: "0" },
    ...{ averageUnitCost: "7.25", short: NO_SHORT, oldRates: [], ...more },
  },
});
const held = (account: string, outcome: object, more = {}) => ({
  ...{ account, asset: "s1", outcome, quantity: "2", short: false },
  ...{ price: { date: "2024-06-28", old: false }, oldOpening: null },
  ...{ parts: null, ...more },
});
const PEA = held("a1", result("300"));
const BROKER = held("a2", result("700"));
const overview = (holdings: object[]) => ({
  ...{ start: "2024-01-02", end: "2024-06-30", netWorth: null },
  ...{ portfolio: result("1000"), holdings },
  accounts: ACCOUNTS.map(({ id }) => {
    return { account: id, outcome: result("1"), cash: [], netWorth: null };
  }),
  assets: [{ asset: "s1", held: "4", owed: "0", outcome: result("1000") }],
  ...{ oldItems: [], splits: [], dividends: [] },
});

let answers: Record<string, unknown>;
let calls: [string, unknown][];
/** What was read. */
let asked: string[];

async function open(
  section = "Home",
  name: string | RegExp = /^Details: World,/,
) {
  mockIPC((command, args) => {
    if (/^(save|delete|set)_/.test(command)) calls.push([command, args]);
    asked.push(command);
    if (command === "delete_asset") answers["assets"] = [];
    if (command === "delete_income") answers["incomes"] = [];
    const answer = answers[command] ?? [];
    // Another list each time, as from the application.
    return Array.isArray(answer) ? [...(answer as unknown[])] : answer;
  });
  render(App);
  await click(section);
  await click(name);
}
const click = async (name: string | RegExp) => {
  await userEvent.click(await screen.findByRole("button", { name }));
};
const words = (element: Element | null | undefined) =>
  element?.textContent.replaceAll(/\s+/g, " ").trim();
const field = (label: string) => screen.getByLabelText(label);
const operations = () =>
  [...assetPage().querySelectorAll(".operations button")].map(words);
const trading = () =>
  [...assetPage().querySelectorAll(".trading button")].map(words);

beforeEach(() => {
  Object.assign(settings, { language: "en", currency: "EUR", gains: "" });
  Object.assign(settings, { account: "", period: "all", automatic: "off" });
  calls = [];
  asked = [];
  answers = {
    app_info: { name: "Test", demo: true },
    accounts: ACCOUNTS,
    assets: [WORLD],
    transactions: [
      trade("t1", "a1", "2024-01-02"),
      trade("t2", "a2", "2024-02-02", { kind: "sell" }),
    ],
    incomes: [DIVIDEND],
    overview: overview([PEA, BROKER]),
    prices: [
      { date: "2024-06-27", price: "99", fetched: true },
      { date: "2024-06-28", price: "100", fetched: true },
    ],
    watched: [{ asset: "s1", price: null, dayChange: { percent: "1.01" } }],
    tags: [{ id: "g1", name: "Fund" }],
    record_tags: { assets: { s1: ["g1"] }, transactions: {}, incomes: {} },
    notes: { accounts: {}, assets: { s1: "For later" } },
    price_evolution: new Promise(() => undefined),
    evolution: { step: 1, points: [], old: [], oldRates: [], oldOpening: [] },
  };
});

it("tells everything about an asset, in order", async () => {
  await open();
  await waitFor(() => {
    expect(words(assetPage().querySelector("header p"))).toBe(
      "€100.00 Day’s change +1.01% Price of Jun 28, 2024",
    );
  });
  const titles = within(assetPage()).getAllByRole("heading");
  expect(titles.map(words)).toEqual([
    "World",
    "Evolution",
    "What you have",
    "Operations",
    "Dividends and interest",
    "Tags and note",
  ]);
  const terms = [...assetPage().querySelectorAll(".held dl > div")];
  expect(terms.map(words)).toEqual([
    "Market value €1,000.00",
    "Return since purchase +11.00%",
    "Quantity 4",
    "Average unit cost €7.25",
  ]);
  expect(operations()).toEqual([
    "Edit Sale Feb 2, 2024, Broker €100.00 2 × €50.00",
    "Edit Purchase Jan 2, 2024, PEA €100.00 2 × €50.00",
    "Edit Dividend Mar 1, 2024, Broker €7.00 gross, no tax",
  ]);
  screen.getByText(/^Tags: .*Fund/);
  screen.getByText("For later", { selector: ".asset-page bdi" });
});

it("switches its amounts when they are touched", async () => {
  await open();
  await click("Return since purchase: +11.00%. Show the gains in money");
  await click(
    "Unrealised gain (since purchase): +€30.00. Show the gains in percent",
  );
  expect(settings.gains).toBe("percent");
  await click("Market value: €1,000.00. Show in dollars");
  expect(settings.currency).toBe("USD");
});

it("buys and sells the asset, in the account that has it", async () => {
  answers["overview"] = overview([BROKER]);
  await open();
  expect(trading()).toEqual(["Sell", "Buy"]);
  await click("Sell");
  expect(field("Type")).toHaveProperty("value", "sell");
  expect(field("Asset")).toHaveProperty("value", "s1");
  expect(field("Account")).toHaveProperty("value", "a2");
  await click("Cancel");
  await click("Buy");
  await userEvent.type(field("Quantity"), "2");
  await userEvent.type(field("Unit price"), "10");
  await click("Save");
  await screen.findByText("The transaction is added.");
  expect(calls[0]?.[1]).toMatchObject({
    transaction: { kind: "buy", asset: "s1" },
  });
});

it("proposes an account that has the asset, or had it", async () => {
  const third = { id: "a0", name: "Empty", currency: "EUR" };
  answers["accounts"] = [third, ...ACCOUNTS];
  await open();
  for (const name of ["Sell", "Buy", "Add a dividend"]) {
    await click(name);
    expect(field("Account")).toHaveProperty("value", "a1");
    await click("Cancel");
  }
  // Nothing was held during the period: the account of the last operation.
  document.body.innerHTML = "";
  answers["overview"] = overview([]);
  await open("Assets", /^World/);
  await click("Sell");
  expect(field("Account")).toHaveProperty("value", "a2");
});

it("keeps the settings of an asset whose prices cannot be read", async () => {
  const failure = Promise.reject(new Error("damaged"));
  failure.catch(() => undefined);
  answers["prices"] = failure;
  await open();
  await openSettings();
  screen.getByRole("button", { name: "Create an alert" });
  await click("Delete: World");
  await click("Delete");
  await waitFor(() => {
    expect(calls).toEqual([["delete_asset", { id: "s1" }]]);
  });
});

it("keeps the keyboard on the page when what it was on is gone", async () => {
  await open();
  const title = screen.getByRole("heading", { name: "World" });
  await click(/^Edit Dividend/);
  await click("Delete");
  await userEvent.click(
    within(screen.getAllByRole("dialog").at(-1) as HTMLElement).getByRole(
      "button",
      { name: "Delete" },
    ),
  );
  await waitFor(() => {
    expect(document.activeElement).toBe(title);
  });

  answers["overview"] = overview([BROKER]);
  await click("Market value: €1,000.00. Show in dollars");
  await click("Sell all");
  await userEvent.type(field("Unit price"), "10");
  answers["overview"] = overview([]);
  answers["transactions"] = [];
  await click("Save");
  await waitFor(() => {
    expect(screen.queryByRole("button", { name: "Sell all" })).toBeNull();
    expect(document.activeElement).toBe(title);
  });
});

it("buys back what was sold short", async () => {
  const short = { ...NO_SHORT, sold: "90", averagePrice: "45" };
  const outcome = result("-10", { investedCapital: "0", short });
  answers["overview"] = overview([held("a2", outcome, { short: true })]);
  await open();
  expect(trading()).toEqual(["Buy back"]);
  screen.getByText("€45.00", { selector: "dd" });
  await click("Buy back");
  expect(field("Type")).toHaveProperty("value", "buy_back");
});

it("corrects and deletes its operations", async () => {
  await open();
  await click(/^Edit Sale/);
  expect(field("Type")).toHaveProperty("value", "sell");
  await click("Cancel");
  await click(/^Edit Dividend/);
  await click("Delete");
  const dialogs = screen.getAllByRole("dialog");
  await userEvent.click(
    within(dialogs.at(-1) as HTMLElement).getByRole("button", {
      name: "Delete",
    }),
  );
  await waitFor(() => {
    expect(screen.queryByRole("dialog")).toBeNull();
  });
  expect(calls).toEqual([["delete_income", { id: "i1" }]]);
  expect(operations()).toHaveLength(2);
  await click("Add a dividend");
  expect(field("Asset")).toHaveProperty("value", "s1");
});

it("follows the chosen account, and says so", async () => {
  settings.account = "a1";
  await open();
  screen.getByText("Only the account “PEA” is shown.", {
    selector: ".asset-page *",
  });
  await click("Market value: €300.00. Show in dollars");
  expect(operations()).toEqual([
    "Edit Purchase Jan 2, 2024, PEA €100.00 2 × €50.00",
  ]);
  const page = await openFigures();
  within(page).getByRole("region", { name: "World, PEA" });
  within(page).getByRole("button", { name: "Sell all" });
});

it("says where a corrected operation went, and keeps the keyboard", async () => {
  settings.account = "a1";
  await open();
  await click(/^Edit Purchase/);
  await userEvent.selectOptions(field("Account"), "a2");
  await click("Save");
  await screen.findByText(/^Saved in “Broker”/);
  // Hidden by the style sheet on a phone, where it cannot take the focus.
  for (const add of document.querySelectorAll("button.add"))
    add.setAttribute("disabled", "");
  await click("Close");
  expect(screen.queryByText(/^Saved in/)).toBeNull();
  expect(document.activeElement?.textContent).toBe("World");
});

it("goes back to where the user was, also with the button of Android", async () => {
  vi.stubGlobal("scrollY", 420);
  const scroll = vi.fn();
  vi.stubGlobal("scrollTo", scroll);
  await open();

  expect(scroll).toHaveBeenLastCalledWith(0, 0);
  // The home waits behind, as it was.
  expect(screen.queryByRole("heading", { name: "Home" })).toBeNull();
  history.back();
  await screen.findByRole("heading", { name: "Home" });
  await waitFor(() => {
    expect(scroll).toHaveBeenLastCalledWith(0, 420);
  });
  expect(document.activeElement?.ariaLabel).toMatch(/^Details: World/);
});

it("names the price that is missing", async () => {
  const missing = [{ kind: "price", asset: "s1", date: "2024-06-30" }];
  const outcome = { error: { code: "missing_data", missing } };
  answers["overview"] = overview([held("a1", outcome)]);
  await open("Assets", /^World/);
  const region = screen.getByRole("region", { name: "World, PEA" });
  within(region).getByText(/World.*Jun 30, 2024/);
});

it("asks once for the results, and for the chart behind only on the way back", async () => {
  const count = (command: string) =>
    asked.filter((one) => one === command).length;
  await open();
  await waitFor(() => {
    expect(count("price_evolution")).toBe(1);
  });
  asked = [];
  await userEvent.click(
    within(assetPage()).getByRole("button", { name: "One month" }),
  );
  await waitFor(() => {
    expect(count("overview")).toBe(1);
  });
  // The chart behind, which takes long with many transactions.
  expect(count("evolution")).toBe(0);
  expect(count("price_evolution")).toBe(1);

  asked = [];
  await click("Buy");
  await userEvent.type(field("Quantity"), "2");
  await userEvent.type(field("Unit price"), "10");
  await click("Save");
  await screen.findByText("The transaction is added.");
  await waitFor(() => {
    expect([count("overview"), count("price_evolution")]).toEqual([1, 1]);
  });
  expect(count("evolution")).toBe(0);

  asked = [];
  await click("Back");
  await waitFor(() => {
    expect([count("overview"), count("evolution")]).toEqual([0, 1]);
  });
});

it("goes back when the asset is deleted", async () => {
  await open("Assets", /^World/);
  await openSettings();
  await click("Delete: World");
  await click("Delete");
  await screen.findByText(/^No asset yet/);
  expect(calls).toEqual([["delete_asset", { id: "s1" }]]);
  expect(screen.queryByRole("button", { name: "Back" })).toBeNull();
});

it("says what is missing, and how to see another period", async () => {
  answers["overview"] = overview([]);
  await open("Assets", /^World/);
  screen.getByText("Nothing was held during this period.");
  await click("One month: What you have");
  expect(settings.period).toBe("month");
  answers["transactions"] = [];
  answers["prices"] = [];
  document.body.innerHTML = "";
  await open("Assets", /^World/);
  const page = within(assetPage());
  await page.findByText("No price yet.");
  expect(page.queryByText(/^Nothing was held/)).toBeNull();
  expect(trading()).toEqual(["Buy"]);
});

it("searches a long list of assets by name or symbol", async () => {
  const more = Array.from({ length: 10 }, (_, index) => ({
    ...{ ...WORLD, id: `m${String(index)}`, name: `Élan ${String(index)}` },
    symbol: `EL${String(index)}`,
  }));
  answers["assets"] = [WORLD, ...more];
  await open("Assets", "New asset");
  await click("Cancel");
  const rows = () =>
    within(screen.getByRole("list", { name: "All assets" }))
      .getAllByRole("button")
      .map(words);
  expect(rows()).toHaveLength(11);
  expect(rows()[0]).toMatch(
    /^World watched WRLD, ETF, EUR For later Tags: .*Fund/,
  );
  await userEvent.type(field("Name or symbol"), "elan 3");
  expect(rows()).toEqual(["Élan 3 EL3, ETF, EUR"]);
  screen.getByText("1 asset found");
  await userEvent.clear(field("Name or symbol"));
  await userEvent.type(field("Name or symbol"), "wrl");
  expect(rows()).toHaveLength(1);
  await userEvent.type(field("Name or symbol"), "x");
  screen.getByText("Nothing found.");
});
