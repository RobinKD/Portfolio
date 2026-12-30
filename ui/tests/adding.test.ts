import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import { settings } from "../src/lib/settings.svelte";

const user = userEvent.setup();
const account = (id: string, name: string) => ({ id, name, currency: "EUR" });
const WORLD = {
  ...{ id: "s1", name: "World", symbol: null, kind: "etf", currency: "EUR" },
};

/** What the application holds. Saving adds to it. */
let lists: Record<string, unknown[]>;
let calls: [string, unknown][];
/** Whether what is held can no longer be read. */
let isBroken: boolean;
/** Answers the choice of a file to import. */
let choose: (file: unknown) => void;

async function open(isPhone = false) {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: isPhone && query.includes("width"),
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  }));
  mockIPC((command, args) => {
    if (command === "app_info") return { name: "Test build", demo: true };
    const saved: Record<string, string> = {
      save_account: "accounts",
      save_asset: "assets",
      save_transaction: "transactions",
      save_income: "incomes",
      save_cash: "cash_entries",
      add_manual_item: "manual_items",
    };
    const list = saved[command];
    if (list) {
      calls.push([command, args]);
      const entries = Object.values(args ?? {}).flat() as unknown[];
      lists[list] = [
        ...(lists[list] ?? []),
        ...entries.filter((entry) => typeof entry === "object"),
      ];
      return null;
    }
    calls.push([command, args]);
    if (command === "open_import")
      return new Promise((resolve) => (choose = resolve));
    if (["overview", "allocation"].includes(command))
      return new Promise(() => undefined);
    if (isBroken && command === "assets")
      return Promise.reject(new Error("database"));
    if (command === "notes") return { accounts: {}, assets: {} };
    return lists[command] ?? [];
  });
  render(App);
  await screen.findByRole("navigation");
}
const click = async (name: string) => {
  await user.click(await screen.findByRole("button", { name }));
};
const add = async (name: string) => {
  await click("Add");
  await click(name);
};
const title = () =>
  within(screen.getByRole("dialog")).getAllByRole("heading")[0]?.textContent;
const field = (name: string) =>
  screen.getByLabelText<HTMLInputElement>(name, { selector: "dialog *" });
const told = (command: string) => calls.filter(([name]) => name === command);
const closed = () =>
  waitFor(() => {
    expect(screen.queryByRole("dialog")).toBeNull();
  });

beforeEach(() => {
  localStorage.clear();
  Object.assign(settings, {
    ...{ language: "en", automatic: "off", transactions: "calendar" },
    account: "",
  });
  calls = [];
  isBroken = false;
  lists = {
    accounts: [account("a1", "Broker"), account("a2", "Bank")],
    assets: [WORLD],
    transactions: [],
  };
});

describe("the button that adds", () => {
  it.each([
    ["A purchase", "New transaction", "Purchase"],
    ["A sale", "New transaction", "Sale"],
    ["A dividend or interest", "New dividend or interest", "Dividend"],
    ["A cash movement", "New cash entry", "Known balance"],
    ["A property or a debt", "New property or debt", "Real estate"],
    ["A short sale", "New transaction", "Short sale"],
    ["An asset", "New asset", "ETF"],
    ["An account", "New account", null],
  ])("opens the form of: %s", async (name, form, kind) => {
    await open(true);
    await add(name);
    expect(title()).toBe(form);
    if (kind)
      expect(
        field("Type").querySelector("option:checked")?.textContent.trim(),
      ).toBe(kind);
    // Leaving the form gives the focus back to the button.
    await click("Cancel");
    await closed();
    await waitFor(() => {
      expect(document.activeElement?.ariaLabel).toBe("Add");
    });
  });

  it("offers what follows a short sale only after one", async () => {
    await open();
    await click("Add");
    const costs = () =>
      ["A buy back", "A borrowing fee or a dividend owed"].map((name) =>
        screen
          .getByRole("button", { name: new RegExp(`^${name}`) })
          .hasAttribute("disabled"),
      );
    expect(costs()).toEqual([true, true]);
    await click("Close");
    await add("A short sale");
    await user.type(field("Quantity"), "2");
    await user.type(field("Unit price"), "10");
    await click("Save");
    await closed();

    await click("Add");
    expect(costs()).toEqual([false, false]);
    await click("A borrowing fee or a dividend owed");
    expect(field("Type").value).toBe("borrow_fee");
    expect(field("Asset").value).toBe("s1");
  });

  it("leads to an account and an asset first", async () => {
    lists = {};
    await open();
    await click("Add");
    screen.getByText(/needs an account first/);
    await click("A purchase");
    expect(title()).toBe("New account");
    await user.type(field("Name"), "Broker");
    await click("Save");
    await waitFor(() => {
      expect(title()).toBe("New asset");
    });
    await user.type(field("Name"), "World");
    await click("Save");
    await waitFor(() => {
      expect(title()).toBe("New transaction");
    });
    expect(field("Type").value).toBe("buy");
    expect(field("Asset").textContent).toContain("World");
  });

  it("gives up when what is needed first is not added", async () => {
    lists = {};
    await open();
    await add("A purchase");
    await click("Cancel");
    await closed();
    expect(told("save_account")).toEqual([]);
  });

  it("closes with the back button, then goes home", async () => {
    await open(true);
    await click("Operations");
    await click("Add");
    await waitFor(() => {
      expect(history.state).toBe(2);
    });
    const heading = () => screen.getByRole("heading", { level: 1 }).textContent;
    history.back();
    await closed();
    expect(heading()).toBe("Operations");
    history.back();
    await waitFor(() => {
      expect(heading()).toBe("Home");
    });
  });

  it("starts an import where its result is told", async () => {
    await open(true);
    await add("A file to import");
    await screen.findByRole("heading", { name: "Settings" });
    await waitFor(() => {
      expect(told("open_import")).toHaveLength(1);
    });
    // The lists above can arrive meanwhile and push it away.
    const reveal = vi.spyOn(Element.prototype, "scrollIntoView").mockClear();
    choose(null);
    const result = await screen.findByText(/^No file was chosen/);
    expect(reveal.mock.contexts).toContain(result);
  });
});

describe("after adding", () => {
  const purchase = async (into: string) => {
    await add("A purchase");
    await user.selectOptions(field("Account"), into);
    await user.clear(field("Date"));
    await user.type(field("Date"), "2024-03-05");
    await user.type(field("Quantity"), "2");
    await user.type(field("Unit price"), "10");
    await click("Save");
    await closed();
  };

  it("reads again what is on screen", async () => {
    await open();
    await waitFor(() => {
      expect(told("overview")).toHaveLength(1);
    });
    await purchase("a1");
    await waitFor(() => {
      expect(told("overview")).toHaveLength(2);
    });
    expect(screen.queryByText(/^Saved in/)).toBeNull();
  });

  it("shows what was saved although the refresh failed, without saving twice", async () => {
    await open();
    await add("A purchase");
    await user.type(field("Quantity"), "2");
    await user.type(field("Unit price"), "10");
    isBroken = true;
    await click("Save");
    await within(screen.getByRole("dialog")).findByRole("alert");
    await click("Save");
    await waitFor(() => {
      expect(told("save_transaction")).toHaveLength(2);
    });
    expect(
      told("save_transaction").map(
        ([, args]) => (args as { isNew: boolean }).isNew,
      ),
    ).toEqual([true, false]);
    await click("Cancel");
    await click("Discard");
    await closed();
    await waitFor(() => {
      expect(told("overview")).toHaveLength(2);
    });
  });

  it("goes to the day of the operation in the calendar", async () => {
    await open();
    await click("Operations");
    await purchase("a1");
    expect(document.querySelector("#day-title")?.textContent).toContain(
      "March 5, 2024",
    );
  });

  it("says at home that the account shown hides it", async () => {
    settings.account = "a1";
    await open();
    await purchase("a2");
    screen.getByText("Saved in “Bank”. This page only shows “Broker”.");
    await click("Show this account");
    expect(settings.account).toBe("a2");
    expect(screen.queryByText(/^Saved in/)).toBeNull();
    expect(document.activeElement?.textContent.trim()).toBe("Add");

    await add("A property or a debt");
    await user.type(field("Name"), "Home");
    await user.type(field("Value"), "5");
    await click("Save");
    await closed();
    screen.getByText(/^Saved\. Property and debts only count for all accounts/);
    await click("Show all accounts");
    expect(settings.account).toBe("");
  });

  it("says nothing in a section that does not follow the account", async () => {
    settings.account = "a1";
    await open();
    await click("Settings");
    await purchase("a2");
    expect(screen.queryByText(/^Saved in/)).toBeNull();
  });
});
