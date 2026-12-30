import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import type { Change, NewQuantity, Transaction } from "../src/lib/api";
import { settings } from "../src/lib/settings.svelte";
import { openSettings } from "./asset";

const user = userEvent.setup();

const trade = (
  id: string,
  kind: "buy" | "sell",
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
  unitPrice: "12.5",
  priceCurrency: "EUR",
  fee: "1",
  feeCurrency: "EUR",
  note: null,
});

const SPLIT = {
  asset: "s1",
  date: "2024-01-20",
  numerator: "4",
  denominator: "1",
};

/** What the application holds, for one holding. Splits are not counted: each test says enough. */
let trades: Transaction[];
let splits: (typeof SPLIT)[];
/** Names of the commands that changed something, and what they got. */
let saved: [string, unknown][];
let answers: Record<string, (args: never) => unknown>;

const sorted = (entries: Transaction[]) =>
  entries.toSorted((a, b) => a.date.localeCompare(b.date));

/** The history after the change, with these quantities. */
function changed(change: Change, quantities: NewQuantity[]): Transaction[] {
  let after = trades;
  if (change.kind === "delete")
    after = trades.filter(({ id }) => id !== change.id);
  if (change.kind === "save") {
    const { transaction } = change;
    after = [...trades.filter(({ id }) => id !== transaction.id), transaction];
  }
  const units = new Map(quantities.map(({ id, quantity }) => [id, quantity]));
  return sorted(after)
    .map((entry) => ({
      ...entry,
      quantity: units.get(entry.id) ?? entry.quantity,
    }))
    .filter(({ quantity }) => quantity !== "0");
}

function blockers(change: Change, quantities: NewQuantity[] = []) {
  let held = 0;
  const sales = [];
  for (const sale of changed(change, quantities)) {
    const units = Number(sale.quantity);
    if (sale.kind === "buy") held += units;
    else if (units <= held) held -= units;
    else {
      sales.push({ sale, held: String(held) });
      held = 0;
    }
  }
  const own = change.kind === "save" ? change.transaction.id : null;
  const mine = sales.find(({ sale }) => sale.id === own);
  return mine ? { own: mine.held, sales: [] } : { own: null, sales };
}

const oversell = (date: string) => ({
  code: "oversell",
  account: "a1",
  asset: "s1",
  date,
});

function save(command: string, change: Change, quantities: NewQuantity[] = []) {
  const { own, sales } = blockers(change, quantities);
  if (own !== null || sales.length > 0)
    // eslint-disable-next-line @typescript-eslint/only-throw-error -- like Tauri does
    throw oversell(sales[0]?.sale.date ?? "2024-01-01");
  trades = changed(change, quantities);
  saved.push([command, quantities]);
  return null;
}

/** Refuses as the real command does if what was shown is no longer true. */
function saveWithSales(args: {
  change: Change;
  shown: unknown;
  quantities: NewQuantity[];
}) {
  const { sales } = blockers(args.change);
  if (JSON.stringify(sales) !== JSON.stringify(args.shown))
    // eslint-disable-next-line @typescript-eslint/only-throw-error -- like Tauri does
    throw { code: "outdated" };
  return save("save_with_sales", args.change, args.quantities);
}

/** Time the user took, which the tests do not wait for. */
let waited = 0;
const later = () => (waited += 1000);
const now = performance.now.bind(performance);

beforeEach(() => {
  waited = 0;
  vi.spyOn(performance, "now").mockImplementation(() => now() + waited);
  localStorage.clear();
  Object.assign(settings, { language: "en", updated: "", automatic: "off" });
  settings.transactions = "calendar";
  saved = [];
  splits = [];
  trades = [
    trade("t1", "buy", "2024-01-02", "200"),
    trade("t2", "sell", "2024-01-15", "200"),
  ];
  answers = {
    app_info: () => ({ name: "Test build", demo: true }),
    accounts: () => [{ id: "a1", name: "Broker", currency: "EUR" }],
    assets: () => [
      { id: "s1", name: "World", symbol: null, kind: "etf", currency: "EUR" },
    ],
    links: () => ({}),
    transactions: () => sorted(trades),
    splits: () => splits,
    overview: () => new Promise(() => undefined),
    evolution: () => new Promise(() => undefined),
    blockers: (args: { change: Change; quantities: NewQuantity[] }) =>
      blockers(args.change, args.quantities),
    save_with_sales: saveWithSales,
    save_transaction: (args: { transaction: Transaction; isNew: boolean }) =>
      save("save_transaction", { kind: "save", ...args }),
    delete_transaction: ({ id }: { id: string }) =>
      save("delete_transaction", { kind: "delete", id }),
  };
});

async function open(section = "Operations") {
  mockIPC((command, args) => {
    const answer = answers[command];
    return answer ? answer(args as never) : [];
  });
  render(App);
  await screen.findByRole("navigation");
  await click(
    settings.language === "fr" ? section.replace("Oper", "Opér") : section,
  );
}

/** The dialog in front. */
function front(): HTMLElement {
  const dialogs = screen.getAllByRole("dialog");
  const last = dialogs.at(-1);
  if (!last) throw new Error("no dialog");
  return last;
}

async function click(name: string | RegExp, inside = document.body) {
  await user.click(within(inside).getByRole("button", { name }));
}

async function type(label: string, text: string, inside = front()) {
  const field = within(inside).getByLabelText(label);
  await user.clear(field);
  await user.type(field, text);
}

const shownNow = () =>
  screen.findByRole("dialog", { name: "Sales to change as well" });

/** The proposal, once the user had the time to see it. */
async function proposal() {
  const dialog = await shownNow();
  later();
  return dialog;
}
const closed = () =>
  waitFor(() => {
    expect(screen.queryByRole("dialog")).toBeNull();
  });
const quantities = (inside: HTMLElement) =>
  within(inside)
    .getAllByLabelText<HTMLInputElement>("New quantity")
    .map(({ value }) => value);

/** Changes the purchase of January 2 in the calendar. */
async function shrink(quantity: string) {
  await click(/^Tuesday, January 2, 2024/, screen.getByRole("grid"));
  await click(/^Edit: Purchase/);
  await type("Quantity", quantity);
  await click("Save", front());
  return proposal();
}

describe("a change that sales block", () => {
  it("is saved with the sale, from the calendar", async () => {
    await open();
    const dialog = await shrink("20");
    within(dialog).getByText("Jan 15, 2024");
    within(dialog).getByText("World, Broker");
    within(dialog).getByText("Sale of 200 at €12.50");
    within(dialog).getByText(/adjust the fees/);
    expect(quantities(dialog)).toEqual(["20"]);
    expect(saved).toEqual([]);
    // Enter in a field saves, as in any form.
    await user.type(within(dialog).getByLabelText("New quantity"), "{Enter}");
    await closed();
    expect(saved).toEqual([
      ["save_with_sales", [{ id: "t2", quantity: "20" }]],
    ]);
    // The day is still there, with the keyboard on what opened the form.
    screen.getByRole("heading", { name: "Tuesday, January 2, 2024" });
    expect(document.activeElement?.getAttribute("aria-label")).toBe(
      "Edit: Purchase, 20 × World, Jan 2, 2024",
    );
  });

  it("says in words that a sale is deleted, from the list in French", async () => {
    settings.transactions = "list";
    settings.language = "fr";
    await open();
    await click(/^Supprimer : Achat/);
    await click("Supprimer", front());
    const dialog = await screen.findByRole("dialog", {
      name: "Ventes à modifier aussi",
    });
    later();
    const field =
      within(dialog).getByLabelText<HTMLInputElement>("Nouvelle quantité");
    expect(field.value).toBe("0");
    within(dialog).getByText("Cette vente sera supprimée.");
    expect(field.getAttribute("aria-describedby")).toBeTruthy();
    await click("Tout enregistrer", dialog);
    await closed();
    expect(trades).toEqual([]);
    screen.getByText("Aucune transaction pour l’instant.");
  });

  it("deletes from the form too, which stays until something is deleted", async () => {
    await open();
    await click(/^Tuesday, January 2, 2024/, screen.getByRole("grid"));
    await click(/^Edit: Purchase/);
    await type("Quantity", "20");
    await click("Delete", front());
    await click("Delete", front());
    // Going back twice deletes nothing and keeps what was typed.
    await click("Back", await proposal());
    await click("Cancel", front());
    const field = within(front()).getByLabelText<HTMLInputElement>("Quantity");
    expect(field.value).toBe("20");
    expect(saved).toEqual([]);
    await click("Delete", front());
    await click("Delete", front());
    const dialog = await proposal();
    // Deleted, but the refresh fails: there is nothing left to edit.
    answers["transactions"] = () => {
      // eslint-disable-next-line @typescript-eslint/only-throw-error -- like Tauri does
      throw { code: "storage", detail: "busy" };
    };
    await click("Save everything", dialog);
    await within(dialog).findByRole("alert");
    expect(trades).toEqual([]);
    await click("Back", dialog);
    await closed();
    expect(saved).toEqual([["save_with_sales", [{ id: "t2", quantity: "0" }]]]);
  });

  it("checks the quantities the user prefers", async () => {
    trades = [
      trade("t1", "buy", "2024-01-02", "10"),
      trade("t2", "sell", "2024-01-15", "4"),
      trade("t3", "sell", "2024-01-16", "6"),
    ];
    await open();
    const dialog = await shrink("3");
    expect(quantities(dialog)).toEqual(["3", "0"]);
    const [first, second] = within(dialog).getAllByLabelText("New quantity");
    if (!first || !second) throw new Error("two sales expected");
    await user.clear(second);
    await user.type(second, "2");
    await user.tab();
    await within(dialog).findByText("Too much: 0 left to sell at that moment.");
    expect(second.getAttribute("aria-invalid")).toBe("true");
    await click("Save everything", dialog);
    const alert = await within(dialog).findByRole("alert");
    expect(alert.textContent).toContain("On Jan 16, 2024, more World");
    await user.clear(first);
    await user.type(first, "x");
    await click("Save everything", dialog);
    within(dialog).getAllByText("Quantity: this value is not valid.");
    expect(saved).toEqual([]);
    await user.clear(first);
    await user.type(first, "1");
    await click("Save everything", dialog);
    await closed();
    expect(saved[0]?.[1]).toEqual([
      { id: "t2", quantity: "1" },
      { id: "t3", quantity: "2" },
    ]);
  });

  it("goes back to the form with what was entered", async () => {
    await open();
    await shrink("20");
    await click("Back", front());
    await waitFor(() => {
      expect(screen.getAllByRole("dialog")).toHaveLength(1);
    });
    const field = within(front()).getByLabelText<HTMLInputElement>("Quantity");
    expect(field.value).toBe("20");
    expect(saved).toEqual([]);
    // Another quantity gets another proposal.
    await type("Quantity", "30");
    await click("Save", front());
    expect(quantities(await proposal())).toEqual(["30"]);
  });

  it("shows a new proposal if the portfolio changed meanwhile", async () => {
    await open();
    const dialog = await shrink("20");
    trades.push(trade("t9", "buy", "2024-01-10", "5"));
    await click("Save everything", dialog);
    await within(dialog).findByText(/Here is the new proposal/);
    expect(quantities(dialog)).toEqual(["25"]);
    expect(saved).toEqual([]);
    // A sale that was not there blocks it too.
    later();
    trades.push(trade("t8", "sell", "2024-01-16", "1"));
    await click("Save everything", dialog);
    await waitFor(() => {
      expect(quantities(dialog)).toEqual(["25", "0"]);
    });
    expect(saved).toEqual([]);
    later();
    trades.push(trade("t10", "buy", "2024-01-11", "500"));
    await click("Save everything", dialog);
    await within(dialog).findByText(/Nothing blocks the change any more/);
    later();
    expect(saved).toEqual([]);
    await click("Save everything", dialog);
    await closed();
    expect(saved).toEqual([["save_with_sales", []]]);
  });

  it("is not saved by a second press meant for what was shown before", async () => {
    await open();
    await click(/^Tuesday, January 2, 2024/, screen.getByRole("grid"));
    await click(/^Edit: Purchase/);
    await type("Quantity", "20");
    await click("Save", front());
    const dialog = await shownNow();
    await click("Save everything", dialog);
    expect(saved).toEqual([]);
    later();
    trades.push(trade("t9", "buy", "2024-01-10", "5"));
    await click("Save everything", dialog);
    await within(dialog).findByText(/Here is the new proposal/);
    await click("Save everything", dialog);
    within(dialog).getByText(/Here is the new proposal/);
    expect(saved).toEqual([]);
    later();
    await click("Save everything", dialog);
    await closed();
    expect(saved).toHaveLength(1);
  });

  it("cannot be left while it is being saved", async () => {
    await open();
    const dialog = await shrink("20");
    let finish: () => void = () => undefined;
    answers.save_with_sales = async (args: never) => {
      await new Promise<void>((resolve) => (finish = resolve));
      return saveWithSales(args);
    };
    await click("Save everything", dialog);
    await click("Back", dialog);
    expect(front()).toBe(dialog);
    finish();
    await closed();
    expect(saved).toHaveLength(1);
  });

  it("is not saved twice if only the refresh fails", async () => {
    await open();
    const dialog = await shrink("20");
    const { transactions } = answers;
    answers.transactions = () => {
      // eslint-disable-next-line @typescript-eslint/only-throw-error -- like Tauri does
      throw { code: "database" };
    };
    await click("Save everything", dialog);
    await within(dialog).findByRole("alert");
    if (transactions) answers.transactions = transactions;
    await click("Save everything", dialog);
    await closed();
    expect(saved).toHaveLength(1);
  });

  it("offers what is held for a sale of more than that", async () => {
    await open();
    await click(/^Monday, January 15, 2024/, screen.getByRole("grid"));
    await click(/^Edit: Sale/);
    await type("Quantity", "250");
    await click("Save", front());
    await within(front()).findByText("Held at that moment: 200.");
    within(front()).getByRole("alert");
    expect(screen.getAllByRole("dialog")).toHaveLength(1);
    await click("Use this quantity", front());
    const field = within(front()).getByLabelText<HTMLInputElement>("Quantity");
    expect(field.value).toBe("200");
    expect(document.activeElement).toBe(field);
    await click("Save", front());
    await closed();
    expect(saved).toHaveLength(1);
  });

  it("does not offer what was held on another day", async () => {
    await open();
    await click(/^Monday, January 15, 2024/, screen.getByRole("grid"));
    await click(/^Edit: Sale/);
    await type("Quantity", "250");
    await click("Save", front());
    await within(front()).findByText("Held at that moment: 200.");
    await type("Date", "2024-01-01");
    expect(within(front()).queryByText(/Held at that moment/)).toBeNull();
    await click("Save", front());
    // Nothing is held before the purchase: there is no quantity to offer.
    await within(front()).findByRole("alert");
    expect(within(front()).queryByText(/Held at that moment/)).toBeNull();
  });
});

describe("a split that sales need", () => {
  beforeEach(() => {
    splits = [SPLIT];
    const [purchase, sale] = trades;
    if (!purchase || !sale) throw new Error("two transactions expected");
    const refusal = () => {
      // eslint-disable-next-line @typescript-eslint/only-throw-error -- like Tauri does
      throw oversell(sale.date);
    };
    Object.assign(answers, {
      delete_split: refusal,
      save_split: refusal,
      blockers: ({ quantities }: { quantities: NewQuantity[] }) => ({
        own: null,
        sales: quantities.length > 0 ? [] : [{ sale, held: "50" }],
      }),
      save_with_sales: ({ change }: { change: Change }) => {
        saved.push(["save_with_sales", change]);
        splits = [];
        return null;
      },
    });
  });

  async function openAsset() {
    await open("Assets");
    await openSettings(/^World/);
    await screen.findByRole("table", { name: "Splits" });
  }

  it("is deleted with the change of these sales", async () => {
    await openAsset();
    await click(/^Delete: Jan 20, 2024/);
    await click("Delete", front());
    const dialog = await proposal();
    expect(quantities(dialog)).toEqual(["50"]);
    await click("Save everything", dialog);
    await closed();
    const change = { kind: "delete_split", asset: "s1", date: SPLIT.date };
    expect(saved).toEqual([["save_with_sales", change]]);
    expect(screen.queryByRole("table", { name: "Splits" })).toBeNull();
  });

  it("is corrected with the change of these sales", async () => {
    await openAsset();
    await click(/^Edit: Jan 20, 2024/);
    await type("Units after", "2");
    await click("Save", front());
    await click("Save everything", await proposal());
    await closed();
    const split = { ...SPLIT, numerator: "2" };
    const change = { kind: "save_split", split, oldDate: SPLIT.date };
    expect(saved).toEqual([["save_with_sales", change]]);
  });
});

describe("a holding that a merge left with too many sales", () => {
  it("is corrected from its details", async () => {
    trades = [
      trade("t1", "buy", "2024-01-02", "10"),
      trade("t2", "sell", "2024-01-15", "8"),
      trade("t3", "sell", "2024-01-16", "8"),
    ];
    const outcome = { error: oversell("2024-01-16") };
    const result = (outcome: unknown) => ({
      start: "2024-01-02",
      end: "2024-06-30",
      portfolio: outcome,
      netWorth: null,
      accounts: [{ account: "a1", outcome, cash: [], netWorth: null }],
      holdings: [
        {
          account: "a1",
          asset: "s1",
          quantity: null,
          price: null,
          oldOpening: null,
          parts: null,
          outcome,
        },
      ],
      oldItems: [],
      splits: [],
      dividends: [],
    });
    let computed = 0;
    answers.overview = () => {
      computed += 1;
      return result(outcome);
    };
    await open("Home");
    await click(/^Details: World/);
    const before = computed;
    await click("Correct the sales");
    const dialog = await proposal();
    within(dialog).getByText(/These sales sell more than the account holds/);
    expect(quantities(dialog)).toEqual(["2"]);
    await click("Save everything", dialog);
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(saved).toEqual([["save_with_sales", [{ id: "t3", quantity: "2" }]]]);
    expect(computed).toBeGreaterThan(before);
  });
});
