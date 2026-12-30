/** What the returns say they are, and what they say about the exchange rate. */
import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";

import App from "../src/App.svelte";
import type { OldRate, PeriodKind } from "../src/lib/api";
import { settings } from "../src/lib/settings.svelte";
import { update } from "../src/lib/update.svelte";
import { NO_SHORT } from "./short";
import { openFigures } from "./asset";

const COIN = {
  id: "s1",
  name: "Coin",
  symbol: null,
  kind: "crypto",
  currency: "EUR",
};
const PERFORMANCE = {
  marketValue: "48333.37",
  investedCapital: "105698.97",
  netGain: "-30000",
  returnPercent: "-38.83",
  realisedGain: "0",
  unrealisedGain: "-57365.6",
  unrealisedPercent: "-54.27",
  fees: "0",
  income: "0",
  incomeTax: "0",
  averageUnitCost: "105698.97",
  short: NO_SHORT,
  oldRates: [] as OldRate[],
};
const PARTS = {
  parts: { asset: "-48123.72", exchangeRate: "-9241.88", oldRates: [] },
};

interface Shown {
  oldRates?: OldRate[];
  parts?: object | null;
  demo?: boolean;
}

/** Steps the interface ran. */
let steps: unknown[];

async function open({
  oldRates = [],
  parts = PARTS,
  demo = false,
}: Shown = {}) {
  const performance = { ...PERFORMANCE, oldRates };
  const outcome = { performance };
  const answers: Record<string, unknown> = {
    app_info: { name: "Test build", demo },
    accounts: [{ id: "a1", name: "Broker", currency: "EUR" }],
    assets: [COIN],
    links: { s1: { source: "yahoo", symbol: "BTC-EUR" } },
    overview: {
      start: "2025-12-29",
      end: "2026-12-28",
      portfolio: outcome,
      netWorth: null,
      accounts: [{ account: "a1", outcome, cash: [], netWorth: null }],
      holdings: [
        {
          account: "a1",
          asset: "s1",
          quantity: "1",
          price: { date: "2026-12-28", old: false },
          outcome,
          parts,
        },
      ],
      oldItems: [],
      splits: [],
      dividends: [],
    },
    evolution: {
      step: 1,
      points: [{ date: "2025-12-29", value: performance }],
      uncertain: false,
      old: [],
      oldRates,
      oldOpening: [],
    },
    update_steps: [
      { kind: "rates" },
      { kind: "prices", asset: "s1" },
      { kind: "coins" },
    ],
  };
  mockIPC((command, args) => {
    if (command === "run_update_step") steps.push(args);
    return answers[command] ?? [];
  });
  render(App);
  await screen.findByRole("slider");
  await waitFor(() => {
    expect(update.running).toBe(false);
  });
  steps.length = 0;
}

/** The figures under their labels. */
function figures(inside: HTMLElement): Record<string, string> {
  const terms = [...inside.querySelectorAll("dl.figures > div")];
  return Object.fromEntries(
    terms.map((term) =>
      ["dt", "dd"].map((tag) => term.querySelector(tag)?.textContent.trim()),
    ),
  ) as Record<string, string>;
}

/** Touching the value shows it in euros. */
const switchCurrency = () =>
  userEvent.click(screen.getByRole("button", { name: /Show in euros$/ }));

async function openHolding() {
  await userEvent.click(
    screen.getByRole("button", { name: /^(Details|Détails)/ }),
  );
  return openFigures();
}

beforeEach(() => {
  steps = [];
  localStorage.clear();
  Object.assign(settings, {
    language: "en",
    period: "year",
    currency: "USD",
    automatic: "off",
    updated: "",
  });
});

it.each<[PeriodKind, string, string]>([
  ["month", "over 1 month", "sur 1 mois"],
  ["year_to_date", "since January 1", "depuis le 1er janvier"],
  ["year", "over 1 year", "sur 1 an"],
  ["five_years", "over 5 years", "sur 5 ans"],
  ["all", "over the whole history", "sur tout l’historique"],
  ["custom", "over the period", "sur la période"],
])("names the return after its period: %s", async (period, english, french) => {
  settings.period = period;
  await open();
  for (const [language, words, gain, percent, since] of [
    ["en", english, "Net gain", "Return", "Return since purchase"],
    ["fr", french, "Gain net", "Rendement", "Rendement depuis l’achat"],
  ] as const) {
    settings.language = language;
    const [gainName, name] = [`${gain} ${words}`, `${percent} ${words}`];
    await userEvent.click(
      screen.getByRole("button", { name: /all the figures|tous les chiffres/ }),
    );
    await waitFor(() => {
      const shown = figures(screen.getByRole("dialog"));
      expect(shown[name]).toMatch(/^[-−]38[.,]83/);
      expect(shown[since]).toMatch(/^[-−]54[.,]27/);
      expect(shown[gainName]).toBeTruthy();
    });
    await userEvent.click(screen.getByRole("button", { name: /Close|Fermer/ }));
    const table = screen.getByRole("table", { name: /By account|Par compte/ });
    const columns = within(table).getAllByRole("columnheader");
    const names = columns.map((column) => column.textContent.trim());
    expect(names).toEqual(expect.arrayContaining([gainName, name, since]));

    // What a screen reader says, and the chart as a table.
    const select = screen.getByLabelText(/^(Chart|Graphique)$/);
    await userEvent.selectOptions(select, name);
    const slider = screen.getByRole("slider");
    expect(slider.getAttribute("aria-label")).toContain(name);
    expect(slider.getAttribute("aria-valuetext")).toContain(name);
    screen.getByText(/^(Each day counts from|Chaque jour compte depuis)/);
  }
});

it("splits the gain of an asset in another currency", async () => {
  await open();
  expect(figures(await openHolding())).toMatchObject({
    "Unrealised gain (since purchase)": "-$57,365.60",
    "Return since purchase": "-54.27%",
    "Change of the asset": "-$48,123.72",
    "Effect of the exchange rate": "-$9,241.88",
  });
  screen.getByText(/gained in EUR/);
});

it("says so when the gain cannot be split, and nothing in the same currency", async () => {
  const missing = [{ kind: "exchange_rate", date: "2026-01-05" }];
  await open({ parts: { error: { code: "missing_data", missing } } });
  let dialog = await openHolding();
  within(dialog).getByText(/^The effect .* no rate for Jan 5, 2026/);
  expect(figures(dialog)["Change of the asset"]).toBeUndefined();
  document.body.innerHTML = "";

  await open({ parts: null });
  dialog = await openHolding();
  expect(within(dialog).queryByText(/gained in EUR|cannot be told/)).toBeNull();
});

it("warns about old exchange rates wherever they count", async () => {
  await open({
    oldRates: [
      { on: "2025-03-01", rate: "2025-02-01" },
      { on: "2026-12-28", rate: "2026-10-01" },
    ],
  });
  const note =
    "Old exchange rate used: the one of Oct 1, 2026 for Dec 28, 2026, the one of Feb 1, 2025 for Mar 1, 2025";
  // The portfolio, its chart, the holding and the account.
  expect(screen.getAllByText(note)).toHaveLength(4);
  expect(within(await openHolding()).getAllByText(note).length).toBeGreaterThan(
    0,
  );
});

it("asks for the rates alone when the displayed currency changes", async () => {
  settings.automatic = "on";
  await open();
  await switchCurrency();
  await waitFor(() => {
    expect(steps).toEqual([{ step: { kind: "rates" }, currency: "EUR" }]);
    expect(update.running).toBe(false);
  });
});

it("keeps what the last update could not get when only the rates are asked", async () => {
  settings.automatic = "on";
  await open();
  const ofPrice = { asset: COIN.id, error: { code: "no_prices" as const } };
  const ofRates = { asset: null, error: { code: "source_changed" as const } };
  Object.assign(update, {
    failures: [ofPrice, ofRates],
    onlyCurrent: [COIN.id],
  });
  await switchCurrency();
  await waitFor(() => {
    expect(steps).toHaveLength(1);
    expect(update.running).toBe(false);
  });
  expect(update.failures).toEqual([ofPrice]);
  expect(update.onlyCurrent).toEqual([COIN.id]);
  Object.assign(update, { failures: [], onlyCurrent: [] });
});

it.each([
  ["without automatic updates", "off", false],
  ["in the demo", "on", true],
] as const)("asks for nothing %s", async (_, automatic, demo) => {
  settings.automatic = automatic;
  await open({ demo });
  const { revision } = update;
  await switchCurrency();
  await screen.findByRole("slider");
  expect([steps, update.revision]).toEqual([[], revision]);
});
