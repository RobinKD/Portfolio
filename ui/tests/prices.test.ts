import { mockIPC } from "@tauri-apps/api/mocks";
import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import type { Price } from "../src/lib/api";
import { dayNumber, toDate } from "../src/lib/chart";
import { settings } from "../src/lib/settings.svelte";
import { entities } from "../src/lib/state.svelte";
import { update } from "../src/lib/update.svelte";
import AssetPage from "../src/views/AssetPage.svelte";

const ASSET = {
  id: "s1",
  name: "World",
  symbol: null,
  kind: "etf" as const,
  currency: "EUR" as const,
};
const FIRST = dayNumber("2024-01-01");
const DAYS = 90;
const text = (day: number) => toDate(day).toISOString().slice(0, 10);
const automatic = (date: string) => ({
  asset: "s1",
  date,
  price: String(100 + dayNumber(date) - FIRST),
  fetched: true,
});

/** The recorded prices, by date, the days deleted by hand, and the answer of the source. */
let prices: Record<string, Price>;
let deleted: string[];
let links: Record<string, unknown>;
let source: () => unknown[];
let calls: [string, unknown][];

const sorted = () =>
  Object.values(prices).sort((a, b) => (a.date < b.date ? -1 : 1));

/** One day in three, unless a part is asked for. */
function evolution(visible?: { start: string; end: string }) {
  const first = visible ? dayNumber(visible.start) : FIRST;
  const last = visible ? dayNumber(visible.end) : FIRST + DAYS;
  const step = visible ? 1 : 3;
  const points = [];
  for (let day = first; day <= last; day += step) {
    const date = text(day);
    const used = sorted().findLast((price) => price.date <= date);
    points.push({ date, value: used?.price ?? null });
  }
  const series = {
    step,
    points,
    uncertain: false,
    old: [],
    oldRates: [],
    oldOpening: [],
  };
  return { prices: series, trades: [], adjusted: false };
}

type Args = {
  date: string;
  price: Price;
  visible?: { start: string; end: string };
};

async function open() {
  mockIPC((command, input) => {
    const args = input as unknown as Args;
    if (/^(set|delete|restore)_/.test(command)) calls.push([command, input]);
    switch (command) {
      case "price_evolution":
        return evolution(args.visible);
      case "prices":
        return sorted();
      case "deleted_prices":
        return deleted;
      case "set_price":
        prices[args.price.date] = { ...args.price, fetched: false };
        return null;
      case "delete_price":
        prices = Object.fromEntries(
          Object.entries(prices).filter(([date]) => date !== args.date),
        );
        deleted = [...deleted, args.date];
        return null;
      case "restore_price":
        prices = Object.fromEntries(
          Object.entries(prices).filter(([date]) => date !== args.date),
        );
        deleted = deleted.filter((date) => date !== args.date);
        return null;
      case "overview":
        return new Promise(() => undefined);
      case "assets":
        return [ASSET];
      case "links":
        return links;
      case "update_steps":
        return [{ kind: "prices", asset: "s1" }];
      case "run_update_step":
        return source();
      default:
        return [];
    }
  });
  render(AssetPage, { asset: ASSET });
  await screen.findByRole("heading", { name: "World" });
  await click("Asset settings");
}

const slider = () => screen.findByRole("slider");
const spoken = async () => (await slider()).getAttribute("aria-valuetext");
const panel = () => screen.getByRole("group", { name: "Day" });
const click = (name: string, inside: HTMLElement = document.body) =>
  userEvent.click(within(inside).getByRole("button", { name }));
const options = () =>
  screen.getByText("Chart options").closest("details") as HTMLDetailsElement;
/** The tools of the day are folded under the chart. */
const correct = async () => {
  await slider();
  if (!options().open) await click("Correct a price");
};
const read = async (date: string) => {
  await correct();
  await fireEvent.change(within(panel()).getByLabelText("Day"), {
    target: { value: date },
  });
};
const buttons = () =>
  within(panel())
    .getAllByRole("button")
    .map((button) => button.textContent.trim())
    .slice(2);
async function enter(value: string) {
  const field = screen.getByLabelText("Price (EUR)");
  await userEvent.clear(field);
  await userEvent.type(field, value);
  await click("Save");
  await waitFor(() => {
    expect(screen.queryByRole("dialog")).toBeNull();
  });
}
/** The answer to a confirmation. */
const confirm = async (name: string) => {
  await click(name, screen.getByRole("dialog"));
  await waitFor(() => {
    expect(screen.queryByRole("dialog")).toBeNull();
  });
};
const byHand = () =>
  screen
    .queryAllByRole("table", { name: "Prices entered by hand" })
    .flatMap((table) => within(table).getAllByRole("rowheader"))
    .map((row) => row.textContent);

beforeEach(() => {
  Object.assign(settings, { language: "en", period: "all", currency: "EUR" });
  // No price at weekends: January 1, 2024 is a Monday.
  const weekdays = Array.from({ length: DAYS + 1 }, (_, day) => day)
    .filter((day) => day % 7 < 5)
    .map((day) => automatic(text(FIRST + day)));
  prices = Object.fromEntries(weekdays.map((price) => [price.date, price]));
  deleted = [];
  links = { s1: { source: "yahoo", symbol: "WRLD.PA" } };
  source = () => [];
  calls = [];
  entities.assets = [ASSET];
  entities.links = links as typeof entities.links;
  update.available = true;
});

describe("prices on the chart", () => {
  it("folds its tools away, but not what is read nor what became of a price", async () => {
    prices["2024-02-08"] = { ...automatic("2024-02-08"), fetched: false };
    await open();
    const chart = await slider();
    expect(options().open).toBe(false);
    for (const tool of ["Zoom in", "Show as table", "Previous day"])
      expect(
        options().contains(screen.getByRole("button", { name: tool })),
      ).toBe(true);
    const outside = [
      chart,
      screen.getByRole("button", { name: "One month" }),
      document.querySelector(".readout"),
    ];
    for (const part of outside) expect(options().contains(part)).toBe(false);
    // The keyboard still reads and zooms.
    await fireEvent.keyDown(chart, { key: "Home" });
    expect(await spoken()).toBe("Jan 1, 2024, Price €100.00");
    await fireEvent.keyDown(chart, { key: "+" });
    screen.getByText(/^From Jan 1, 2024/, { selector: ".chart-box > p" });

    await click("Correct a price");
    expect(options().open).toBe(true);
    expect(document.activeElement?.textContent.trim()).toBe("Edit this price");
    await read("2024-02-08");
    await click("Back to the automatic price", panel());
    await confirm("Back to the automatic price");
    options().open = false;
    const outcome = await screen.findByText(/^The source has no price for/);
    expect(options().contains(outcome)).toBe(false);
  });

  it("corrects the exact day, even between two points", async () => {
    await open();
    await correct();
    screen.getByText("One value every 3 days");
    await userEvent.click(screen.getByRole("button", { name: "Zoom in" }));
    const range = () => screen.getByText(/^From /).textContent;
    const zoomed = range();
    await read("2024-03-05");
    expect(await spoken()).toBe("Mar 5, 2024, Price €164.00");
    await click("Previous day");
    await click("Next day");
    await click("Next day");
    expect(await spoken()).toBe("Mar 6, 2024, Price €165.00");
    expect(buttons()).toEqual(["Edit this price", "Delete"]);
    const edit = screen.getByRole("button", { name: "Edit this price" });
    await click("Edit this price");
    expect(screen.getByLabelText("Date")).toHaveProperty("disabled", true);
    expect(screen.getByLabelText("Price (EUR)")).toHaveProperty("value", "165");
    await enter("12.5");
    expect(calls).toEqual([
      [
        "set_price",
        { price: { asset: "s1", date: "2024-03-06", price: "12.5" } },
      ],
    ]);
    // The new value everywhere, on the same day and part of the period.
    expect(await spoken()).toBe("Mar 6, 2024, Price €12.50, Entered by hand");
    expect(range()).toBe(zoomed);
    expect(byHand()).toEqual(["Mar 6, 2024"]);
    expect((await slider()).querySelectorAll(".mark")).toHaveLength(1);
    expect(document.activeElement).toBe(edit);
    expect(buttons()).toContain("Back to the automatic price");
    expect(
      screen.getByText("Entered by hand", { selector: ".legend" }),
    ).toBeTruthy();
  });

  it("never edits another day without saying so", async () => {
    await open();
    await read("2024-02-10");
    expect(await spoken()).toBe(
      "Feb 10, 2024, Price €139.00, price of Feb 9, 2024",
    );
    within(panel()).getByText(
      /^No price on this day\.\s+The one of Feb 9, 2024 is used\.$/,
    );
    expect(buttons()).toEqual([
      "Add a price for this day",
      "Edit the price of Feb 9, 2024",
    ]);
    await click("Add a price for this day");
    expect(screen.getByLabelText("Date")).toHaveProperty("value", "2024-02-10");
    await enter("7");
    expect(prices["2024-02-10"]?.price).toBe("7");
    expect(prices["2024-02-09"]?.price).toBe("139");
    expect(await spoken()).toBe("Feb 10, 2024, Price €7.00, Entered by hand");

    await read("2024-02-11");
    await click("Edit the price of Feb 10, 2024");
    await enter("8");
    expect(prices["2024-02-10"]?.price).toBe("8");
    expect(prices["2024-02-11"]).toBeUndefined();
    expect(await spoken()).toBe(
      "Feb 11, 2024, Price €8.00, price of Feb 10, 2024",
    );
  });

  it("ignores a day out of the period, for example while its year is typed", async () => {
    await open();
    await read("2024-02-08");
    const field = within(panel()).getByLabelText("Day");
    await read("0002-02-08");
    expect(await spoken()).toContain("Feb 8, 2024");
    await fireEvent.blur(field);
    expect(field).toHaveProperty("value", "2024-02-08");
    await read("2024-01-01");
    const previous = screen.getByRole("button", { name: "Previous day" });
    expect(previous.ariaDisabled).toBe("true");
    await userEvent.click(previous);
    expect(await spoken()).toContain("Jan 1, 2024");
  });

  it("goes back to the automatic price at once", async () => {
    prices["2024-02-08"] = { ...automatic("2024-02-08"), price: "3" };
    prices["2024-02-08"].fetched = false;
    let answer: (failures: unknown[]) => void = () => undefined;
    source = () =>
      new Promise((resolve) => (answer = resolve)) as unknown as unknown[];
    await open();
    await read("2024-02-08");
    await click("Back to the automatic price", panel());
    expect(screen.getByRole("dialog").textContent).toMatch(
      /The price entered by hand, €3\.00, is deleted\. The price of Feb 8, 2024 is asked at once from Yahoo Finance/,
    );
    await confirm("Back to the automatic price");
    expect(calls).toEqual([
      ["restore_price", { asset: "s1", date: "2024-02-08" }],
    ]);
    await screen.findByText("Asking for the price of Feb 8, 2024…");
    expect(await spoken()).toContain("price of Feb 7, 2024");
    prices["2024-02-08"] = automatic("2024-02-08");
    answer([]);
    await screen.findByText(
      "The automatic price of Feb 8, 2024 is back: €138.00.",
    );
    expect(await spoken()).toBe("Feb 8, 2024, Price €138.00");
    expect(byHand()).toEqual([]);
  });

  it("says what happens without the source, and without a price of the day", async () => {
    deleted = ["2024-02-08"];
    delete prices["2024-02-08"];
    source = () => [{ asset: "s1", error: { code: "offline" } }];
    await open();
    // Deleted by hand: only the list and the day itself tell.
    await screen.findByText("Deleted by hand");
    expect(byHand()).toEqual(["Feb 8, 2024"]);
    expect(
      screen.queryByRole("button", { name: /^Delete: Feb 8, 2024/ }),
    ).toBeNull();
    await click("Back to the automatic price: Feb 8, 2024, Deleted by hand");
    expect(screen.getByRole("dialog").textContent).not.toContain("is deleted.");
    await confirm("Back to the automatic price");
    await screen.findByText(
      /^The price of Feb 8, 2024 has not arrived\. The source can’t be reached.* The next update asks for it again\./,
    );

    // A Saturday.
    source = () => [];
    await read("2024-02-10");
    await click("Add a price for this day");
    await enter("5");
    await click("Back to the automatic price", panel());
    await confirm("Back to the automatic price");
    await screen.findByText(/^The source has no price for Feb 10, 2024: /);
  });

  it("does not blame the source for what did not come from it", async () => {
    deleted = ["2024-02-10"];
    // The rates and another asset failed, but the source answered for this one.
    source = () => [
      { asset: null, error: { code: "throttled" } },
      { asset: "s2", error: { code: "offline" } },
    ];
    await open();
    await slider();
    await click("Back to the automatic price: Feb 10, 2024, Deleted by hand");
    await confirm("Back to the automatic price");
    await screen.findByText(/^The source has no price for Feb 10, 2024: /);

    // The price of the day came back, and the user deletes it.
    deleted = ["2024-02-08"];
    delete prices["2024-02-08"];
    source = () => {
      prices["2024-02-08"] = automatic("2024-02-08");
      return [];
    };
    await read("2024-02-10");
    await click("Add a price for this day");
    await enter("5");
    await click("Back to the automatic price: Feb 8, 2024, Deleted by hand");
    await confirm("Back to the automatic price");
    await screen.findByText(/^The automatic price of Feb 8, 2024 is back/);
    await read("2024-02-08");
    await click("Delete this price");
    await confirm("Delete");
    expect(screen.queryByText(/^The source has no price/)).toBeNull();
  });

  it("only offers it for an asset with a source", async () => {
    links = {};
    entities.links = {};
    deleted = ["2024-02-08"];
    delete prices["2024-02-08"];
    prices["2024-02-07"] = { ...automatic("2024-02-07"), fetched: false };
    await open();
    await read("2024-02-07");
    expect(byHand()).toEqual(["Feb 7, 2024"]);
    expect(
      screen.queryByRole("button", { name: /^Back to the automatic/ }),
    ).toBeNull();
  });

  it("deletes a price, and keeps the keyboard with the day", async () => {
    await open();
    await read("2024-02-08");
    await click("Delete this price");
    expect(screen.getByRole("dialog").textContent).toContain(
      "No automatic price will replace it",
    );
    await confirm("Delete");
    expect(await spoken()).toContain("price of Feb 7, 2024");
    within(panel()).getByText(/^The price of this day was deleted by hand/);
    expect(buttons()).toContain("Back to the automatic price");
    await waitFor(() => {
      expect(document.activeElement?.textContent.trim()).toBe(
        "Add a price for this day",
      );
    });
  });

  it("edits a day from the table, which shows the visible part", async () => {
    await open();
    await correct();
    await click("Show as table");
    // Each row has its own button.
    expect(
      screen.queryByRole("button", { name: "Correct a price" }),
    ).toBeNull();
    const table = screen.getByRole("table", { name: "Evolution: Price" });
    expect(within(table).getAllByRole("rowheader")).toHaveLength(31);
    // March 31 is a Sunday.
    await click("Add: Mar 31, 2024");
    expect(screen.getByLabelText("Date")).toHaveProperty("value", "2024-03-31");
    await enter("5");
    await click("Edit: Mar 31, 2024", table);
    await enter("6");
    expect(prices["2024-03-31"]?.price).toBe("6");
  });

  it("keeps the list of an asset without a source short", async () => {
    links = {};
    entities.links = {};
    prices = Object.fromEntries(
      Object.entries(prices).map(([date, price]) => [
        date,
        { ...price, fetched: false },
      ]),
    );
    await open();
    await slider();
    expect(byHand()).toHaveLength(10);
    // Too many marks would hide the line.
    expect((await slider()).querySelectorAll(".mark")).toHaveLength(0);
    screen.getByText(/^65 prices entered by hand here: zoom in/);
    await correct();
    for (let press = 0; press < 3; press += 1) await click("Zoom in");
    expect((await slider()).querySelectorAll(".mark").length).toBeGreaterThan(
      5,
    );
  });

  it("takes a first price", async () => {
    links = {};
    entities.links = {};
    prices = {};
    await open();
    await screen.findByText("No price yet.");
    expect(screen.queryByRole("slider")).toBeNull();
    await click("New price");
    await fireEvent.input(screen.getByLabelText("Date"), {
      target: { value: "2024-02-08" },
    });
    await enter("5");
    await slider();
    expect(byHand()).toHaveLength(1);
  });
});
