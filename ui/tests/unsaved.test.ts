import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import App from "../src/App.svelte";
import { settings } from "../src/lib/settings.svelte";
import { update } from "../src/lib/update.svelte";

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
const PERFORMANCE = {
  marketValue: "1500",
  investedCapital: "1200",
  netGain: "300",
  returnPercent: "25",
  realisedGain: "0",
  unrealisedGain: "300",
  fees: "0",
  averageUnitCost: "1200",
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
      outcome: { performance: PERFORMANCE },
    },
  ],
  splits: [],
};
const SERIES = {
  step: 1,
  points: [{ date: "2024-06-30", value: PERFORMANCE }],
  uncertain: false,
  old: [],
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

const user = userEvent.setup();

/** Shows this section of the application. */
async function show(section: string, answers: Record<string, unknown> = {}) {
  const all: Record<string, unknown> = {
    app_info: { name: "Test build", demo: false },
    accounts: [ACCOUNT],
    assets: [ASSET],
    transactions: [TRANSACTION],
    overview: OVERVIEW,
    evolution: SERIES,
    automatic_backups: [],
    exchange_rates: [{ date: "2024-01-02", usdPerEur: "1.1" }],
    links: { s1: { source: "yahoo", symbol: "WRLD" } },
    propose_price: PROPOSAL,
    search_listings: [],
    ...answers,
  };
  mockIPC((command) => all[command] ?? null);
  render(App);
  await screen.findByRole("heading", { level: 1 });
  await click(section);
}

const click = async (name: string) => {
  await user.click(await screen.findByRole("button", { name }));
};
const dialogs = () => screen.queryAllByRole("dialog");
const closed = () =>
  waitFor(() => {
    expect(dialogs()).toHaveLength(0);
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
  });
  update.available = false;
});

describe.each(Object.entries(WAYS))("leaving with %s", (_, leave) => {
  it.each([
    ["Accounts", "Add"],
    ["Accounts", "Edit: Broker"],
    ["Transactions", "Add"],
    ["Transactions", "Edit: Sale, 1.5 × World, Jan 2, 2024"],
    ["Assets", "Add"],
    ["Assets", "Edit: World"],
    ["Exchange rates", "Add"],
    ["Settings", "Export a backup"],
    ["Accounts", "Delete: Broker"],
  ])("closes at once without input: %s, %s", async (section, opener) => {
    await show(section);
    await click(opener);
    expect(dialogs()).toHaveLength(1);
    await leave();
    await closed();
    await waitFor(() => {
      expect(document.activeElement).toBe(
        screen.getByRole("button", { name: opener }),
      );
    });
  });
});

it("never asks about the period chosen in the details of a holding", async () => {
  await show("Overview");
  await click("Details: World, Broker, 1.5");
  const dialog = dialogs()[0];
  if (!dialog) throw new Error("no dialog");
  const custom = screen.getAllByRole("button", {
    name: "Dates of your choice",
  });
  await user.click(custom.at(-1) ?? dialog);
  const start = [...dialog.querySelectorAll("input")][0];
  if (!start) throw new Error("no date");
  await user.clear(start);
  await user.type(start, "2024-02-01");
  await click("Close");
  await closed();
});
