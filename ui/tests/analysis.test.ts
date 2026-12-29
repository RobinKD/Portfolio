/** The sections of the analysis together: each one also has tests of its own. */
import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";

import App from "../src/App.svelte";
import { fire } from "../src/lib/fire.svelte";
import { settings } from "../src/lib/settings.svelte";

const SHARE = {
  ...{ id: "s1", name: "Share", symbol: null, kind: "etf", currency: "EUR" },
};
const WORLD = { ...SHARE, id: "s2", name: "World" };
const missing = [{ kind: "price", asset: "s1", date: "2025-03-31" }];
const group = {
  ...{ kind: "asset", id: "s1", value: "600", share: "100" },
  ...{ returnPercent: "25", assets: ["s1"], accounts: ["a1"] },
};
const groups = { all: [group], others: null };
const ALLOCATION = {
  ...{ day: "2025-03-31", total: "600", overall: "600" },
  ...{ asset: groups, kind: groups, account: groups, currency: groups },
  ...{ shorts: [], debts: "0", negativeCash: "0", shortExchange: "0" },
  ...{ leftOut: [], old: [], oldRates: [], oldItems: [] },
  ...{ estimated: false, uncertain: false },
};
const side = { marketValue: "600", netGain: "1", returnPercent: "1" };
const quiet = { uncertain: false, old: [], oldRates: [], oldOpening: [] };
const COMPARISON = {
  ...{ step: 1, ...quiet, failure: null, late: null, oldTrades: null },
  points: ["2024-03-31", "2025-03-31"].map((date) => ({
    ...{ date, value: { portfolio: "600", twin: "600" } },
  })),
  figures: { portfolio: side, twin: side, difference: side },
  leftOut: { short: false, cash: false, items: false, interest: false },
  isEmpty: false,
};
const RISKS = {
  findings: [
    {
      ...{ check: "largest_asset", limit: "25", defaultLimit: "25" },
      ...{ minimum: false, assets: ["s1"], accounts: [] },
      outcome: {
        ...{ state: "measured", value: "100", side: "above", respected: false },
      },
    },
  ],
  ...{ problems: [], old: [], oldOpening: [], oldRates: [] },
  ...{ estimated: false, uncertain: false },
};
const NO_ENDS = { best: [], worst: [], others: [] };
const RANKING = {
  ...{ start: "2024-03-31", end: "2025-03-31", ...quiet },
  byGain: {
    ...NO_ENDS,
    best: [{ asset: "s1", short: false, netGain: "1", returnPercent: "1" }],
  },
  ...{ byReturn: NO_ENDS, withoutReturn: [], leftOut: [] as object[] },
  ...{ count: 1, assetsGain: "1", interest: "0", netGain: "1" },
};
const STREAK = { first: "2025-03-01", last: "2025-03-01", months: 1 };
const STREAKS = {
  ...{ current: STREAK, longest: STREAK, failure: null, oldRates: [] },
  lastMonths: Array.from({ length: 12 }, (_, index) => ({
    month: `2025-${String(index + 1).padStart(2, "0")}-01`,
    ...{ purchases: 1, amount: "1", counts: true },
  })),
};
const START = {
  ...{ withoutGoods: "600", withGoods: "600", goods: "0", debts: "0" },
  ...{ estimated: false, uncertain: false, old: [], oldRates: [] },
  oldItems: [],
};
const outcome = (annualReturn: string) => ({
  ...{ annualReturn, months: 24, date: "2027-03-31" },
});
const SIMULATED = {
  ...{ monthly: "2", target: "600000" },
  outlook: {
    ...{ lower: outcome("3"), entered: outcome("5"), higher: outcome("7") },
    points: ["2025-03-31", "2027-03-31"].map((date) => ({
      ...{ date, lower: "1", entered: "2", higher: "3" },
    })),
  },
};

const COMMANDS = [
  "allocation",
  "ranking",
  "streaks",
  "comparison",
  "risks",
  "fire_start",
] as const;
let answers: Record<string, unknown>;
let refused: Record<string, object>;
let calls: string[];

const counts = () =>
  COMMANDS.map((name) => calls.filter((command) => command === name).length);

async function open() {
  mockIPC((command) => {
    calls.push(command);
    if (command === "overview") return new Promise(() => undefined);
    const refusal = refused[command];
    if (refusal) throw Object.assign(new Error(), refusal);
    return answers[command] ?? [];
  });
  render(App);
  await userEvent.click(
    await screen.findByRole("button", { name: "Analysis" }),
  );
}
const isShown = {
  allocation: () => document.querySelector(".shares") !== null,
  streaks: () => screen.queryByRole("radiogroup") !== null,
  ranking: () => screen.queryByRole("table", { name: "Best" }) !== null,
  comparison: () =>
    screen.queryByRole("table", { name: "Comparison with an index" }) !== null,
  risks: () => document.querySelector(".risks > li") !== null,
  fire_start: () => screen.queryByText(/^Starting wealth: €600/) !== null,
};
const shown = () => COMMANDS.filter((name) => isShown[name]());

beforeEach(() => {
  localStorage.clear();
  Object.assign(settings, {
    ...{ language: "en", currency: "EUR", automatic: "off" },
    ...{ account: "", index: "s2", period: "all", mood: "off" },
  });
  fire.amounts.EUR = { start: "", saving: "1000", expenses: "24000" };
  fire.goods = true;
  calls = [];
  refused = {};
  answers = {
    app_info: { name: "Test build", demo: false },
    accounts: [{ id: "a1", name: "Broker", currency: "EUR" }],
    assets: [SHARE, WORLD],
    links: { s1: { source: "yahoo", symbol: "SHR" } },
    allocation: ALLOCATION,
    streaks: STREAKS,
    ranking: RANKING,
    comparison: COMPARISON,
    risks: RISKS,
    fire_start: START,
    simulate_fire: SIMULATED,
  };
});

it("shows the sections, named apart, and asks for each once", async () => {
  await open();
  await waitFor(() => {
    expect(shown()).toEqual(COMMANDS);
  });
  expect(counts()).toEqual([1, 1, 1, 1, 1, 1]);
  const headings = screen.getAllByRole("heading");
  expect(headings.map(({ tagName }) => tagName).join(" ")).toMatch(
    /^H1 H2( H3)* H2( H3)* H2 H2 H2( H3)* H2( H3)*$/,
  );
  const ids = [...document.querySelectorAll("[id]")].map(({ id }) => id);
  expect(new Set(ids).size).toBe(ids.length);
  const tables = { name: "Show as table" };
  await waitFor(() => {
    expect(screen.getAllByRole("button", tables)).toHaveLength(2);
  });
  for (const button of screen.getAllByRole("button", tables))
    await userEvent.click(button);
  const names = screen
    .getAllByRole("table")
    .map((table) => table.getAttribute("aria-label"));
  expect(names).toHaveLength(4);
  expect(new Set(names).size).toBe(4);

  // The ranking and the comparison share their period, which both show.
  const month = (more: string) =>
    screen.getByRole("button", { name: `One month${more}` });
  const ofRanking = ": Best and worst assets";
  await userEvent.click(month(""));
  expect(month(ofRanking).getAttribute("aria-pressed")).toBe("true");
  await waitFor(() => {
    expect(counts()).toEqual([1, 2, 1, 2, 1, 1]);
  });
  await userEvent.click(
    screen.getByRole("button", { name: `One year${ofRanking}` }),
  );
  expect(month("").getAttribute("aria-pressed")).toBe("false");
  await waitFor(() => {
    expect(counts()).toEqual([1, 3, 1, 3, 1, 1]);
  });
  const groups = screen.getAllByRole("group", { name: /^Period/ });
  expect(groups.map((group) => group.getAttribute("aria-label"))).toEqual([
    `Period${ofRanking}`,
    "Period",
  ]);
  screen.getByText(/2025, whatever the chosen period/);
});

it("asks no source by itself", async () => {
  await open();
  await waitFor(() => {
    expect(shown()).toEqual(COMMANDS);
  });
  const online = ["update_steps", "run_update_step", "search_listings"];
  for (const name of [...online, "propose_price", "stock_mood", "coin_mood"])
    expect(calls).not.toContain(name);
});

it("shows the mood of the market first, and the others without it", async () => {
  settings.mood = "on";
  refused["stock_mood"] = refused["coin_mood"] = { code: "database" };
  await open();
  await waitFor(() => {
    expect(shown()).toEqual(COMMANDS);
  });
  const headings = screen.getAllByRole("heading", { level: 2 });
  expect(headings[0]?.textContent).toBe("Market mood");
  const ids = [...document.querySelectorAll("[id]")].map(({ id }) => id);
  expect(new Set(ids).size).toBe(ids.length);
});

it.each(COMMANDS)("keeps the other sections if %s fails", async (failed) => {
  refused[failed] = { code: "database" };
  await open();
  const others = COMMANDS.filter((name) => name !== failed);
  await waitFor(() => {
    expect(shown()).toEqual(others);
  });
});

it("asks every section again once a price is entered in one of them", async () => {
  for (const name of COMMANDS)
    refused[name] = { code: "missing_data", missing };
  answers["allocation"] = {
    ...ALLOCATION,
    ...{ asset: { all: [], others: null } },
    leftOut: [{ kind: "asset", id: "s1", error: refused["allocation"] }],
  };
  answers["ranking"] = {
    ...{ ...RANKING, byGain: NO_ENDS, count: 0, netGain: null },
    leftOut: [{ asset: "s1", error: refused["ranking"] }],
  };
  answers["streaks"] = { ...STREAKS, failure: refused["streaks"] };
  answers["risks"] = { ...RISKS, problems: [refused["risks"]] };
  delete refused["allocation"];
  delete refused["streaks"];
  delete refused["ranking"];
  delete refused["risks"];
  await open();
  await waitFor(() => {
    expect(
      screen.getAllByRole("button", { name: /^Enter: Price of Share/ }),
    ).toHaveLength(6);
  });
  for (const place of [0, 1, 2, 3, 4, 5]) {
    calls = [];
    const buttons = screen.getAllByRole("button", { name: /^Enter: Price/ });
    await userEvent.click(buttons[place] as HTMLElement);
    const dialog = screen.getByRole("dialog");
    await userEvent.type(within(dialog).getByLabelText(/^Price/), "60");
    if (place === 5) {
      refused = {};
      answers["allocation"] = ALLOCATION;
      answers["ranking"] = RANKING;
      answers["streaks"] = STREAKS;
      answers["risks"] = RISKS;
    }
    await userEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(counts()).toEqual([1, 1, 1, 1, 1, 1]);
    });
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBe(null);
    });
  }
  await waitFor(() => {
    expect(shown()).toEqual(COMMANDS);
  });
});

it("asks each section once after an update", async () => {
  answers["update_steps"] = [{ kind: "prices", asset: "s1" }];
  answers["comparison"] = { ...COMPARISON, late: "2024-06-27" };
  answers["links"] = { s2: { source: "yahoo", symbol: "WRLD" } };
  await open();
  await waitFor(() => {
    expect(shown()).toEqual(COMMANDS);
  });
  screen.getByText(/asks for earlier prices/);
  calls = [];
  await userEvent.click(screen.getByRole("button", { name: "Update prices" }));
  await waitFor(() => {
    expect(counts()).toEqual([1, 1, 1, 1, 1, 1]);
  });
});

it("offers no earlier prices where no update can ask for them", async () => {
  answers["app_info"] = { name: "Test build", demo: true };
  answers["comparison"] = { ...COMPARISON, late: "2024-06-27" };
  await open();
  await screen.findByText(/first known price of the index is of Jun 27, 2024/);
  expect(screen.queryByText(/asks for earlier prices/)).toBe(null);
});
