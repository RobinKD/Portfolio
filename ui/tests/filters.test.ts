/** The filters of the transactions, in the list and in the calendar. */
import { mockIPC } from "@tauri-apps/api/mocks";
import {
  cleanup,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";

import App from "../src/App.svelte";
import { clearFilters } from "../src/lib/filters.svelte";
import { settings } from "../src/lib/settings.svelte";

const user = userEvent.setup();

const asset = (id: string, name: string, symbol: string | null) => ({
  ...{ id, name, symbol, kind: "etf", currency: "EUR" },
});
const trade = (id: string, asset: string, date: string, more = {}) => ({
  ...{ id, account: "a1", asset, kind: "buy", date, time: null, note: null },
  ...{ quantity: "2", unitPrice: "10", priceCurrency: "EUR" },
  ...{ fee: "0", feeCurrency: "EUR", ...more },
});
const income = (id: string, asset: string | null, date: string) => ({
  ...{ id, account: "a1", asset, kind: asset ? "dividend" : "interest" },
  ...{ date, gross: "12", tax: "0", currency: "EUR", note: null },
});

let trades: ReturnType<typeof trade>[];
let incomes: ReturnType<typeof income>[];
let tags: { id: string; name: string }[];

async function open() {
  const answers: Record<string, unknown> = {
    app_info: { name: "Test build", demo: true },
    accounts: [
      { id: "a1", name: "Broker", currency: "EUR" },
      { id: "a2", name: "Bank", currency: "EUR" },
    ],
    assets: [asset("s1", "Énergie verte", "NRJ"), asset("s2", "World", "WRLD")],
    links: {},
    transactions: trades,
    incomes,
    tags: tags.map((tag) => ({
      ...{ ...tag, assets: 1, transactions: 1, incomes: 0 },
    })),
    record_tags: {
      assets: { s1: ["g1"] },
      transactions: { t2: ["g1", "g2"] },
      incomes: { i2: ["g2"] },
    },
  };
  mockIPC((command, args) => {
    if (command === "overview") return new Promise(() => undefined);
    if (command === "save_transaction") {
      const { transaction, isNew } = args as unknown as {
        transaction: (typeof trades)[0];
        isNew: boolean;
      };
      if (isNew) trades.push(transaction);
      else
        trades = trades.map((t) => (t.id === transaction.id ? transaction : t));
      answers.transactions = trades;
    }
    return answers[command] ?? [];
  });
  render(App);
  await screen.findByRole("navigation");
  await click("Operations");
}
/** Shows the filters other than the search. */
const more = () => click("Filter");
const click = (name: string | RegExp) =>
  user.click(screen.getByRole("button", { name }));
const field = (name: string) =>
  screen.getByLabelText<HTMLInputElement | HTMLSelectElement>(name);
const dates = () =>
  screen
    .queryAllByRole("button", { name: /^Edit: / })
    .map((button) => /\w+ \d+, \d+$/.exec(button.ariaLabel ?? "")?.[0]);
const active = () =>
  within(screen.getByRole("list", { name: "Active filters" }))
    .getAllByRole("listitem")
    .map((item) =>
      item.textContent.replace(/[\u2068\u2069×]|\s+$/g, "").trim(),
    );

const [T1, T2, T3, I1, I2] = [
  ...["Jan 1, 2024", "Jan 2, 2024", "Mar 3, 2024", "Mar 4, 2024"],
  "Mar 5, 2024",
];

beforeEach(() => {
  localStorage.clear();
  clearFilters();
  Object.assign(settings, {
    ...{ language: "en", automatic: "off", transactions: "list", account: "" },
  });
  trades = [
    trade("t1", "s1", "2024-01-01"),
    trade("t2", "s2", "2024-01-02", { note: "Première fois", account: "a2" }),
    trade("t3", "s2", "2024-03-03", { kind: "sell" }),
  ];
  incomes = [
    income("i1", "s1", "2024-03-04"),
    income("i2", null, "2024-03-05"),
  ];
  tags = [
    { id: "g1", name: "Climate" },
    { id: "g2", name: "Fun" },
  ];
});

it("searches names, symbols and notes, without case or accents", async () => {
  await open();
  const search = async (text: string) => {
    await user.clear(field("Search"));
    await user.type(field("Search"), text);
    return dates();
  };
  expect(dates()).toEqual([I2, I1, T3, T2, T1]);
  expect(await search("energie")).toEqual([I1, T1]);
  expect(await search("WRL")).toEqual([T3, T2]);
  expect(await search("premiere  world")).toEqual([T2]);
  expect(screen.getByText("1 of 5 operations shown")).toBeTruthy();
  expect(await search("nowhere")).toEqual([]);
  expect(screen.getByText("No operation matches these filters.")).toBeTruthy();
  expect(screen.queryByText("No transaction yet.")).toBeNull();
  await click("Remove all filters");
  expect(dates()).toHaveLength(5);
  expect(document.activeElement).toBe(field("Search"));
  expect(screen.queryByRole("button", { name: /^Remove/ })).toBeNull();
});

it("narrows by tag, asset, kind and account together", async () => {
  await open();
  await more();
  // Those of the asset count for its operations.
  await user.selectOptions(field("Tag"), "\u2068Climate\u2069");
  expect(dates()).toEqual([I1, T2, T1]);
  expect(within(field("Tag")).getByText("Add another one")).toHaveProperty(
    "selected",
    true,
  );
  expect(screen.getByText(/Cash has no tags; it is in Accounts/)).toBeTruthy();
  await user.selectOptions(field("Tag"), "\u2068Fun\u2069");
  expect(dates()).toEqual([T2]);
  expect(active()).toEqual(["Tag: Climate", "Tag: Fun"]);
  await click(/^Remove the filter Tag: .*Climate/);
  expect(dates()).toEqual([I2, T2]);
  await user.selectOptions(field("Show"), "Purchases and sales");
  expect(dates()).toEqual([T2]);
  await click("Remove all filters");
  await user.selectOptions(field("Asset"), "\u2068World\u2069");
  await user.selectOptions(field("Show"), "Sale");
  expect(dates()).toEqual([T3]);
  expect(active()).toEqual(["Sale", "World"]);
  settings.account = "a2";
  expect(await screen.findByText("0 of 1 operations shown")).toBeTruthy();
});

it("keeps the filters while the application is open", async () => {
  await open();
  await more();
  await user.type(field("Search"), "world");
  await user.selectOptions(field("Tag"), "\u2068Fun\u2069");
  await click("Assets");
  await click("Operations");
  expect(dates()).toEqual([T2]);
  expect(localStorage.getItem("settings") ?? "").not.toContain("world");
  // The tag was deleted meanwhile, on another device.
  cleanup();
  tags = [{ id: "g1", name: "Climate" }];
  await open();
  expect(active()).toEqual(["Text: world"]);
  expect(dates()).toEqual([T3, T2]);
});

it("brings the calendar to a match, and shows what was just added", async () => {
  settings.transactions = "calendar";
  await open();
  expect(dates()).toEqual([I2]);
  await user.type(field("Search"), "premiere");
  expect(dates()).toEqual([T2]);
  await click("Wednesday, January 3, 2024");
  await click("Add on this day");
  await user.type(field("Quantity"), "3");
  await user.type(field("Unit price"), "7");
  await click("Save");
  expect(
    await screen.findByRole("button", { name: /^Edit: .*Jan 3, 2024$/ }),
  ).toBeTruthy();
  expect(field("Search").value).toBe("");
});

it("tells that a change took an operation out of the filters", async () => {
  await open();
  await more();
  await user.type(field("Search"), "premiere");
  await user.selectOptions(field("Show"), "Purchase");
  await click(/^Edit: /);
  await user.clear(field("Note (optional)"));
  await click("Save");
  const gone = () => screen.queryByText(/saved, but no longer matches/);
  await waitFor(() => {
    expect(gone()).toBeTruthy();
  });
  expect(screen.getByText("No operation matches these filters.")).toBeTruthy();
  await click(/^Remove the filter Text/);
  expect(gone()).toBeNull();
  expect(dates()).toEqual([T2, T1]);
  // A change that leaves it in the filters does not touch them.
  settings.transactions = "calendar";
  await user.click(await screen.findByRole("button", { name: /^Edit: / }));
  await click("Save");
  await waitFor(() => {
    expect(screen.queryByRole("dialog")).toBeNull();
  });
  expect(active()).toEqual(["Purchase"]);
});

it("still names a kind that the chosen account does not have", async () => {
  await open();
  await more();
  await user.selectOptions(field("Show"), "Sale");
  settings.account = "a2";
  expect(await screen.findByText("0 of 1 operations shown")).toBeTruthy();
  expect(field("Show").value).toBe("sell");
});

it("starts other filters at the first page", async () => {
  trades = Array.from({ length: 250 }, (_, index) =>
    trade(`t${String(index)}`, index % 5 === 0 ? "s1" : "s2", "2024-01-01"),
  );
  await open();
  await click("Next");
  expect(screen.getByText("101–200 of 252")).toBeTruthy();
  await user.type(field("Search"), "world");
  expect(screen.getByText("1–100 of 200")).toBeTruthy();
});
