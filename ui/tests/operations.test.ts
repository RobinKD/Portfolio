import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import type { Income, Transaction } from "../src/lib/api";
import { clearFilters } from "../src/lib/filters.svelte";
import { settings } from "../src/lib/settings.svelte";

const user = userEvent.setup();

const trade = (id: string, more: Partial<Transaction>): Transaction => ({
  ...{ id, account: "a1", asset: "s1", kind: "buy", date: "2024-02-05" },
  ...{ time: null, quantity: "2", unitPrice: "10.5", priceCurrency: "EUR" },
  ...{ fee: "0", feeCurrency: "USD", note: null, total: "21", ...more },
});
const income = (id: string, more: Partial<Income>): Income => ({
  ...{ id, account: "a1", asset: "s1", kind: "dividend", date: "2024-02-05" },
  ...{ gross: "12", tax: "1.80", currency: "USD", note: null, ...more },
});

let trades: Transaction[];
let incomes: Income[];
let deleted: unknown[];
/** What an answer fails with, once something was deleted. */
let failure: unknown;
/** What a deletion waits for. */
let pending: Promise<void> | undefined;

/** The window is too narrow for a table. */
beforeEach(() => {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: query.includes("79rem"),
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  }));
  localStorage.clear();
  clearFilters();
  Object.assign(settings, {
    ...{ language: "en", automatic: "off", transactions: "list", account: "" },
  });
  deleted = [];
  failure = null;
  pending = undefined;
  trades = [
    trade("t1", { date: "2024-01-02" }),
    trade("t2", { kind: "sell", time: "09:30", fee: "1", note: "Half" }),
  ];
  incomes = [income("i1", {})];
});

async function open(section = "Operations") {
  mockIPC(async (command, args) => {
    const { id } = args as { id?: string };
    switch (command) {
      case "app_info":
        return { name: "Test build", demo: true };
      case "accounts":
        return [{ id: "a1", name: "Broker", currency: "EUR" }];
      case "assets":
        return [
          { id: "s1", name: "World", symbol: null, kind: "etf" },
          { id: "s2", name: "Energy", symbol: null, kind: "etf" },
        ].map((asset) => ({ ...asset, currency: "EUR" }));
      case "tags":
        return [{ id: "g1", name: "Fun" }];
      case "record_tags":
        return { assets: {}, transactions: { t2: ["g1"] }, incomes: {} };
      case "transactions":
        // eslint-disable-next-line @typescript-eslint/only-throw-error -- as the application does
        if (deleted.length > 0 && failure) throw failure;
        return trades;
      case "incomes":
        return incomes;
      case "overview":
        return new Promise(() => undefined);
      case "delete_transaction":
      case "delete_income":
        await pending;
        deleted.push([command, id]);
        trades = trades.filter((entry) => entry.id !== id);
        incomes = incomes.filter((entry) => entry.id !== id);
        return null;
      default:
        return [];
    }
  });
  render(App);
  await screen.findByRole("navigation");
  await click(section);
}

const click = async (name: string | RegExp, inside = document.body) => {
  await user.click(within(inside).getByRole("button", { name }));
};
const dialogs = () => screen.queryAllByRole("dialog");
/** In the dialog in front of the others. */
const answer = (name: string) => click(name, dialogs().at(-1));
const SALE = /^Edit World Sale/;
const rows = () =>
  screen.queryAllByRole("button", { name: /^(Edit|Modifier) / });
const texts = () =>
  rows().map((row) => row.textContent.trim().replace(/\s+/g, " "));

describe("the rows of a narrow window", () => {
  it("say all of an operation in two lines, and more only if there is some", async () => {
    await open();
    expect(screen.queryByRole("table")).toBeNull();
    expect(texts()).toEqual([
      "Edit World Dividend, Feb 5, 2024, Broker $12.00 gross, with $1.80 of tax",
      "Edit World Sale, Feb 5, 2024, 09:30, Broker €21.00 2 × €10.50 Fee: $1.00 Half Tags: \u2068Fun\u2069",
      "Edit World Purchase, Jan 2, 2024, Broker €21.00 2 × €10.50",
    ]);
  });

  it("leave out the day under its title in the calendar", async () => {
    settings.transactions = "calendar";
    await open();
    expect(texts()).toEqual([
      "Edit World Dividend, Broker $12.00 gross, with $1.80 of tax",
      "Edit World Sale, 09:30, Broker €21.00 2 × €10.50 Fee: $1.00 Half Tags: \u2068Fun\u2069",
    ]);
  });

  it("name interest once, a cost as paid, and only the total that is too large", async () => {
    settings.language = "fr";
    trades = [
      trade("t1", { kind: "short_sell" }),
      trade("t2", { total: null }),
    ];
    incomes = [
      income("i1", { asset: null, kind: "interest", gross: "4.2", tax: "0" }),
      income("i2", { kind: "borrow_fee", gross: "3.65", tax: "0" }),
    ];
    settings.transactions = "calendar";
    await open("Opérations");
    const [cost, interest, large, short] = texts().map((text) =>
      text.replace(/[\u00a0\u202f]/g, " "),
    );
    expect(cost).toBe("Modifier World Frais d’emprunt, Broker -3,65 $");
    expect(interest).toBe("Modifier Intérêts Broker 4,20 $ brut, sans impôt");
    expect(large).toMatch(
      /^Modifier World Achat, Broker Total trop grand 2 × 10,50 €/,
    );
    expect(short).toBe(
      "Modifier World Vente à découvert, Broker 21,00 € 2 × 10,50 €",
    );
  });

  it("open the form, which deletes too, all with the keyboard", async () => {
    settings.transactions = "calendar";
    await open();
    screen.getByRole("button", { name: SALE }).focus();
    await user.keyboard("{Enter}");
    expect(dialogs()).toHaveLength(1);
    // Not deleted: the form is still there, with what was typed.
    const quantity = screen.getByLabelText<HTMLInputElement>("Quantity");
    await user.type(quantity, "7");
    await answer("Delete");
    expect(dialogs().at(-1)?.textContent).toContain(
      "Sale, 2 × World, Feb 5, 2024",
    );
    await answer("Cancel");
    expect(dialogs()).toHaveLength(1);
    expect(quantity.value).toBe("27");
    expect(document.activeElement?.textContent.trim()).toBe("Delete");
    // Deleted: nothing is left to ask about it.
    await user.keyboard("{Enter}");
    await answer("Delete");
    await waitFor(() => {
      expect(dialogs()).toHaveLength(0);
    });
    expect(deleted).toEqual([["delete_transaction", "t2"]]);
    expect(rows()).toHaveLength(1);
    expect(document.activeElement?.tagName).toBe("SECTION");
  });

  it("delete an income, and leave its form even if the refresh fails", async () => {
    await open();
    await click(/^Edit World Dividend/);
    await answer("Delete");
    expect(screen.getByText(/will not be proposed again/)).toBeTruthy();
    failure = { code: "storage", detail: "busy" };
    await answer("Delete");
    expect(await screen.findByRole("alert")).toBeTruthy();
    await answer("Cancel");
    await waitFor(() => {
      expect(dialogs()).toHaveLength(0);
    });
    expect(deleted).toEqual([["delete_income", "i1"]]);
  });

  it("cannot leave a deletion under way, which would then close another form", async () => {
    await open();
    await click(SALE);
    await answer("Delete");
    let end = () => {};
    pending = new Promise((resolve) => (end = resolve));
    await answer("Delete");
    await answer("Cancel");
    expect(dialogs()).toHaveLength(2);
    // Nor a second time.
    await answer("Delete");
    end();
    await waitFor(() => {
      expect(dialogs()).toHaveLength(0);
    });
    expect(deleted).toEqual([["delete_transaction", "t2"]]);
  });

  it("only read again what is already deleted", async () => {
    await open();
    await click(SALE);
    await answer("Delete");
    failure = { code: "storage", detail: "busy" };
    await answer("Delete");
    await screen.findByRole("alert");
    failure = null;
    await answer("Delete");
    await waitFor(() => {
      expect(dialogs()).toHaveLength(0);
    });
    expect(deleted).toEqual([["delete_transaction", "t2"]]);
    expect(rows()).toHaveLength(2);
    // The keyboard goes on from the list.
    expect(document.activeElement?.ariaLabel).toBe("List");
  });

  it("offer no deletion for a new operation", async () => {
    settings.transactions = "calendar";
    await open();
    for (const name of ["Add on this day", "Add income on this day"]) {
      await click(name);
      expect(
        within(screen.getByRole("dialog")).queryByRole("button", {
          name: "Delete",
        }),
      ).toBeNull();
      await answer("Cancel");
    }
  });
});

describe("the compact page", () => {
  it("counts the filters behind their button, not the search", async () => {
    await open();
    await user.type(screen.getByLabelText("Search"), "world");
    await click("Filter");
    await user.selectOptions(screen.getByLabelText("Show"), "Sale");
    await user.selectOptions(
      screen.getByLabelText("Tag"),
      screen.getByRole("option", { name: /Fun/ }),
    );
    const button = () =>
      screen.getByRole("button", { name: "Filter, 2 active filters" });
    expect(button().textContent.trim().replace(/\s+/g, " ")).toBe("Filter 2");
    await user.click(button());
    expect(button().getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByLabelText("Show")).toBeNull();
    // What is active stays visible and removable.
    expect(rows()).toHaveLength(1);
    await click("Remove the filter Sale");
    expect(
      screen.getByRole("button", { name: "Filter, 1 active filter" }),
    ).toBeTruthy();
  });

  it("explains only the marks of the month shown", async () => {
    settings.transactions = "calendar";
    await open();
    const keys = () =>
      [...document.querySelectorAll(".keys > span")].map((key) =>
        key.textContent.trim(),
      );
    expect(keys()).toEqual(["Sale", "Dividend"]);
    await click("Previous month");
    expect(keys()).toEqual(["Purchase"]);
    await click("Previous month");
    expect(keys()).toEqual([]);
  });

  it("tells its two kinds of arrows apart", async () => {
    settings.transactions = "calendar";
    await open();
    const shapes = [
      "Previous month with operations",
      "Previous month",
      "Next month",
      "Next month with operations",
    ].map((name) => screen.getByRole("button", { name }).innerHTML);
    expect(new Set(shapes).size).toBe(4);
  });

  it("adds below the operations of the day, and keeps its switch without a match", async () => {
    settings.transactions = "calendar";
    await open();
    const add = screen.getByRole("button", { name: "Add on this day" });
    const last = rows().at(-1);
    expect(last?.compareDocumentPosition(add)).toBe(
      Node.DOCUMENT_POSITION_FOLLOWING,
    );
    await user.type(screen.getByLabelText("Search"), "nowhere");
    expect(rows()).toEqual([]);
    expect(screen.getByRole("button", { name: "List" })).toBeTruthy();
  });
});
