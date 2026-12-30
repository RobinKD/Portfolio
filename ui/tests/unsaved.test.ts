import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import App from "../src/App.svelte";
import { settings } from "../src/lib/settings.svelte";
import { startUpdate, update } from "../src/lib/update.svelte";
import { NO_SHORT } from "./short";
import { openFigures } from "./asset";

const ACCOUNT = { id: "a1", name: "Broker", currency: "EUR" };
const ALERT = {
  alert: {
    id: "w1",
    kind: "price",
    side: "above",
    asset: "s1",
    threshold: "120",
    currency: "EUR",
    paused: false,
    note: null,
  },
  adjusted: null,
  now: { reading: { value: "110", reached: false } },
  reachedOn: null,
  unseen: null,
};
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
  kind: "sell",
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
  asset: null,
  kind: "interest",
  date: "2024-01-05",
  gross: "5",
  tax: "1",
  currency: "EUR",
  note: null,
};
const CASH = {
  id: "c1",
  account: "a1",
  kind: "balance",
  date: "2024-01-05",
  amount: "398",
  currency: "EUR",
  note: null,
};
const PERFORMANCE = {
  marketValue: "1500",
  investedCapital: "1200",
  netGain: "300",
  returnPercent: "25",
  realisedGain: "0",
  unrealisedGain: "300",
  fees: "0",
  income: "0",
  incomeTax: "0",
  averageUnitCost: "1200",
  short: NO_SHORT,
  unrealisedPercent: "25",
  oldRates: [],
};
const OVERVIEW = {
  start: "2024-01-02",
  end: "2024-06-30",
  portfolio: { performance: PERFORMANCE },
  accounts: [],
  holdings: [
    {
      account: "a1",
      asset: "s1",
      quantity: "1.5",
      price: { date: "2024-06-28", old: false },
      short: false,
      parts: null,
      outcome: { performance: PERFORMANCE },
    },
  ],
  assets: [],
  oldItems: [],
  splits: [],
  dividends: ["2024-03-05", "2024-06-05"].map((exDate) => ({
    account: "a1",
    asset: "s1",
    exDate,
    quantity: "1.5",
    adjusted: false,
    amount: "2",
    gross: "3",
    currency: "USD",
    usualTax: "0.45",
    entered: null,
  })),
};
/** Names of its dividends. */
const DIVIDENDS = [
  "World, Broker, ex-dividend date Mar 5, 2024",
  "World, Broker, ex-dividend date Jun 5, 2024",
] as const;
const SERIES = {
  step: 1,
  points: [{ date: "2024-06-30", value: PERFORMANCE }],
  uncertain: false,
  old: [],
  oldRates: [],
  oldOpening: [],
};
const PROPOSAL = {
  price: "95.5",
  currency: "EUR",
  date: "2024-01-02",
  time: null,
  precision: "day",
  beforeSplit: false,
  converted: null,
};

const ITEM = {
  id: "h1",
  name: "Home",
  kind: "real_estate",
  debt: false,
  currency: "EUR",
  note: null,
  current: { date: "2024-01-02", amount: "5", ended: false, old: false },
};

const user = userEvent.setup();

/** Shows this section of the application. */
async function show(section: string, answers: Record<string, unknown> = {}) {
  const all: Record<string, unknown> = {
    app_info: { name: "Test build", demo: false },
    accounts: [ACCOUNT],
    alerts: [ALERT],
    assets: [ASSET],
    transactions: [TRANSACTION],
    incomes: [INCOME],
    cash_entries: [CASH],
    cash_balances: [],
    manual_items: [ITEM],
    overview: OVERVIEW,
    evolution: SERIES,
    automatic_backups: [],
    exchange_rates: [{ date: "2024-01-02", usdPerEur: "1.1" }],
    links: { s1: { source: "yahoo", symbol: "WRLD" } },
    watched: [],
    tags: [],
    prices: [],
    deleted_prices: [],
    splits: [],
    propose_price: PROPOSAL,
    read_alert: ALERT.now,
    search_listings: [],
    ...answers,
  };
  mockIPC((command) =>
    command in answers ? answers[command] : (all[command] ?? null),
  );
  render(App);
  await screen.findByRole("heading", { level: 1 });
  await click(section);
}

const click = async (name: string) => {
  await user.click(await screen.findByRole("button", { name }));
};
/** Through several buttons, if one leads to another. */
const openForm = async (path: string) => {
  for (const name of path.split(" > ")) await click(name);
};
/** Where the focus goes back to. */
const firstOf = (path: string) => path.replace(/^(Add) > .*|.* > /, "$1");
const PAGE = "World WRLD, ETF, EUR > Asset settings";
/** The dividends wait in a dialog, which stays open below the one of the answer. */
const WAITING = "2 dividends to confirm";
const below = (path: string) => (path.startsWith(WAITING) ? 1 : 0);
const dialogs = () => screen.queryAllByRole("dialog");
const closed = (path = "") =>
  waitFor(() => {
    expect(dialogs()).toHaveLength(below(path));
  });

/** Every way to leave a dialog. jsdom has no Escape for one: the browser sends this event. */
const WAYS: Record<string, () => Promise<void>> = {
  "the button": () => click("Cancel"),
  Escape: () => {
    dialogs()
      .at(-1)
      ?.dispatchEvent(new Event("cancel", { cancelable: true }));
    return Promise.resolve();
  },
  "the back button": async () => {
    await new Promise((resolve) => {
      window.addEventListener("popstate", resolve, { once: true });
      history.back();
    });
  },
};

beforeEach(() => {
  localStorage.clear();
  Object.assign(settings, {
    language: "en",
    automatic: "off",
    period: "all",
    transactions: "list",
  });
  update.available = false;
});

describe.each(Object.entries(WAYS))("leaving with %s", (_, leave) => {
  it.each([
    ["Accounts", "New account"],
    ["Accounts", "Edit: Broker"],
    ["Operations", "Add > A purchase"],
    ["Operations", "Edit: Sale, 1.5 × World, Jan 2, 2024"],
    ["Operations", "Add > A dividend or interest"],
    ["Operations", "Edit: Interest, Broker, Jan 5, 2024"],
    ["Home", `${WAITING} > Confirm…: ${DIVIDENDS[0]}`],
    ["Home", `${WAITING} > Confirm all (2)`],
    ["Accounts", "Add cash"],
    ["Accounts", "Edit: Known balance, €398.00, Broker, Jan 5, 2024"],
    ["Alerts", "New alert"],
    ["Alerts", "Edit: World: price at or above €120.00"],
    ["Property and debts", "New property or debt"],
    ["Property and debts", "Update: Home"],
    ["Assets", "New asset"],
    ["Assets", `${PAGE} > Edit: World`],
    ["Settings", "Exchange rates > New exchange rate"],
    ["Settings", "Export a backup"],
    ["Accounts", "Delete: Broker"],
  ])("closes at once without input: %s, %s", async (section, opener) => {
    await show(section);
    await openForm(opener);
    expect(dialogs()).toHaveLength(1 + below(opener));
    await leave();
    await closed(opener);
    await waitFor(() => {
      expect(document.activeElement).toBe(
        screen.getByRole("button", { name: firstOf(opener) }),
      );
    });
  });
});

const question = () =>
  screen.queryByRole("dialog", { name: "Discard what you entered?" });
const field = (label: string) =>
  screen.getByLabelText<HTMLInputElement | HTMLSelectElement>(label);

/** Changes a field of each form. */
const FORMS: [string, string, string, () => Promise<void>][] = [
  ["Accounts", "New account", "Name", () => user.type(field("Name"), "Bank")],
  [
    "Accounts",
    "Edit: Broker",
    "Currency",
    () => user.selectOptions(field("Currency"), "USD"),
  ],
  [
    "Operations",
    "Add > A purchase",
    "Quantity",
    () => user.type(field("Quantity"), "2.5"),
  ],
  [
    "Operations",
    "Edit: Sale, 1.5 × World, Jan 2, 2024",
    "Type",
    () => user.selectOptions(field("Type"), "Purchase"),
  ],
  [
    "Operations",
    "Add > A dividend or interest",
    "Gross amount",
    () => user.type(field("Gross amount"), "4"),
  ],
  [
    "Home",
    `${WAITING} > Confirm…: ${DIVIDENDS[0]}`,
    "Tax withheld (USD)",
    () => user.type(field("Tax withheld (USD)"), "1"),
  ],
  [
    "Accounts",
    "Add cash",
    "Type",
    () => user.selectOptions(field("Type"), "transfer"),
  ],
  [
    "Accounts",
    "Edit: Known balance, €398.00, Broker, Jan 5, 2024",
    "Balance",
    () => user.type(field("Balance"), "0"),
  ],
  [
    "Alerts",
    "Edit: World: price at or above €120.00",
    "Price (EUR)",
    () => user.type(field("Price (EUR)"), "0"),
  ],
  [
    "Property and debts",
    "New property or debt",
    "Type",
    () => user.selectOptions(field("Type"), "loan"),
  ],
  [
    "Property and debts",
    "Update: Home",
    "Value (EUR)",
    () => user.type(field("Value (EUR)"), "6"),
  ],
  [
    "Assets",
    `${PAGE} > Edit: World`,
    "Name",
    () => user.type(field("Name"), "!"),
  ],
  [
    "Settings",
    "Exchange rates > New exchange rate",
    "Dollars for one euro",
    () => user.type(field("Dollars for one euro"), "1"),
  ],
  [
    "Settings",
    "Export a backup",
    "Password (optional)",
    () => user.type(field("Password (optional)"), "secret"),
  ],
];

describe.each(Object.entries(WAYS))("leaving input with %s", (_, leave) => {
  it.each(FORMS)("asks first: %s, %s", async (section, opener, label, edit) => {
    await show(section);
    await openForm(opener);
    await edit();
    const { value } = field(label);
    await leave();
    await waitFor(() => {
      expect(question()).toBeTruthy();
    });

    await click("Keep editing");
    await waitFor(() => {
      expect(question()).toBeNull();
    });
    expect(field(label).value).toBe(value);
    expect(dialogs()).toHaveLength(1 + below(opener));

    await leave();
    await click("Discard");
    await closed(opener);
    await waitFor(() => {
      expect(document.activeElement).toBe(
        screen.getByRole("button", { name: firstOf(opener) }),
      );
    });
  });

  it("asks again, and keeps the input when the question is left", async () => {
    await show("Accounts");
    await click("New account");
    await user.type(field("Name"), "Bank");
    for (let time = 0; time < 3; time += 1) {
      await WAYS["the back button"]?.();
      await waitFor(() => {
        expect(question()).toBeTruthy();
      });
      await (leave === WAYS["the button"] ? click("Keep editing") : leave());
      await waitFor(() => {
        expect(question()).toBeNull();
      });
      expect(field("Name").value).toBe("Bank");
      await waitFor(() => {
        expect(document.activeElement).toBe(field("Name"));
        // The history, which changes later, is ready for the next way back.
        expect(history.state).toBe(2);
      });
    }
  });
});

it("answers the back button after it was pressed twice in a row", async () => {
  await show("Accounts");
  await click("New account");
  await user.type(field("Name"), "Bank");
  await WAYS["the button"]?.();
  await waitFor(() => {
    expect(question()).toBeTruthy();
    expect(history.state).toBe(3);
  });

  // Android then goes back by two entries at once: past the question and the form.
  await new Promise((resolve) => {
    window.addEventListener("popstate", resolve, { once: true });
    history.go(-2);
  });
  await waitFor(() => {
    expect(question()).toBeTruthy();
    expect(history.state).toBe(3);
  });
  await WAYS["the back button"]?.();
  await waitFor(() => {
    expect(question()).toBeNull();
    expect(document.activeElement).toBe(
      screen.getByRole("button", { name: "Cancel" }),
    );
  });
  expect(field("Name").value).toBe("Bank");
});

it("stays open during a restoration, whatever closes it", async () => {
  let fail: (cause: unknown) => void = () => undefined;
  const summary = { accounts: 1, assets: 1, transactions: 1, lastChange: null };
  await show("Settings", {
    import_backup: { id: 1, current: summary, backup: summary },
    get restore_backup() {
      return new Promise((_, reject) => (fail = reject));
    },
  });
  await click("Import a backup");
  await click("Replace");
  await WAYS["the back button"]?.();
  const dialog = dialogs()[0] as HTMLDialogElement;
  dialog.close();
  dialog.dispatchEvent(new Event("close"));
  await waitFor(() => {
    expect(history.state).toBe(2);
  });
  expect(dialog.open).toBe(true);

  fail({ code: "database" });
  await within(dialog).findByRole("alert");
  await WAYS["the back button"]?.();
  await closed();
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(
    "Settings",
  );
});

it("asks nothing once a change is undone", async () => {
  await show("Operations");
  await click("Edit: Sale, 1.5 × World, Jan 2, 2024");
  await user.type(field("Quantity"), "0");
  await user.type(field("Quantity"), "{Backspace}");
  await user.selectOptions(field("Type"), "Purchase");
  await user.selectOptions(field("Type"), "Sale");
  await click("Cancel");
  expect(dialogs()).toHaveLength(0);
});

it("does not count a proposed price as input", async () => {
  await show("Operations");
  await click("Edit: Sale, 1.5 × World, Jan 2, 2024");
  await click("Propose a price");
  await waitFor(() => {
    expect(field("Unit price").value).toBe("95.5");
  });
  // Reading it does not make it input, but changing it does.
  await user.click(field("Unit price"));
  await user.click(field("Quantity"));
  await click("Cancel");
  expect(dialogs()).toHaveLength(0);

  await click("Edit: Sale, 1.5 × World, Jan 2, 2024");
  await click("Propose a price");
  await waitFor(() => {
    expect(field("Unit price").value).toBe("95.5");
  });
  await user.type(field("Unit price"), "9");
  await click("Cancel");
  expect(question()).toBeTruthy();
});

it("counts typed text that a proposal replaced as gone", async () => {
  await show("Operations");
  await click("Edit: Sale, 1.5 × World, Jan 2, 2024");
  await user.type(field("Unit price"), "9");
  await click("Propose a price");
  await waitFor(() => {
    expect(field("Unit price").value).toBe("95.5");
  });
  await click("Cancel");
  expect(dialogs()).toHaveLength(0);
});

it("does not ask about a search or after saving", async () => {
  await show("Assets");
  await click("New asset");
  await user.type(screen.getByRole("searchbox"), "wor");
  await click("Cancel");
  expect(dialogs()).toHaveLength(0);

  await click("Accounts");
  await click("New account");
  await user.type(field("Name"), "Bank");
  await click("Save");
  await closed();
});

it("keeps the input if the browser closes the dialog by itself", async () => {
  await show("Accounts");
  await click("New account");
  await user.type(field("Name"), "Bank");
  const dialog = dialogs()[0] as HTMLDialogElement;
  // It announces it, without letting anyone prevent it.
  dialog.dispatchEvent(new Event("cancel"));
  expect(question()).toBeNull();
  dialog.close();
  dialog.dispatchEvent(new Event("close"));
  await waitFor(() => {
    expect(question()).toBeTruthy();
  });
  expect(dialog.open).toBe(true);
  await click("Keep editing");
  expect(field("Name").value).toBe("Bank");
});

it("keeps a form open when an update brings what it asks for", async () => {
  const missing = [{ kind: "rate", date: "2024-01-02" }];
  let complete = false;
  const answers = {
    get overview() {
      return complete
        ? OVERVIEW
        : {
            ...OVERVIEW,
            portfolio: { error: { code: "missing_data", missing } },
          };
    },
    update_steps: [],
  };
  await show("Home", answers);
  await click(
    "Enter: EUR/USD exchange rate on Jan 2, 2024, or the last one before",
  );
  await user.type(field("Dollars for one euro"), "1.2");
  complete = true;
  await startUpdate();
  await waitFor(() => {
    expect(
      screen.queryByText("to complete the results", { exact: false }),
    ).toBeNull();
  });
  expect(field("Dollars for one euro").value).toBe("1.2");
});

it("never asks about the period chosen in the details of a holding", async () => {
  await show("Home");
  await click("Details: World, Broker, 1.5 units");
  const dialog = await openFigures();
  const custom = screen.getAllByRole("button", {
    name: "Dates of your choice: World, Broker",
  });
  await user.click(custom.at(-1) ?? dialog);
  const start = [...dialog.querySelectorAll("input")][0];
  if (!start) throw new Error("no date");
  await user.clear(start);
  await user.type(start, "2024-02-01");
  await click("Back");
  await closed();
});
