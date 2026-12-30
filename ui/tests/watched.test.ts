import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import type { Asset, Links, Watched } from "../src/lib/api";
import { settings } from "../src/lib/settings.svelte";
import { update } from "../src/lib/update.svelte";
import { openSettings } from "./asset";

const asset = (id: string, name: string): Asset => ({
  ...{ id, name, symbol: null, kind: "etf", currency: "USD" },
});
const WORLD = asset("s1", "World");
const MOON = asset("s2", "Moon");
const LINK = { source: "yahoo", symbol: "WRLD" } as const;
const price = (id: string, value: string, date: string): Watched["price"] => ({
  ...{ asset: id, date, price: value, fetched: true, recentUntil: date },
});

let assets: Asset[];
let accounts: unknown[];
let links: Links;
let watched: Watched[];
let calls: [string, unknown][];
/** A command that fails. */
let failing: string;
let found: unknown[];

const EMPTY = {
  ...{ start: "2024-01-02", end: "2024-06-30", netWorth: null },
  portfolio: { error: { code: "missing_data", missing: [] } },
  ...{ holdings: [], assets: [], oldItems: [], splits: [], dividends: [] },
  accounts: ["a1", "a2"].map((account) => ({
    account,
    outcome: { error: { code: "missing_data", missing: [] } },
    ...{ cash: [], netWorth: null },
  })),
};

/** What changes the portfolio, or asks a source for prices. */
const NOTED = /^(save|delete|unlink|link|run|watch(?=_asset|_listing))_/;

async function open(section = "Home") {
  const answers: Record<string, (args: never) => unknown> = {
    app_info: () => ({ name: "Test build", demo: false }),
    accounts: () => accounts,
    assets: () => assets,
    links: () => links,
    watched: () => watched,
    watch_asset: (args: { asset: string; watched: boolean }) => {
      watched = watched.filter((row) => row.asset !== args.asset);
      if (args.watched)
        watched.push({
          asset: args.asset,
          price: null,
          dayChange: {
            unchecked: { reason: "no_price", asset: args.asset, date: null },
          },
        });
      return null;
    },
    watch_listing: (args: { asset: Asset }) => {
      assets = [...assets, { ...args.asset, id: "s9" }];
      return "s9";
    },
    search_listings: ({ source }: { source: string }) =>
      source === "yahoo" ? found : [],
    update_steps: () => assets.map(({ id }) => ({ kind: "prices", asset: id })),
    overview: () => EMPTY,
    evolution: () => new Promise(() => undefined),
    price_evolution: () => new Promise(() => undefined),
    read_alert: () => ({ reading: { value: "1", reached: false } }),
  };
  mockIPC((command, args) => {
    if (NOTED.test(command)) calls.push([command, args]);
    if (command === failing) throw new Error("no answer");
    return command in answers ? answers[command]?.(args as never) : [];
  });
  render(App);
  await click(section);
}
const click = async (name: string | RegExp) => {
  await userEvent.click(await screen.findByRole("button", { name }));
};
const list = () => within(screen.getByRole("table", { name: "Watched" }));

beforeEach(() => {
  assets = [MOON, WORLD];
  accounts = [{ id: "a1", name: "Broker", currency: "EUR" }];
  links = {};
  watched = [];
  calls = [];
  failing = "";
  found = [];
  settings.language = "en";
  settings.automatic = "off";
  settings.account = "";
  settings.onlyCurrent = {};
  update.failures = [];
});

it("shows the price of each followed asset, and says why it has no change", async () => {
  watched = [
    {
      asset: "s1",
      price: price("s1", "104.8", "2024-06-10"),
      dayChange: { percent: "-2.504" },
    },
    {
      asset: "s2",
      price: price("s2", "3", "2024-05-02"),
      dayChange: {
        unchecked: { reason: "old_price", asset: "s2", date: "2024-05-02" },
      },
    },
  ];
  await open();
  await screen.findByRole("table", { name: "Watched" });
  const rows = list()
    .getAllByRole("row")
    .map((row) => row.textContent.replaceAll(/\s+/g, " ").trim());
  expect(rows).toHaveLength(3);
  // By name, like the other assets.
  expect(rows[1]).toMatch(/^Moon ?No change of the day: .*Moon.*May 2, 2024/);
  expect(rows[1]).toMatch(/\$3\.00 ?May 2, 2024 ?–/);
  expect(rows[2]).toMatch(/^World ?\$104\.80 ?Jun 10, 2024 ?-2\.50%/);
});

it("explains what following is, then follows and unfollows an asset", async () => {
  links = { s1: LINK };
  settings.automatic = "on";
  settings.updated = new Date().toISOString();
  await open("Assets");
  await openSettings(/^World/);
  screen.getByText(/^“Watch” keeps the asset on the home page/);
  failing = "watch_asset";
  await click("Watch: World");
  await screen.findByRole("alert");
  failing = "";
  calls = [];
  await click("Watch: World");
  await screen.findByRole("button", { name: "Stop watching: World" });
  expect(screen.queryByRole("alert")).toBeNull();
  // Its older prices are asked for at once, and those of no other asset.
  const step = { kind: "prices", asset: "s1" };
  await waitFor(() => {
    expect(calls).toEqual([
      ["watch_asset", { asset: "s1", watched: true }],
      ["run_update_step", { step, currency: settings.currency }],
    ]);
  });

  await click("Back");
  expect(screen.getByRole("button", { name: /^World/ }).textContent).toContain(
    "watched",
  );

  await click("Home");
  calls = [];
  await userEvent.click(
    list().getByRole("button", { name: "Stop watching: World" }),
  );
  await waitFor(() => {
    expect(screen.queryByRole("table", { name: "Watched" })).toBeNull();
  });
  expect(calls).toEqual([["watch_asset", { asset: "s1", watched: false }]]);
  // The list left with its last asset: the keyboard goes on from the title.
  await waitFor(() => {
    expect(document.activeElement?.textContent).toBe("Home");
  });
});

it("asks for nothing when an asset without a source is followed", async () => {
  settings.automatic = "on";
  settings.updated = new Date().toISOString();
  await open("Assets");
  await openSettings(/^World/);
  await click("Watch: World");
  await screen.findByRole("button", { name: "Stop watching: World" });
  expect(calls).toEqual([["watch_asset", { asset: "s1", watched: true }]]);
});

it("follows what a search finds, once", async () => {
  const listing = (symbol: string, more = {}) => ({
    ...{ listing: { source: "yahoo", symbol }, ticker: symbol },
    ...{ name: `Fund ${symbol}`, kind: "etf", exchange: null },
    ...{ currency: "USD", onlyCurrent: false, ...more },
  });
  links = { s1: LINK };
  watched = [{ asset: "s1", price: null, dayChange: { percent: "0" } }];
  found = [
    listing("WRLD"),
    listing("NOW", { onlyCurrent: true }),
    listing("PENCE", { currency: "GBp" }),
  ];
  await open("Assets");
  await click("New asset");
  await userEvent.type(screen.getByLabelText("Name, symbol or ISIN"), "fund");
  const known = await screen.findByRole("button", {
    name: /^Already watched: Fund WRLD/,
  });
  expect(known).toHaveProperty("disabled", true);
  expect(
    screen.queryByRole("button", { name: /^Watch: Fund PENCE/ }),
  ).toBeNull();

  // Without a history, it asks first.
  await click(/^Watch: Fund NOW/);
  expect(calls).toEqual([]);
  failing = "watch_listing";
  await click("Choose it anyway");
  await screen.findByText(/unexpected|went wrong|error/i);
  failing = "";
  calls = [];
  await click("Choose it anyway");
  await waitFor(() => {
    expect(screen.queryByLabelText("Name, symbol or ISIN")).toBeNull();
  });
  await waitFor(() => {
    expect(calls.map(([command]) => command)).toEqual([
      "watch_listing",
      "run_update_step",
    ]);
  });
  expect(calls[0]?.[1]).toMatchObject({
    asset: { name: "Fund NOW", symbol: "NOW", kind: "etf", currency: "USD" },
    listing: { source: "yahoo", symbol: "NOW" },
  });
  expect(calls[1]?.[1]).toMatchObject({ step: { asset: "s9" } });
});

it("adds an alert or a transaction for the followed asset from its details", async () => {
  watched = [{ asset: "s1", price: null, dayChange: { percent: "1" } }];
  await open();
  await click("Details: World");
  screen.getByRole("heading", { level: 1, name: "World" });
  await openSettings();
  screen.getByRole("button", { name: "Stop watching: World" });
  await click("Create an alert");
  expect(screen.getByLabelText("Asset")).toHaveProperty("value", "s1");
  await click("Cancel");
  await click("Buy");
  expect(screen.getByLabelText("Asset")).toHaveProperty("value", "s1");
  await userEvent.type(screen.getByLabelText("Quantity"), "2");
  await userEvent.type(screen.getByLabelText("Unit price"), "10");
  await click("Save");
  await screen.findByText(/^The transaction is added/);
  const saved = calls.find(([command]) => command === "save_transaction");
  expect(saved?.[1]).toMatchObject({
    isNew: true,
    transaction: { asset: "s1", account: "a1", quantity: "2", unitPrice: "10" },
  });
});

it("needs an account for a transaction", async () => {
  accounts = [];
  await open("Assets");
  await click(/^World/);
  const add = screen.getByRole("button", { name: "Buy" });
  expect(add).toHaveProperty("disabled", true);
  screen.getByText("To add a transaction, first add an account.");
});

it("shows a followed asset as one short button where a table does not fit", async () => {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: query.includes("79rem"),
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  }));
  watched = [
    {
      asset: "s1",
      price: price("s1", "104.8", "2024-06-10"),
      dayChange: { percent: "-2.504" },
    },
    {
      asset: "s2",
      price: null,
      dayChange: {
        unchecked: { reason: "no_price", asset: "s2", date: null },
      },
    },
  ];
  await open();
  const list = within(await screen.findByRole("list", { name: "Watched" }));
  const names = list
    .getAllByRole("button")
    .map((row) => row.textContent.replaceAll(/\s+/g, " ").trim());
  expect(names).toEqual([
    expect.stringMatching(
      /^Moon ?Last price – ?Day’s change – ?No change of the day: .*Moon.*\.$/,
    ),
    expect.stringMatching(
      /^World ?Jun 10, 2024 ?Last price \$104\.80 ?Day’s change -2\.50%$/,
    ),
  ]);
  // Its page has the button to stop.
  expect(screen.queryByRole("button", { name: /^Stop watching/ })).toBeNull();
  await openSettings(/^World/);
  await click("Stop watching: World");
  await click("Back");
  await screen.findByRole("button", { name: /^Moon/ });
  expect(screen.queryByRole("button", { name: /^World/ })).toBeNull();
  // The row it was opened from is gone.
  expect(document.activeElement?.textContent).toBe("Home");
});

it("says that the list does not depend on the chosen account", async () => {
  accounts = [
    { id: "a1", name: "Broker", currency: "EUR" },
    { id: "a2", name: "Other", currency: "EUR" },
  ];
  watched = [{ asset: "s1", price: null, dayChange: { percent: "1" } }];
  const text = "The same list for all accounts.";
  await open();
  expect(screen.queryByText(text)).toBeNull();
  await click(/All accounts/);
  await click("Broker");
  await screen.findByText(text);
});

it("proposes what is only followed last in the forms of the portfolio", async () => {
  // Moon is first by name, and only followed. Then it is bought.
  watched = [{ asset: "s2", price: null, dayChange: { percent: "1" } }];
  const labels = () =>
    [...screen.getByLabelText<HTMLSelectElement>("Asset").options].map(
      ({ label }) => label,
    );
  await open("Operations");
  await click("Add");
  await click("A purchase");
  expect(labels()).toEqual(["World", "Moon"]);
  expect(screen.getByLabelText("Asset")).toHaveProperty("value", "s1");
  await click("Cancel");
  await click("Add");
  await click("A dividend or interest");
  expect(labels()).toContain("Moon");
  expect(screen.getByLabelText("Asset")).toHaveProperty("value", "s1");
});
