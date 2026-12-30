import { mockIPC } from "@tauri-apps/api/mocks";
import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import App from "../src/App.svelte";
import type { Income, Transaction } from "../src/lib/api";
import { describeError } from "../src/lib/errors";
import { en } from "../src/lib/messages/en";
import { fr } from "../src/lib/messages/fr";
import { settings } from "../src/lib/settings.svelte";
import { NO_SHORT } from "./short";
import { openFigures } from "./asset";

const user = userEvent.setup();

const trade = (
  id: string,
  kind: Transaction["kind"],
  date: string,
  quantity: string,
): Transaction => ({
  id,
  account: "a1",
  asset: "s1",
  kind,
  date,
  time: null,
  quantity,
  unitPrice: "100",
  priceCurrency: "EUR",
  fee: "0",
  feeCurrency: "EUR",
  note: null,
});
const FEE: Income = {
  id: "i1",
  account: "a1",
  asset: "s1",
  kind: "borrow_fee",
  date: "2024-01-20",
  gross: "3.5",
  tax: "0",
  currency: "EUR",
  note: null,
};

/** 10 units sold short at 100, whose price is now 130: a loss of 300, without other holdings. */
const PERFORMANCE = {
  marketValue: "-300",
  investedCapital: "0",
  netGain: "-303.5",
  returnPercent: "-30.35",
  realisedGain: "0",
  unrealisedGain: "-300",
  unrealisedPercent: "-30",
  fees: "0",
  income: "0",
  incomeTax: "0",
  averageUnitCost: null,
  short: {
    sold: "1000",
    averagePrice: "100",
    buyBackCost: "1300",
    costs: "3.5",
  },
  oldRates: [],
};
const HOLDING = {
  account: "a1",
  asset: "s1",
  quantity: "10",
  short: true,
  price: { date: "2024-06-28", old: false },
  parts: null,
  outcome: { performance: PERFORMANCE } as object,
};
const PROPOSED = {
  account: "a1",
  asset: "s1",
  exDate: "2024-05-06",
  quantity: "10",
  owed: true,
  adjusted: false,
  amount: "0.5",
  gross: "5",
  currency: "EUR",
  usualTax: null,
  entered: null,
};
const overview = (holding = HOLDING, shortExchange = "-4.5") => ({
  start: "2024-01-02",
  end: "2024-06-30",
  portfolio: holding.outcome,
  netWorth: {
    worth: {
      total: "4695.5",
      holdings: "-300",
      cash: "5000",
      property: "0",
      debts: "0",
      shortExchange: shortExchange,
      oldRates: [],
      estimated: false,
    },
  },
  accounts: [
    { account: "a1", outcome: holding.outcome, cash: [], netWorth: null },
  ],
  holdings: [holding],
  oldItems: [],
  splits: [],
  dividends: [] as object[],
});
const series = (value: object) => ({
  step: 1,
  points: [
    { date: "2024-06-29", value },
    { date: "2024-06-30", value },
  ],
  uncertain: false,
  old: [],
  oldRates: [],
  oldOpening: [],
});

let trades: Transaction[];
let incomes: Income[];
let answers: Record<string, (args: never) => unknown>;
/** Names of the commands that change something, and what they got. */
let saved: [string, unknown][];
const save = (command: string) => (args: unknown) => {
  saved.push([command, args]);
  return null;
};

beforeEach(() => {
  localStorage.clear();
  Object.assign(settings, { language: "en", updated: "", automatic: "off" });
  Object.assign(settings, { currency: "EUR", transactions: "calendar" });
  saved = [];
  trades = [trade("t1", "short_sell", "2024-01-15", "10")];
  incomes = [FEE];
  answers = {
    app_info: () => ({ name: "Test build", demo: true }),
    accounts: () => [{ id: "a1", name: "Broker", currency: "EUR" }],
    assets: () => [
      { id: "s1", name: "World", symbol: null, kind: "etf", currency: "EUR" },
    ],
    links: () => ({}),
    transactions: () => trades,
    incomes: () => incomes,
    overview: () => overview(),
    evolution: () =>
      series({
        marketValue: "-300",
        investedCapital: "0",
        soldShort: "1000",
        netGain: "-303.5",
        returnPercent: "-30.35",
      }),
    price_evolution: () => ({
      prices: {
        ...series({}),
        points: [
          { date: "2024-01-14", value: "101" },
          { date: "2024-01-15", value: "100" },
        ],
      },
      trades: trades.map((entry) => ({ ...entry, entered: null })),
      adjusted: false,
    }),
    held_units: () => ({ quantity: "10", short: true }),
    save_transaction: save("save_transaction"),
    save_with_sales: save("save_with_sales"),
    save_income: save("save_income"),
    confirm_dividends: save("confirm_dividends"),
  };
});

async function open(section?: string) {
  mockIPC((command, args) => answers[command]?.(args as never) ?? []);
  render(App);
  await screen.findByRole("navigation");
  if (section) await click(section);
}

function front(): HTMLElement {
  const last = screen.getAllByRole("dialog").at(-1);
  if (!last) throw new Error("no dialog");
  return last;
}
async function click(name: string | RegExp, inside = document.body) {
  await user.click(await within(inside).findByRole("button", { name }));
}
async function type(label: string, text: string) {
  const field = within(front()).getByLabelText(label);
  await user.clear(field);
  await user.type(field, text);
}
const choose = (label: string, option: string) =>
  user.selectOptions(within(front()).getByLabelText(label), option);
const optionsOf = (label: string) =>
  within(within(front()).getByLabelText(label))
    .getAllByRole("option")
    .map((option) => option.textContent.trim());

describe("a position sold short", () => {
  it("has a badge and its own figures, never a bare negative quantity", async () => {
    await open();
    const details = await screen.findByRole("button", {
      name: "Details: World, short, Broker, 10 to buy back",
    });
    const row = screen.getByRole("row", { name: /^World/ });
    within(row).getByText("short");
    within(row).getByText("Broker, 10 to buy back");
    // In the row, and next to the account.
    const note = "Sold short: €1,000.00, cost to buy back: €1,300.00";
    expect(screen.getAllByText(note).length).toBeGreaterThan(0);
    // No capital was invested: a dash, not zero.
    within(row).getByText("–");
    screen.getByText("Exchange rate on short sales");
    screen.getByText(/gained or lost/);

    await user.click(details);
    const page = within(await openFigures());
    expect(page.getAllByText("short").length).toBeGreaterThan(0);
    const dialog = page.getByRole("region", { name: "World, Broker" });
    const figure = (label: string) =>
      within(dialog)
        .getByText(label, { selector: "dt" })
        .nextElementSibling?.textContent.trim();
    expect(figure("Units to buy back")).toBe("10");
    expect(figure("Average sale price")).toBe("€100.00");
    expect(figure("Sold short")).toBe("€1,000.00");
    expect(figure("Cost to buy back today")).toBe("€1,300.00");
    expect(figure("Value counted (unrealised gain)")).toBe("-€300.00");
    expect(figure("Return since the short sale")).toMatch(/30/);
    expect(figure("Borrowing fees and dividends owed")).toBe("€3.50");
    expect(within(dialog).queryByText("Invested capital")).toBeNull();
    within(dialog).getByText(/the loss can exceed the amount sold/);

    await click("Buy back all");
    expect(within(front()).getByLabelText("Type")).toHaveProperty(
      "value",
      "buy_back",
    );
    expect(within(front()).getByLabelText("Quantity")).toHaveProperty(
      "value",
      "10",
    );
    await type("Unit price", "130");
    await click("Save", front());
    expect(saved).toMatchObject([
      ["save_transaction", { transaction: { kind: "buy_back" } }],
    ]);
  });

  it("names its gain and its return after the short sale, not a purchase", async () => {
    const held = {
      ...HOLDING,
      account: "a2",
      short: false,
      outcome: {
        performance: {
          ...PERFORMANCE,
          investedCapital: "500",
          short: NO_SHORT,
        },
      },
    };
    const both = {
      performance: { ...PERFORMANCE, investedCapital: "500" },
    };
    answers["overview"] = () => ({
      ...overview(),
      portfolio: both,
      holdings: [HOLDING, held],
      assets: [],
    });
    await open();
    const table = await screen.findByRole("table", { name: "Holdings" });
    const labels = within(table)
      .getAllByRole("row")
      .slice(1)
      .map((row) =>
        within(row)
          .getAllByRole("cell")
          .map((cell) => cell.dataset["label"])
          .slice(2, 4),
      );
    // On a phone, each value has its own name.
    expect(labels).toEqual([
      ["Unrealised gain (since the short sale)", "Return since the short sale"],
      ["Unrealised gain (since purchase)", "Return since purchase"],
    ]);
    const mixed = "Return since purchase or short sale";
    // Short above its column, in full in its hint and in the figures.
    const column = within(table).getByRole("columnheader", {
      name: "Gain in %",
    });
    expect(column.title).toBe(mixed);
    await click("See all the figures");
    screen.getByText(mixed, { selector: "dt" });
  });

  it("tells how to correct units both held and sold short", async () => {
    const error = {
      code: "buy_while_short",
      account: "a1",
      asset: "s1",
      date: "2024-02-01",
    };
    const broken = { ...HOLDING, quantity: null, outcome: { error } };
    answers["overview"] = () => overview(broken as never);
    await open();
    await user.click(
      await screen.findByRole("button", { name: /^Details: World/ }),
    );
    await screen.findByText(
      /^In Operations, correct or delete .* its type, date/,
    );
  });

  it("offers the right correction when too much is bought back", async () => {
    const error = {
      code: "over_buy_back",
      account: "a1",
      asset: "s1",
      date: "2024-02-01",
    };
    const broken = { ...HOLDING, quantity: null, outcome: { error } };
    answers["overview"] = () => overview(broken as never);
    const sale = trade("t2", "buy_back", "2024-02-01", "12");
    answers["blockers"] = () => ({ own: null, sales: [{ sale, held: "10" }] });
    await open();
    await user.click(
      await screen.findByRole("button", { name: /^Details: World/ }),
    );
    await click("Correct the buy backs");
    const dialog = await screen.findByRole("dialog", {
      name: "Buy backs to change as well",
    });
    within(dialog).getByText("Buy back of 12 at €100.00");
    within(dialog).getByText(/buy back more than the account sold short/);
    expect(within(dialog).queryByText(/sales/)).toBeNull();
  });
});

describe("the forms", () => {
  it("explain a short sale and warn about its loss", async () => {
    await open("Operations");
    await click("Add");
    await click("A purchase");
    expect(optionsOf("Type")).toEqual([
      "Purchase",
      "Sale",
      "Short sale",
      "Buy back",
    ]);
    expect(within(front()).queryByText(/borrowed/)).toBeNull();
    await choose("Type", "Short sale");
    within(front()).getByText(/borrowed .* loss can exceed .* not investment/);
    expect(within(front()).queryByRole("button", { name: /all$/ })).toBeNull();
    await choose("Type", "Buy back");
    await click("Buy back all", front());
    const quantity = within(front()).getByLabelText("Quantity");
    expect(quantity).toHaveProperty("value", "10");
    // Nothing is held, so there is nothing to sell.
    await choose("Type", "Sale");
    await click("Sell all", front());
    await waitFor(() => {
      expect(quantity).toHaveProperty("value", "0");
    });
  });

  it("offer the costs only once something was sold short", async () => {
    incomes = [];
    trades = [trade("t1", "buy", "2024-01-15", "10")];
    await open("Operations");
    await click("Add");
    await click("A dividend or interest");
    expect(optionsOf("Type")).toEqual(["Dividend", "Interest"]);
  });

  it("take a cost as one amount, without tax", async () => {
    await open("Operations");
    await click("Add");
    await click("A dividend or interest");
    await choose("Type", "Borrowing fee");
    expect(within(front()).queryByLabelText(/^Tax/)).toBeNull();
    within(front()).getByText(/What your broker asks for lending/);
    await type("Date", "2024-02-01");
    await type("Amount", "4.25");
    await click("Save", front());
    const income = { kind: "borrow_fee", asset: "s1", gross: "4.25", tax: "0" };
    expect(saved).toMatchObject([["save_income", { income }]]);
  });

  it("propose a cost for what was sold short", async () => {
    const named = (id: string, name: string) => ({ id, name, currency: "EUR" });
    answers["accounts"] = () => [named("a0", "Bank"), named("a1", "Broker")];
    answers["assets"] = () =>
      [named("s0", "Alpha"), named("s1", "World")].map((asset) => ({
        ...asset,
        symbol: null,
        kind: "etf",
      }));
    await open("Operations");
    await click("Add");
    await click("A dividend or interest");
    await choose("Type", "Borrowing fee");
    expect(optionsOf("Asset")).toEqual(["World"]);
    await type("Amount", "4.25");
    await click("Save", front());
    const income = { kind: "borrow_fee", account: "a1", asset: "s1" };
    expect(saved).toMatchObject([["save_income", { income }]]);
  });

  it("confirm a dividend owed to the lender as a cost", async () => {
    answers["overview"] = () => ({ ...overview(), dividends: [PROPOSED] });
    await open();
    await click("1 dividend to confirm");
    screen.getByText(/^To pay to the lender/);
    await click(/^Confirm…/);
    within(front()).getByText(/^To pay to the lender/);
    expect(within(front()).queryByLabelText(/^Tax/)).toBeNull();
    await click("Confirm", front());
    const dividends = [{ owed: true, gross: "5", tax: "0" }];
    expect(saved).toMatchObject([["confirm_dividends", { dividends }]]);
  });
});

describe("the calendar and the charts", () => {
  it("mark short sales and their costs apart", async () => {
    await open("Operations");
    await click(/^Saturday, January 20, 2024.*1 borrowing fee/);
    screen.getByText("€3.50 paid");
    await click(/^Monday, January 15, 2024.*1 short sale/);
    screen.getByRole("button", {
      name: "Edit: Short sale, 10 × World, Jan 15, 2024",
    });
    expect(document.querySelector(".mark.short_sell")).toBeTruthy();
    expect(document.querySelector(".mark.borrow_fee")).toBeTruthy();
  });

  it("compare the value with the amount sold short", async () => {
    await open();
    const slider = await screen.findByRole("slider");
    const spoken = slider.getAttribute("aria-valuetext");
    expect(spoken).toContain("Sold short €1,000.00");
    expect(spoken).not.toContain("Invested capital");
  });
});

describe("the cash next to a short sale", () => {
  it("has no line of its own without an effect of the exchange rate", async () => {
    // What a calculation can leave in the last decimals.
    answers["overview"] = () =>
      overview(HOLDING, "0.0000000000000000000000001");
    await open();
    await screen.findByText("Net worth", { selector: "h2" });
    expect(screen.queryByText("Exchange rate on short sales")).toBeNull();
    expect(screen.queryByText(/gained or lost/)).toBeNull();
  });

  it("says what a balance leaves out while units are owed on its day", async () => {
    const asked: unknown[] = [];
    answers["held_units"] = (args: { date: string }) => {
      asked.push(args);
      const isOpen = args.date < "2024-03-01";
      return { quantity: isOpen ? "10" : "0", short: isOpen };
    };
    await open("Accounts");
    await click("Add cash");
    const hint = /without the money received from it/;
    // Today, everything is bought back.
    await waitFor(() => {
      expect(asked).toHaveLength(1);
    });
    expect(screen.queryByText(hint)).toBeNull();
    const day = within(front()).getByLabelText("Date");
    await fireEvent.input(day, { target: { value: "2024-02-01" } });
    await screen.findByText(hint);
    // Before the sale, there is nothing to ask.
    await fireEvent.input(day, { target: { value: "2024-01-14" } });
    await waitFor(() => {
      expect(screen.queryByText(hint)).toBeNull();
    });
    expect(asked).toHaveLength(2);
    await fireEvent.input(day, { target: { value: "2024-02-01" } });
    await screen.findByText(hint);
    await choose("Type", "Deposit");
    await waitFor(() => {
      expect(screen.queryByText(hint)).toBeNull();
    });
  });
});

describe("a refused operation", () => {
  it.each([
    ["buy_while_short", "choose “Buy back”", "« Rachat à découvert »"],
    ["short_while_held", "choose “Sale”", "« Vente »"],
    ["over_buy_back", "bought back than “Broker” sold", "le rachat de World"],
  ])("names the right one: %s", (code, english, french) => {
    const names = { account: () => "Broker", asset: () => "World" };
    const error = { code, account: "a1", asset: "s1", date: "2024-01-02" };
    expect(describeError(error, en, "en", names)).toContain(english);
    expect(describeError(error, fr, "fr", names)).toContain(french);
  });
});

it("has the figures of a portfolio without short sales as before", async () => {
  incomes = [];
  trades = [trade("t1", "buy", "2024-01-15", "10")];
  const performance = { ...PERFORMANCE, short: NO_SHORT };
  const holding = { ...HOLDING, short: false, outcome: { performance } };
  answers["overview"] = () => ({ ...overview(holding), netWorth: null });
  answers["evolution"] = () => series({ ...performance, soldShort: "0" });
  await open();
  await user.click(
    await screen.findByRole("button", { name: /^Details: World/ }),
  );
  const page = within(await openFigures());
  expect(screen.queryByText(/short/i)).toBeNull();
  page.getByText("Invested capital", { selector: "dt" });
  page.getByRole("button", { name: "Sell all" });
});
