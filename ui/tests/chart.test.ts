import { mockIPC } from "@tauri-apps/api/mocks";
import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import Evolution from "../src/components/Evolution.svelte";
import PriceEvolution from "../src/components/PriceEvolution.svelte";
import {
  amountScale,
  dateTicks,
  dayNumber,
  extremes,
  nearest,
  path,
  runs,
  toDate,
} from "../src/lib/chart";
import { formatTick } from "../src/lib/format";
import { settings } from "../src/lib/settings.svelte";
import { entities } from "../src/lib/state.svelte";

const plain = (text: string) => text.replace(/[\u00a0\u202f]/g, " ");

/** Labels of the vertical axis for these values. */
function labels(
  values: number[],
  unit: "EUR" | "percent" = "EUR",
  language: "en" | "fr" = "en",
) {
  const { ticks, low, high, exponent } = amountScale(values, false);
  expect(low).toBeLessThanOrEqual(Math.min(...values));
  expect(high).toBeGreaterThanOrEqual(Math.max(...values));
  const largest = Math.max(Math.abs(low), Math.abs(high));
  const magnitude = Math.floor(Math.log10(largest) + 1e-9);
  return ticks.map(({ text }) =>
    plain(formatTick(text, unit, { exponent, magnitude }, language)),
  );
}

describe("amount axis", () => {
  it.each([
    [
      [0, 950],
      ["€0", "€500", "€1,000"],
    ],
    [
      [12_000, 31_000],
      ["€10K", "€15K", "€30K", "€35K"],
    ],
    // Close to each other: rounding to thousands would repeat a label.
    [
      [1_000_010, 1_000_030],
      ["€1,000,010", "€1,000,015", "€1,000,020"],
    ],
    [
      [-900, -120],
      ["-€1,000", "-€800", "-€600", "-€400", "-€200", "€0"],
    ],
    [
      [0.31, 1.2],
      ["€0.00", "€0.50", "€1.00", "€1.50"],
    ],
    [
      [1e-10, 3e-10],
      ["€1E-10", "€1.5E-10", "€2E-10"],
    ],
    [
      [1e26, 3e26],
      ["€1E26", "€1.5E26", "€2E26"],
    ],
    [
      [0, 9e26],
      ["€0", "€5E26"],
    ],
    // Close to each other, and too large or too small to write in full.
    [
      [5e17, 5.00004e17],
      ["€5E17", "€5.00001E17", "€5.00004E17"],
    ],
    [
      [3.1e-7, 3.107e-7],
      ["€3.1E-7", "€3.102E-7", "€3.108E-7"],
    ],
  ])("labels %j with round amounts", (values, expected) => {
    expect(labels(values)).toEqual(expect.arrayContaining(expected));
    expect(new Set(labels(values)).size).toBe(labels(values).length);
    expect(labels(values).length).toBeLessThanOrEqual(7);
  });

  it("uses the format of the language", () => {
    expect(labels([12_000, 31_000], "EUR", "fr")).toContain("20 k €");
    expect(labels([-3, 12], "percent", "fr")).toContain("-5 %");
  });

  it("gives a flat line some room, and one of zeros none below", () => {
    const { low, high } = amountScale([100, 100], false);
    expect([low < 100, high > 100]).toEqual([true, true]);
    expect(amountScale([0, 0], true).low).toBe(0);
    expect(amountScale([], false).ticks.length).toBeGreaterThan(1);
  });

  it("includes zero for a gain", () => {
    expect(amountScale([200, 300], true).low).toBe(0);
    expect(amountScale([-300, -200], true).high).toBeCloseTo(0);
  });
});

describe("time axis", () => {
  const WIDTHS = { day: 60, month: 80, year: 44 };
  const ticks = (first: string, last: string, width: number) => {
    const [from, to] = [dayNumber(first), dayNumber(last)];
    const { days, style } = dateTicks(from, to, width, WIDTHS);
    const dates = days.map((day) => toDate(day).toISOString().slice(0, 10));
    return { dates, style };
  };

  it.each([
    ["2024-03-01", "2024-03-31", 270, "day", "2024-03-04"],
    ["2024-01-15", "2025-01-15", 270, "month", "2024-07-01"],
    ["2024-01-15", "2025-01-15", 1000, "month", "2024-03-01"],
    ["2015-06-01", "2025-06-01", 270, "year", "2016-01-01"],
    ["0001-01-01", "9999-12-31", 270, "year", "2000-01-01"],
  ])("from %s to %s on %i pixels", (first, last, width, style, included) => {
    const result = ticks(first, last, width);
    expect(result.style).toBe(style);
    expect(result.dates).toContain(included);
    expect(result.dates.length).toBeGreaterThan(1);
    const room = width / WIDTHS[result.style] + 1;
    expect(result.dates.length).toBeLessThanOrEqual(room);
    expect(result.dates.every((day) => day >= first && day <= last)).toBe(true);
  });

  it("names a single day", () => {
    const day = "2024-03-05";
    expect(ticks(day, day, 270)).toEqual({ dates: [day], style: "day" });
  });
});

describe("lines", () => {
  it("stop at a gap and start again after it", () => {
    const parts = runs([null, [0, 1], [1, 2], null, [3, 4], null]);
    expect(parts).toEqual([
      [
        [0, 1],
        [1, 2],
      ],
      [[3, 4]],
    ]);
    expect(path(parts[0] ?? [], false)).toBe("M0.0 1.0L1.0 2.0");
    expect(path(parts[0] ?? [], true)).toBe("M0.0 1.0H1.0V2.0");
  });

  it("find the closest day and the extreme values", () => {
    expect([-5, 11, 16, 99].map((day) => nearest([0, 10, 20], day))).toEqual([
      0, 1, 2, 2,
    ]);
    expect(extremes(["2", "-10.5", "9"])).toEqual(["-10.5", "9"]);
    expect(extremes([])).toBeNull();
  });
});

const point = (date: string, value: string, netGain = "0") => ({
  date,
  value: {
    marketValue: value,
    investedCapital: "1000",
    soldShort: "0",
    netGain,
    returnPercent: netGain === "0" ? null : "12.345",
  },
});
const POINTS = [
  point("2024-01-01", "1000"),
  { date: "2024-01-02", value: null },
  point("2024-01-03", "1234.567890123456789012", "-5.5"),
  point("2024-01-04", "9007199254740993.129", "7"),
];
const SERIES = {
  step: 1,
  points: POINTS,
  uncertain: false,
  old: [],
  oldRates: [],
  oldOpening: [],
};

type Handler = (args: Record<string, unknown>) => unknown;

const answer = (command: string, handler: Handler) => {
  mockIPC((name, args) => {
    return name === command ? handler(args as Record<string, unknown>) : null;
  });
};

const slider = () => screen.findByRole("slider");
const spoken = async () =>
  plain((await slider()).getAttribute("aria-valuetext") ?? "");
const choose = (label: string, option: string) =>
  userEvent.selectOptions(screen.getByLabelText(label), option);

beforeEach(() => {
  Object.assign(settings, { language: "en", period: "all", currency: "EUR" });
  const account = { name: "Broker", currency: "EUR" as const };
  entities.accounts = ["a1", "a2"].map((id) => ({ ...account, id, name: id }));
});

describe("evolution", () => {
  const show = () =>
    render(Evolution, { scope: {}, currency: "EUR", version: {} });

  it("reads each day with the keyboard, from exact amounts", async () => {
    answer("evolution", () => SERIES);
    show();
    const last =
      "Jan 4, 2024, Market value €9,007,199,254,740,993.13, Invested capital €1,000.00";
    expect(await spoken()).toBe(last);
    (await slider()).focus();
    await userEvent.keyboard("{ArrowLeft}");
    expect(await spoken()).toBe(
      "Jan 3, 2024, Market value €1,234.57, Invested capital €1,000.00",
    );
    await userEvent.keyboard("{ArrowLeft}");
    expect(await spoken()).toBe(
      "Jan 2, 2024, Market value –, Invested capital –",
    );
    await userEvent.keyboard("{Home}{ArrowLeft}");
    expect(await spoken()).toContain("Jan 1, 2024");
    await userEvent.keyboard("{End}{ArrowRight}");
    expect(await spoken()).toBe(last);
    screen.getByText(/^No value on days/);
  });

  it("reads the day under the pointer until it leaves", async () => {
    answer("evolution", () => SERIES);
    show();
    await fireEvent.pointerMove(await slider(), { clientX: 0 });
    expect(await spoken()).toContain("Jan 1, 2024");
    const leave = new MouseEvent("pointerleave");
    Object.assign(leave, { pointerType: "mouse" });
    await fireEvent(await slider(), leave);
    expect(await spoken()).toContain("Jan 4, 2024");
  });

  it.each([
    ["2024-03-02", "2024-05-30", ["Mar 2", "May 30"]],
    ["2024-01-20", "2024-10-01", ["Jan 20", "Oct 1"]],
    ["2024-02-01", "2025-11-30", ["Feb 2024", "Nov 2025"]],
  ])(
    "dates both ends from %s to %s if a phone has room for one round date",
    async (first, last, expected) => {
      const width = vi
        .spyOn(HTMLElement.prototype, "clientWidth", "get")
        .mockReturnValue(230);
      answer("evolution", () => ({
        ...SERIES,
        points: [point(first, "1000"), point(last, "1200")],
      }));
      show();
      const texts = (await slider()).querySelectorAll("text");
      const labels = [...texts].map((text) => text.textContent.trim());
      expect(labels.slice(-2)).toEqual(expected);
      expect(labels.slice(0, -2).join()).toMatch(/^(€[\d,]+,?)+$/);
      width.mockRestore();
    },
  );

  it("shows one measure at a time, without asking again", async () => {
    let asked = 0;
    answer("evolution", () => {
      asked += 1;
      return SERIES;
    });
    show();
    await slider();
    await choose("Chart", "Net gain over the whole history");
    const gain = "Net gain over the whole history";
    expect(await spoken()).toBe(`Jan 4, 2024, ${gain} +€7.00`);
    await choose("Chart", "Return over the whole history");
    const percent = "Return over the whole history";
    expect(await spoken()).toBe(`Jan 4, 2024, ${percent} +12.35%`);
    expect(asked).toBe(1);
  });

  it("gives the same values as a table", async () => {
    answer("evolution", () => SERIES);
    show();
    await slider();
    await userEvent.click(
      screen.getByRole("button", { name: "Show as table" }),
    );
    expect(screen.queryByRole("slider")).toBeNull();
    const table = screen.getByRole("table", { name: "Evolution: Value" });
    const rows = within(table).getAllByRole("row").slice(1);
    expect(rows.map((row) => row.textContent.replace(/\s+/g, " ").trim()))
      .toMatchInlineSnapshot(`
      [
        "Jan 4, 2024€9,007,199,254,740,993.13€1,000.00",
        "Jan 3, 2024€1,234.57€1,000.00",
        "Jan 2, 2024––",
        "Jan 1, 2024€1,000.00€1,000.00",
      ]
    `);
  });

  it("never shows the answer to an earlier choice", async () => {
    const answers: Record<string, (value: unknown) => void> = {};
    answer("evolution", ({ account, period }) => {
      const { kind } = period as { kind: string };
      const key = `${typeof account === "string" ? account : "whole"} ${kind}`;
      return new Promise((resolve) => (answers[key] = resolve));
    });
    const { rerender } = show();
    await rerender({ scope: { account: "a2" } });
    const of = (value: string) => ({
      ...SERIES,
      points: [point("2024-01-04", value)],
    });
    answers["a2 all"]?.(of("222"));
    expect(await spoken()).toContain("€222.00");
    answers["whole all"]?.(of("111"));
    await Promise.resolve();
    expect(await spoken()).toContain("€222.00");

    settings.period = "year";
    await waitFor(async () => {
      expect((await slider()).closest(".waiting")).not.toBeNull();
    });
    answers["a2 year"]?.(of("333"));
    await waitFor(async () => {
      expect(await spoken()).toContain("€333.00");
    });
    expect((await slider()).closest(".waiting")).toBeNull();
  });

  it("names the assets whose price is old", async () => {
    const old = ["A", "B", "C", "D", "E"].map((id, index) => {
      const asset = { id, name: `Fund ${id}`, symbol: null };
      entities.assets.push({ ...asset, kind: "etf", currency: "EUR" });
      return { asset: id, date: `2023-11-1${String(index)}` };
    });
    answer("evolution", () => ({ ...SERIES, old }));
    const { unmount } = show();
    await screen.findByText(
      "Old prices: Fund A (Nov 10, 2023), Fund B (Nov 11, 2023), Fund C (Nov 12, 2023) and 2 more",
    );
    unmount();
    const scope = { account: "a1", asset: "B" };
    answer("evolution", () => ({ ...SERIES, old: old.slice(1, 2) }));
    render(Evolution, { scope, currency: "EUR", version: {} });
    await screen.findByText("Old price: Nov 11, 2023");
  });

  it("explains a chart without any value, and an error", async () => {
    const points = [{ date: "2024-01-01", value: null }];
    answer("evolution", () => ({
      step: 1,
      points,
      uncertain: true,
      old: [],
      oldRates: [],
      oldOpening: [],
    }));
    const { unmount } = show();
    await screen.findByText(/^No value can be shown/);
    screen.getByText(/^Uncertain result/);
    unmount();
    answer("evolution", () => {
      throw { code: "overflow" } as unknown as Error;
    });
    show();
    await screen.findByText(/too large/);
  });
});

describe("price evolution", () => {
  const ASSET = {
    id: "s1",
    name: "World",
    symbol: null,
    kind: "etf" as const,
    currency: "USD" as const,
  };

  it("shows purchases and sales with the price", async () => {
    const trade = (date: string, kind: string, unitPrice: string | null) => ({
      date,
      time: null,
      kind,
      quantity: "4",
      unitPrice,
      entered: null as object | null,
    });
    const entered = { price: "2", currency: "EUR" };
    answer("price_evolution", () => ({
      prices: {
        step: 3,
        points: [
          { date: "2024-01-01", value: "1.5" },
          { date: "2024-01-04", value: "2.25" },
        ],
        uncertain: false,
        old: [{ asset: "s1", date: "2023-11-12" }],
        oldRates: [],
        oldOpening: [],
      },
      trades: [
        trade("2024-01-01", "buy", "1.4"),
        trade("2024-01-02", "sell", "2"),
        trade("2024-01-04", "buy", "2.2"),
        { ...trade("2024-01-04", "buy", "2.3"), entered, time: "09:05" },
        { ...trade("2024-01-04", "buy", null), entered },
      ],
      adjusted: true,
    }));
    const prices = [
      { asset: "s1", date: "2024-01-01", price: "1.5", fetched: true },
      { asset: "s1", date: "2024-01-04", price: "2.25", fetched: true },
    ];
    const { container } = render(PriceEvolution, {
      asset: ASSET,
      prices,
      deleted: [],
      isLinked: false,
      hasHistory: true,
      onadd: vi.fn(),
      onedit: vi.fn(),
      ondelete: vi.fn(),
      onrestore: vi.fn(),
    });
    expect(await spoken()).toBe(
      "Jan 4, 2024, Price $2.25, Sale, Jan 2, 2024: 4 × $2.00, and 3 more",
    );
    expect(container.querySelectorAll(".plot .trade")).toHaveLength(4);
    screen.getByText("One value every 3 days");
    screen.getByText(/in units of today/);
    screen.getByText("Old price: Nov 12, 2023");
    await userEvent.click(
      screen.getByRole("button", { name: "Show as table" }),
    );
    const list = screen.getByRole("list", { name: "Purchases and sales" });
    const items = within(list).getAllByRole("listitem");
    expect(items.slice(0, 3).map((item) => item.textContent)).toEqual([
      "Purchase, Jan 4, 2024: 4 units, price entered: €2.00. Not on the chart, because the exchange rate of that day is missing.",
      "Purchase, Jan 4, 2024, 09:05: 4 × $2.30 (converted; entered: €2.00)",
      "Purchase, Jan 4, 2024: 4 × $2.20",
    ]);
    expect(items).toHaveLength(5);
  });
});
