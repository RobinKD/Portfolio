import { mockIPC } from "@tauri-apps/api/mocks";
import {
  cleanup,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import App from "../src/App.svelte";
import { type Group, returnStep } from "../src/lib/allocation";
import { settings } from "../src/lib/settings.svelte";
import { treemap } from "../src/lib/treemap";

const ACCOUNTS = [
  { id: "a1", name: "PEA", currency: "EUR" },
  { id: "a2", name: "Broker", currency: "USD" },
];
const ASSETS = Array.from({ length: 13 }, (_, index) => ({
  id: `s${String(index)}`,
  name: `Asset ${String(index)}`,
  symbol: null,
  kind: "etf",
  currency: "EUR",
}));

const group = (kind: Group["kind"], id: string | null, more = {}): Group => ({
  kind,
  id,
  value: "600",
  share: "60",
  returnPercent: "25",
  assets: [],
  accounts: ["a1"],
  ...more,
});
const few = (...all: Group[]) => ({ all, others: null });
const FOUND = {
  day: "2025-03-31",
  total: "1000",
  overall: "1000",
  asset: few(
    group("asset", "s0", { assets: ["s0"] }),
    group("asset", "s1", {
      value: "320",
      share: "32",
      returnPercent: "-20",
      assets: ["s1"],
      accounts: ["a1", "a2"],
    }),
    group("cash", null, { value: "80", share: "8", returnPercent: null }),
  ),
  kind: few(group("kind", "etf", { share: "100", assets: ["s0", "s1"] })),
  account: few(group("account", "a2"), group("items", null)),
  currency: few(group("currency", "USD")),
  shorts: [] as object[],
  debts: "0",
  negativeCash: "0",
  shortExchange: "0",
  leftOut: [] as object[],
  old: [] as object[],
  oldRates: [],
  oldItems: [],
  estimated: false,
  uncertain: false,
};

/** A holding of the overview, as far as its details need it. */
const heldUnits = (quantity: string | null, outcome: object) => ({
  end: "2025-03-31",
  holdings: [
    {
      account: "a1",
      asset: "s0",
      quantity,
      short: false,
      parts: null,
      outcome,
    },
  ],
});
const SALE = {
  sale: {
    id: "t3",
    account: "a1",
    asset: "s0",
    kind: "sell",
    date: "2025-01-02",
    time: null,
    quantity: "8",
    unitPrice: "10",
    priceCurrency: "EUR",
    fee: "0",
    feeCurrency: "EUR",
    note: null,
  },
  held: "2",
};

let results: object | null;
let found: typeof FOUND & { tag?: Group[] };
let tags: object[];
let calls: [string, unknown][];
const user = userEvent.setup();

async function open(assets: object[] = ASSETS) {
  mockIPC((command, args) => {
    calls.push([command, args]);
    switch (command) {
      case "app_info":
        return { name: "Test build", demo: true };
      case "accounts":
        return ACCOUNTS;
      case "assets":
        return assets;
      case "tags":
        return tags;
      case "allocation":
        return found;
      case "overview":
        return results ?? new Promise(() => undefined);
      case "risks":
      case "evolution":
      case "ranking":
      case "streaks":
        return new Promise(() => undefined);
      case "blockers":
        // Corrected by any new quantity.
        return {
          own: null,
          sales: (args as { quantities: object[] }).quantities.length
            ? []
            : [SALE],
        };
      default:
        return [];
    }
  });
  render(App);
  const nav = await screen.findByRole("navigation");
  await user.click(
    within(nav).getByRole("button", { name: /^(Analysis|Analyse)$/ }),
  );
  await screen.findByRole("heading", { level: 2, name: /^(Alloc|Répart)/ });
}
const text = (element: Element | null | undefined) =>
  element?.textContent.replace(/\s+/g, " ").trim() ?? "";
const lines = async () => {
  await waitFor(() => {
    expect(document.querySelector(".shares")).not.toBeNull();
  });
  return [...document.querySelectorAll(".shares > li")].map(text);
};
const choose = (label: string, option: string) =>
  user.selectOptions(screen.getByRole("combobox", { name: label }), option);
const asked = () =>
  calls.filter(([name]) => name === "allocation").map(([, args]) => args);

beforeEach(() => {
  localStorage.clear();
  Object.assign(settings, {
    language: "en",
    currency: "EUR",
    account: "",
    period: "all",
    automatic: "off",
  });
  found = structuredClone(FOUND);
  calls = [];
  tags = [];
  results = null;
});

describe("the list", () => {
  it("shows the holdings by asset, then what is asked for", async () => {
    await open();
    expect(await lines()).toEqual([
      "Asset 0 60.00% €600.00",
      "Asset 1 32.00% €320.00",
      "Cash 8.00% €80.00",
    ]);
    expect(asked()).toEqual([{ base: "holdings", currency: "EUR" }]);
    const bars = document.querySelectorAll(".share > rect");
    expect(bars[1]?.getAttribute("width")).toBe("32.000%");

    await choose("Group by", "Type");
    expect(await lines()).toEqual(["ETF Asset 0, Asset 1 100.00% €600.00"]);
    await choose("Group by", "Currency");
    expect(await lines()).toEqual(["US dollar 60.00% €600.00"]);
    expect(screen.getByText(/The currency is that of the price/)).toBeTruthy();
    expect(asked()).toHaveLength(1);
    await choose("Of what", "Net worth");
    expect(asked()[1]).toEqual({ base: "net_worth", currency: "EUR" });
  });

  it("follows the chosen account, without the group of the accounts", async () => {
    settings.account = "a1";
    await open();
    await lines();
    expect(asked()).toEqual([
      { account: "a1", base: "holdings", currency: "EUR" },
    ]);
    expect(screen.getByText("Allocation: PEA")).toBeTruthy();
    expect(screen.queryByRole("option", { name: "Account" })).toBeNull();
  });

  it("puts the smallest together until all are asked for", async () => {
    const all = ASSETS.map(({ id }) => group("asset", id, { assets: [id] }));
    const others = group("others", null, { value: "42", share: "4.2" });
    found.asset = { all, others } as never;
    await open();
    const shown = await lines();
    expect(shown).toHaveLength(11);
    expect(shown[10]).toBe("Others (3) 4.20% €42.00");
    await user.click(screen.getByRole("button", { name: "Show all 13" }));
    expect(await lines()).toHaveLength(13);
    await user.click(screen.getByRole("button", { name: "Show fewer" }));
    expect(await lines()).toHaveLength(11);
  });

  it("opens a holding, after a choice between its accounts", async () => {
    await open();
    await lines();
    await user.click(screen.getByRole("button", { name: /^Asset 0/ }));
    expect(screen.getByRole("dialog", { name: "Asset 0, PEA" })).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Close" }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    await user.click(screen.getByRole("button", { name: /^Asset 1/ }));
    await user.click(
      within(screen.getByRole("dialog")).getByRole("button", {
        name: "Broker",
      }),
    );
    expect(
      screen.getByRole("dialog", { name: "Asset 1, Broker" }),
    ).toBeTruthy();
    expect(screen.queryByRole("button", { name: /^Cash/ })).toBeNull();
  });

  it("opens the transactions of an account", async () => {
    await open();
    await choose("Group by", "Account");
    expect(screen.getByText(/the account shown everywhere/)).toBeTruthy();
    await user.click(screen.getByRole("button", { name: /^Broker 60/ }));
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(
      "Transactions",
    );
    expect(settings.account).toBe("a2");
  });
});

describe("a holding opened from here", () => {
  const press = (name: string) =>
    user.click(
      within(screen.getAllByRole("dialog").at(-1) as HTMLElement).getByRole(
        "button",
        { name },
      ),
    );
  const sent = (command: string) =>
    calls.find(([name]) => name === command)?.[1];

  it("is sold completely, and the allocation is asked for again", async () => {
    await open();
    await lines();
    // Only the quantity is needed here: the figures have their own tests.
    results = heldUnits("12.5", { error: { code: "overflow" } });
    await user.click(screen.getByRole("button", { name: /^Asset 0/ }));
    await press("Sell all");
    const form = screen.getByRole("dialog", { name: /transaction/i });
    await user.type(within(form).getByLabelText(/^Unit price/), "10");
    await press("Save");
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(sent("save_transaction")).toMatchObject({
      isNew: true,
      transaction: {
        account: "a1",
        asset: "s0",
        kind: "sell",
        date: "2025-03-31",
        quantity: "12.5",
      },
    });
    expect(asked()).toHaveLength(2);
  });

  it("has its sales corrected, and the allocation is asked for again", async () => {
    await open();
    await lines();
    results = heldUnits(null, {
      error: {
        code: "oversell",
        account: "a1",
        asset: "s0",
        date: "2025-01-02",
      },
    });
    await user.click(screen.getByRole("button", { name: /^Asset 0/ }));
    await press("Correct the sales");
    await waitFor(() => {
      expect(screen.getAllByRole("dialog")).toHaveLength(2);
    });
    // A press just after the proposal would be a double click.
    await new Promise((resolve) => setTimeout(resolve, 750));
    await press("Save everything");
    await waitFor(() => {
      expect(screen.getAllByRole("dialog")).toHaveLength(1);
    });
    expect(sent("save_with_sales")).toMatchObject({
      change: { kind: "correct", account: "a1", asset: "s0" },
      quantities: [{ id: "t3", quantity: "2" }],
    });
    expect(asked()).toHaveLength(2);
  });
});

describe("what has no share", () => {
  it("is told down to the total of the overview", async () => {
    found.shorts = [
      { account: "a2", asset: "s2", gain: "-28", buyBackCost: "128" },
    ];
    Object.assign(found, { debts: "-700", overall: "272" });
    await open();
    await lines();
    await choose("Of what", "Net worth");
    await waitFor(() => {
      expect(
        [...document.querySelectorAll(".summary > div")].map(text),
      ).toEqual([
        "Total shared out €1,000.00",
        "Asset 2, sold short (Broker) Gain or loss. Cost to buy back: €128.00 -€28.00",
        "Debts -€700.00",
        "Net worth €272.00",
      ]);
    });
  });

  it("is named when its value is unknown, with a way to enter it", async () => {
    const missing = [{ kind: "price", asset: "s3", date: "2025-03-31" }];
    found.leftOut = [
      {
        account: "a1",
        asset: "s3",
        item: null,
        error: { code: "missing_data", missing },
      },
      { account: "a2", asset: null, item: null, error: { code: "overflow" } },
    ];
    found.old = [{ asset: "s1", date: "2025-01-02" }];
    found.uncertain = true;
    await open();
    await lines();
    expect(
      screen.getByText(/^Left out.*: Asset 3, Cash \(Broker\)\..*incomplete/),
    ).toBeTruthy();
    expect(
      screen.getByRole("button", { name: /^Enter: Price of Asset 3/ }),
    ).toBeTruthy();
    expect(document.querySelectorAll("main .error")).toHaveLength(1);
    expect(screen.getByText("Old prices: Asset 1 (Jan 2, 2025)")).toBeTruthy();
    expect(screen.getByText(/a split waits/)).toBeTruthy();
  });

  it("leaves an empty portfolio without a map", async () => {
    found = { ...found, asset: few(), total: "0", overall: "0" };
    settings.language = "fr";
    await open();
    expect(await screen.findByText(/^Rien à répartir/)).toBeTruthy();
    expect(screen.queryByRole("slider")).toBeNull();
  });
});

describe("the map", () => {
  it("writes the sign of each return and is read with the keyboard", async () => {
    await open();
    const map = await screen.findByRole("slider", {
      name: "Map of the shares",
    });
    const tiles = [...map.querySelectorAll("svg > svg")];
    expect(tiles.map(text)).toEqual([
      "Asset 0+25.00%",
      "Asset 1-20.00%",
      "Cash",
    ]);
    expect(
      tiles.map((tile) => tile.querySelector("rect")?.classList[1]),
    ).toEqual(["gain-2", "loss-2", "flat"]);
    const read = () => map.getAttribute("aria-valuetext");
    expect(read()).toBe("Asset 0: 60.00%, €600.00, +25.00% since the purchase");
    map.focus();
    await user.keyboard("{ArrowRight}");
    expect(read()).toBe("Asset 1: 32.00%, €320.00, -20.00% since the purchase");
    await user.keyboard("{End}{ArrowDown}");
    expect(read()).toBe("Cash: 8.00%, €80.00, no known return");
  });

  it("keeps the figures apart from a name written the other way", async () => {
    found.asset = few(group("asset", "s9", { assets: ["s9"] }));
    await open(ASSETS.map((asset) => ({ ...asset, name: "\u202eFund" })));
    await screen.findByRole("slider");
    const read = document.querySelector(".map-read");
    expect(read?.querySelector("bdi")?.textContent).toBe("\u202eFund");
    expect(text(read)).toBe(
      "\u202eFund: 60.00%, €600.00, +25.00% since the purchase",
    );
  });

  it.each(["", "a"])(
    "cuts a name between two characters, %#",
    async (first) => {
      const name = first + "😀".repeat(500);
      await open(ASSETS.map((asset) => ({ ...asset, name })));
      const map = await screen.findByRole("slider");
      expect(text(map.querySelector("text"))).toMatch(/^a?(😀)+…$/u);
    },
  );

  it("is read by pointing at a rectangle", async () => {
    await open();
    const map = await screen.findByRole("slider");
    map.getBoundingClientRect = () => new DOMRect(100, 50, 700, 320);
    map.dispatchEvent(
      new MouseEvent("pointermove", {
        bubbles: true,
        clientX: 790,
        clientY: 360,
      }),
    );
    await waitFor(() => {
      expect(map.getAttribute("aria-valuetext")).toMatch(/^Cash/);
    });
  });
});

it.each([
  ["-10", "loss-2"],
  ["-9.99", "loss-1"],
  ["-0.004", "flat"],
  [null, "flat"],
  ["0.01", "gain-1"],
  ["250", "gain-2"],
])("colours a return of %s", (percent, step) => {
  expect(returnStep(percent)).toBe(step);
});

describe("the geometry", () => {
  const series = (count: number, power: number) =>
    Array.from({ length: count }, (_, index) => 1000 / (index + 1) ** power);
  it.each([
    [[5], 700, 320],
    [[6, 6, 4, 3, 2, 2, 1], 600, 400],
    [[224000, 5816, 2296, 1678, 1017], 328, 320],
    [series(200, 0), 328, 320],
    [series(200, 1.5), 1100, 320],
    [series(11, 6), 90, 320],
  ])("fills the surface in proportion, %#", (values, width, height) => {
    const rects = treemap(values, width, height);
    const sum = values.reduce((a, b) => a + b, 0);
    values.forEach((value, index) => {
      const { x, y, ...size } = rects[index] ?? new DOMRect();
      const expected = (value / sum) * width * height;
      const area = size.width * size.height;
      expect(Math.abs(area - expected)).toBeLessThan(expected / 100);
      expect(Math.min(x, y)).toBeGreaterThanOrEqual(0);
      expect(x + size.width).toBeLessThan(width + 1e-6);
      expect(y + size.height).toBeLessThan(height + 1e-6);
      for (const other of rects.slice(index + 1)) {
        const wide =
          Math.min(x + size.width, other.x + other.width) -
          Math.max(x, other.x);
        const high =
          Math.min(y + size.height, other.y + other.height) -
          Math.max(y, other.y);
        expect(Math.min(wide, high)).toBeLessThan(1e-6);
      }
    });
  });

  it("stays inside, with values too small to see beside large ones", () => {
    // The same sets each time, over 50 orders of size.
    let seed = 1;
    const random = () => (seed = (seed * 48271) % 2147483647) / 2147483647;
    for (let set = 0; set < 300; set += 1) {
      const values = Array.from(
        { length: 1 + Math.floor(random() * 100) },
        () => 10 ** (random() * 50 - 25),
      ).sort((a, b) => b - a);
      for (const { x, y, width, height } of treemap(values, 1100, 320)) {
        expect(x + width).toBeLessThan(1100 + 1e-6);
        expect(y + height).toBeLessThan(320 + 1e-6);
      }
    }
  });

  it("makes rectangles close to squares, whatever their order of size", () => {
    const rects = treemap([6, 6, 4, 3, 2, 2, 1], 600, 400);
    const longest = rects.map(({ width, height }) =>
      Math.max(width / height, height / width),
    );
    expect(Math.max(...longest)).toBeLessThan(3);
  });

  it("gives nothing impossible to a value too small to see", () => {
    for (const rect of treemap([1e25, 1, 1e-28], 300, 300))
      expect(Object.values(rect).every(Number.isFinite)).toBe(true);
  });
});

it("groups by tag without a map, since an asset can count several times", async () => {
  await open();
  const by = () => screen.getByRole("combobox", { name: "Group by" });
  expect(within(by()).queryByRole("option", { name: "Tag" })).toBeNull();
  cleanup();
  tags = Array.from({ length: 12 }, (_, index) => ({
    ...{ id: `g${String(index)}`, name: `Tag ${String(index)}` },
    ...{ assets: 1, transactions: 0, incomes: 0 },
  }));
  found.tag = [
    ...tags.map((_, index) =>
      group("tag", `g${String(index)}`, { share: "90", assets: ["s0"] }),
    ),
    group("untagged", null, { share: "10", value: "100", assets: ["s1"] }),
  ];
  await open();
  await lines();
  expect(screen.getByRole("heading", { name: "Map" })).toBeTruthy();
  await choose("Group by", "Tag");
  expect(await lines()).toHaveLength(10);
  expect((await lines())[0]).toMatch(/Tag 0.*90\.00%/);
  await user.click(screen.getByRole("button", { name: "Show all 13" }));
  expect((await lines()).at(-1)).toMatch(/^Without a tag.*10\.00%/);
  expect(screen.queryByRole("heading", { name: "Map" })).toBeNull();
  expect(screen.getByText(/can add up to more than 100%/)).toBeTruthy();
});
