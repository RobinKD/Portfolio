import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";

import App from "../src/App.svelte";
import type { Asset, IndexComparison } from "../src/lib/api";
import { settings } from "../src/lib/settings.svelte";
import { update } from "../src/lib/update.svelte";

const asset = (id: string, name: string): Asset => ({
  ...{ id, name, symbol: null, kind: "etf", currency: "EUR" },
});
const side = (marketValue: string, netGain: string, returnPercent: string) => ({
  ...{ marketValue, netGain, returnPercent },
});
const COMPARISON: IndexComparison = {
  step: 1,
  points: [
    { date: "2024-06-28", value: { portfolio: "1000", twin: "1000" } },
    { date: "2024-06-29", value: { portfolio: "1100", twin: "1150" } },
  ],
  uncertain: false,
  old: [],
  oldRates: [],
  oldOpening: [],
  figures: {
    portfolio: side("1100", "99", "9.9"),
    twin: side("1150", "150", "15"),
    difference: side("-50", "-51", "-5.1"),
  },
  failure: null,
  late: null,
  oldTrades: null,
  leftOut: { short: false, cash: false, items: false, interest: false },
  isEmpty: false,
};
const noPrice = (id: string) => ({
  code: "missing_data",
  missing: [{ kind: "price", asset: id, date: "2024-06-28" }],
});

let watched: string[];
let demo: boolean;
let answer: IndexComparison;
let refusal: unknown;
let calls: [string, unknown][];

const called = (name: string) =>
  calls.filter(([command]) => command === name).map(([, args]) => args);

async function open() {
  const accounts = ["Broker", "Bank"].map((name) => ({
    ...{ id: name.toLowerCase(), name, currency: "EUR" },
  }));
  const answers: Record<string, () => unknown> = {
    app_info: () => ({ name: "Test build", demo }),
    accounts: () => accounts,
    assets: () => [asset("s1", "Share"), asset("s2", "World")],
    links: () => ({ s2: { source: "yahoo", symbol: "WRLD" } }),
    watched: () =>
      watched.map((id) => ({ asset: id, price: null, dayChange: {} })),
    // Shown elsewhere: they have tests of their own.
    overview: () => new Promise(() => undefined),
    allocation: () => new Promise(() => undefined),
    streaks: () => new Promise(() => undefined),
    ranking: () => new Promise(() => undefined),
    risks: () => new Promise(() => undefined),
    fire_start: () => new Promise(() => undefined),
    simulate_fire: () => new Promise(() => undefined),
    update_steps: () => [
      { kind: "prices", asset: "s1" },
      { kind: "prices", asset: "s2" },
    ],
    comparison: () => {
      // eslint-disable-next-line @typescript-eslint/only-throw-error -- Like the commands.
      if (refusal) throw refusal;
      return answer;
    },
  };
  mockIPC((command, args) => {
    calls.push([command, args]);
    return answers[command]?.() ?? [];
  });
  render(App);
  await userEvent.click(
    await screen.findByRole("button", { name: "Analysis" }),
  );
  return screen.findByRole<HTMLSelectElement>("combobox", { name: "Index" });
}
const cells = () =>
  within(screen.getByRole("table", { name: "Comparison with an index" }))
    .getAllByRole("row")
    .map((row) =>
      [...row.children].map((cell) => cell.textContent.trim()).join(" | "),
    );

beforeEach(() => {
  watched = ["s2"];
  demo = false;
  answer = COMPARISON;
  refusal = null;
  calls = [];
  settings.language = "en";
  settings.currency = "EUR";
  settings.automatic = "off";
  settings.account = "";
  settings.index = "";
  settings.period = "all";
  update.failures = [];
});

it("computes and asks for nothing until an index is chosen among those followed", async () => {
  settings.automatic = "on";
  const choice = await open();
  await waitFor(() => {
    expect(update.running).toBe(false);
    expect(called("run_update_step")).toHaveLength(2);
  });
  expect([...choice.options].map(({ text }) => text)).toEqual([
    "None",
    "World",
  ]);
  screen.getByText(/ETF that follows the MSCI World/);
  expect(called("comparison")).toEqual([]);
  expect(called("update_steps")).toEqual([{ currency: "EUR" }]);

  // Then only what this index needs.
  calls = [];
  await userEvent.selectOptions(choice, "World");
  await screen.findByRole("table", { name: "Comparison with an index" });
  await waitFor(() => {
    expect(called("run_update_step")).toEqual([
      {
        step: { kind: "prices", asset: "s2" },
        currency: "EUR",
        index: "s2",
      },
    ]);
  });
  expect(called("update_steps")).toEqual([{ currency: "EUR", index: "s2" }]);
  expect(localStorage.getItem("settings")).toContain('"index":"s2"');
});

it("shows both sides, their difference and what is always to know", async () => {
  await userEvent.selectOptions(await open(), "World");
  await screen.findByText("-€50.00");
  expect(cells()).toEqual([
    " | Your holdings | In the index | Difference",
    "Market value | €1,100.00 | €1,150.00 | -€50.00",
    "Net gain over the whole history | +€99.00 | +€150.00 | -€51.00",
    "Return over the whole history | +9.90% | +15.00% | -5.10%",
  ]);
  screen.getByText(/amount without the fees/);
  screen.getByText(/pays out its dividends is at a disadvantage/);
  screen.getByText(/not investment advice/);
  expect(screen.queryByText(/first known price|old price|Not compared/)).toBe(
    null,
  );
  // Nothing is asked while the updates are only on demand.
  expect(called("update_steps")).toEqual([]);
});

it("follows the account, and says from when it counts and what it leaves out", async () => {
  settings.account = "broker";
  settings.index = "s2";
  watched = [];
  answer = {
    ...COMPARISON,
    late: "2024-06-27",
    oldTrades: { count: 2, date: "2024-06-28", price: "2024-06-10" },
    leftOut: { short: true, cash: true, items: true, interest: true },
  };
  const choice = await open();
  // No longer followed, it stays the chosen one.
  expect(choice.selectedOptions[0]?.text).toBe("World");
  await screen.findByRole("heading", {
    name: "Comparison with an index: Broker",
  });
  await screen.findByText(/index is of Jun 27, 2024/);
  screen.getByText(/index: 2\. The first, of Jun 28.* Jun 10, 2024/);
  screen.getByText(
    /: short sales, cash, property and debts, interest of accounts\./,
  );
  expect(called("comparison")).toEqual([
    {
      account: "broker",
      index: "s2",
      period: { kind: "all", start: settings.start, end: settings.end },
      currency: "EUR",
    },
  ]);
  screen.getByText(/nothing is asked until you use this button/);
});

it("says why there are no figures, and updates on demand", async () => {
  refusal = noPrice("s2");
  await userEvent.selectOptions(await open(), "World");
  await screen.findByText(/World has no price early enough/);
  screen.getByText(/nothing is asked until you use this button/);
  expect(called("update_steps")).toEqual([]);
  refusal = null;
  await userEvent.click(screen.getByRole("button", { name: "Update prices" }));
  await screen.findByRole("table", { name: "Comparison with an index" });
  expect(called("update_steps")).toEqual([{ currency: "EUR", index: "s2" }]);
  expect(screen.queryByText(/early enough/)).toBe(null);
});

it("asks for the missing prices of the holdings, or of an index without a source", async () => {
  watched = ["s1", "s2"];
  answer = {
    ...COMPARISON,
    figures: null,
    failure: noPrice("s1") as IndexComparison["failure"],
  };
  const choice = await open();
  await userEvent.selectOptions(choice, "World");
  await screen.findByText(/Price of .Share/);
  expect(screen.queryByRole("table", { name: /^Comparison/ })).toBe(null);
  refusal = noPrice("s1");
  await userEvent.selectOptions(choice, "Share");
  await waitFor(() => {
    expect(called("comparison")).toHaveLength(2);
  });
  await screen.findByRole("button", { name: /^Enter: Price of Share/ });
});

it("treats a deleted index as none, and says when nothing was held", async () => {
  settings.index = "gone";
  const choice = await open();
  expect(choice.value).toBe("");
  expect(called("comparison")).toEqual([]);
  demo = true;
  answer = { ...COMPARISON, figures: null, points: [], isEmpty: true };
  await userEvent.selectOptions(choice, "World");
  await screen.findByText("No holding to compare in this period.");
});
