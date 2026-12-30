import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import { settings } from "../src/lib/settings.svelte";
import { NO_SHORT } from "./short";

const HOME = {
  id: "h1",
  name: "Home",
  kind: "real_estate",
  debt: false,
  currency: "EUR",
  note: null,
  current: { date: "2022-05-01", amount: "200000", ended: false, old: true },
};
const BOAT = {
  ...HOME,
  id: "b1",
  name: "Boat",
  kind: "vehicle",
  note: "Blue",
  current: { date: "2024-02-01", amount: "0", ended: true, old: false },
};
const LOAN = {
  ...HOME,
  id: "l1",
  name: "Loan",
  kind: "mortgage",
  debt: true,
  currency: "USD",
  current: { date: "2024-05-01", amount: "150.5", ended: false, old: false },
};
const VALUES = [
  { date: "2020-05-01", amount: "180000" },
  { date: "2022-05-01", amount: "200000" },
];
const PERFORMANCE = {
  marketValue: "0",
  investedCapital: "0",
  netGain: "0",
  returnPercent: null,
  realisedGain: "0",
  unrealisedGain: "0",
  fees: "0",
  income: "0",
  incomeTax: "0",
  averageUnitCost: null,
  short: NO_SHORT,
  unrealisedPercent: "25",
  oldRates: [],
};
const OVERVIEW = {
  start: "2020-05-01",
  end: "2024-06-30",
  portfolio: { performance: PERFORMANCE },
  netWorth: {
    worth: {
      total: "199860",
      holdings: "0",
      cash: "0",
      estimated: false,
      manualAssets: "200000",
      debts: "-140",
      shortExchange: "0",
      oldRates: [],
    },
  },
  accounts: [],
  holdings: [],
  oldItems: [{ item: "h1", date: "2022-05-01" }],
  splits: [],
  dividends: [],
};
const series = (value: unknown) => ({
  step: 1,
  points: [
    { date: "2024-06-29", value: null },
    { date: "2024-06-30", value },
  ],
  uncertain: false,
  old: [],
  oldRates: [],
  oldOpening: [],
});
const ID: unknown = expect.stringMatching(/^[0-9a-f-]{36}$/);

/** Commands that change something. */
let calls: [string, unknown][];
/** A command that fails. */
let failing: string;

async function open(items: unknown[], answers: Record<string, unknown> = {}) {
  const all: Record<string, unknown> = {
    app_info: { name: "Test build", demo: true },
    links: {},
    manual_items: items,
    manual_values: VALUES,
    manual_evolution: series("200000"),
    net_worth_evolution: series({ netWorth: "199860", estimated: false }),
    overview: OVERVIEW,
    ...answers,
  };
  mockIPC((command, args) => {
    if (command === failing) throw new Error("no answer");
    if (/^(add|update|set|delete)_/.test(command)) {
      calls.push([command, args]);
      return null;
    }
    return all[command] ?? [];
  });
  render(App);
  await screen.findByRole("heading", { level: 1 });
}

const click = async (name: string, inside: HTMLElement = document.body) => {
  await userEvent.click(within(inside).getByRole("button", { name }));
};
async function type(label: string, text: string) {
  const field = screen.getByLabelText(label);
  await userEvent.clear(field);
  await userEvent.type(field, text);
}
const title = () => screen.getByRole("heading", { level: 1 }).textContent;

beforeEach(() => {
  calls = [];
  failing = "";
  settings.language = "en";
  settings.period = "all";
  settings.currency = "EUR";
  vi.setSystemTime("2024-06-30T12:00:00");
});

it("creates an item with its first value", async () => {
  await open([]);
  await click("Property and debts");
  expect(screen.getByText(/^Nothing yet/)).toBeTruthy();
  await click("New property or debt");
  await type("Name", "Livret");
  await userEvent.selectOptions(screen.getByLabelText("Type"), "savings");
  expect(screen.getByText(/it would count twice/)).toBeTruthy();
  await type("Value", "1,234");
  await click("Save");
  expect(screen.getByRole("alert").textContent).toMatch(/^Value:/);
  expect(calls).toEqual([]);

  await userEvent.selectOptions(screen.getByLabelText("Type"), "loan");
  expect(screen.getByText(/as a positive amount/)).toBeTruthy();
  await type("Still owed", "1234.50");
  await userEvent.selectOptions(
    screen.getByLabelText("Currency: Still owed"),
    "USD",
  );
  await click("Save");
  const item = {
    id: ID,
    name: "Livret",
    kind: "loan",
    currency: "USD",
    note: "",
  };
  const value = { date: "2024-06-30", amount: "1234.50" };
  expect(calls).toEqual([["add_manual_item", { item, value }]]);
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("saves what was corrected after a failed refresh", async () => {
  await open([]);
  await click("Property and debts");
  await click("New property or debt");
  await type("Name", "Flat");
  await type("Value", "20000");
  failing = "manual_items";
  await click("Save");
  await screen.findByRole("alert");
  await type("Value", "200000");
  await type("Date", "2024-06-01");
  failing = "";
  await click("Save");
  expect(screen.queryByRole("dialog")).toBeNull();
  const [first, ...others] = calls;
  expect(first?.[0]).toBe("add_manual_item");
  const value = { date: "2024-06-01", amount: "200000" };
  expect(others).toEqual([
    ["update_manual_item", { item: expect.objectContaining({ id: ID }) }],
    ["set_manual_value", { item: ID, value }],
    ["delete_manual_value", { item: ID, date: "2024-06-30" }],
  ]);
});

it("lists property and debts, and says what is old or over", async () => {
  await open([BOAT, HOME, LOAN]);
  await click("Property and debts");
  const rows = (name: string) =>
    within(screen.getByRole("table", { name }))
      .getAllByRole("rowheader")
      .map((cell) => cell.textContent.trim());
  expect(rows("Property")).toEqual(["Home", "Boat Blue"]);
  expect(rows("Debts")).toEqual(["Loan"]);
  expect(
    screen.getByText("Value of more than a year ago: May 1, 2022"),
  ).toBeTruthy();
  expect(screen.getByText("Sold or closed since Feb 1, 2024")).toBeTruthy();
  expect(screen.getByText("Value of May 1, 2024")).toBeTruthy();
  expect(screen.getByText("$150.50")).toBeTruthy();
});

it("updates a value from the list", async () => {
  await open([HOME]);
  await click("Property and debts");
  await click("Update: Home");
  expect(screen.getByText(/Last value: €200,000.00, May 1, 2022/)).toBeTruthy();
  await type("Value (EUR)", "210 000");
  await click("Save");
  const value = { date: "2024-06-30", amount: "210000" };
  expect(calls).toEqual([["set_manual_value", { item: "h1", value }]]);
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("corrects and deletes the values of an item", async () => {
  await open([HOME]);
  await click("Property and debts");
  await click("Details: Home");
  await screen.findByText("No value before the first known one");
  await click("Edit: May 1, 2020, €180,000.00");
  expect(screen.getByLabelText("Date")).toHaveProperty("disabled", true);
  await type("Value (EUR)", "181000.5");
  await click("Save");
  await click("Delete: May 1, 2022, €200,000.00");
  await click("Delete", screen.getByRole("dialog"));
  expect(calls).toEqual([
    [
      "set_manual_value",
      { item: "h1", value: { date: "2020-05-01", amount: "181000.5" } },
    ],
    ["delete_manual_value", { item: "h1", date: "2022-05-01" }],
  ]);
});

it("ends an item with a zero, unless a later value would count again", async () => {
  await open([LOAN]);
  await click("Property and debts");
  await click("Details: Loan");
  await click("Repaid…");
  await type("Date", "2022-04-30");
  await click("Save");
  expect(screen.getByRole("alert").textContent).toMatch(/^A later value/);
  expect(calls).toEqual([]);
  await type("Date", "2022-05-01");
  await click("Save");
  const value = { date: "2022-05-01", amount: "0" };
  expect(calls).toEqual([["set_manual_value", { item: "l1", value }]]);
});

it("edits and deletes an item, and says what goes with it", async () => {
  await open([HOME]);
  await click("Property and debts");
  await click("Details: Home");
  await click("Edit");
  await userEvent.selectOptions(screen.getByLabelText("Currency"), "USD");
  expect(screen.getByText(/100 EUR will become 100 USD/)).toBeTruthy();
  await click("Save");
  const { id, name, kind } = HOME;
  const item = { id, name, kind, currency: "USD", note: "" };
  expect(calls).toEqual([["update_manual_item", { item }]]);
  await click("Delete");
  const dialog = screen.getByRole("dialog");
  expect(within(dialog).getByText(/“Home” and all its values/)).toBeTruthy();
  await click("Delete", dialog);
  expect(calls[1]).toEqual(["delete_manual_item", { id }]);
});

it("goes back to the list with the back button", async () => {
  await open([HOME]);
  await click("Property and debts");
  await click("Details: Home");
  expect(title()).toBe("Home");
  await waitFor(() => {
    expect(history.state).toBe(2);
  });
  history.back();
  await waitFor(() => {
    expect(title()).toBe("Property and debts");
  });
});

it("shows the parts of the net worth and its old values", async () => {
  await open([HOME, LOAN]);
  const heading = await screen.findByRole("heading", { name: "Net worth" });
  const section = heading.closest("section");
  if (!section) throw new Error("no section");
  const figures = [...section.querySelectorAll("dl > div")].map((figure) =>
    [...figure.children].map((part) => part.textContent.trim()).join(" "),
  );
  expect(figures).toEqual([
    "Total €199,860.00",
    "Holdings €0.00",
    "Cash €0.00",
    "Property €200,000.00",
    "Debts -€140.00",
  ]);
  // With the total, and with its chart.
  const old = "Values of more than a year ago: Home (May 1, 2022)";
  await waitFor(() => {
    expect(screen.getAllByText(old)).toHaveLength(2);
  });
  expect(screen.getByText(/count from their first known value/)).toBeTruthy();
  expect(screen.queryByText(/first known balance on/)).toBeNull();
});
