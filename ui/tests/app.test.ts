import { mockIPC } from "@tauri-apps/api/mocks";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import { settings } from "../src/lib/settings.svelte";
import { startUpdate, update } from "../src/lib/update.svelte";
import { NO_SHORT } from "./short";
import { assetPage, openFigures, openSettings } from "./asset";

const ACCOUNT = { id: "a1", name: "Broker", currency: "EUR" };
const ASSET = {
  id: "s1",
  name: "World",
  symbol: "WRLD",
  kind: "etf",
  currency: "EUR",
};
const TRANSACTION = {
  id: "t1",
  account: "a1",
  asset: "s1",
  kind: "buy",
  date: "2024-01-02",
  time: null,
  quantity: "1.5",
  unitPrice: "1234.5",
  priceCurrency: "EUR",
  fee: "0",
  feeCurrency: "EUR",
  note: null,
};
const INCOME = {
  id: "i1",
  account: "a1",
  asset: "s1",
  kind: "dividend",
  date: "2024-02-01",
  gross: "12",
  tax: "1.80",
  currency: "USD",
  note: null,
};

const PERFORMANCE = {
  marketValue: "1500",
  investedCapital: "1200",
  netGain: "-12.5",
  returnPercent: "24.256",
  realisedGain: "0",
  unrealisedGain: "300",
  fees: "2.5",
  income: "0",
  incomeTax: "0",
  averageUnitCost: "1234.5",
  short: NO_SHORT,
  unrealisedPercent: "25",
  oldRates: [],
};
const HOLDING = {
  account: "a1",
  asset: "s1",
  quantity: "3.3333333333333333333333333333",
  price: { date: "2024-06-28", old: false },
  short: false,
  parts: null,
  outcome: { performance: PERFORMANCE },
};
const OVERVIEW = {
  start: "2024-01-02",
  end: "2024-06-30",
  portfolio: HOLDING.outcome,
  netWorth: null,
  accounts: [
    { account: "a1", outcome: HOLDING.outcome, cash: [], netWorth: null },
  ],
  holdings: [HOLDING],
  assets: [],
  oldItems: [],
  splits: [],
  dividends: [],
};

const SERIES = {
  step: 1,
  points: [{ date: "2024-06-30", value: PERFORMANCE }],
  uncertain: false,
  old: [],
  oldRates: [],
  oldOpening: [],
};

const SUMMARY = {
  accounts: 2,
  assets: 7,
  transactions: 31,
  incomes: 12,
  cashEntries: 5,
  manualItems: 0,
  alerts: 0,
  watched: 0,
  lastChange: "2024-06-30T12:00:00Z",
};
const COMPARISON = {
  id: 3,
  backup: SUMMARY,
  current: { ...SUMMARY, assets: 8 },
};

/** Identifier the interface chose for a new entry. */
const ID: unknown = expect.stringMatching(/^[0-9a-f-]{36}$/);

type Handler = (args: Record<string, unknown>) => unknown;

/** Commands the interface called, except those that only read. */
let calls: [string, unknown][];

/** Shows the application with these answers to its commands. */
async function open(handlers: Record<string, Handler> = {}) {
  const answers: Record<string, Handler> = {
    app_info: () => ({ name: "Test build", demo: false }),
    accounts: () => [ACCOUNT],
    alerts: () => [],
    assets: () => [ASSET],
    transactions: () => [TRANSACTION],
    incomes: () => [],
    cash_entries: () => [],
    cash_balances: () => [],
    manual_items: () => [],
    net_worth_evolution: () => SERIES,
    overview: () => OVERVIEW,
    evolution: () => SERIES,
    price_evolution: () => ({
      prices: { ...SERIES, points: [{ date: "2024-06-30", value: "1" }] },
      trades: [],
      adjusted: false,
    }),
    automatic_backups: () => [],
    links: () => ({}),
    watched: () => [],
    tags: () => [],
    prices: () => [],
    deleted_prices: () => [],
    splits: () => [],
    update_steps: () => [],
    ...handlers,
  };
  mockIPC((command, args) => {
    if (
      /^((save|delete|set|restore|forget|confirm|ignore)_|merge_backup)/.test(
        command,
      )
    )
      calls.push([command, args]);
    return answers[command]?.(args as Record<string, unknown>) ?? null;
  });
  render(App);
  await screen.findByRole("heading", { level: 1 });
}

const fail = (error: unknown) => () => {
  throw error;
};

async function click(name: string, inside: HTMLElement = document.body) {
  await userEvent.click(within(inside).getByRole("button", { name }));
}

async function type(label: string, text: string) {
  const field = screen.getByLabelText(label);
  await userEvent.clear(field);
  await userEvent.type(field, text);
}

beforeEach(() => {
  calls = [];
  localStorage.clear();
  settings.language = "en";
  settings.theme = "system";
  settings.period = "all";
  settings.currency = "EUR";
  Object.assign(settings, { updated: "", automatic: "off" });
  settings.transactions = "list";
});

describe("accounts", () => {
  it("creates an account", async () => {
    await open({ accounts: () => [] });
    await click("Accounts");
    await click("New account");
    await type("Name", "Bank");
    await userEvent.selectOptions(screen.getByLabelText("Currency"), "USD");
    await click("Save");
    const account = { id: ID, name: "Bank", currency: "USD" };
    expect(calls).toEqual([["save_account", { account, isNew: true }]]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("saves the same account again when only the refresh failed", async () => {
    let refreshed = false;
    await open({
      save_account: () => ((refreshed = false), null),
      accounts: () => {
        if (calls.length > 0 && !refreshed) {
          refreshed = true;
          fail({ code: "database" })();
        }
        return [];
      },
    });
    await click("Accounts");
    await click("New account");
    await type("Name", "Bank");
    await click("Save");
    expect(screen.getByRole("alert")).toBeTruthy();
    await type("Name", "Bank 2");
    await click("Save");
    const saved = calls.map(([, args]) => args as Record<string, object>);
    expect(saved[0]).toMatchObject({ account: { id: ID }, isNew: true });
    expect(saved[1]).toMatchObject({
      account: { ...saved[0]?.["account"], name: "Bank 2" },
      isNew: false,
    });
  });

  it("asks before deleting, and explains a refusal", async () => {
    await open({ delete_account: fail({ code: "in_use", entity: "account" }) });
    await click("Accounts");
    await click("Delete: Broker");
    expect(calls).toEqual([]);
    await click("Delete", screen.getByRole("dialog"));
    expect(calls).toEqual([["delete_account", { id: "a1" }]]);
    expect(screen.getByRole("alert").textContent).toContain("Delete them");
  });
});

describe("assets", () => {
  it("warns before changing the currency of an asset in use", async () => {
    await open({
      save_asset: ({ currencyConfirmed }) =>
        currencyConfirmed ? null : fail({ code: "currency_in_use" })(),
    });
    await click("Assets");
    await openSettings(/^World/);
    await click("Edit: World");
    await userEvent.selectOptions(screen.getByLabelText("Currency"), "USD");
    await click("Save");
    expect(screen.getByText(/100 EUR will become 100 USD/)).toBeTruthy();
    await click("Change the currency");
    const asset = { ...ASSET, currency: "USD" };
    expect(calls).toEqual([
      ["save_asset", { asset, isNew: false, currencyConfirmed: false }],
      ["save_asset", { asset, isNew: false, currencyConfirmed: true }],
    ]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

describe("transactions", () => {
  it("sends decimals as text", async () => {
    settings.language = "fr";
    await open();
    await click("Opérations");
    await click("Ajouter");
    await click("Un achat");
    await type("Date", "2024-03-05");
    await type("Quantité", "0,1000000000000000000001");
    await type("Prix unitaire", "12.5");
    await click("Enregistrer");
    const transaction = {
      ...TRANSACTION,
      id: ID,
      date: "2024-03-05",
      quantity: "0.1000000000000000000001",
      unitPrice: "12.5",
      note: "",
    };
    expect(calls).toEqual([["save_transaction", { transaction, isNew: true }]]);
  });

  it("refuses an ambiguous number and keeps the form", async () => {
    await open();
    await click("Operations");
    await click("Edit: Purchase, 1.5 × World, Jan 2, 2024");
    await type("Unit price", "1,234");
    await click("Save");
    expect(screen.getByRole("alert").textContent).toContain("several ways");
    expect(calls).toEqual([]);
    await type("Unit price", "1234");
    await click("Save");
    expect(calls).toHaveLength(1);
  });

  describe("asks for the prices that a change needs", () => {
    /** The steps run after opening the form of the transaction, changing it and saving. */
    async function stepsAfter(change: () => Promise<void>) {
      const steps: unknown[] = [];
      await open({
        update_steps: () => [
          { kind: "rates" },
          { kind: "prices", asset: "s1" },
          { kind: "prices", asset: "s2" },
          { kind: "coins" },
        ],
        run_update_step: ({ step }) => (steps.push(step), []),
      });
      await waitFor(() => {
        expect(update.running).toBe(false);
      });
      steps.length = 0;
      await click("Operations");
      await click("Edit: Purchase, 1.5 × World, Jan 2, 2024");
      await change();
      await click("Save");
      expect(calls).toHaveLength(1);
      await waitFor(() => {
        expect(update.running).toBe(false);
      });
      return steps;
    }
    const earlier = async () => {
      await fireEvent.input(screen.getByLabelText("Date"), {
        target: { value: "2020-01-02" },
      });
    };

    it("when the date changes", async () => {
      settings.automatic = "on";
      expect(await stepsAfter(earlier)).toEqual([
        { kind: "rates" },
        { kind: "prices", asset: "s1" },
      ]);
    });

    it("without saying that nothing is linked when another asset is", async () => {
      settings.automatic = "on";
      const steps: unknown[] = [];
      await open({
        update_steps: () => [{ kind: "prices", asset: "s2" }],
        run_update_step: ({ step }) => (steps.push(step), []),
      });
      await waitFor(() => {
        expect(update.running).toBe(false);
      });
      await startUpdate("s1");
      expect(steps).toHaveLength(1);
      expect(screen.queryByText(/Link an asset/)).toBeNull();
    });

    it("but not for a note", async () => {
      settings.automatic = "on";
      expect(await stepsAfter(() => type("Note (optional)", "Gift"))).toEqual(
        [],
      );
    });

    it("nor without automatic updates", async () => {
      expect(await stepsAfter(earlier)).toEqual([]);
    });
  });

  it("shows a long list in pages, from the newest", async () => {
    const transactions = Array.from({ length: 201 }, (_, index) => ({
      ...TRANSACTION,
      id: `t${String(index)}`,
      quantity: String(index + 1),
    }));
    await open({ transactions: () => transactions });
    await click("Operations");
    expect(screen.getAllByRole("rowheader")).toHaveLength(100);
    expect(
      screen.getByRole("button", { name: /^Edit: .* 201 ×/ }),
    ).toBeTruthy();
    await click("Next");
    await click("Next");
    expect(screen.getByText("201–201 of 201")).toBeTruthy();
    expect(screen.getByRole("button", { name: /^Edit: .* 1 ×/ })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Next" })).toHaveProperty(
      "disabled",
      true,
    );
  });

  it("needs an account and an asset", async () => {
    await open({ accounts: () => [], transactions: () => [] });
    await click("Operations");
    expect(screen.getByText(/Add an account and an asset/)).toBeTruthy();
    await click("Add");
    await click("A purchase");
    expect(screen.getByRole("dialog", { name: "New account" })).toBeTruthy();
  });
});

describe("cash", () => {
  const SAVINGS = { id: "a2", name: "Savings", currency: "USD" };
  const KNOWN = {
    id: "c1",
    account: "a1",
    kind: "balance",
    date: "2024-01-05",
    amount: "398",
    currency: "EUR",
    note: "Statement",
  };
  const DEPOSIT = {
    ...KNOWN,
    id: "c2",
    kind: "deposit",
    date: "2024-02-01",
    amount: "20.5",
    note: null,
  };
  const BALANCE = {
    account: "a1",
    currency: "EUR",
    amount: "418.504",
    tooLarge: false,
    disputed: null,
    negative: false,
    estimated: false,
    known: "2024-01-05",
  };
  const NET_WORTH = {
    worth: {
      total: "1918.504",
      holdings: "1500",
      cash: "418.504",
      shortExchange: "0",
      oldRates: [],
      estimated: false,
    },
  };
  const WITH_CASH = {
    ...OVERVIEW,
    netWorth: NET_WORTH,
    accounts: [
      {
        ...OVERVIEW.accounts[0],
        cash: [
          BALANCE,
          {
            ...BALANCE,
            currency: "USD",
            amount: "-7",
            negative: true,
            estimated: true,
          },
        ],
        netWorth: NET_WORTH,
      },
    ],
  };
  const texts = (role: string) =>
    screen.getAllByRole(role).map((element) => element.textContent);
  const sent = () =>
    calls.map(([, args]) => args as { entries: object[]; isNew: boolean });

  it("starts with a known balance, which can be negative", async () => {
    await open();
    await click("Accounts");
    expect(screen.queryByText("Cash today")).toBeNull();
    await click("Add cash");
    await type("Date", "2024-03-05");
    // The number keyboard of a phone may have no minus.
    expect(screen.getByLabelText("Balance")).toHaveProperty(
      "inputMode",
      "text",
    );
    await type("Balance", "-12.50");
    await click("Save");
    const entry = {
      ...KNOWN,
      id: ID,
      date: "2024-03-05",
      amount: "-12.50",
      note: "",
    };
    expect(calls).toEqual([["save_cash", { entries: [entry], isNew: true }]]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("compares a balance with the computed one", async () => {
    const asked: unknown[] = [];
    await open({
      cash_entries: () => [KNOWN],
      cash_balances: () => [BALANCE],
      cash_gap: (args) => (
        asked.push(args),
        { computed: "410", difference: "-12", estimated: true }
      ),
    });
    await click("Accounts");
    await click("Edit: Known balance, €398.00, Broker, Jan 5, 2024");
    await screen.findByText(
      /Computed balance on this day: €410.00, an estimate. Difference: -€12.00/,
    );
    expect(asked).toEqual([{ entry: KNOWN }]);
    await type("Balance", "x");
    expect(screen.queryByText(/Computed balance/)).toBeNull();
    // An entry is edited alone: it cannot become a transfer.
    const kinds = within(screen.getByLabelText("Type"));
    expect(kinds.queryByRole("option", { name: /Transfer/ })).toBeNull();
  });

  it("says that a deposit alone is not followed", async () => {
    await open();
    await click("Accounts");
    await click("Add cash");
    expect(screen.queryByText(/its cash is not followed/)).toBeNull();
    await userEvent.selectOptions(screen.getByLabelText("Type"), "deposit");
    expect(screen.getByText(/its cash is not followed/)).toBeTruthy();
  });

  it("starts each account with a known balance", async () => {
    await open({
      accounts: () => [ACCOUNT, SAVINGS],
      cash_entries: () => [KNOWN],
    });
    await click("Accounts");
    await click("Add cash");
    const kind = screen.getByLabelText("Type");
    expect(kind).toHaveProperty("value", "deposit");
    const account = screen.getByLabelText("Account", { selector: "dialog *" });
    await userEvent.selectOptions(account, "Savings");
    expect(kind).toHaveProperty("value", "balance");
    // What the user chose stays.
    await userEvent.selectOptions(kind, "withdrawal");
    await userEvent.selectOptions(account, "Broker");
    expect(kind).toHaveProperty("value", "withdrawal");
  });

  it("saves both halves of an exchange together", async () => {
    let refreshed = true;
    await open({
      accounts: () => [ACCOUNT, SAVINGS],
      cash_entries: () => [KNOWN],
      links: () => {
        if (calls.length === 1 && refreshed) {
          refreshed = false;
          fail({ code: "database" })();
        }
        return {};
      },
    });
    await click("Accounts");
    await click("Add cash");
    await userEvent.selectOptions(screen.getByLabelText("Type"), "transfer");
    await type("Date", "2024-03-05");
    await type("Amount", "100");
    // The other account is in dollars: only the user knows what arrived.
    expect(screen.getByLabelText("Amount received")).toHaveProperty(
      "value",
      "",
    );
    const to = screen.getByLabelText("To the account");
    await userEvent.selectOptions(to, "Broker");
    expect(screen.getByLabelText("Amount received")).toHaveProperty(
      "value",
      "100",
    );
    await click("Save");
    expect(screen.getByRole("alert").textContent).toContain("Choose another");
    await userEvent.selectOptions(to, "Savings");
    await type("Amount received", "103.25");
    await click("Save");
    // Another type would leave the other half behind.
    expect(
      texts("option").filter((text) => /Deposit|Transfer/.test(text)),
    ).toEqual(["Transfer or exchange"]);
    await click("Save");
    const half = { date: "2024-03-05", note: "" };
    const [first, second] = sent();
    expect(first).toMatchObject({
      isNew: true,
      entries: [
        { ...half, account: "a1", kind: "withdrawal", currency: "EUR" },
        {
          ...half,
          account: "a2",
          kind: "deposit",
          amount: "103.25",
          currency: "USD",
        },
      ],
    });
    // Only the refresh failed: saving again changes the same entries.
    expect(second).toEqual({ entries: first?.entries, isNew: false });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("shows the balances of the accounts and their entries", async () => {
    await open({
      accounts: () => [ACCOUNT, SAVINGS],
      cash_entries: () => [KNOWN, DEPOSIT],
      cash_balances: () => [
        { ...BALANCE, amount: "-3", negative: true, estimated: true },
        { ...BALANCE, currency: "USD", amount: null },
      ],
      delete_cash: () => null,
    });
    await click("Accounts");
    const row = await screen.findByText(/-€3.00/);
    expect(row.textContent).toContain("Known balance of Jan 5, 2024");
    expect(screen.getByText(/a deposit may be missing/)).toBeTruthy();
    expect(screen.getByText(/Cash is an estimate/)).toBeTruthy();
    expect(screen.getByText(/USD: an exchange rate is missing/)).toBeTruthy();

    const list = screen.getByRole("table", { name: "Cash" });
    const names = within(list).getAllByRole("rowheader");
    expect(names.map((name) => name.textContent.trim())).toEqual([
      "Deposit",
      "Known balance Statement",
    ]);
    await click("Delete: Deposit, €20.50, Broker, Feb 1, 2024");
    await click("Delete", screen.getByRole("dialog"));
    expect(calls).toEqual([["delete_cash", { id: "c2" }]]);
  });

  it("tells a balance that is too large from one without a rate", async () => {
    const [row] = WITH_CASH.accounts;
    const cash = [{ ...BALANCE, amount: null, tooLarge: true }];
    const netWorth = { error: { code: "overflow" } };
    const accounts = [{ ...row, cash, netWorth }];
    await open({ overview: () => ({ ...WITH_CASH, accounts }) });
    await screen.findByText(
      "Cash: EUR: an amount is too large to calculate with",
    );
  });

  it("says how to correct what a merge can leave", async () => {
    const [row] = WITH_CASH.accounts;
    const [holding] = WITH_CASH.holdings;
    const day = "2024-01-05";
    const cash = [{ ...BALANCE, amount: null, disputed: day }];
    const netWorth = { error: { code: "two_balances", date: day } };
    const error = { code: "oversell", asset: "s1", account: "a1", date: day };
    await open({
      overview: () => ({
        ...WITH_CASH,
        netWorth,
        accounts: [{ ...row, cash, netWorth }],
        holdings: [{ ...holding, quantity: null, outcome: { error } }],
      }),
    });
    await screen.findByText(/Cash: EUR: two different balances are known/);
    screen.getAllByText(/Two different cash balances are known on Jan 5, 2024/);
    screen.getByText(/Add the purchase or split that is missing/);
    await click("Details: World, Broker");
    await within(assetPage()).findByText(
      /more World would be sold than “Broker” holds/,
    );
    expect(screen.queryByRole("button", { name: "Sell all" })).toBeNull();
  });

  it("explains a second balance of the same day", async () => {
    await open({
      save_cash: fail({ code: "balance_taken", date: "2024-01-05" }),
    });
    await click("Accounts");
    await click("Add cash");
    await type("Balance", "1");
    await click("Save");
    expect(screen.getByRole("alert").textContent).toContain(
      "already has a known balance in this currency on Jan 5, 2024",
    );
  });

  it("shows the net worth apart from the results", async () => {
    const asked: unknown[] = [];
    await open({
      overview: () => WITH_CASH,
      net_worth_evolution: (args) => (
        asked.push(args),
        {
          ...SERIES,
          points: [
            {
              date: "2024-06-30",
              value: { netWorth: "1918.504", estimated: true },
            },
          ],
        }
      ),
    });
    await screen.findByRole("heading", { name: "Net worth" });
    expect(texts("definition").slice(-3)).toEqual([
      "€1,918.50",
      "€1,500.00",
      "€418.50",
    ]);
    expect(screen.getByText("Cash: €418.50, -$7.00 (estimate)")).toBeTruthy();
    // Explained once, next to the total or the chart it concerns.
    expect(screen.queryByText(/Cash is an estimate/)).toBeNull();
    expect(screen.getByText("Net worth: €1,918.50")).toBeTruthy();
    expect(screen.getByText(/a deposit may be missing/)).toBeTruthy();

    const measure = await screen.findByLabelText("Chart");
    expect(measure).toHaveProperty("value", "value");
    await userEvent.selectOptions(measure, "worth");
    await screen.findByText(/only from its first known balance on/);
    expect(screen.getByText(/Cash is an estimate/)).toBeTruthy();
    expect(asked).toHaveLength(1);
    expect(asked[0]).toMatchObject({ currency: "EUR" });
  });

  it("starts the chart with the net worth without any holding", async () => {
    await open({
      overview: () => ({ ...WITH_CASH, holdings: [] }),
    });
    const measure = await screen.findByLabelText("Chart");
    expect(measure).toHaveProperty("value", "worth");
  });

  it("names what the net worth lacks", async () => {
    const missing = [{ kind: "exchange_rate", date: "2024-03-20" }];
    const netWorth = { error: { code: "missing_data", missing } };
    await open({ overview: () => ({ ...WITH_CASH, netWorth }) });
    await screen.findByText("Data missing");
    expect(screen.getByText(/EUR\/USD.*Mar 20, 2024/)).toBeTruthy();
  });

  it("shows nothing of it without a known balance", async () => {
    await open();
    await screen.findByLabelText("Chart");
    expect(screen.queryByText(/net worth/i)).toBeNull();
    expect(screen.queryByText(/cash/i)).toBeNull();
  });
});

describe("dividends and interest", () => {
  const INTEREST = {
    ...INCOME,
    id: "i2",
    asset: null,
    kind: "interest",
    date: "2023-12-31",
    gross: "4.2",
    tax: "0",
    currency: "EUR",
  };
  const PROPOSED = {
    account: "a1",
    asset: "s1",
    exDate: "2024-05-06",
    quantity: "25",
    owed: false,
    adjusted: false,
    amount: "0.341",
    gross: "8.53",
    currency: "USD",
    usualTax: "1.28",
    entered: null,
  };
  const named = (day: string) => `World, Broker, ex-dividend date ${day}`;
  const names = () =>
    screen
      .getAllByRole("button", { name: /^Edit: / })
      .map((button) => button.getAttribute("aria-label"));

  it("are listed by date with the transactions, or alone", async () => {
    await open({ incomes: () => [INTEREST, INCOME] });
    await click("Operations");
    const dividend = "Edit: Dividend, World, Feb 1, 2024";
    const interest = "Edit: Interest, Broker, Dec 31, 2023";
    const purchase = "Edit: Purchase, 1.5 × World, Jan 2, 2024";
    expect(names()).toEqual([dividend, purchase, interest]);
    expect(
      screen.getByText("$12.00 gross, $1.80 of tax withheld"),
    ).toBeTruthy();
    expect(screen.getByText("€4.20 gross, no tax withheld")).toBeTruthy();
    await click("Filter");
    const show = screen.getByLabelText("Show");
    await userEvent.selectOptions(show, "Dividends and interest");
    expect(names()).toEqual([dividend, interest]);
    await userEvent.selectOptions(show, "Purchases and sales");
    expect(names()).toEqual([purchase]);
  });

  it("are entered, corrected and deleted", async () => {
    await open({ incomes: () => [INCOME] });
    await click("Operations");
    await click("Add");
    await click("A dividend or interest");
    await userEvent.selectOptions(screen.getByLabelText("Type"), "Interest");
    await type("Date", "2024-03-05");
    await type("Gross amount", "4.2");
    await click("Save");
    await click("Edit: Dividend, World, Feb 1, 2024");
    await type("Tax withheld (USD)", "1,234");
    await click("Save");
    expect(screen.getByRole("alert").textContent).toContain("Tax withheld");
    await type("Tax withheld (USD)", "2");
    await click("Save");
    await click("Delete: Dividend, World, Feb 1, 2024");
    expect(screen.getByText(/will not be proposed again/)).toBeTruthy();
    await click("Delete", screen.getByRole("dialog"));
    const interest = { ...INTEREST, id: ID, date: "2024-03-05", note: "" };
    expect(calls).toEqual([
      ["save_income", { income: interest, isNew: true }],
      [
        "save_income",
        { income: { ...INCOME, tax: "2", note: "" }, isNew: false },
      ],
      ["delete_income", { id: "i1" }],
    ]);
  });

  it("need only an account for interest", async () => {
    await open({ assets: () => [], transactions: () => [] });
    await click("Operations");
    await click("Add");
    await click("A dividend or interest");
    expect(screen.getByLabelText("Type")).toHaveProperty("value", "interest");
    await type("Gross amount", "1");
    await click("Save");
    expect(calls[0]?.[1]).toMatchObject({
      income: { asset: null, kind: "interest", currency: "EUR" },
    });
  });

  it("show in the results only if there are some", async () => {
    const outcome = {
      performance: { ...PERFORMANCE, income: "10.2", incomeTax: "1.8" },
    };
    const total = "Dividends and interest, net";
    await open();
    await screen.findByRole("row", { name: /World/ });
    expect(screen.queryByText(total)).toBeNull();
    expect(screen.queryByText("Tax withheld on income")).toBeNull();
    cleanup();
    await open({
      overview: () => ({
        ...OVERVIEW,
        portfolio: outcome,
        holdings: [{ ...HOLDING, outcome }],
      }),
    });
    await screen.findByRole("row", { name: /World/ });
    // The account, which is alone in its table, has none.
    expect(screen.queryByText(total)).toBeNull();
    const check = (place: HTMLElement) => {
      for (const text of ["€10.20", "€1.80", total])
        within(place).getByText(text);
    };
    await click("See all the figures");
    check(screen.getByRole("dialog"));
    await click("Close");
    await userEvent.click(
      screen.getByRole("button", { name: /^Details: World/ }),
    );
    check(await openFigures());
  });

  it("have a chart without any holding", async () => {
    const outcome = { performance: { ...PERFORMANCE, income: "4.2" } };
    await open({
      overview: () => ({ ...OVERVIEW, portfolio: outcome, holdings: [] }),
    });
    expect(await screen.findByLabelText("Zoom in")).toBeTruthy();
    expect(screen.queryByText(/Nothing to draw/)).toBeNull();
  });

  it("are confirmed one by one from what the source reports", async () => {
    let dividends = [PROPOSED];
    await open({
      overview: () => ({ ...OVERVIEW, dividends }),
      confirm_dividends: () => ((dividends = []), null),
    });
    await userEvent.click(await screen.findByText("1 dividend to confirm"));
    screen.getByRole("dialog", { name: "Dividends to confirm" });
    expect(screen.getByText("$8.53 gross: 25 × $0.341")).toBeTruthy();
    expect(screen.queryByText(/^Confirm all/)).toBeNull();
    const confirm = `Confirm…: ${named("May 6, 2024")}`;
    await click(confirm);
    expect(screen.getByText(/payment date is not known/)).toBeTruthy();
    expect(screen.getByLabelText("Tax withheld (USD)")).toHaveProperty(
      "value",
      "1.28",
    );
    await click("Cancel");
    expect(document.activeElement?.ariaLabel).toBe(confirm);
    await click(confirm);
    await type("Date", "2024-05-20");
    await type("Gross amount", "8.5");
    await click("Confirm");
    const { account, asset, exDate, currency } = PROPOSED;
    const received = {
      ...{ account, asset, exDate, owed: false, currency },
      ...{ date: "2024-05-20", gross: "8.5", tax: "1.28", note: "" },
    };
    expect(calls).toEqual([["confirm_dividends", { dividends: [received] }]]);
    await waitFor(() => {
      expect(screen.queryByText("Dividends to confirm")).toBeNull();
      // Its row is gone too: the keyboard goes on from the top.
      expect(document.activeElement).toBe(
        screen.getByRole("heading", { level: 1 }),
      );
    });
    expect(screen.queryByText(/dividends? to confirm/)).toBeNull();
  });

  it("are confirmed or ignored together, except doubtful ones", async () => {
    const days = ["2024-01-05", "2024-02-05", "2024-03-05", "2024-04-05"];
    let dividends = days.map((exDate) => ({
      ...PROPOSED,
      exDate,
      entered: exDate === "2024-04-05" ? "2024-04-12" : null,
    }));
    await open({
      overview: () => ({ ...OVERVIEW, dividends }),
      ignore_dividends: ({ dividends: gone }) => {
        const ignored = (gone as { exDate: string }[]).map((g) => g.exDate);
        dividends = dividends.filter(({ exDate }) => !ignored.includes(exDate));
        return null;
      },
    });
    await userEvent.click(await screen.findByText("4 dividends to confirm"));
    screen.getByText(/already entered: a dividend on Apr 12, 2024/);
    // From the newest, a few at a time.
    expect(screen.queryByText(new RegExp(named("Jan 5, 2024")))).toBeNull();
    await click("Confirm all (3)");
    expect(screen.getByText(/^3 dividends .* no tax withheld/)).toBeTruthy();
    expect(screen.getByText(/already entered: 1\./)).toBeTruthy();
    await click("Confirm", screen.getAllByRole("dialog").at(-1));
    const { account, asset, gross, currency } = PROPOSED;
    const received = ["2024-03-05", "2024-02-05", "2024-01-05"].map((day) => ({
      ...{ account, asset, owed: false, gross, currency },
      ...{ exDate: day, date: day, tax: "0", note: null },
    }));
    expect(calls).toEqual([["confirm_dividends", { dividends: received }]]);
    calls = [];
    await click(`Ignore: ${named("Apr 5, 2024")}`);
    await screen.findByText("Ignore all (3)");
    // The others can still be answered, and the keyboard is still there.
    expect(document.activeElement?.className).toBe("missing");
    expect(screen.getByRole("dialog").contains(document.activeElement)).toBe(
      true,
    );
    await click("Ignore all (3)");
    await click("Ignore", screen.getAllByRole("dialog").at(-1));
    const key = (exDate: string) => ({ account, asset, exDate });
    expect(calls).toEqual([
      ["ignore_dividends", { dividends: [key("2024-04-05")] }],
      ["ignore_dividends", { dividends: days.slice(0, 3).map(key) }],
    ]);
  });
});

describe("overview", () => {
  it("shows signed results and asks again for another period and currency", async () => {
    const asked: unknown[] = [];
    await open({
      overview: (args) => {
        asked.push(args);
        return OVERVIEW;
      },
    });
    const row = await screen.findByRole("row", { name: /World/ });
    const cells = within(row).getAllByRole("cell");
    expect(cells.map((cell) => cell.textContent.trim())).toEqual([
      "€1,500.00",
      "€1,200.00",
      "+€300.00",
      "+25.00%",
    ]);
    // The other figures are in the details.
    await click("Details: World, Broker, 3.33333333 units");
    const page = await openFigures();
    for (const amount of ["-€12.50", "+24.26%", "€0.00", "€2.50"])
      within(page).getByText(amount);
    await click("Back");
    const periods = screen.getByRole("group", { name: "Period" });
    const buttons = within(periods).getAllByRole("button");
    expect(buttons.map((button) => button.textContent.trim())).toEqual([
      "1 M",
      "YTD",
      "1 Y",
      "5 Y",
      "All",
      "Dates…",
    ]);
    expect(screen.queryByLabelText("First day")).toBeNull();
    await click("Dates of your choice");
    expect(buttons.map((button) => button.ariaPressed)).toEqual([
      ...Array<string>(5).fill("false"),
      "true",
    ]);
    screen.getByLabelText("First day");
    await click("Market value: €1,500.00. Show in dollars");
    expect(asked.at(0)).toMatchObject({
      period: { kind: "all" },
      currency: "EUR",
    });
    expect(asked.at(-1)).toMatchObject({
      period: { kind: "custom", start: settings.start, end: settings.end },
      currency: "USD",
    });
    expect(localStorage.getItem("settings")).toContain('"period":"custom"');
  });

  it("lets the user choose another period when one has nothing or fails", async () => {
    settings.period = "custom";
    let asked = 0;
    await open({
      overview: ({ period }) => {
        const { kind } = period as { kind: string };
        if (kind === "custom")
          throw { code: "invalid_period" } as unknown as Error;
        return kind === "month"
          ? { ...OVERVIEW, holdings: [], accounts: [] }
          : OVERVIEW;
      },
      evolution: () => {
        asked += 1;
        return SERIES;
      },
    });
    await screen.findByText("The period ends before it starts.");
    await click("One month");
    await screen.findByText("Nothing to draw for this period.");
    expect(asked).toBe(0);
    const button = screen.getByRole("button", { name: /^All/ });
    await userEvent.click(button);
    await screen.findByRole("slider");
    // The same button, so that the keyboard stays there.
    expect(document.activeElement).toBe(button);
  });

  it("keeps the details of a holding open whatever the period", async () => {
    await open({
      overview: ({ period }) => {
        const { kind } = period as { kind: string };
        return { ...OVERVIEW, holdings: kind === "month" ? [] : [HOLDING] };
      },
    });
    await userEvent.click(
      await screen.findByRole("button", { name: /^Details: World/ }),
    );
    const page = await openFigures();
    await click("One month: World, Broker", page);
    await within(page).findByText("Nothing was held during this period.");
    expect(within(page).queryByRole("button", { name: "Sell all" })).toBe(null);
    await click("One year: World, Broker", page);
    await within(page).findByRole("slider");
    within(page).getByRole("button", { name: "Sell all" });
  });

  it("hides the results until those of the new choice arrive", async () => {
    let finish: (value: unknown) => void = () => undefined;
    const asked: unknown[] = [];
    await open({
      overview: ({ currency }) =>
        currency === "EUR"
          ? OVERVIEW
          : new Promise((resolve) => (finish = resolve)),
      evolution: (args) => {
        asked.push(args);
        return SERIES;
      },
    });
    const total = () => screen.getByRole("heading", { name: "Portfolio" });
    await screen.findByRole("slider");
    expect(total().closest(".waiting")).toBeNull();
    await click("Market value: €1,500.00. Show in dollars");
    expect(total().closest(".waiting")).not.toBeNull();
    finish(OVERVIEW);
    await waitFor(() => {
      expect(total().closest(".waiting")).toBeNull();
    });
    await click("Details: World, Broker, 3.33333333 units");
    finish(OVERVIEW);
    await within(await openFigures()).findByRole("slider");
    const period = { kind: "all", start: settings.start, end: settings.end };
    expect(asked).toEqual([
      { period, currency: "EUR" },
      { period, currency: "USD" },
      { account: "a1", asset: "s1", period, currency: "USD" },
    ]);
  });

  it("sells exactly the reported quantity", async () => {
    await open();
    await userEvent.click(
      await screen.findByRole("button", { name: /^Details: World/ }),
    );
    expect(screen.getByText("€1,234.50")).toBeTruthy();
    await click("Sell all");
    await type("Unit price", "10");
    await click("Save");
    expect(calls).toMatchObject([
      [
        "save_transaction",
        {
          transaction: {
            kind: "sell",
            quantity: HOLDING.quantity,
            date: OVERVIEW.end,
          },
        },
      ],
    ]);
  });

  it("names missing data and lets the user enter it", async () => {
    const missing = [
      { kind: "price", asset: "s1", date: "2024-06-30" },
      { kind: "exchange_rate", date: "2024-01-02" },
    ];
    const outcome = { error: { code: "missing_data", missing } };
    let entered = false;
    await open({
      set_price: () => {
        entered = true;
        return null;
      },
      overview: () =>
        entered ? OVERVIEW : { ...OVERVIEW, portfolio: outcome },
    });
    await screen.findByText(/EUR\/USD exchange rate on Jan 2, 2024/);
    // The holding that can be computed is still there.
    expect(screen.getByRole("row", { name: /World/ })).toBeTruthy();
    await click(
      "Enter: Price of World on Jun 30, 2024, or the last one before",
    );
    await type("Price (EUR)", "12,5");
    await click("Save");
    const price = { asset: "s1", date: "2024-06-30", price: "12.5" };
    expect(calls).toEqual([["set_price", { price }]]);
    await screen.findAllByText("€1,500.00");
    expect(screen.queryByText(/exchange rate on/)).toBeNull();
  });
});

describe("missing data", () => {
  const missing = (...items: unknown[]) => ({
    error: { code: "missing_data", missing: items },
  });
  const price = (asset: string) => ({
    kind: "price",
    asset,
    date: "2024-06-30",
  });

  it("tells two assets with the same name apart", async () => {
    const outcome = missing(price("s1"), price("s2"));
    await open({
      assets: () => [ASSET, { ...ASSET, id: "s2" }],
      overview: () => ({ ...OVERVIEW, portfolio: outcome }),
      set_price: () => null,
    });
    const buttons = await screen.findAllByRole("button", { name: /^Enter/ });
    expect(buttons).toHaveLength(2);
  });

  it("lets the user enter what only a holding needs", async () => {
    // The average cost of a holding needs the rate of a purchase before the period.
    const rate = { kind: "exchange_rate", date: "2020-01-02" };
    const holding = { ...HOLDING, outcome: missing(rate) };
    await open({
      overview: () => ({ ...OVERVIEW, holdings: [holding] }),
      set_exchange_rate: () => null,
    });
    await screen.findByText(/^Update, or link/);
    await click(
      "Enter: EUR/USD exchange rate on Jan 2, 2020, or the last one before",
    );
    await type("Dollars for one euro", "1.1");
    await click("Save");
    const entered = { date: "2020-01-02", usdPerEur: "1.1" };
    expect(calls).toEqual([["set_exchange_rate", { rate: entered }]]);
  });
});

describe("sources", () => {
  const listing = { source: "yahoo", symbol: "WRLD.PA" };
  const found = (symbol: string, currency: string) => ({
    ...{ name: `Fund ${symbol}`, ticker: symbol, exchange: "Paris" },
    ...{ kind: "etf", currency, listing: { ...listing, symbol } },
  });

  it("creates an asset from a search, links it and updates it", async () => {
    settings.automatic = "on";
    const steps: unknown[] = [];
    const search = vi.fn(({ source }) =>
      source === "yahoo" ? [found("WRLD.PA", "EUR"), found("X.L", "GBp")] : [],
    );
    await open({
      search_listings: search,
      link_asset: (args) => (calls.push(["link_asset", args]), null),
      update_steps: () => [
        { kind: "prices", asset: "s1" },
        ...calls.slice(1).map(([, args]) => ({
          ...{ kind: "prices", asset: (args as { asset: string }).asset },
        })),
      ],
      run_update_step: ({ step }) => (steps.push(step), []),
    });
    await click("Assets");
    await click("New asset");
    await type("Name, symbol or ISIN", "world");
    expect(search).not.toHaveBeenCalled();
    const pence = await screen.findByRole("button", { name: /X\.L.*GBp/ });
    expect(pence).toHaveProperty("disabled", true);
    await userEvent.click(
      screen.getByRole("button", { name: /^Fund WRLD\.PA/ }),
    );
    expect(screen.getByLabelText("Currency")).toHaveProperty("disabled", true);
    await click("Save");
    const [saved, linked] = calls.map(([, args]) => args as never);
    expect(saved).toMatchObject({
      asset: { name: "Fund WRLD.PA", symbol: "WRLD.PA", currency: "EUR" },
    });
    expect(linked).toEqual({ asset: ID, listing });
    expect(steps).toHaveLength(2);
  });

  it("shows failures and old prices, and asks about a split", async () => {
    settings.automatic = "on";
    const split = {
      ...{ asset: "s1", date: "2024-06-10", numerator: "10" },
      ...{ denominator: "1", heldBefore: "10", heldAfter: "100" },
      ...{ owedBefore: "0", owedAfter: "0" },
    };
    const holding = { ...HOLDING, price: { date: "2024-01-05", old: true } };
    await open({
      update_steps: () => [{ kind: "prices", asset: "s1" }],
      run_update_step: () => [{ asset: "s1", error: { code: "throttled" } }],
      overview: () => ({ ...OVERVIEW, holdings: [holding], splits: [split] }),
      answer_reported_split: (args) => (calls.push(["answer", args]), null),
    });
    expect((await screen.findByRole("alert")).textContent).toContain("World");
    await screen.findByText("Old price: Jan 5, 2024");
    await click("1 split waits for your answer");
    expect(screen.getByText(/10 units become 100/)).toBeTruthy();
    // The holding, its account and the total.
    expect(screen.getAllByText(/^Uncertain result/)).toHaveLength(3);
    screen.getByText(/^Last update: .*, incomplete$/);
    await click("Ignore: World: split 10 for 1 on Jun 10, 2024.");
    const answer = { asset: "s1", date: "2024-06-10", apply: false };
    expect(calls).toEqual([["answer", answer]]);
    expect(settings.updated).not.toBe("");
  });

  it("asks about the next split after an answer", async () => {
    const split = {
      ...{ asset: "s1", date: "2024-06-10", numerator: "10" },
      ...{ denominator: "1", heldBefore: "10", heldAfter: "100" },
      ...{ owedBefore: "0", owedAfter: "0" },
    };
    const next = { ...split, date: "2024-06-20" };
    const answers: unknown[] = [];
    let refresh: (value: unknown) => void = () => undefined;
    await open({
      overview: () =>
        answers.length === 0
          ? { ...OVERVIEW, splits: [split, next] }
          : new Promise((resolve) => (refresh = resolve)),
      answer_reported_split: (args) => (answers.push(args), null),
    });
    const button = (action: string, day: number) =>
      screen.getByRole<HTMLButtonElement>("button", {
        name: `${action}: World: split 10 for 1 on Jun ${String(day)}, 2024.`,
      });
    await userEvent.click(
      await screen.findByText("2 splits wait for your answer"),
    );
    await userEvent.click(button("Apply", 10));
    // A second answer about the same split would be refused.
    expect(button("Apply", 10).disabled).toBe(true);
    expect(button("Ignore", 10).disabled).toBe(true);
    // Not on the page behind the dialog once that button is gone.
    await vi.waitFor(() => {
      expect(document.activeElement?.closest("dialog")).not.toBeNull();
      expect(document.activeElement).not.toBe(button("Apply", 10));
    });
    refresh({ ...OVERVIEW, splits: [next] });
    await vi.waitFor(() => {
      expect(screen.queryByText(/on Jun 10/)).toBeNull();
    });
    await userEvent.click(button("Ignore", 20));
    expect(answers).toEqual([
      { asset: "s1", date: "2024-06-10", apply: true },
      { asset: "s1", date: "2024-06-20", apply: false },
    ]);
  });

  it("updates every asset linked during an update", async () => {
    settings.automatic = "on";
    let finish: (value: unknown[]) => void = () => undefined;
    const steps: unknown[] = [];
    const run = vi.fn(({ step }) => {
      steps.push((step as { asset: string }).asset);
      return steps.length === 1
        ? new Promise((resolve) => (finish = resolve))
        : [];
    });
    const assets = ["s0", "s1", "s2"];
    await open({
      update_steps: () => assets.map((asset) => ({ kind: "prices", asset })),
      run_update_step: run,
    });
    await vi.waitFor(() => {
      expect(steps).toHaveLength(1);
    });
    void startUpdate("s1");
    void startUpdate("s2");
    finish([]);
    await vi.waitFor(() => {
      expect(steps).toEqual(["s0", "s1", "s2", "s1", "s2"]);
    });
  });

  it("shows the new results of an open holding after an update", async () => {
    settings.automatic = "on";
    let finish: (value: unknown[]) => void = () => undefined;
    let quantity = "10";
    await open({
      update_steps: () => [{ kind: "prices", asset: "s1" }],
      run_update_step: () => new Promise((resolve) => (finish = resolve)),
      overview: () => ({ ...OVERVIEW, holdings: [{ ...HOLDING, quantity }] }),
    });
    await userEvent.click(
      await screen.findByRole("button", { name: /^Details: World/ }),
    );
    const content = () => assetPage().textContent;
    expect(content()).not.toContain("77");
    quantity = "77";
    finish([]);
    await vi.waitFor(() => {
      expect(content()).toContain("77");
    });
  });

  it("does not claim an update when there is nothing to ask for", async () => {
    settings.automatic = "on";
    await open({ update_steps: () => [] });
    await screen.findByText(/^Nothing to update/);
    expect(settings.updated).toBe("");
  });

  it("updates when the user comes back, but not too often", async () => {
    settings.automatic = "on";
    const steps = vi.fn(() => [{ kind: "rates" }]);
    await open({ update_steps: steps, run_update_step: () => [] });
    await screen.findByText(/^Last update/);
    const comeBack = () =>
      document.dispatchEvent(new Event("visibilitychange"));
    comeBack();
    expect(steps).toHaveBeenCalledTimes(1);
    settings.updated = "2024-01-01T00:00:00.000Z";
    comeBack();
    comeBack();
    await vi.waitFor(() => {
      expect(settings.updated).not.toContain("2024");
    });
    expect(steps).toHaveBeenCalledTimes(2);
  });

  it("asks nothing when opening if the user or a recent update says so", async () => {
    const steps = vi.fn(() => []);
    Object.assign(settings, {
      updated: new Date().toISOString(),
      automatic: "on",
    });
    await open({ update_steps: steps });
    expect(steps).not.toHaveBeenCalled();
    await click("Update prices");
    expect(steps).toHaveBeenCalledOnce();
    cleanup();
    Object.assign(settings, { updated: "", automatic: "off" });
    await open({ update_steps: steps });
    expect(steps).toHaveBeenCalledOnce();
  });
});

describe("market data", () => {
  it("shows a long list in pages, from the newest", async () => {
    const rates = Array.from({ length: 150 }, (_, index) => ({
      date: `${String(1900 + index)}-01-01`,
      usdPerEur: "1.1",
    }));
    await open({ exchange_rates: () => rates });
    await click("Settings");
    await click("Exchange rates");
    await screen.findByText("Jan 1, 2049");
    expect(screen.getAllByRole("rowheader")).toHaveLength(100);
    await click("Next");
    expect(screen.getAllByRole("rowheader")).toHaveLength(50);
    expect(screen.getByText("Jan 1, 1900")).toBeTruthy();
  });

  it("fills in the quantity held when selling", async () => {
    await open({ held_units: () => ({ quantity: "2.5", short: false }) });
    await click("Operations");
    await click("Add");
    await click("A purchase");
    await userEvent.selectOptions(screen.getByLabelText("Type"), "Sale");
    await click("Sell all");
    const quantity = screen.getByLabelText("Quantity");
    expect(quantity).toHaveProperty("value", "2.5");
  });

  it("edits a split and deletes a price", async () => {
    const split = {
      asset: "s1",
      date: "2024-02-01",
      numerator: "4",
      denominator: "1",
    };
    await open({
      splits: () => [split],
      prices: () => [{ asset: "s1", date: "2024-03-01", price: "10" }],
    });
    await click("Assets");
    await openSettings(/^World/);
    await screen.findByText("4 for 1");
    await click("Edit: Feb 1, 2024, 4 for 1");
    await type("Units after", "5 000");
    await click("Save");
    await click("Delete: Mar 1, 2024, €10.00");
    await click("Delete", screen.getByRole("dialog"));
    expect(calls).toEqual([
      [
        "save_split",
        { split: { ...split, numerator: "5000" }, oldDate: split.date },
      ],
      ["delete_price", { asset: "s1", date: "2024-03-01" }],
    ]);
  });

  it("adds an exchange rate", async () => {
    await open({ exchange_rates: () => [] });
    await click("Settings");
    await click("Exchange rates");
    await screen.findByText(/No exchange rate yet/);
    await click("New exchange rate");
    await type("Date", "2024-01-02");
    await type("Dollars for one euro", "1,0956");
    await click("Save");
    const rate = { date: "2024-01-02", usdPerEur: "1.0956" };
    expect(calls).toEqual([["set_exchange_rate", { rate }]]);
  });
});

describe("files for other applications", () => {
  it("exports in the chosen format, unless the user cancels", async () => {
    let chosen = false;
    const formats: unknown[] = [];
    await open({
      export_data: ({ format }) => (formats.push(format), chosen),
    });
    await click("Settings");
    await click("Export the data");
    await click("Choose the file");
    expect(screen.getByText(/No file was chosen/)).toBeTruthy();
    chosen = true;
    await userEvent.selectOptions(screen.getByLabelText("Format"), "JSON");
    await click("Choose the file");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByText("The file is saved.")).toBeTruthy();
    expect(formats).toEqual(["csv", "json"]);
  });
});

describe("backups", () => {
  it("exports, unless the user cancels", async () => {
    let chosen = false;
    const passwords: unknown[] = [];
    await open({
      export_backup: ({ password }) => (passwords.push(password), chosen),
    });
    await click("Settings");
    await click("Export a backup");
    expect(screen.getByText(/anyone who has the file can read/)).toBeTruthy();
    await click("Choose the file");
    expect(screen.queryByText("The backup is saved.")).toBeNull();
    // On Android, a chooser that failed gives the same answer: it must not be silent.
    expect(screen.getByText(/No file was chosen/)).toBeTruthy();
    chosen = true;
    await type("Password (optional)", "secret");
    expect(screen.getByText(/nobody can recover/)).toBeTruthy();
    await click("Choose the file");
    expect(screen.getByRole("alert").textContent).toContain("not the same");
    await type("Repeat the password", "secret");
    await click("Choose the file");
    expect(screen.getByText("The backup is saved.")).toBeTruthy();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(passwords).toEqual([null, "secret"]);
  });

  it("asks for the password of an encrypted backup", async () => {
    await open({
      import_backup: fail({ code: "password_needed" }),
      unlock_backup: ({ password }) =>
        password === "right" ? COMPARISON : fail({ code: "wrong_password" })(),
    });
    await click("Settings");
    await click("Import a backup");
    await type("Password", "wrong");
    await click("Open");
    expect(screen.getByRole("alert").textContent).toContain("not the right");
    await type("Password", "right");
    await click("Open");
    expect(screen.getByText("Replace the portfolio?")).toBeTruthy();
    await click("Cancel");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(calls).toEqual([["forget_backup", {}]]);
  });

  it("offers the data of the other installation", async () => {
    await open({
      other_installation: () => "Portfolio",
      open_other_installation: () => COMPARISON,
    });
    await click("Settings");
    await userEvent.click(
      await screen.findByText("Copy the data of Portfolio"),
    );
    expect(screen.getByText("Replace the portfolio?")).toBeTruthy();
  });

  it("replaces the portfolio only after a confirmation", async () => {
    let restored = false;
    await open({
      import_backup: () => COMPARISON,
      restore_backup: () => ((restored = true), null),
      accounts: () => (restored ? [{ ...ACCOUNT, name: "Restored" }] : []),
    });
    await click("Settings");
    await click("Import a backup");
    const dialog = screen.getByRole("dialog");
    expect(dialog.textContent).toMatch(/Current portfolio.*8.*Backup.*7/);
    await click("Cancel");
    expect(calls).toEqual([["forget_backup", {}]]);

    await click("Import a backup");
    update.pricesChecked = "2025-03-31T12:00:00Z";
    await click("Replace");
    expect(calls.slice(1)).toEqual([["restore_backup", { id: 3 }]]);
    // Those were the prices of the other portfolio.
    expect(update.pricesChecked).toBe("");
    await screen.findByRole("heading", { name: "Home" });
    await click("Accounts");
    expect(screen.getByRole("rowheader", { name: "Restored" })).toBeTruthy();
  });

  it("explains why a file is refused, and accepts a cancelled choice", async () => {
    let answer: Handler = fail({ code: "backup_damaged" });
    await open({ import_backup: (args) => answer(args) });
    await click("Settings");
    await click("Import a backup");
    expect(screen.getByRole("alert").textContent).toContain("damaged");
    answer = () => null;
    await click("Import a backup");
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByText(/No file was chosen/)).toBeTruthy();
  });

  it("ignores a password checked after its dialog was closed", async () => {
    let answer: (comparison: unknown) => void = () => undefined;
    await open({
      import_backup: fail({ code: "password_needed" }),
      unlock_backup: () => new Promise((resolve) => (answer = resolve)),
    });
    await click("Settings");
    await click("Import a backup");
    await click("Open");
    await click("Cancel");
    answer(COMPARISON);
    await new Promise((resolve) => setTimeout(resolve));
    expect(screen.queryByRole("dialog")).toBeNull();
    // Nor does the core keep it: the checks of the alerts would wait for it.
    expect(calls).toEqual([
      ["forget_backup", {}],
      ["forget_backup", {}],
    ]);
  });

  it("does not keep a backup chosen after the settings were left", async () => {
    let answer: (comparison: unknown) => void = () => undefined;
    await open({
      import_backup: () => new Promise((resolve) => (answer = resolve)),
    });
    await click("Settings");
    await click("Import a backup");
    await click("Home");
    answer(COMPARISON);
    await waitFor(() => {
      expect(calls).toEqual([["forget_backup", {}]]);
    });
  });

  it("cannot be cancelled while the portfolio is being replaced", async () => {
    let fails: (cause: unknown) => void = () => undefined;
    await open({
      import_backup: () => COMPARISON,
      restore_backup: () => new Promise((_, reject) => (fails = reject)),
    });
    await click("Settings");
    await click("Import a backup");
    await click("Replace");
    await click("Cancel");
    fails({ code: "store_unavailable" });
    expect((await screen.findByRole("alert")).textContent).toContain("space");
    await click("Cancel");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("restores an automatic backup", async () => {
    const backup = {
      name: "automatic-1",
      time: "2024-06-30T12:00:00Z",
      reason: "before-update",
    };
    let opened: unknown;
    await open({
      automatic_backups: () => [backup],
      open_automatic_backup: ({ name }) => ((opened = name), COMPARISON),
      restore_backup: fail({ code: "store_unavailable" }),
    });
    await click("Settings");
    await screen.findByText("Before an update");
    await userEvent.click(screen.getByRole("button", { name: /^Restore/ }));
    expect(opened).toBe("automatic-1");
    // A failure keeps the dialog open, to try again.
    await click("Replace");
    expect(screen.getByRole("alert").textContent).toContain("free disk space");
  });

  const MERGE = {
    counts: [
      { kind: "account", effect: "added", count: 1 },
      { kind: "transaction", effect: "added", count: 12 },
      { kind: "transaction", effect: "replaced", count: 21 },
      { kind: "asset", effect: "brought_back", count: 1 },
    ],
    changes: 22,
    page: 20,
    problems: [],
    lookalikes: [],
    ahead: null,
  };
  const CHANGE = {
    kind: "transaction",
    effect: "replaced",
    old: TRANSACTION,
    new: { ...TRANSACTION, account: "new", quantity: "2", note: "Checked" },
    names: ["Savings", "World"],
    currency: null,
  };

  it("merges after a preview, then shows the result", async () => {
    let merged = false;
    const starts: unknown[] = [];
    await open({
      import_backup: () => COMPARISON,
      preview_merge: () => MERGE,
      merge_changes: ({ start }) => (
        starts.push(start),
        [
          { ...CHANGE, new: { ...CHANGE.new, note: `From ${String(start)}` } },
          {
            kind: "asset",
            effect: "brought_back",
            old: null,
            new: ASSET,
            names: [],
            currency: null,
          },
        ]
      ),
      merge_backup: () => ((merged = true), { ...MERGE }),
      accounts: () => (merged ? [{ ...ACCOUNT, name: "Merged" }] : [ACCOUNT]),
    });
    await click("Settings");
    await click("Merge a backup");
    await screen.findByText("12 added, 21 replaced");
    const dialog = within(screen.getByRole("dialog"));
    dialog.getByText("Transaction: Savings, World, Jan 2, 2024");
    dialog.getByText("Account: Savings instead of Broker");
    dialog.getByText("Quantity: 2 instead of 1.5");
    dialog.getByText("Note: From 0 instead of nothing");
    // What did not change is left out.
    expect(dialog.queryByText(/^Unit price/)).toBeNull();
    dialog.getByText("Asset: World");
    dialog.getByText("Symbol: WRLD");
    await click("Next");
    await dialog.findByText("Note: From 20 instead of nothing");
    expect(starts).toEqual([0, 20]);
    expect(calls).toEqual([]);

    await click("Merge", screen.getByRole("dialog"));
    await screen.findByText("The backup is merged");
    expect(document.activeElement?.textContent).toMatch(/This is what changed/);
    // The list starts again.
    await screen.findByText("Note: From 0 instead of nothing");
    expect(calls).toEqual([["merge_backup", { id: 3 }]]);
    await click("Close");
    await screen.findByRole("heading", { name: "Home" });
    await click("Accounts");
    screen.getByRole("rowheader", { name: "Merged" });
  });

  it("warns before a merge, and says what to correct", async () => {
    const problems = [
      { kind: "oversell", account: "A", asset: "B", date: "2024-01-05" },
      {
        kind: "two_balances",
        account: "A",
        date: "2024-01-05",
        currency: "EUR",
      },
      { kind: "two_splits", asset: "B", dates: ["2024-01-05", "2024-01-06"] },
      { kind: "two_currencies", asset: "C" },
      { kind: "twice", entries: "transaction", account: "D", count: 2 },
    ];
    const lookalikes = Array.from({ length: 7 }, (_, index) => ({
      kind: "account",
      name: `Twin ${String(index)}`,
    }));
    const ahead = "2030-06-30T12:00:00Z";
    await open({
      other_installation: () => "Portfolio",
      open_other_installation: () => COMPARISON,
      preview_merge: () => ({
        ...MERGE,
        changes: 0,
        problems,
        lookalikes,
        ahead,
      }),
      merge_backup: fail({ code: "store_unavailable" }),
    });
    await click("Settings");
    await userEvent.click(
      await screen.findByText("Merge the data of Portfolio"),
    );
    await screen.findByText(/dated Jun 30, 2030/);
    screen.getByText(/Twin 0, .*Twin 4 and 2 more/);
    screen.getByText(/more B would be sold than “A” holds.*Add the purchase/);
    screen.getByText(/two different known balances in EUR on Jan 5, 2024/);
    screen.getByText(/the same split on Jan 5, 2024 and on Jan 6, 2024/);
    screen.getByText(/currency of C was changed on one side only/);
    screen.getByText(/“D”: 2 transactions were entered on each side/);
    // A failure keeps the dialog open, and closing it gives the backup up.
    await click("Merge", screen.getByRole("dialog"));
    expect(screen.getByRole("alert").textContent).toContain("free disk space");
    await click("Cancel");
    expect(calls.at(-1)).toEqual(["forget_backup", {}]);
  });

  it("tells tags with the same name apart from what counts twice", async () => {
    const replaced = { effect: "replaced", names: ["Broker"], currency: null };
    await open({
      import_backup: () => COMPARISON,
      preview_merge: () => ({
        ...MERGE,
        counts: [{ kind: "tagged", effect: "added", count: 3 }],
        lookalikes: [
          { kind: "tag", name: "Risk" },
          { kind: "account", name: "Twin" },
        ],
      }),
      merge_changes: () => [
        { ...replaced, kind: "tag", old: { name: "A" }, new: { name: "B" } },
        { ...replaced, kind: "note", old: { note: "C" }, new: { note: "D" } },
      ],
    });
    await click("Settings");
    await click("Merge a backup");
    await screen.findByText(/same name but stay separate: Risk\./);
    screen.getByText(/started separately: Twin\./);
    screen.getByText("Tags on assets, transactions and income");
    await screen.findByText(/Name: B instead of A/);
    screen.getByText(/Note: D instead of C/);
  });

  it("does not merge what is already there", async () => {
    await open({
      import_backup: () => COMPARISON,
      preview_merge: () => ({ ...MERGE, counts: [], changes: 0 }),
    });
    await click("Settings");
    await click("Merge a backup");
    await screen.findByText(/already has everything/);
    const dialog = screen.getByRole("dialog");
    expect(within(dialog).getAllByRole("button")).toHaveLength(1);
  });

  it("merges an encrypted backup, and explains one that cannot be compared", async () => {
    await open({
      import_backup: fail({ code: "password_needed" }),
      unlock_backup: () => COMPARISON,
      preview_merge: fail({ code: "backup_damaged" }),
    });
    await click("Settings");
    await click("Merge a backup");
    await type("Password", "right");
    await click("Open");
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("damaged");
    expect(screen.queryByText("Replace the portfolio?")).toBeNull();
  });

  it("are not available in the demo", async () => {
    await open({ app_info: () => ({ name: "Test build", demo: true }) });
    await click("Settings");
    expect(screen.getByText(/not available in the demo/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: /backup/ })).toBeNull();
  });
});

describe("application", () => {
  it("labels the demo", async () => {
    await open({ app_info: () => ({ name: "Test build", demo: true }) });
    expect(screen.getByText(/^Demo/)).toBeTruthy();
  });

  it("offers a backup when the file cannot be opened", async () => {
    let unreadable = true;
    await open({
      accounts: () => {
        if (unreadable) fail({ code: "newer_schema" })();
        return [ACCOUNT];
      },
      import_backup: () => ({ id: 3, backup: SUMMARY, current: null }),
      restore_backup: () => ((unreadable = false), null),
    });
    expect(screen.getByRole("alert").textContent).toContain("newer version");
    expect(screen.queryByRole("navigation")).toBeNull();
    expect(screen.queryByText("Export a backup")).toBeNull();
    // There is nothing to merge into.
    expect(screen.queryByText("Merge a backup")).toBeNull();
    await click("Import a backup");
    expect(screen.getByText(/It can’t be read/)).toBeTruthy();
    await click("Replace");
    await screen.findByRole("navigation");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("switches and remembers the language and the theme", async () => {
    await open();
    expect(document.title).toBe("Test build");
    await click("Settings");
    await userEvent.selectOptions(screen.getByLabelText("Language"), "fr");
    await userEvent.selectOptions(screen.getByLabelText("Thème"), "dark");
    expect(document.documentElement.lang).toBe("fr");
    expect(document.documentElement.dataset["theme"]).toBe("dark");
    expect(JSON.parse(localStorage.getItem("settings") ?? "")).toEqual({
      ...settings,
      language: "fr",
      theme: "dark",
    });
  });
});
