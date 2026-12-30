/** Hidden amounts: none may be left anywhere, but in what is entered or confirmed. */
import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { tick } from "svelte";
import { beforeEach, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import * as exact from "../src/lib/exact";
import { fire } from "../src/lib/fire.svelte";
import * as format from "../src/lib/format";
import { holdingRow } from "../src/lib/holdings";
import { changeFields } from "../src/lib/merge";
import type { MergeChange } from "../src/lib/api";
import { hideAmounts, privacy } from "../src/lib/privacy.svelte";
import { settings } from "../src/lib/settings.svelte";
import { sync } from "../src/lib/sync.svelte";
import { openFigures } from "./asset";

/** Every amount and quantity of the user has these digits; prices of the market do not. */
const OWN = "7777.77";
const UNITS = "777.7";
const PRICE = "15.25";
const [DAY, END] = ["2024-05-02", "2024-06-28"];

const quiet = { uncertain: false, old: [], oldRates: [], oldOpening: [] };
const byDay = <T>(value: T) => ({
  ...{ step: 1, ...quiet },
  points: [DAY, END].map((date) => ({ date, value })),
});
const outcome = {
  performance: {
    ...{ marketValue: OWN, investedCapital: OWN, netGain: OWN },
    ...{ unrealisedGain: `-${OWN}`, unrealisedPercent: "-12.5" },
    ...{ returnPercent: "12.5", realisedGain: OWN, fees: OWN, income: OWN },
    ...{ incomeTax: OWN, averageUnitCost: OWN, oldRates: [] },
    short: { sold: OWN, averagePrice: OWN, buyBackCost: OWN, costs: OWN },
  },
};
const balance = {
  ...{ account: "a1", currency: "EUR", amount: OWN, tooLarge: false },
  ...{ disputed: null, negative: false, estimated: true, known: DAY },
};
const netWorth = {
  worth: {
    ...{ total: OWN, holdings: OWN, cash: OWN, manualAssets: OWN },
    ...{ debts: `-${OWN}`, shortExchange: OWN, estimated: false },
    oldRates: [],
  },
};
const held = (account: string, asset: string) => ({
  ...{ account, asset, outcome, quantity: UNITS, short: false },
  ...{ price: { date: END, old: false }, oldOpening: null },
  parts: { parts: { asset: OWN, exchangeRate: OWN, oldRates: [] } },
});
const OVERVIEW = {
  ...{ start: DAY, end: END, portfolio: outcome, netWorth },
  accounts: ["a1", "a2"].map((account) => ({
    ...{ account, outcome, cash: [balance], netWorth },
  })),
  holdings: [held("a1", "s1"), held("a1", "s2"), held("a2", "s2")],
  assets: [{ asset: "s2", outcome, held: UNITS, owed: UNITS }],
  oldItems: [],
  splits: [
    {
      ...{ asset: "s1", date: DAY, numerator: "2", denominator: "1" },
      ...{ heldBefore: UNITS, heldAfter: UNITS, owedBefore: "0" },
      owedAfter: "0",
    },
  ],
  dividends: [
    {
      ...{ account: "a1", asset: "s1", exDate: DAY, incomeId: "d1" },
      ...{ quantity: UNITS, owed: false, adjusted: false, amount: OWN },
      ...{ gross: OWN, currency: "EUR", usualTax: null, entered: null },
    },
  ],
};
const TRADE = {
  ...{ id: "t1", account: "a1", asset: "s1", kind: "buy", date: DAY },
  ...{ time: null, quantity: UNITS, unitPrice: OWN, priceCurrency: "EUR" },
  ...{ fee: OWN, feeCurrency: "EUR", note: null },
};
const INCOME = {
  ...{ id: "i1", account: "a1", asset: "s1", kind: "dividend", date: DAY },
  ...{ gross: OWN, tax: OWN, currency: "EUR", note: null },
};
const group = {
  ...{ kind: "asset", id: "s1", value: OWN, share: "100" },
  ...{ returnPercent: "12.5", assets: ["s1"], accounts: ["a1"] },
};
const groups = { all: [group], others: null };
const side = { marketValue: OWN, netGain: OWN, returnPercent: "12.5" };
const ranked = {
  best: [{ asset: "s1", short: false, netGain: OWN, returnPercent: "12.5" }],
  ...{ worst: [], others: [] },
};
const STREAK = { first: "2024-05-01", last: "2024-05-01", months: 1 };
const reached = (annualReturn: string) => ({
  ...{ annualReturn, months: 24, date: "2026-06-28" },
});
const ITEM = {
  ...{ id: "m1", name: "Home", kind: "real_estate", currency: "EUR" },
  ...{ note: null, debt: false },
  current: { date: DAY, amount: OWN, ended: false, old: false },
};
const alert = (id: string, kind: string, threshold: string, value: string) => ({
  alert: {
    ...{ id, kind, threshold, side: "above", paused: false, note: null },
    ...{ asset: kind === "price" ? "s1" : null, currency: "EUR" },
  },
  ...{ adjusted: threshold, now: { reading: { value, reached: true } } },
  ...{ reachedOn: END, unseen: { on: END, value } },
});
const REPLACED = {
  ...{ kind: "transaction", effect: "replaced", currency: null },
  ...{ old: TRADE, new: { ...TRADE, quantity: "7770" } },
  names: ["Broker", "Share"],
} as MergeChange;
const MERGE = {
  counts: [{ kind: "transaction", effect: "replaced", count: 1 }],
  ...{ changes: 1, page: 10, problems: [], lookalikes: [], ahead: null },
};
const ANSWERS: Record<string, unknown> = {
  app_info: { name: "Test build", demo: false },
  accounts: ["Broker", "Other"].map((name, index) => ({
    ...{ id: `a${String(index + 1)}`, name, currency: "EUR" },
  })),
  assets: ["Share", "World"].map((name, index) => ({
    ...{ id: `s${String(index + 1)}`, name, symbol: null, kind: "etf" },
    currency: "EUR",
  })),
  ...{ transactions: [TRADE], incomes: [INCOME], links: {} },
  cash_entries: [
    {
      ...{ id: "c1", account: "a1", kind: "deposit", date: DAY },
      ...{ amount: OWN, currency: "EUR", note: null },
    },
  ],
  cash_balances: [balance],
  overview: OVERVIEW,
  evolution: byDay({
    ...{ marketValue: OWN, investedCapital: OWN, soldShort: OWN },
    ...{ netGain: OWN, returnPercent: "12.5" },
  }),
  net_worth_evolution: byDay({ netWorth: OWN, estimated: false }),
  allocation: {
    ...{ day: END, total: OWN, overall: OWN, ...quiet, oldItems: [] },
    ...{ asset: groups, kind: groups, account: groups, currency: groups },
    shorts: [{ account: "a1", asset: "s2", gain: OWN, buyBackCost: OWN }],
    ...{ debts: `-${OWN}`, negativeCash: `-${OWN}`, shortExchange: OWN },
    ...{ leftOut: [], estimated: false },
  },
  ranking: {
    ...{ start: DAY, end: END, ...quiet, byGain: ranked, byReturn: ranked },
    ...{ withoutReturn: [], leftOut: [], count: 1 },
    ...{ assetsGain: OWN, interest: OWN, netGain: OWN },
  },
  streaks: {
    ...{ current: STREAK, longest: STREAK, failure: null, oldRates: [] },
    lastMonths: Array.from({ length: 12 }, (_, index) => ({
      month: `2024-${String(index + 1).padStart(2, "0")}-01`,
      ...{ purchases: 1, amount: OWN, counts: true },
    })),
  },
  comparison: {
    ...byDay({ portfolio: OWN, twin: OWN }),
    ...{ failure: null, late: null, oldTrades: null, isEmpty: false },
    figures: { portfolio: side, twin: side, difference: side },
    leftOut: { short: false, cash: false, items: false, interest: false },
  },
  risks: {
    findings: [
      {
        ...{ check: "reserve", limit: "6", defaultLimit: "6", minimum: true },
        ...{ assets: [], accounts: [] },
        outcome: {
          ...{ state: "measured", value: "8.5", side: "above" },
          respected: true,
        },
      },
    ],
    ...{ problems: [], ...quiet, estimated: false },
  },
  fire_start: {
    ...{ withoutGoods: OWN, withGoods: OWN, goods: OWN, debts: `-${OWN}` },
    ...{ estimated: false, ...quiet, oldItems: [] },
  },
  simulate_fire: {
    ...{ fromMonthly: OWN, monthly: OWN, target: OWN },
    outlook: {
      ...{ lower: reached("3"), entered: reached("5"), higher: reached("8") },
      points: [DAY, "2026-06-28"].map((date) => ({
        ...{ date, lower: OWN, entered: OWN, higher: OWN },
      })),
    },
  },
  alerts: [
    alert("n1", "value", OWN, "7777.99"),
    alert("n2", "price", PRICE, "15.5"),
  ],
  manual_items: [ITEM],
  manual_values: [DAY, END].map((date) => ({ date, amount: OWN })),
  manual_evolution: byDay(OWN),
  watched: [
    {
      asset: "s2",
      price: { asset: "s2", date: END, price: PRICE, fetched: true },
      dayChange: { percent: "1.5" },
    },
  ],
  prices: [{ asset: "s1", date: END, price: PRICE, fetched: false }],
  price_evolution: {
    ...{ prices: byDay(PRICE), adjusted: false, late: null },
    trades: [
      {
        ...{ date: END, time: null, kind: "buy", quantity: UNITS },
        ...{ unitPrice: OWN, entered: { price: OWN, currency: "USD" } },
      },
    ],
  },
  exchange_rates: [{ date: END, usdPerEur: "1.125", fetched: true }],
  merge_changes: [REPLACED],
};

/** The shape of a drawing, which stays, and what the style sheet looks at. */
const SHAPE =
  /^(d|x|y|[xy][12]|c[xy]|transform|style|class|width|height|viewBox)$/;
/** An amount with its currency, even rounded, or the digits of an own one. */
const AMOUNT = /[€$]\s?[\d.]|\d[KM]?\s?[€$]|7,?77|7\.8K/;

/** The prices of the market of this test, which stay. */
const MARKET = /€1\d\.\d\d(?!\d)/g;

/** Every text, attribute and field of the page. */
function texts(): string[] {
  const all: string[] = [document.title];
  const nodes = document.createTreeWalker(
    document.documentElement,
    NodeFilter.SHOW_ALL,
  );
  for (let node = nodes.nextNode(); node; node = nodes.nextNode()) {
    if (node instanceof Element) {
      for (const { name, value } of node.attributes)
        if (!SHAPE.test(name)) all.push(value);
      if (node instanceof HTMLInputElement) all.push(node.value);
    } else all.push(node.nodeValue ?? "");
  }
  return all.map((text) => text.trim());
}
const own = () =>
  texts().filter((text) => AMOUNT.test(text.replaceAll(MARKET, "")));

/** What is told does not depend on the text of an amount. */
const told = () => document.querySelectorAll("dt, li, tr, p").length;

/** The place shows amounts. Once they are hidden, only these prices of the market are left. */
async function expectHidden(place: string, ...prices: string[]) {
  await waitFor(() => {
    expect(own().length, `${place}: nothing to hide`).toBeGreaterThan(0);
  });
  const before = told();
  hideAmounts(true);
  await tick();
  expect(told(), place).toBe(before);
  expect(own(), place).toEqual([]);
  const left = texts().flatMap((text) => text.match(MARKET) ?? []);
  expect([...new Set(left)].sort(), place).toEqual(prices);
  hideAmounts(false);
  await tick();
}

const button = (name: string | RegExp, index = 0) => {
  const found = screen.getAllByRole("button", { name })[index];
  if (!found) throw new Error(String(name));
  return found;
};
const click = (name: string | RegExp, index?: number) =>
  userEvent.click(button(name, index));
const close = () => click(/^(Close|Cancel)$/);
const choose = (label: string, value: string) =>
  userEvent.selectOptions(screen.getByLabelText(label), value);
/** The prices that the home tells: a watched asset and an alert. */
const HOME = ["€15.25", "€15.50"];
/** Those of the chart of an asset and of its axis. */
const PRICES = ["€13.00", "€14.00", "€15.00", "€15.25", "€16.00", "€17.00"];
/** The home stays behind the page of an asset. */
const BOTH = [...new Set([...HOME, ...PRICES])].sort();

async function open(isPhone = false) {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: isPhone && query.includes("width <"),
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  }));
  mockIPC((command) => ANSWERS[command] ?? []);
  render(App);
  await screen.findByRole(isPhone ? "list" : "table", { name: "Holdings" });
}

beforeEach(() => {
  localStorage.clear();
  hideAmounts(false);
  Object.assign(settings, {
    ...{ language: "en", currency: "EUR", automatic: "off", gains: "money" },
    ...{ account: "", index: "s2", period: "all", mood: "off" },
    ...{ start: DAY, end: END, transactions: "list", background: "off" },
    goals: { EUR: OWN, USD: "" },
  });
  fire.amounts.EUR = { start: "", saving: OWN, expenses: OWN };
  Object.assign(sync, { state: null, received: null, failure: null });
});

it("leaves no amount on the home, on a phone and in a wide window", async () => {
  await open(true);
  await screen.findByText(/^Market value: from/);
  await expectHidden("home", ...HOME);
  await click("Show as table");
  await expectHidden("table of the chart", ...HOME);
  await choose("Chart", "worth");
  await expectHidden("table of the net worth", ...HOME);
});

it("leaves no amount in what the home opens", async () => {
  await open();
  await expectHidden("wide home", ...HOME);
  await click("See all the figures");
  await expectHidden("all the figures", ...HOME);
  await close();
  await click(/^Details: World/);
  await screen.findByRole("slider");
  await expectHidden("shared asset", ...BOTH);
  await openFigures();
  await click(/^Details: Broker/);
  const details = await screen.findByRole("region", { name: "World, Broker" });
  await within(details).findByRole("slider");
  await expectHidden("holding", ...BOTH);
});

it("leaves no amount in the analysis, but in the field being typed in", async () => {
  await open();
  await click("Analysis");
  await screen.findByRole("heading", { name: "Estimate" });
  await screen.findByRole("radiogroup");
  await expectHidden("analysis");
  for (const table of screen.getAllByRole("button", { name: "Show as table" }))
    await userEvent.click(table);
  await expectHidden("tables of the analysis");

  hideAmounts(true);
  const goal = screen.getByLabelText<HTMLInputElement>(/^Goal per month/);
  await waitFor(() => {
    expect(goal.value).toBe(format.HIDDEN);
  });
  await userEvent.click(goal);
  expect(goal.value).toBe(OWN);
  await userEvent.type(goal, "1");
  expect(settings.goals.EUR).toBe(`${OWN}1`);
  await userEvent.tab();
  expect(goal.value).toBe(format.HIDDEN);
  expect(settings.goals.EUR).toBe(`${OWN}1`);
});

it("leaves no amount in the other sections", async () => {
  await open();
  await click("Operations");
  await expectHidden("operations");
  await click("Accounts");
  await expectHidden("accounts and cash");
  await click("Alerts");
  await expectHidden("alerts", ...HOME);
  await click("Property and debts");
  await expectHidden("property");
  await click("Details: Home");
  await screen.findByRole("slider");
  await expectHidden("values of a thing");
  await click("Show as table");
  await expectHidden("table of its values");
  await click("Assets");
  await click(/^Share/);
  await screen.findByRole("slider");
  await expectHidden("prices of an asset", ...PRICES);
  await click("Show as table");
  hideAmounts(true);
  await tick();
  expect(own()).toEqual([]);
  hideAmounts(false);
  await click("Show as chart");
  // The mark of a purchase is on the line, not at what it cost.
  const mark = () => document.querySelector(".trade")?.outerHTML;
  const before = mark();
  hideAmounts(true);
  await tick();
  expect(before).toBeDefined();
  expect(mark()).not.toBe(before);
});

it("shows what a synchronisation replaced without its amounts", async () => {
  await open();
  const last = { number: 9, id: "p", device: "Phone", isIncoming: false };
  sync.state = {
    ...{ devices: [], unreachable: null, pairing: null, paired: null },
    ...{ activity: null, last: { ...last, merge: 1, error: null } },
  };
  sync.received = { number: 9, merge: MERGE as never };
  const notice = within(await screen.findByLabelText("Synchronisation"));
  await userEvent.click(notice.getByRole("button", { name: "Details" }));
  await screen.findByText(/^Quantity/);
  await expectHidden("synchronisation", ...HOME);
  hideAmounts(true);
  // Found by the amounts, although both are dots.
  const [row, ...others] = changeFields(REPLACED);
  expect(others).toEqual([]);
  expect(row).toEqual({
    ...{ label: "Quantity", old: format.HIDDEN, new: format.HIDDEN },
  });
  expect(changeFields(REPLACED, true)[0]?.new).toBe("7,770");
});

it("keeps the amounts of what is entered or confirmed", async () => {
  await open();
  hideAmounts(true);
  const dialog = () => screen.getByRole("dialog").textContent;
  await click("1 dividend to confirm");
  expect(dialog()).toContain("€7,777.77");
  await close();
  await click("1 split waits for your answer");
  expect(dialog()).toContain(UNITS);
  await close();
  await click("Operations");
  await click(/^Edit: Purchase/);
  expect(screen.getByLabelText<HTMLInputElement>("Quantity").value).toBe(UNITS);
  await close();
  await click(/^Delete: Purchase/);
  expect(dialog()).toContain(UNITS);
  await close();
  await click("Accounts");
  await click(/^Delete: Deposit/);
  expect(dialog()).toContain("€7,777.77");
  await close();
  await click("Alerts");
  await click(/^Delete: .*••••/);
  expect(dialog()).toContain("€7,777.77");
  await close();
  await click("Property and debts");
  await click("Details: Home");
  await click(/^Delete: Jun/);
  expect(dialog()).toContain("€7,777.77");
});

it("does not tell that a single unit is held", () => {
  const holding = { ...held("a1", "s1"), quantity: "1" } as never;
  const detail = () => holdingRow(holding, OVERVIEW as never, true).detail;
  expect(detail()).toBe("1 unit");
  hideAmounts(true);
  expect(detail()).toBe("•••• units");
});

it("hides with the eye or the setting, and remembers it from the start", async () => {
  await open();
  const name = "Hide the amounts";
  const eye = button(name);
  expect(eye.ariaPressed).toBe("false");
  await userEvent.click(eye);
  expect(eye.ariaPressed).toBe("true");
  button("Market value: ••••. Show in dollars");
  vi.resetModules();
  const again = await import("../src/lib/privacy.svelte");
  expect(again.privacy.hidden).toBe(true);
  await click("Settings");
  await userEvent.click(screen.getByRole("checkbox", { name }));
  expect(privacy.hidden).toBe(false);
  expect(localStorage.getItem("hideAmounts")).toBe("no");
});

it("hides in one place, with the same dots for any amount", () => {
  hideAmounts(true);
  const scale = { exponent: 1, magnitude: 2 };
  const rule = { side: "above", threshold: "1", currency: "EUR" } as const;
  const all = [
    format.formatMoney("-1", "EUR", "en"),
    format.formatGain("123456", "EUR", "en"),
    format.formatWhole("1", "EUR", "en"),
    format.formatPrice("1", "USD", "fr"),
    format.formatUnitCost("1", "EUR", "en"),
    format.formatHeld("1", "en"),
    format.formatQuantity("1", "en"),
    format.formatTick("100", "EUR", scale, "en"),
    format.formatCompared("1", rule, "en"),
  ];
  expect(new Set(all)).toEqual(new Set([format.HIDDEN]));
  expect(format.formatPercent("1", "en")).toBe("+1.00%");
  expect(format.formatTick("100", "percent", scale, "en")).toBe("100%");
  expect(format.formatNumber("1.5", "en")).toBe("1.5");
  expect(exact.formatMoney("1", "EUR", "en")).toBe("€1.00");
});
