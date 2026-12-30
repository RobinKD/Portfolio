/** Listings without a history, and days without a recent price. */
import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import Evolution from "../src/components/Evolution.svelte";
import PriceEvolution from "../src/components/PriceEvolution.svelte";
import type { Point, Scope } from "../src/lib/api";
import { strokes } from "../src/lib/chart";
import { settings } from "../src/lib/settings.svelte";
import { entities } from "../src/lib/state.svelte";
import { update } from "../src/lib/update.svelte";
import { openSettings } from "./asset";

const GOLD = {
  id: "gold",
  name: "My gold",
  symbol: null,
  kind: "etf" as const,
  currency: "EUR" as const,
};
const WORLD = { ...GOLD, id: "world", name: "World" };
const NAME = "Gold 3x Daily";

const listing = (symbol: string, onlyCurrent: boolean) => ({
  listing: { source: "yahoo", symbol },
  ticker: symbol,
  name: NAME,
  kind: "etf",
  exchange: symbol,
  currency: "EUR",
  onlyCurrent,
});

const click = (name: string | RegExp) =>
  userEvent.click(screen.getByRole("button", { name }));

beforeEach(() => {
  localStorage.clear();
  Object.assign(settings, {
    language: "en",
    period: "all",
    currency: "EUR",
    automatic: "off",
    updated: "",
    onlyCurrent: {},
    keptListings: [],
  });
  Object.assign(update, { onlyCurrent: [], failures: [] });
});

describe("a listing without history", () => {
  let links: Record<string, object>;
  let searches: unknown[];
  let failing: object[];

  async function open(asset: object = GOLD) {
    mockIPC((command, args) => {
      const known = args as { asset: string; listing: { symbol: string } };
      switch (command) {
        case "app_info":
          return { name: "Test build", demo: false };
        case "assets":
          return [asset];
        case "links":
          return links;
        case "search_listings":
          searches.push(args);
          return [listing("GOLD.MI", false), listing("GOLD.SG", true)];
        case "link_asset":
          links = { [known.asset]: known.listing };
          return null;
        case "update_steps":
          return [{ kind: "prices", asset: "gold" }];
        case "run_update_step":
          return failing;
        case "overview":
          return {
            start: "2024-01-01",
            end: "2024-01-02",
            portfolio: { error: { code: "missing_data", missing: [] } },
            netWorth: null,
            accounts: [],
            holdings: [],
            assets: [],
            oldItems: [],
            splits: [],
            dividends: [],
          };
        default:
          return [];
      }
    });
    render(App);
    await screen.findByText(/^Nothing was held/);
  }

  const only = [
    { asset: "gold", error: { code: "only_current_price", name: NAME } },
  ];

  beforeEach(() => {
    links = { gold: { source: "yahoo", symbol: "GOLD.SG" } };
    searches = [];
    failing = only;
  });

  it("is told by the search before it is linked, and the user decides", async () => {
    links = {};
    await open();
    await click("Assets");
    await openSettings("Prices and splits: My gold");
    await click("Link to a source");
    const field = screen.getByLabelText("Name, symbol or ISIN");
    await userEvent.type(field, "gold");
    const [doubtful] = await screen.findAllByRole(
      "button",
      { name: /GOLD\.SG.*Only its current price/ },
      { timeout: 2000 },
    );
    if (!doubtful) throw new Error("not found");
    await userEvent.click(doubtful);
    expect(screen.getByRole("alert").textContent).toMatch(/^The source only/);
    // Nothing is chosen yet.
    expect(field.isConnected).toBe(true);
    await click("Choose it anyway");
    expect(field.isConnected).toBe(false);
    screen.getByText(/Yahoo Finance, GOLD\.SG/);

    // The user knows: only the page of the asset says it again.
    links = { gold: { source: "yahoo", symbol: "GOLD.SG" } };
    const dialog = within(screen.getByRole("dialog"));
    await userEvent.click(
      dialog.getByRole("button", { name: "Link to a source" }),
    );
    const note = /only gives the current price of this listing, and no/;
    await waitFor(() => {
      expect(screen.getAllByText(note)).toHaveLength(1);
      expect(update.running).toBe(false);
    });
    await click("Home");
    await click("Update prices");
    await waitFor(() => {
      expect(update.running).toBe(false);
    });
    expect(screen.queryByText(note)).toBeNull();
  });

  it("is no longer told after an update once the user keeps it", async () => {
    await open();
    await click("Update prices");
    const note = /only gives the current price of this listing, and no/;
    await screen.findByText(note);
    await click("Keep this listing: My gold");
    expect(screen.queryByText(note)).toBeNull();
    // Also after another start of the application.
    expect(localStorage.getItem("settings")).toContain(
      '"keptListings":["GOLD.SG"]',
    );
    await click("Update prices");
    await waitFor(() => {
      expect(update.running).toBe(false);
    });
    expect(screen.queryByText(note)).toBeNull();

    await click("Assets");
    await click("Prices and splits: My gold");
    screen.getByText(note);
    screen.getByRole("button", { name: "Choose another listing" });

    // Another listing of the same kind is told again.
    links = { gold: { source: "yahoo", symbol: "GOLD.F" } };
    entities.links = links as typeof entities.links;
    await click("Home");
    await click("Update prices");
    await screen.findByText(note);
  });

  it("is told after an update, apart from the failures, until another is chosen", async () => {
    await open();
    await click("Update prices");
    const note = /only gives the current price of this listing, and no/;
    await screen.findByText(note);
    expect(screen.queryByText(/incomplete/)).toBeNull();
    expect(settings.incomplete).toBe(false);
    // Another start of the application still knows it.
    expect(localStorage.getItem("settings")).toContain("GOLD.SG");

    // A failure says nothing about it.
    failing = [{ asset: "gold", error: { code: "offline" } }];
    await click("Update prices");
    await screen.findByText(/incomplete|My gold/);
    expect(settings.onlyCurrent["gold"]?.symbol).toBe("GOLD.SG");

    await click("Assets");
    await click("Prices and splits: My gold");
    screen.getByText(note);
    failing = [];
    await click("Choose another listing");
    // The name of the source, not the one of the user, and one request.
    expect(searches).toEqual([{ source: "yahoo", text: NAME }]);
    await userEvent.click(
      await screen.findByRole("button", { name: /GOLD\.MI/ }),
    );
    const dialog = screen.getByRole("dialog");
    await userEvent.click(
      within(dialog).getByRole("button", { name: "Link to a source" }),
    );
    await waitFor(() => {
      expect(screen.queryByText(note)).toBeNull();
      expect(update.running).toBe(false);
    });
    expect(settings.onlyCurrent).toEqual({});
  });
});

describe("days without a recent price", () => {
  const amounts = {
    marketValue: "100",
    investedCapital: "80",
    soldShort: "0",
    netGain: "20",
    returnPercent: "25",
  };
  const without = {
    ...amounts,
    marketValue: null,
    netGain: null,
    returnPercent: null,
  };
  const days = ["2024-01-01", "2024-01-02", "2024-01-03", "2024-01-04"];

  /** The two days in the middle have an old price. */
  function points(isAlone: boolean): Point<object>[] {
    return days.map((date, index) =>
      index === 1 || index === 2
        ? { date, value: isAlone ? without : amounts, old: ["gold"] }
        : { date, value: amounts },
    );
  }

  const series = (points: Point<unknown>[]) => ({
    step: 1,
    points,
    uncertain: false,
    old: [],
    oldRates: [],
    oldOpening: [{ asset: "gold", date: "2023-12-01" }],
  });

  async function show(scope: Scope = {}) {
    entities.assets = [GOLD, WORLD];
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(400);
    mockIPC(() => series(points(scope.asset !== undefined)));
    render(Evolution, {
      scope,
      currency: "EUR",
      version: {},
    });
    return screen.findByRole("slider");
  }

  const lines = (slider: HTMLElement, order: number) =>
    [...slider.querySelectorAll(`.series-${String(order)} path.line`)].map(
      (line) => line.classList.contains("dashed"),
    );

  it("separates dashed lines from the others", () => {
    const at = (x: number): [number, number] => [x, 0];
    const line = [at(0), at(1), at(2), at(3), null, at(5), at(6), null, at(8)];
    const old = [false, false, true, false, true, false, false, false, true];
    expect(strokes(line, old)).toEqual([
      { points: [at(0), at(1)], dashed: false },
      { points: [at(1), at(2), at(3)], dashed: true },
      { points: [at(5), at(6)], dashed: false },
    ]);
  });

  it("leaves a gap for one asset, with its capital, and says why", async () => {
    const slider = await show({ account: "a1", asset: "gold" });
    expect(lines(slider, 1)).toEqual([]);
    expect(lines(slider, 2)).toEqual([false]);
    slider.focus();
    await userEvent.keyboard("{ArrowLeft}");
    expect(slider.getAttribute("aria-valuetext")).toBe(
      "Jan 3, 2024, Market value –, Invested capital €80.00, no recent price",
    );
    screen.getByText(/^No value on days without a price .* Add prices/);
    expect(screen.queryByText(/is missing/)).toBeNull();

    await click("Show as table");
    const rows = screen.getAllByRole("row", { name: /no recent price/ });
    expect(rows).toHaveLength(2);
    const select = screen.getByLabelText("Chart");
    await userEvent.selectOptions(select, "Net gain over the whole history");
    screen.getByText("Old price at the start of the period: Dec 1, 2023");
    settings.language = "fr";
    await screen.findByText(/^Pas de valeur les jours sans cours/);
    screen.getByText("Cours ancien au début de la période : 1 déc. 2023");
  });

  it("draws dashes for a portfolio and names the assets", async () => {
    const slider = await show();
    expect(lines(slider, 1)).toEqual([true]);
    expect(lines(slider, 2)).toEqual([false]);
    slider.focus();
    await userEvent.keyboard("{ArrowLeft}");
    const text = "Invested capital €80.00, Old price: My gold";
    expect(slider.getAttribute("aria-valuetext")).toContain(text);
    screen.getByText(/^Dashes: .* for My gold$/);
    settings.language = "fr";
    await screen.findByText(/^Pointillés : .* pour My gold$/);
    await click("Afficher en tableau");
    expect(screen.getAllByText("Cours ancien : My gold")).toHaveLength(2);
  });

  it("tells a late history, and a chart with only an old price", async () => {
    const old = days.map((date) => ({ date, value: null, old: ["gold"] }));
    const late = { needed: "2023-06-01", first: "2023-12-01" };
    mockIPC(() => ({
      prices: series(old),
      trades: [],
      adjusted: false,
      late,
    }));
    const nothing = () => undefined;
    const props = {
      asset: GOLD,
      prices: [],
      deleted: [],
      isLinked: true,
      hasHistory: true,
      onadd: nothing,
      onedit: nothing,
      ondelete: nothing,
      onrestore: nothing,
    };
    const { rerender } = render(PriceEvolution, props);
    await screen.findByText(/^No value to show: no price is recent enough/);
    const note =
      /^The first known price is of Dec 1, 2023, after .* Jun 1, 2023/;
    screen.getByText(note);
    // The page already says something worse.
    await rerender({ ...props, hasHistory: false });
    expect(screen.queryByText(note)).toBeNull();
  });
});
