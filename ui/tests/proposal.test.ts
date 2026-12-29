import { mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import TransactionForm from "../src/components/TransactionForm.svelte";
import type { Asset, Proposal, Transaction } from "../src/lib/api";
import { settings } from "../src/lib/settings.svelte";
import { entities } from "../src/lib/state.svelte";
import { update } from "../src/lib/update.svelte";

const asset = (id: string, currency: "EUR" | "USD"): Asset => ({
  id,
  name: id,
  symbol: null,
  kind: "stock",
  currency,
});
const STORED: Transaction = {
  id: "t1",
  account: "a1",
  asset: "share",
  kind: "buy",
  date: "2026-12-01",
  time: "10:15",
  quantity: "2",
  unitPrice: "120.5",
  priceCurrency: "EUR",
  fee: "1",
  feeCurrency: "USD",
  note: null,
};
const PROPOSAL: Proposal = {
  price: "135.64",
  currency: "USD",
  date: "2026-12-23",
  time: "16:45",
  precision: "minute",
  beforeSplit: false,
  converted: null,
};
const NOTE =
  "Proposed price, an estimate: last price at Dec 23, 2026, 16:45, to the minute. Prefer the price on your broker’s statement.";

type Question = Record<"asset" | "date" | "at" | "currency", string | null>;
let asked: Question[];
let saved: Transaction[];
/** Gives the answer to each question, which can come later. */
let answer: (question: Question) => Promise<Proposal>;

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(new Date(2026, 11, 27, 21, 4));
  asked = [];
  saved = [];
  answer = () => Promise.resolve(PROPOSAL);
  settings.automatic = "on";
  update.available = true;
  Object.assign(entities, {
    accounts: [{ id: "a1", name: "Broker", currency: "EUR" }],
    assets: [asset("share", "USD"), asset("fund", "EUR"), asset("own", "EUR")],
    transactions: [],
    links: {
      share: { source: "yahoo", symbol: "SHARE" },
      fund: { source: "yahoo", symbol: "FUND" },
    },
  });
  mockIPC((command, args) => {
    if (command === "propose_price") {
      asked.push(args as unknown as Question);
      return answer(args as unknown as Question);
    }
    if (command === "save_transaction")
      saved.push((args as unknown as { transaction: Transaction }).transaction);
    return command === "links" ? {} : [];
  });
});

afterEach(() => {
  vi.useRealTimers();
});

function open(transaction: Transaction | null = null) {
  render(TransactionForm, { transaction, onclose: vi.fn() });
}
const field = (label: string) =>
  screen.getByLabelText<HTMLInputElement>(label, { exact: true });
const price = () => field("Unit price").value;
/** That of the tags is apart. */
const statusLine = () =>
  screen
    .queryAllByRole("status")
    .find((line) => line.classList.contains("hint"));
const status = () => statusLine()?.textContent;
const type = (label: string, value: string) =>
  fireEvent.input(field(label), { target: { value } });
const choose = (label: string, value: string) =>
  fireEvent.change(field(label), { target: { value } });
const press = (name: string) =>
  fireEvent.click(screen.getByRole("button", { name }));
const wait = (ms = 1000) => vi.advanceTimersByTimeAsync(ms);

describe("a new transaction", () => {
  it("gets the price of its moment, once the user pauses", async () => {
    open();
    await type("Date", "2026-12-22");
    await wait(300);
    await type("Date", "2026-12-23");
    await type("Time (optional)", "16:45");
    await wait(300);
    expect(asked).toEqual([]);
    await wait();
    expect(asked).toEqual([
      { asset: "share", date: "2026-12-23", at: "16:45", currency: "USD" },
    ]);
    expect(price()).toBe("135.64");
    expect(status()).toBe(NOTE);

    // Another moment: the price proposed for the first one is gone at once.
    answer = () => Promise.resolve({ ...PROPOSAL, price: "9" });
    await type("Time (optional)", "17:00");
    expect(price()).toBe("");
    expect(status()).toBe("");
    await wait();
    expect(price()).toBe("9");
  });

  it("keeps a typed price, whatever changes", async () => {
    open();
    await wait();
    await type("Unit price", "12");
    expect(status()).toBe("");
    await type("Date", "2026-12-23");
    await choose("Asset", "fund");
    await wait();
    expect(price()).toBe("12");
    expect(asked).toHaveLength(1);
    // Only the button replaces it.
    await press("Propose a price");
    await wait();
    expect(price()).toBe("135.64");
  });

  it("drops an answer that comes too late", async () => {
    const waiting: ((proposal: Proposal) => void)[] = [];
    answer = () => new Promise((resolve) => waiting.push(resolve));
    open();
    await wait();
    await choose("Asset", "fund");
    await wait();
    expect(status()).toBe("Looking for the price…");
    waiting[1]?.({ ...PROPOSAL, price: "2" });
    await wait();
    waiting[0]?.({ ...PROPOSAL, price: "1" });
    await wait();
    expect(price()).toBe("2");

    await press("Propose a price");
    await type("Unit price", "12");
    waiting[2]?.({ ...PROPOSAL, price: "3" });
    await wait();
    expect(price()).toBe("12");
  });

  it("is saved during a request, as entered", async () => {
    answer = () => new Promise(() => undefined);
    open();
    await wait();
    await type("Quantity", "1");
    await type("Unit price", "12");
    await press("Propose a price");
    await press("Save");
    await wait();
    expect(saved).toHaveLength(1);
    expect(saved[0]).toMatchObject({ unitPrice: "12", time: null });
  });

  it("follows the currency of its asset until the user chooses", async () => {
    open();
    await choose("Currency: Fee", "USD");
    await choose("Asset", "fund");
    expect(field("Currency: Unit price").value).toBe("EUR");
    expect(field("Currency: Fee").value).toBe("USD");
    await choose("Asset", "share");
    expect(field("Currency: Unit price").value).toBe("USD");
    await wait();
    // A price in dollars is wrong in euros.
    const converted = {
      price: "135.64",
      currency: "USD" as const,
      usdPerEur: "1.0823",
      rateDate: "2026-12-23",
    };
    answer = () => Promise.resolve({ ...PROPOSAL, price: "125.33", converted });
    await choose("Currency: Unit price", "EUR");
    expect(price()).toBe("");
    await wait();
    expect(asked.at(-1)?.currency).toBe("EUR");
    expect(price()).toBe("125.33");
    expect(status()).toContain(
      "Converted from $135.64 with the rate of Dec 23, 2026: 1.0823 dollars for one euro.",
    );
    await type("Quantity", "1");
    await choose("Asset", "own");
    await type("Unit price", "7");
    await press("Save");
    await wait();
    expect(saved[0]).toMatchObject({
      asset: "own",
      priceCurrency: "EUR",
      feeCurrency: "USD",
    });
  });

  it("has its fee in the currency of its price until the user chooses", async () => {
    open();
    expect(field("Currency: Fee").value).toBe("USD");
    await choose("Currency: Unit price", "EUR");
    expect(field("Currency: Fee").value).toBe("EUR");
    await choose("Currency: Fee", "USD");
    await choose("Currency: Unit price", "USD");
    await choose("Currency: Unit price", "EUR");
    expect(field("Currency: Fee").value).toBe("USD");
  });

  it("asks only on demand if the user wants no automatic request", async () => {
    settings.automatic = "off";
    open();
    await type("Date", "2026-12-23");
    await wait();
    expect(asked).toEqual([]);
    await press("Propose a price");
    await wait();
    expect(price()).toBe("135.64");
  });

  it("says quietly why there is no price", async () => {
    // A command fails with an object, like here.
    // eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors
    answer = () => Promise.reject({ code: "no_prices" });
    open();
    await wait();
    expect(status()).toBe(
      "No proposed price. The source has no price for this moment.",
    );
    expect(screen.queryByRole("alert")).toBeNull();
    await choose("Asset", "own");
    await wait();
    expect(asked).toHaveLength(1);
    expect(status()).toMatch(/^To have this price proposed, link the asset/);
    expect(screen.queryByRole("button", { name: /Propose/ })).toBeNull();
    // The demo has no source.
    cleanup();
    update.available = false;
    open();
    await wait();
    expect(statusLine()).toBeUndefined();
    expect(asked).toHaveLength(1);
  });
});

describe("a saved transaction", () => {
  it("keeps its price, time and currencies", async () => {
    open(STORED);
    await wait();
    await choose("Asset", "fund");
    await type("Date", "2026-12-02");
    await wait();
    expect(asked).toEqual([]);
    await press("Save");
    await wait();
    expect(saved[0]).toEqual({
      ...STORED,
      asset: "fund",
      date: "2026-12-02",
      note: "",
    });
  });

  it("is not saved with half a time", async () => {
    open(STORED);
    Object.defineProperty(field("Time (optional)"), "validity", {
      value: { badInput: true },
    });
    await press("Save");
    await wait();
    expect(saved).toEqual([]);
    screen.getByText("Time: this value is not valid.");
  });

  it("gets another price only with the button", async () => {
    open(STORED);
    // eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors
    answer = () => Promise.reject({ code: "offline" });
    await press("Propose a price");
    await wait();
    expect(price()).toBe("120.5");
    expect(status()).toMatch(/^No proposed price\. /);
    answer = () =>
      Promise.resolve({
        ...PROPOSAL,
        time: null,
        precision: "day",
        beforeSplit: true,
      });
    await press("Propose a price");
    await wait();
    expect(price()).toBe("135.64");
    expect(status()).toContain("closing price of Dec 23, 2026.");
    expect(status()).toContain("before a later split");
    expect(asked[0]).toEqual({
      asset: "share",
      date: "2026-12-01",
      at: "10:15",
      currency: "EUR",
    });
  });
});
