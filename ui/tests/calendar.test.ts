import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import App from "../src/App.svelte";
import type { Income, Transaction } from "../src/lib/api";
import { today } from "../src/lib/format";
import { settings } from "../src/lib/settings.svelte";

const user = userEvent.setup();

const trade = (id: string, date: string, more = {}): Transaction => ({
  id,
  account: "a1",
  asset: "s1",
  kind: "buy",
  date,
  time: null,
  quantity: "2",
  unitPrice: "10.5",
  priceCurrency: "EUR",
  fee: "1",
  feeCurrency: "USD",
  note: null,
  ...more,
});
const income = (id: string, date: string, more = {}): Income => ({
  id,
  account: "a1",
  asset: "s1",
  kind: "dividend",
  date,
  gross: "12",
  tax: "1.80",
  currency: "USD",
  note: null,
  ...more,
});

/** What the application holds. Saving and deleting change it. */
let trades: Transaction[];
let incomes: Income[];

const byDate = <T extends { date: string }>(entries: T[]) =>
  entries.toSorted((a, b) => a.date.localeCompare(b.date));
const withEntry = <T extends { id: string }>(entries: T[], entry: T) => [
  ...entries.filter(({ id }) => id !== entry.id),
  entry,
];

/** Shows the section of the transactions. */
async function open() {
  const answers: Record<string, (args: never) => unknown> = {
    app_info: () => ({ name: "Test build", demo: true }),
    accounts: () => [{ id: "a1", name: "Broker", currency: "EUR" }],
    assets: () => [
      { id: "s1", name: "World", symbol: null, kind: "etf", currency: "EUR" },
    ],
    links: () => ({}),
    transactions: () => byDate(trades),
    incomes: () => byDate(incomes),
    overview: () => new Promise(() => undefined),
    save_transaction: ({ transaction }: { transaction: Transaction }) => {
      trades = withEntry(trades, transaction);
      return null;
    },
    delete_transaction: ({ id }: { id: string }) => {
      trades = trades.filter((entry) => entry.id !== id);
      return null;
    },
    save_income: ({ income }: { income: Income }) => {
      incomes = withEntry(incomes, income);
      return null;
    },
    delete_income: ({ id }: { id: string }) => {
      incomes = incomes.filter((entry) => entry.id !== id);
      return null;
    },
  };
  mockIPC((command, args) => {
    const answer = answers[command];
    return answer ? answer(args as never) : [];
  });
  render(App);
  await screen.findByRole("navigation");
  await click("Transactions");
}

async function click(name: string | RegExp, inside = document.body) {
  await user.click(within(inside).getByRole("button", { name }));
}

const rows = () =>
  screen
    .getAllByRole("row")
    .slice(1)
    .map((row) =>
      [...row.children]
        .slice(0, -1)
        .map((cell) => cell.textContent.trim().replace(/\s+/g, " ")),
    );

beforeEach(() => {
  localStorage.clear();
  Object.assign(settings, { language: "en", updated: "", automatic: "off" });
  trades = [
    trade("t1", "2024-01-02"),
    trade("t2", "2024-02-05", {
      kind: "sell",
      time: "09:30",
      quantity: "0.5",
      note: "Half",
    }),
  ];
  incomes = [
    income("i1", "2024-02-05"),
    income("i2", "2023-12-31", {
      asset: null,
      kind: "interest",
      gross: "4.2",
      tax: "0",
      currency: "EUR",
    }),
  ];
});

describe("the list", () => {
  it("shows every operation from the newest, with its filter", async () => {
    await open();
    const all = [
      [
        "World",
        "Feb 5, 2024",
        "Dividend",
        "Broker",
        "$12.00 gross, $1.80 of tax withheld",
      ],
      [
        "World Half",
        "Feb 5, 2024, 09:30",
        "Sale",
        "Broker",
        "0.5",
        "€10.50",
        "$1.00",
      ],
      ["World", "Jan 2, 2024", "Purchase", "Broker", "2", "€10.50", "$1.00"],
      [
        "Interest",
        "Dec 31, 2023",
        "Interest",
        "Broker",
        "€4.20 gross, no tax withheld",
      ],
    ];
    expect(rows()).toEqual(all);
    const show = screen.getByLabelText("Show");
    await user.selectOptions(show, "Purchases and sales");
    expect(rows()).toEqual([all[1], all[2]]);
    await user.selectOptions(show, "Dividends and interest");
    expect(rows()).toEqual([all[0], all[3]]);
  });

  it("adds an operation today", async () => {
    await open();
    for (const name of ["Add", "Add income"]) {
      await click(name);
      expect(screen.getByLabelText("Date")).toHaveProperty("value", today());
      await click("Cancel");
    }
  });
});
