import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import App from "../src/App.svelte";
import { settings } from "../src/lib/settings.svelte";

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
  quantity: "1.5",
  unitPrice: "1234.5",
  fee: "0",
  note: null,
};

type Handler = (args: Record<string, unknown>) => unknown;

/** Commands the interface called, except those that only read. */
let calls: [string, unknown][];

/** Shows the application with these answers to its commands. */
async function open(handlers: Record<string, Handler> = {}) {
  const answers: Record<string, Handler> = {
    app_info: () => ({ name: "Test build" }),
    accounts: () => [ACCOUNT],
    assets: () => [ASSET],
    transactions: () => [TRANSACTION],
    ...handlers,
  };
  mockIPC((command, args) => {
    if (/^(save|delete)_/.test(command)) calls.push([command, args]);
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
});

describe("accounts", () => {
  it("creates an account", async () => {
    await open({ accounts: () => [] });
    await click("Accounts");
    await click("Add");
    await type("Name", "Bank");
    await userEvent.selectOptions(screen.getByLabelText("Currency"), "USD");
    await click("Save");
    const account = { id: null, name: "Bank", currency: "USD" };
    expect(calls).toEqual([["save_account", { account }]]);
    expect(screen.queryByRole("dialog")).toBeNull();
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
    await click("Edit: World");
    await userEvent.selectOptions(screen.getByLabelText("Currency"), "USD");
    await click("Save");
    expect(screen.getByText(/100 EUR will become 100 USD/)).toBeTruthy();
    await click("Change the currency");
    const asset = { ...ASSET, currency: "USD" };
    expect(calls).toEqual([
      ["save_asset", { asset, currencyConfirmed: false }],
      ["save_asset", { asset, currencyConfirmed: true }],
    ]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

describe("transactions", () => {
  it("sends decimals as text", async () => {
    settings.language = "fr";
    await open();
    await click("Ajouter");
    await type("Date", "2024-03-05");
    await type("Quantité", "0,1000000000000000000001");
    await type("Prix unitaire (EUR)", "12.5");
    await click("Enregistrer");
    const transaction = {
      ...TRANSACTION,
      id: null,
      date: "2024-03-05",
      quantity: "0.1000000000000000000001",
      unitPrice: "12.5",
      note: "",
    };
    expect(calls).toEqual([["save_transaction", { transaction }]]);
  });

  it("refuses an ambiguous number and keeps the form", async () => {
    await open();
    await click("Edit: Purchase, 1.5 × World, Jan 2, 2024");
    await type("Unit price (EUR)", "1,234");
    await click("Save");
    expect(screen.getByRole("alert").textContent).toContain("several ways");
    expect(calls).toEqual([]);
    await type("Unit price (EUR)", "1234");
    await click("Save");
    expect(calls).toHaveLength(1);
  });

  it("needs an account and an asset", async () => {
    await open({ accounts: () => [], transactions: () => [] });
    expect(screen.getByText(/Add an account and an asset/)).toBeTruthy();
    const add = screen.getByRole("button", { name: "Add" });
    expect(add).toHaveProperty("disabled", true);
  });
});

describe("application", () => {
  it("explains that the file cannot be opened, without a way to change it", async () => {
    await open({ accounts: fail({ code: "newer_schema" }) });
    expect(screen.getByRole("alert").textContent).toContain("newer version");
    expect(screen.queryByRole("button")).toBeNull();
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
      language: "fr",
      theme: "dark",
    });
  });
});
