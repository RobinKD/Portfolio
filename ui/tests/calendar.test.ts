import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import type { Income, Transaction } from "../src/lib/api";
import {
  addDays,
  addMonths,
  busyAfter,
  busyBefore,
  dayIn,
  openingDay,
  weekdayNames,
  weeksOf,
  yearsToChoose,
} from "../src/lib/calendar";
import { clearFilters } from "../src/lib/filters.svelte";
import { today } from "../src/lib/format";
import { settings } from "../src/lib/settings.svelte";
import { reload } from "../src/lib/state.svelte";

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
  await click(settings.language === "fr" ? "Opérations" : "Operations");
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
  clearFilters();
  Object.assign(settings, { language: "en", updated: "", automatic: "off" });
  settings.transactions = "calendar";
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
  beforeEach(() => {
    settings.transactions = "list";
  });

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
    await click("Filter");
    const show = screen.getByLabelText("Show");
    await user.selectOptions(show, "Purchases and sales");
    expect(rows()).toEqual([all[1], all[2]]);
    await user.selectOptions(show, "Dividends and interest");
    expect(rows()).toEqual([all[0], all[3]]);
  });

  it("adds an operation today", async () => {
    await open();
    for (const name of ["A purchase", "A dividend or interest"]) {
      await click("Add");
      await click(name);
      expect(screen.getByLabelText("Date")).toHaveProperty("value", today());
      await click("Cancel");
    }
  });
});

describe("the days", () => {
  it("move over months, years and leap days", () => {
    expect(addDays("2024-02-28", 1)).toBe("2024-02-29");
    expect(addDays("2024-01-01", -1)).toBe("2023-12-31");
    expect(addMonths("2024-01-31", 1)).toBe("2024-02-29");
    expect(addMonths("2023-03-31", -1)).toBe("2023-02-28");
    expect(addMonths("2024-12-15", 1)).toBe("2025-01-15");
    expect(addMonths("2024-02-29", 12)).toBe("2025-02-28");
    // Text of this form has no other years.
    expect(addDays("9999-12-31", 1)).toBe("9999-12-31");
    expect(addDays("0000-01-01", -1)).toBe("0000-01-01");
    expect(addMonths("9999-12-31", 1)).toBe("9999-12-31");
  });

  it("start the week as the language does", () => {
    // September 1, 2024 is a Sunday.
    expect(weeksOf("2024-09", "en")[0]?.[0]).toBe("2024-09-01");
    const french = weeksOf("2024-09", "fr");
    expect(french[0]).toEqual([...Array<null>(6).fill(null), "2024-09-01"]);
    expect(french).toHaveLength(6);
    expect(french.flat().filter((day) => day !== null)).toHaveLength(30);
    expect(weeksOf("2024-02", "fr").flat()).toContain("2024-02-29");
    expect(weekdayNames("en")[0]).toEqual({ short: "Sun", long: "Sunday" });
    expect(weekdayNames("fr")[0]).toEqual({ short: "lun", long: "lundi" });
  });

  it("open where there are operations", () => {
    const days = ["2024-01-02", "2024-01-20", "2024-03-05", "2024-05-09"];
    expect(openingDay(days, "2024-01-10")).toBe("2024-01-20");
    expect(openingDay(days, "2024-04-10")).toBe("2024-03-05");
    expect(openingDay(days, "2023-04-10")).toBe("2024-01-20");
    expect(openingDay([], "2023-04-10")).toBe("2023-04-10");
    expect(busyBefore(days, "2024-03")).toBe("2024-01-20");
    expect(busyAfter(days, "2024-03")).toBe("2024-05-09");
    expect(busyBefore(days, "2024-01")).toBeUndefined();
    expect(busyAfter(days, "2024-05")).toBeUndefined();
    expect(dayIn(days, "2024-01", "2024-03-05")).toBe("2024-01-20");
    expect(dayIn(days, "2024-02", "2024-03-31")).toBe("2024-02-29");
    const years = yearsToChoose(["1999-01-01"], "2031-01-01", "2024-04-10");
    expect(years.slice(0, 2)).toEqual(["1999", "2014"]);
    expect(years.slice(-2)).toEqual(["2024", "2031"]);
  });
});

/** The names of the actions on the operations below the calendar. */
const edits = () =>
  screen
    .queryAllByRole("button", { name: /^(Edit|Modifier) ?:/ })
    .map((button) => button.getAttribute("aria-label"));
const chosen = () =>
  within(screen.getByRole("grid", { hidden: true }))
    .getByRole("gridcell", { selected: true })
    .querySelector("button")
    ?.getAttribute("aria-label");
const field = (label: string) => screen.getByLabelText<HTMLInputElement>(label);
const inDialog = () => screen.getByRole("dialog");
async function typeIn(label: string, text: string) {
  await user.clear(field(label));
  await user.type(field(label), text);
}

const DIVIDEND = "Edit: Dividend, World, Feb 5, 2024";
const SALE = "Edit: Sale, 0.5 × World, Feb 5, 2024";
const PURCHASE = "Edit: Purchase, 2 × World, Jan 2, 2024";
const FEBRUARY_5 = "Monday, February 5, 2024, 1 sale, 1 dividend";

describe("the calendar", () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["Date"], now: new Date(2024, 4, 15, 12) });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("opens on the last month with operations, on its latest day", async () => {
    trades.push(trade("t3", "2024-02-05"), trade("t4", "2024-02-03"));
    await open();
    const name = "Monday, February 5, 2024, 1 purchase, 1 sale, 1 dividend";
    expect(screen.getByRole("grid", { name: "February 2024" })).toBeTruthy();
    expect(chosen()).toBe(name);
    const marks = screen.getByRole("button", { name }).querySelectorAll("svg");
    expect([...marks].map((mark) => mark.classList[1])).toEqual([
      "buy",
      "sell",
      "dividend",
    ]);
    expect(new Set([...marks].map((mark) => mark.innerHTML)).size).toBe(3);
    expect(
      screen.getByRole("heading", { name: "Monday, February 5, 2024" }),
    ).toBeTruthy();
    expect(edits()).toEqual([
      DIVIDEND,
      "Edit: Purchase, 2 × World, Feb 5, 2024",
      SALE,
    ]);
  });

  it("opens on the current month if it has operations", async () => {
    trades.push(trade("t3", "2024-05-15"), trade("t4", "2024-05-02"));
    trades.push(trade("t5", "2024-05-15"), trade("t6", "2024-06-01"));
    await open();
    expect(chosen()).toBe("Wednesday, May 15, 2024, 2 purchases");
    const today = screen.getByRole("button", { current: "date" });
    expect(today.getAttribute("aria-label")).toBe(chosen());
  });

  it("shows the operations of the chosen day, and none for an empty one", async () => {
    await open();
    await click("Saturday, February 3, 2024");
    expect(edits()).toEqual([]);
    expect(screen.getByText("No operation on this day.")).toBeTruthy();
    const reveal = vi.spyOn(Element.prototype, "scrollIntoView");
    reveal.mockClear();
    await click(FEBRUARY_5);
    expect(edits()).toEqual([DIVIDEND, SALE]);
    // Below the calendar, they can be out of sight on a phone.
    expect(reveal).toHaveBeenCalledOnce();
  });

  it("goes from month to month, with or without operations", async () => {
    trades.push(trade("t3", "2023-06-10"), trade("t4", "2023-06-20"));
    await open();
    await click("Previous month");
    expect(chosen()).toBe("Tuesday, January 2, 2024, 1 purchase");
    await click("Previous month");
    await click("Previous month");
    expect(chosen()).toBe("Thursday, November 30, 2023");
    await click("Previous month with operations");
    expect(chosen()).toBe("Tuesday, June 20, 2023, 1 purchase");
    const previous = screen.getByRole("button", {
      name: "Previous month with operations",
    });
    // It keeps the focus, but there is nothing before.
    expect(previous.getAttribute("aria-disabled")).toBe("true");
    await user.click(previous);
    expect(chosen()).toBe("Tuesday, June 20, 2023, 1 purchase");
    await click("Next month with operations");
    expect(chosen()).toBe("Sunday, December 31, 2023, 1 interest payment");
    await click("Next month");
    expect(chosen()).toBe("Tuesday, January 2, 2024, 1 purchase");
    await user.selectOptions(field("Month"), "February");
    expect(chosen()).toBe(FEBRUARY_5);
    await user.selectOptions(field("Year"), "2019");
    expect(chosen()).toBe("Tuesday, February 5, 2019");
    const said = screen.getAllByRole("status").map((line) => line.textContent);
    expect(said).toContain("February 2019");
  });

  it("is used with the keyboard", async () => {
    await open();
    const days = screen.getByRole("grid");
    const stops = () => days.querySelectorAll("[tabindex='0']");
    expect(stops()).toHaveLength(1);
    (stops()[0] as HTMLElement).focus();
    for (const [key, name] of [
      ["{ArrowLeft}", "Sunday, February 4, 2024"],
      ["{ArrowUp}", "Sunday, January 28, 2024"],
      ["{End}", "Wednesday, January 31, 2024"],
      ["{PageDown}", "Thursday, February 29, 2024"],
      ["{Home}", "Sunday, February 25, 2024"],
      ["{ArrowDown}", "Sunday, March 3, 2024"],
      ["{ArrowRight}", "Monday, March 4, 2024"],
      ["{PageUp}", "Sunday, February 4, 2024"],
      ["{Shift>}{PageUp}{/Shift}", "Saturday, February 4, 2023"],
      ["{Shift>}{PageDown}{/Shift}", "Sunday, February 4, 2024"],
      ["{Control>}{ArrowRight}{/Control}", "Sunday, February 4, 2024"],
      ["{ArrowRight}{Enter}", FEBRUARY_5],
    ] as const) {
      await user.keyboard(key);
      expect(chosen()).toBe(name);
      expect(document.activeElement?.getAttribute("aria-label")).toBe(name);
      expect(stops()).toHaveLength(1);
    }
    expect(edits()).toEqual([DIVIDEND, SALE]);
  });

  it("speaks French, from Monday", async () => {
    settings.language = "fr";
    trades.push(trade("t3", "2024-02-05"), trade("t4", "2024-02-05"));
    await open();
    const headers = within(screen.getByRole("grid"))
      .getAllByRole("columnheader")
      .map((header) => header.textContent);
    expect(headers).toEqual(["lun", "mar", "mer", "jeu", "ven", "sam", "dim"]);
    expect(chosen()).toBe(
      "lundi 5 février 2024, 2 achats, 1 vente, 1 dividende",
    );
    await click("Mois précédent avec opérations");
    await click("Mois précédent");
    expect(chosen()).toBe("dimanche 31 décembre 2023, 1 versement d’intérêts");
    await click("Mois suivant");
    await click("Ajouter ce jour-là");
    expect(field("Date").value).toBe("2024-01-02");
  });

  it("follows the filter, and shows again what it hides once saved", async () => {
    await open();
    await click("Filter");
    await user.selectOptions(field("Show"), "Dividends and interest");
    expect(chosen()).toBe("Monday, February 5, 2024, 1 dividend");
    expect(edits()).toEqual([DIVIDEND]);
    await click("Previous month with operations");
    expect(chosen()).toBe("Sunday, December 31, 2023, 1 interest payment");
    await click("Add on this day");
    await typeIn("Quantity", "3");
    await typeIn("Unit price", "7");
    await click("Save");
    expect(field("Show").value).toBe("all");
    expect(edits()).toHaveLength(2);
  });

  it("adds an operation on the chosen day, and shows it", async () => {
    await open();
    await click("Saturday, February 3, 2024");
    await click("Add on this day");
    expect(field("Date").value).toBe("2024-02-03");
    await typeIn("Quantity", "3");
    await typeIn("Unit price", "7");
    await click("Save");
    expect(chosen()).toBe("Saturday, February 3, 2024, 1 purchase");
    expect(edits()).toEqual(["Edit: Purchase, 3 × World, Feb 3, 2024"]);
    expect(document.activeElement?.textContent.trim()).toBe("Add on this day");

    await click("Add income on this day");
    expect(field("Date").value).toBe("2024-02-03");
    await typeIn("Date", "2024-03-09");
    await typeIn("Gross amount", "4");
    await click("Save");
    expect(chosen()).toBe("Saturday, March 9, 2024, 1 dividend");
  });

  it("goes to the new day of an operation, with the keyboard", async () => {
    await open();
    await click(SALE);
    await typeIn("Date", "2024-04-02");
    await click("Save");
    expect(chosen()).toBe("Tuesday, April 2, 2024, 1 sale");
    // Its button went away with the day.
    const region = screen.getByRole("region", {
      name: "Tuesday, April 2, 2024",
    });
    expect(document.activeElement).toBe(region);
  });

  it("stays on the day of a deleted operation, and keeps the focus", async () => {
    await open();
    await click(DIVIDEND.replace("Edit", "Delete"));
    await click("Delete", inDialog());
    expect(chosen()).toBe("Monday, February 5, 2024, 1 sale");
    expect(edits()).toEqual([SALE]);
    expect(document.activeElement?.tagName).toBe("SECTION");
    // A dialog that changes nothing gives the focus back.
    await click(SALE);
    await click("Cancel");
    expect(document.activeElement?.getAttribute("aria-label")).toBe(SALE);
  });

  it("keeps the focus once nothing is left, and starts again", async () => {
    trades = [trade("t1", "2024-01-02")];
    incomes = [];
    await open();
    await click(PURCHASE.replace("Edit", "Delete"));
    await click("Delete", inDialog());
    expect(screen.queryByRole("grid")).toBeNull();
    expect(screen.getByText("No transaction yet.")).toBeTruthy();
    expect(document.activeElement?.textContent.trim()).toBe("Add");
  });

  it("is refreshed by an update or a merge, without moving", async () => {
    await open();
    trades = [trade("t9", "2024-05-01"), trade("t8", "2024-02-05")];
    await reload();
    expect(await screen.findByLabelText(/February 5.*1 purchase/)).toBeTruthy();
    expect(chosen()).toBe("Monday, February 5, 2024, 1 purchase, 1 dividend");
    expect(edits()).toHaveLength(2);
  });

  it("opens on the first operations a merge brings", async () => {
    trades = [];
    incomes = [];
    await open();
    expect(screen.queryByRole("grid")).toBeNull();
    trades = [trade("t9", "2024-04-01")];
    await reload();
    await screen.findByRole("grid");
    expect(chosen()).toBe("Monday, April 1, 2024, 1 purchase");
    // It is open now: what comes next does not move it either.
    trades = [...trades, trade("t10", "2024-05-02")];
    await reload();
    expect(chosen()).toBe("Monday, April 1, 2024, 1 purchase");
    await click("Next month with operations");
    expect(chosen()).toBe("Thursday, May 2, 2024, 1 purchase");
  });

  it("does not call a day empty when the filter hides its operations", async () => {
    await open();
    await click("Previous month with operations");
    await click("Filter");
    await user.selectOptions(field("Show"), "Dividends and interest");
    expect(chosen()).toBe("Tuesday, January 2, 2024");
    expect(screen.queryByText("No operation on this day.")).toBeNull();
    expect(
      screen.getByText("The filters hide the operations of this day."),
    ).toBeTruthy();
    await click("Wednesday, January 3, 2024");
    expect(screen.getByText("No operation on this day.")).toBeTruthy();
  });

  it("survives a merge that removes what a dialog is about", async () => {
    await open();
    await click(SALE);
    trades = [trade("t1", "2024-01-02")];
    incomes = [];
    await reload();
    await click("Cancel");
    expect(chosen()).toBe("Monday, February 5, 2024");
    expect(screen.getByText("No operation on this day.")).toBeTruthy();
    expect(document.activeElement?.tagName).toBe("SECTION");
  });

  it.each([{}, { transactions: "table" }, { transactions: null }])(
    "is the default when the remembered setting is %o",
    async (stored) => {
      localStorage.setItem("settings", JSON.stringify(stored));
      vi.resetModules();
      const fresh = await import("../src/lib/settings.svelte");
      expect(fresh.settings.transactions).toBe("calendar");
    },
  );

  it("shows a day with many operations in pages", async () => {
    trades = Array.from({ length: 10_000 }, (_, index) =>
      trade(`t${String(index)}`, "2024-02-05"),
    );
    await open();
    expect(chosen()).toBe(
      "Monday, February 5, 2024, 10000 purchases, 1 dividend",
    );
    expect(edits()).toHaveLength(100);
  });

  it("leaves its place to the list, which is remembered", async () => {
    await open();
    const views = screen.getByRole("group", {
      name: "Show the transactions as",
    });
    await click("List", views);
    expect(screen.queryByRole("grid")).toBeNull();
    expect(edits()).toHaveLength(4);
    expect(localStorage.getItem("settings")).toContain('"transactions":"list"');
    await click("Calendar", views);
    expect(chosen()).toBe(FEBRUARY_5);
    expect(
      within(views)
        .getByRole("button", { name: "Calendar" })
        .getAttribute("aria-pressed"),
    ).toBe("true");
  });
});
