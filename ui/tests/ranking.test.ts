import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";

import App from "../src/App.svelte";
import type { Ranking } from "../src/lib/ranking";
import { settings } from "../src/lib/settings.svelte";

const NAMES = ["World", "Owed", "Lost", "Paid", "\u202Eelbat", "Lost"];
const ASSETS = NAMES.map((name, index) => ({
  ...{ id: `s${String(index)}`, name, symbol: null },
  ...{ kind: "etf", currency: "EUR" },
}));
const ACCOUNTS = ["Broker", "Second"].map((name, index) => ({
  ...{ id: `a${String(index)}`, name, currency: "EUR" },
}));
const ranked = (
  index: number,
  netGain: string,
  returnPercent: string | null,
  short = false,
) => ({ asset: `s${String(index)}`, short, netGain, returnPercent });
const world = ranked(0, "300", "3");
const owed = ranked(1, "25.004", "25", true);
const lost = ranked(2, "-20", "-20");
const paid = ranked(3, "3", null);
const FOUND: Ranking = {
  ...{ start: "2025-01-01", end: "2025-03-31" },
  byGain: { best: [world, owed, paid], worst: [lost], others: ["s4"] },
  byReturn: { best: [owed, world], worst: [lost], others: [] },
  ...{ withoutReturn: [paid], leftOut: [], count: 5 },
  ...{ assetsGain: "308.004", interest: "4", netGain: "312.004" },
  ...{ uncertain: false, old: [], oldOpening: [], oldRates: [] },
};

let found: Ranking;
let failure: object | null;
let asked: unknown[];

async function open() {
  mockIPC((command, args) => {
    if (command === "ranking") {
      asked.push(args);
      if (failure) throw Object.assign(new Error(), failure);
      return found;
    }
    if (command === "accounts") return ACCOUNTS;
    if (command === "assets") return ASSETS;
    if (command === "app_info") return { name: "Test build", demo: false };
    // Shown elsewhere: they have tests of their own.
    return /^(overview|allocation|streaks|risks|fire_start)$/.test(command)
      ? new Promise(() => undefined)
      : [];
  });
  render(App);
  await userEvent.click(await screen.findByRole("button", { name: /^Analys/ }));
}
const text = (element: Element) =>
  element.textContent.replace(/\s+/g, " ").trim();
const rows = async (name: string) => {
  const table = await screen.findByRole("table", { name });
  const cells = (row: HTMLElement) => [...row.children].map(text).join(" ");
  return within(table).getAllByRole("row").slice(1).map(cells);
};
const sums = () => [...document.querySelectorAll(".summary > div")].map(text);

beforeEach(() => {
  localStorage.clear();
  Object.assign(settings, {
    ...{ language: "en", currency: "EUR", automatic: "off" },
    ...{ account: "", index: "", period: "year_to_date" },
  });
  found = structuredClone(FOUND);
  failure = null;
  asked = [];
});

it("shows both ends by gain, then by return without asking again", async () => {
  await open();
  expect(await rows("Best")).toEqual([
    "World +€300.00 +3.00%",
    "Owed with a short sale +€25.00 +25.00%",
    "Paid +€3.00 –",
  ]);
  expect(await rows("Worst")).toEqual(["Lost -€20.00 -20.00%"]);
  screen.getByText("Between both lists: 1 (\u2068elbat\u2069).");
  screen.getByText(/^Without a return, because no capital .*Paid/);
  screen.getByText("From Jan 1, 2025 to Mar 31, 2025");
  expect(sums()).toEqual([
    "Assets with a known result (5) +€308.00",
    "Interest of the accounts +€4.00",
    "Net gain since January 1 +€312.00",
  ]);
  const order = screen.getByRole("combobox", { name: "Order by" });
  await userEvent.selectOptions(order, "Return");
  expect(await rows("Best")).toEqual([
    "Owed with a short sale +€25.00 +25.00%",
    "World +€300.00 +3.00%",
  ]);
  expect(asked).toHaveLength(1);
});

it("does not deny a gain that has no return", async () => {
  const none = { best: [], worst: [], others: [] };
  Object.assign(found, {
    ...{ byGain: { ...none, best: [paid] }, byReturn: none },
    ...{ count: 1, assetsGain: "3", interest: "0", netGain: "3" },
  });
  await open();
  expect(await rows("Best")).toEqual(["Paid +€3.00 –"]);
  screen.getByText("No asset with a loss.");
  const order = screen.getByRole("combobox", { name: "Order by" });
  await userEvent.selectOptions(order, "Return");
  screen.getByText("No asset with a positive return.");
  screen.getByText("No asset with a negative return.");
  expect(screen.queryByText("No asset with a gain.")).toBe(null);
});

it("follows the account, the currency and the period", async () => {
  Object.assign(settings, { account: "a1", currency: "USD" });
  await open();
  await screen.findByRole("heading", { name: /^Best and worst.*Second/ });
  const name = "One month: Best and worst assets";
  await userEvent.click(screen.getByRole("button", { name }));
  await waitFor(() => {
    expect(asked).toHaveLength(2);
  });
  expect(asked[1]).toMatchObject({
    ...{ account: "a1", currency: "USD", period: { kind: "month" } },
  });
  expect(settings.period).toBe("month");
});

it("tells what has no result and why, with assets of the same name", async () => {
  const missing = [{ kind: "price" as const, asset: "s2", date: "2025-03-31" }];
  const error = { code: "missing_data" as const, missing };
  Object.assign(found, {
    ...{ interest: null, netGain: null },
    leftOut: [
      ...[2, 5].map((index) => ({ asset: `s${String(index)}`, error })),
      { asset: null, error: { code: "overflow" } },
    ],
  });
  await open();
  await rows("Best");
  screen.getByRole("button", { name: /^Enter: Price of Lost/ });
  screen.getByText("\u2068Lost\u2069: Data missing");
  screen.getByText(/^Interest of the accounts: ./);
  expect(sums().at(-1)).toBe("Net gain since January 1 Data missing");
});

it("says so in French when there is nothing to rank, or an error", async () => {
  settings.language = "fr";
  const none = { best: [], worst: [], others: [] };
  Object.assign(found, { count: 0, byGain: none, byReturn: none });
  await open();
  await screen.findByText("Aucun actif n’était détenu pendant cette période.");
  failure = { code: "invalid_period" };
  const month = "Un mois : Meilleurs et moins bons actifs";
  await userEvent.click(screen.getByRole("button", { name: month }));
  await screen.findByRole("alert");
});
