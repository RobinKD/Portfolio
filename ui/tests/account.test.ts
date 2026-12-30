import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { tick } from "svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import type { Income } from "../src/lib/api";
import { settings } from "../src/lib/settings.svelte";
import { reload } from "../src/lib/state.svelte";
import { NO_SHORT } from "./short";

const LONG = "Compte-titres ordinaire du courtier au nom très long";
const PEA = { id: "a1", name: "PEA", currency: "EUR" };
const BROKER = { id: "a2", name: LONG, currency: "USD" };
const ASSETS = ["World", "Motors"].map((name, index) => ({
  id: `s${String(index + 1)}`,
  name,
  symbol: null,
  kind: "etf",
  currency: "EUR",
}));

const performance = (value: string, more = {}) => ({
  performance: {
    marketValue: value,
    investedCapital: `${value}0`,
    netGain: `-${value}`,
    returnPercent: "2.5",
    realisedGain: "0",
    unrealisedGain: "3",
    unrealisedPercent: "4.5",
    fees: "1",
    income: "0",
    incomeTax: "0",
    averageUnitCost: null,
    short: NO_SHORT,
    oldRates: [],
    ...more,
  },
});
const worth = (total: string, more = {}) => ({
  worth: {
    total,
    holdings: "10",
    cash: "5",
    estimated: false,
    manualAssets: "0",
    debts: "0",
    shortExchange: "0",
    oldRates: [],
    ...more,
  },
});
const balance = (account: string, amount: string) => ({
  account,
  currency: "EUR",
  amount,
  tooLarge: false,
  disputed: null,
  negative: false,
  estimated: false,
  known: "2024-01-05",
});
const holding = (account: string, asset: string, outcome: unknown) => ({
  account,
  asset,
  quantity: "2",
  short: false,
  price: { date: "2024-06-28", old: false },
  oldOpening: null,
  outcome,
  parts: null,
});
const missing = (asset: string) => ({
  error: {
    code: "missing_data",
    missing: [{ kind: "price", asset, date: "2024-06-30" }],
  },
});
const split = (asset: string) => ({
  asset,
  date: "2024-05-01",
  numerator: 4,
  denominator: 1,
  origin: "fetched",
  heldBefore: "7",
  heldAfter: "28",
  owedBefore: "0",
  owedAfter: "0",
});
const dividend = (account: string, asset: string) => ({
  account,
  asset,
  exDate: "2024-04-01",
  quantity: "2",
  owed: false,
  adjusted: false,
  amount: "1",
  gross: "2",
  currency: "EUR",
  usualTax: null,
  entered: null,
});
const OVERVIEW = {
  start: "2024-01-02",
  end: "2024-06-30",
  portfolio: performance("333"),
  netWorth: worth("9000", { manualAssets: "8000" }),
  accounts: [
    {
      account: "a1",
      outcome: performance("111"),
      cash: [balance("a1", "51")],
      netWorth: worth("162"),
    },
    { account: "a2", outcome: performance("222"), cash: [], netWorth: null },
  ],
  holdings: [
    holding("a1", "s1", performance("111")),
    holding("a2", "s2", performance("222")),
  ],
  oldItems: [{ item: "m1", date: "2020-01-01" }],
  splits: [split("s1"), split("s2")],
  dividends: [dividend("a1", "s1"), dividend("a2", "s2")],
};
const trade = (id: string, account: string, date: string) => ({
  id,
  account,
  asset: account === "a1" ? "s1" : "s2",
  kind: "buy",
  date,
  time: null,
  quantity: "2",
  unitPrice: "10",
  priceCurrency: "EUR",
  fee: "0",
  feeCurrency: "EUR",
  note: null,
});
const income = (id: string, account: string, date: string): Income => ({
  id,
  account,
  asset: null,
  kind: "interest",
  date,
  gross: "12",
  tax: "0",
  currency: "EUR",
  note: null,
});

type Entry = ReturnType<typeof trade> | Income;
let accounts: (typeof PEA)[];
let trades: Entry[];
let incomes: Entry[];
let overview: object;
let calls: [string, Record<string, unknown>][];
/** Accounts that owe units, whatever the day. */
let owing: string[];

const user = userEvent.setup();
const button = (name: string | RegExp, inside: HTMLElement = document.body) =>
  within(inside).getByRole("button", { name });
const click = async (name: string | RegExp, inside?: HTMLElement) => {
  await user.click(button(name, inside));
};
const save = (list: Entry[], entry: Entry) =>
  [...list.filter(({ id }) => id !== entry.id), entry].sort((a, b) =>
    a.date.localeCompare(b.date),
  );

async function open(isPhone = false) {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: isPhone && query.includes("width"),
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  }));
  const answers: Record<string, (args: never) => unknown> = {
    app_info: () => ({ name: "Test build", demo: true }),
    accounts: () => accounts,
    assets: () => ASSETS,
    links: () => ({}),
    manual_items: () => [{ id: "m1", name: "Home", kind: "real_estate" }],
    transactions: () => trades,
    incomes: () => incomes,
    overview: () => overview,
    evolution: () => new Promise(() => undefined),
    net_worth_evolution: () => new Promise(() => undefined),
    held_units: ({ account }: { account: string }) => {
      const short = owing.includes(account);
      return { quantity: short ? "2" : "0", short };
    },
    save_transaction: ({ transaction }: { transaction: Entry }) => {
      trades = save(trades, transaction);
      return null;
    },
    save_income: ({ income }: { income: Entry }) => {
      incomes = save(incomes, income);
      return null;
    },
  };
  mockIPC((command, args) => {
    calls.push([command, args as Record<string, unknown>]);
    const answer = answers[command];
    return answer ? answer(args as never) : [];
  });
  const shown = render(App);
  await screen.findByRole("heading", { level: 1 });
  return shown;
}

const BUBBLE = /^Account shown: /;
const bubble = () => button(BUBBLE);
async function choose(name: string) {
  await user.click(bubble());
  await click(name, screen.getByRole("dialog"));
}
const text = (element: Element | null | undefined) =>
  element?.textContent.replace(/\s+/g, " ").trim() ?? "";
const section = async (title: string) => {
  const heading = await screen.findByRole("heading", { level: 2, name: title });
  const found = heading.closest<HTMLElement>("section, dialog");
  if (!found) throw new Error("no section");
  return found;
};
/** The figures under a title, by name. */
const figures = async (title: string) =>
  Object.fromEntries(
    [...(await section(title)).querySelectorAll("dt")].map((name) => [
      text(name),
      text(name.nextElementSibling),
    ]),
  );
/** All those of the portfolio or of the account, which the row under the chart opens. */
const allFigures = async (title: string) => {
  await section(title);
  await click("See all the figures");
  const found = await figures(`All the figures: ${title}`);
  await click("Close");
  return found;
};
const goTo = (name: string) => click(name, screen.getByRole("navigation"));
const asked = (command: string) => calls.filter(([name]) => name === command);

beforeEach(() => {
  localStorage.clear();
  Object.assign(settings, {
    language: "en",
    period: "all",
    currency: "EUR",
    updated: "",
    automatic: "off",
    transactions: "list",
    account: "",
  });
  accounts = [PEA, BROKER];
  trades = [
    trade("t1", "a1", "2024-01-02"),
    trade("t2", "a2", "2024-02-05"),
    trade("t3", "a2", "2024-02-06"),
  ];
  incomes = [income("i1", "a1", "2024-01-09")];
  overview = OVERVIEW;
  owing = [];
  calls = [];
});

describe("the choice", () => {
  it("is made in the accounts tab, apart from the actions, and remembered", async () => {
    await open();
    await goTo("Accounts");
    expect(screen.queryByRole("button", { name: BUBBLE })).toBeNull();
    const choices = screen.getAllByRole("radio");
    expect(choices.map((choice) => text(choice.closest("label")))).toEqual([
      "All accounts",
      "PEA",
      LONG,
    ]);
    expect(screen.getByRole("radio", { checked: true })).toBe(choices[0]);
    const first = choices[0]?.closest("tr");
    expect(first?.querySelector("button")).toBeNull();

    await user.click(screen.getByText("PEA"));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("radio", { checked: true })).toBe(choices[1]);
    expect(localStorage.getItem("settings")).toContain('"account":"a1"');
    await click("Edit: PEA");
    expect(screen.getByRole("dialog")).toBeTruthy();
  });

  it.each([false, true])(
    "is made from a bubble in the other tabs, on a phone: %s",
    async (isPhone) => {
      await open(isPhone);
      expect(text(bubble())).toBe("All accounts");
      expect(bubble().closest(".bar")).not.toBeNull();
      await user.click(bubble());
      const dialog = screen.getByRole("dialog");
      expect(within(dialog).queryByText(/does not depend/)).toBeNull();
      expect(button("All accounts", dialog).getAttribute("aria-current")).toBe(
        "true",
      );
      await click(LONG, dialog);
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(document.activeElement).toBe(bubble());
      expect(bubble().getAttribute("aria-label")).toBe(
        `Account shown: ${LONG}`,
      );
      if (isPhone) await goTo("More");
      await click("Assets");
      await user.click(bubble());
      expect(screen.getByText(/does not depend on it/)).toBeTruthy();
      expect(
        button(LONG, screen.getByRole("dialog")).getAttribute("aria-current"),
      ).toBe("true");
    },
  );

  it("closes without choosing with the back button, and with the keyboard", async () => {
    await open();
    bubble().focus();
    await user.keyboard("{Enter}");
    expect(screen.getByRole("dialog")).toBeTruthy();
    await waitFor(() => {
      expect(history.state).toBe(1);
    });
    history.back();
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(document.activeElement).toBe(bubble());

    await user.keyboard("{Enter}");
    screen
      .getByRole("dialog")
      .dispatchEvent(new Event("cancel", { cancelable: true }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(settings.account).toBe("");
  });

  it.each([0, 1])("is not offered with %s account", async (count) => {
    accounts = [PEA].slice(0, count);
    settings.account = "a1";
    await open();
    expect(await section("Portfolio")).toBeTruthy();
    expect(screen.queryByRole("button", { name: BUBBLE })).toBeNull();
    await goTo("Accounts");
    expect(screen.queryAllByRole("radio")).toEqual([]);
    expect(screen.queryByText("All accounts")).toBeNull();
  });

  it("falls back to all accounts once the chosen one is gone", async () => {
    accounts = [PEA, BROKER, { ...PEA, id: "a3", name: "Third" }];
    settings.account = "a3";
    await open();
    expect(text(bubble())).toBe("Third");
    accounts = [PEA, BROKER];
    await reload();
    await waitFor(() => {
      expect(text(bubble())).toBe("All accounts");
    });
    expect((await allFigures("Portfolio"))["Market value"]).toBe("€333.00");
  });

  it("does not come back by itself once it was gone", async () => {
    settings.account = "a2";
    await open();
    accounts = [PEA];
    await reload();
    accounts = [PEA, BROKER];
    await reload();
    await waitFor(() => {
      expect(text(bubble())).toBe("All accounts");
    });
    expect(localStorage.getItem("settings")).toContain('"account":""');
  });

  it("closes with a tap outside of it, and not inside", async () => {
    await open();
    await user.click(bubble());
    const dialog = screen.getByRole("dialog");
    dialog.getBoundingClientRect = () => new DOMRect(100, 100, 200, 300);
    const tap = (clientX: number, clientY: number) => {
      dialog.dispatchEvent(new MouseEvent("click", { clientX, clientY }));
    };
    tap(105, 390);
    await tick();
    expect(screen.queryByRole("dialog")).toBe(dialog);
    tap(50, 390);
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(settings.account).toBe("");
    expect(document.activeElement).toBe(bubble());
  });

  it("is in French too", async () => {
    settings.language = "fr";
    settings.account = "a1";
    await open();
    expect(await section("Compte : PEA")).toBeTruthy();
    await click("Compte affiché : PEA");
    expect(button("Tous les comptes", screen.getByRole("dialog"))).toBeTruthy();
  });
});

describe("the overview", () => {
  it("shows everything with all accounts", async () => {
    await open();
    expect((await allFigures("Portfolio"))["Market value"]).toBe("€333.00");
    expect(await figures("Net worth")).toMatchObject({
      Total: "€9,000.00",
      Property: "€8,000.00",
    });
    expect(screen.getByRole("table", { name: "By account" })).toBeTruthy();
    expect(screen.queryByText(/belong to no account/)).toBeNull();
    expect(screen.getByText(/Home \(Jan 1, 2020\)/)).toBeTruthy();
  });

  it("gives each account the figures of its row in the table by account", async () => {
    await open();
    await section("Portfolio");
    const table = screen.getByRole("table", { name: "By account" });
    const names = within(table).getAllByRole("columnheader").slice(1).map(text);
    const rows = within(table)
      .getAllByRole("row")
      .slice(1)
      .map((row) => within(row).getAllByRole("cell").map(text));
    for (const [index, { name }] of accounts.entries()) {
      await choose(name);
      const own = await allFigures(`Account: ${name}`);
      expect(names.map((column) => own[column])).toEqual(rows[index]);
      expect(screen.queryByRole("table", { name: "By account" })).toBeNull();
    }
    expect(asked("overview")).toHaveLength(1);
  });

  const ATTENTION = [
    ["1 split waits for your answer", 1],
    ["1 dividend to confirm", 0],
  ] as const;

  it("shows only what concerns the account", async () => {
    settings.account = "a1";
    await open();
    await section("Account: PEA");
    const total = document.querySelector<HTMLElement>(".attention");
    if (!total) throw new Error("nothing to answer");
    const holdings = screen.getByRole("table", { name: "Holdings" });
    expect(within(holdings).getAllByRole("rowheader").map(text)).toEqual([
      expect.stringMatching(/^World PEA, 2/),
    ]);
    for (const [row, others] of ATTENTION) {
      await userEvent.click(within(total).getByText(row));
      const waiting = within(screen.getByRole("dialog"));
      expect(waiting.getAllByText(/World/).length).toBeGreaterThan(0);
      expect(waiting.queryByText(/Motors/)).toBeNull();
      expect(waiting.queryAllByText(/for all accounts together/)).toHaveLength(
        others,
      );
      await userEvent.click(waiting.getByRole("button", { name: "Close" }));
    }

    const worth = await section("Net worth: PEA");
    expect(await figures("Net worth: PEA")).toMatchObject({
      Total: "€162.00",
      Holdings: "€10.00",
      Cash: "€5.00",
    });
    expect(within(worth).getByText(/belong to no account/)).toBeTruthy();
    expect(within(worth).getByText("Cash: €51.00")).toBeTruthy();
    expect(screen.queryByText(/Home \(/)).toBeNull();

    await section("Evolution: PEA");
    await waitFor(() => {
      expect(asked("evolution").at(-1)?.[1]).toMatchObject({ account: "a1" });
    });
    await choose("All accounts");
    await waitFor(() => {
      expect(asked("evolution").at(-1)?.[1]).not.toHaveProperty("account");
    });
    await choose(LONG);
    expect(await section(`Account: ${LONG}`)).toBeTruthy();
    expect(screen.queryByRole("heading", { name: /^Net worth/ })).toBeNull();
  });

  it("tells the exchange rate on short sales only where it counts", async () => {
    const own = worth("162", { shortExchange: "-7" });
    const [pea, broker] = OVERVIEW.accounts;
    overview = {
      ...OVERVIEW,
      netWorth: worth("9000", { shortExchange: "-7" }),
      accounts: [
        { ...pea, netWorth: own },
        { ...broker, netWorth: worth("30") },
      ],
    };
    const line = "Exchange rate on short sales";
    await open();
    expect(await figures("Net worth")).toMatchObject({ [line]: "-€7.00" });
    await choose("PEA");
    expect(await figures("Net worth: PEA")).toMatchObject({
      Total: "€162.00",
      [line]: "-€7.00",
    });
    expect(screen.getByText(/gained or lost/)).toBeTruthy();
    await choose(LONG);
    expect(await figures(`Net worth: ${LONG}`)).not.toHaveProperty([line]);
    expect(screen.queryByText(/gained or lost/)).toBeNull();
  });

  it("keeps the failure of one account away from the others", async () => {
    const [first, second] = OVERVIEW.accounts;
    const [world, motors] = OVERVIEW.holdings;
    overview = {
      ...OVERVIEW,
      portfolio: missing("s2"),
      accounts: [first, { ...second, outcome: missing("s2") }],
      holdings: [world, { ...motors, outcome: missing("s2") }],
      splits: [],
      dividends: [],
    };
    settings.account = "a1";
    await open();
    expect((await allFigures("Account: PEA"))["Market value"]).toBe("€111.00");
    expect(screen.queryByText(/Motors/)).toBeNull();

    await choose(LONG);
    expect((await screen.findAllByText(/Motors/)).length).toBeGreaterThan(1);
    expect(await figures(`Account: ${LONG}`)).toEqual({});
    await choose("PEA");
    await waitFor(() => {
      expect(screen.queryByText(/Motors/)).toBeNull();
    });
  });
});

describe("the transactions", () => {
  const dates = () =>
    screen
      .getAllByRole("row")
      .slice(1)
      .map((row) => text(row.children[1]));

  it("lists and filters only those of the account", async () => {
    await open();
    await goTo("Operations");
    expect(dates()).toHaveLength(4);
    await choose(LONG);
    expect(dates()).toEqual(["Feb 6, 2024", "Feb 5, 2024"]);
    expect(screen.queryByRole("button", { name: "Filter" })).toBeNull();
    expect(
      screen.getByText(`Only the account “${LONG}” is shown.`),
    ).toBeTruthy();
    await choose("PEA");
    expect(dates()).toEqual(["Jan 9, 2024", "Jan 2, 2024"]);
    await user.click(screen.getByRole("button", { name: "Filter" }));
    expect(screen.getByLabelText("Show")).toBeTruthy();
  });

  it("opens the calendar on a day of the account", async () => {
    settings.transactions = "calendar";
    await open();
    await goTo("Operations");
    const day = () => text(document.querySelector("#day-title"));
    expect(day()).toContain("February 6, 2024");
    await choose("PEA");
    expect(day()).toContain("January 9, 2024");
    await choose(LONG);
    expect(day()).toContain("February 6, 2024");
  });

  it("says that an account has none, and still lets the user add one", async () => {
    incomes = [];
    trades = trades.filter(({ account }) => account === "a2");
    settings.account = "a1";
    await open();
    await goTo("Operations");
    expect(screen.getByText("No transaction in “PEA”.")).toBeTruthy();
    expect(button("Add")).toHaveProperty("disabled", false);
  });

  it.each(["list", "calendar"] as const)(
    "starts with the account, and says where another one got the entry, in the %s",
    async (view) => {
      settings.transactions = view;
      settings.account = "a2";
      await open();
      await goTo("Operations");
      await click("Add");
      await click("A purchase");
      const field = screen.getByLabelText("Account", { selector: "dialog *" });
      expect(field).toHaveProperty("value", "a2");
      await user.selectOptions(field, "a1");
      await user.type(screen.getByLabelText("Quantity"), "3");
      const price = screen.getByLabelText("Unit price");
      await user.clear(price);
      await user.type(price, "4");
      const date = screen.getByLabelText("Date");
      await user.clear(date);
      await user.type(date, "2024-03-05");
      await click("Save");
      expect(await screen.findByText(/^Saved in “PEA”/)).toBeTruthy();
      expect(document.body.textContent).not.toContain("Mar 5, 2024");

      await click("Show this account");
      expect(text(bubble())).toBe("PEA");
      expect(screen.queryByText(/^Saved in/)).toBeNull();
      expect(dates()).toContain("Mar 5, 2024");
      expect(document.activeElement).not.toBe(document.body);
    },
  );

  it("starts an income with the account, and says nothing when it stays there", async () => {
    settings.account = "a2";
    await open();
    await goTo("Operations");
    await click("Add");
    await click("A dividend or interest");
    const field = screen.getByLabelText("Account", { selector: "dialog *" });
    expect(field).toHaveProperty("value", "a2");
    await user.type(screen.getByLabelText("Gross amount"), "3");
    await click("Save");
    await waitFor(() => {
      expect(dates()).toHaveLength(3);
    });
    expect(screen.queryByText(/^Saved in/)).toBeNull();
  });

  describe("with a cost of a short sale", () => {
    const short = (id: string, account: string, asset: string, date: string) =>
      ({ ...trade(id, account, date), asset, kind: "short_sell" }) as const;
    const field = (label: string) =>
      screen.getByLabelText<HTMLSelectElement>(label, {
        selector: "dialog *",
      });
    const chooseCost = () => user.selectOptions(field("Type"), "Borrowing fee");

    it("proposes one of the account shown", async () => {
      trades = [
        short("t1", "a1", "s2", "2024-01-02"),
        short("t2", "a2", "s2", "2024-02-05"),
      ];
      settings.account = "a1";
      await open();
      await goTo("Operations");
      await click("Add");
      await click("A dividend or interest");
      await chooseCost();
      expect(field("Account").value).toBe("a1");
      expect(field("Asset").value).toBe("s2");
    });

    it("leaves an entry in its account", async () => {
      trades = [short("t2", "a2", "s2", "2024-02-05")];
      const entry: Income = {
        ...income("i1", "a1", "2024-01-09"),
        asset: "s1",
        kind: "dividend",
      };
      incomes = [entry];
      await open();
      await goTo("Operations");
      await click(/^Edit: .*World/);
      await chooseCost();
      expect(field("Account").value).toBe("a1");
      expect(field("Asset").value).toBe("s1");
    });
  });
});

describe("the cash", () => {
  it("starts with the account, and moves to another one", async () => {
    settings.account = "a2";
    await open();
    await goTo("Accounts");
    await click("Add cash");
    const field = (label: string) =>
      screen.getByLabelText<HTMLSelectElement>(label, {
        selector: "dialog *",
      });
    expect(field("Account").value).toBe("a2");
    await user.selectOptions(field("Type"), "transfer");
    expect(field("From the account").value).toBe("a2");
    expect(field("To the account").value).toBe("a1");
  });

  it("says what a balance leaves out for the account of the form", async () => {
    settings.account = "a2";
    owing = ["a2"];
    trades = ["a1", "a2"].map((account) => ({
      ...trade(`t-${account}`, account, "2024-01-02"),
      kind: "short_sell",
    }));
    await open();
    await goTo("Accounts");
    await click("Add cash");
    const hint = /without the money received from it/;
    await screen.findByText(hint);
    const account = screen.getByLabelText("Account", { selector: "dialog *" });
    await user.selectOptions(account, "a1");
    await waitFor(() => {
      expect(screen.queryByText(hint)).toBeNull();
    });
    await user.selectOptions(account, "a2");
    await screen.findByText(hint);
  });
});
