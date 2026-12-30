import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";

import App from "../src/App.svelte";
import type {
  Alert,
  AlertRead,
  AlertRule,
  AlertStatus,
  Asset,
} from "../src/lib/api";
import { changeFields, changeTitle } from "../src/lib/merge";
import { settings } from "../src/lib/settings.svelte";
import { startUpdate } from "../src/lib/update.svelte";
import { openSettings } from "./asset";

const WORLD: Asset = {
  id: "s1",
  name: "World",
  symbol: null,
  kind: "etf",
  currency: "USD",
};
const PRICE: Alert = {
  id: "w1",
  kind: "price",
  side: "above",
  asset: "s1",
  threshold: "120.505",
  currency: "USD",
  paused: false,
  note: "Sell",
};
const reading = (value: string, reached: boolean): AlertRead => ({
  reading: { value, reached },
});
const status = (
  alert: Partial<Alert>,
  other: Partial<AlertStatus> = {},
): AlertStatus => ({
  alert: { ...PRICE, ...alert },
  adjusted: null,
  now: reading("110", false),
  reachedOn: null,
  unseen: null,
  ...other,
});

let calls: [string, unknown][];
let list: AlertStatus[];
let read: (rule: AlertRule) => AlertRead;
/** A command that fails. */
let failing: string;
/** Holds an update back. */
let step: Promise<unknown>;

async function open(section = "Alerts", assets = [WORLD]) {
  const answers: Record<string, (args: never) => unknown> = {
    app_info: () => ({ name: "Test build", demo: false }),
    assets: () => assets,
    links: () => ({}),
    alerts: () => list,
    read_alert: ({ rule }: { rule: AlertRule }) => read(rule),
    update_steps: () => [{ kind: "rates" }],
    run_update_step: () => step,
    overview: () => new Promise(() => undefined),
  };
  mockIPC((command, args) => {
    if (command === failing) throw new Error("no answer");
    if (/^((save|delete|dismiss|set)_|alerts)/.test(command))
      calls.push([command, args]);
    if (/^(save|delete|dismiss|set)_/.test(command)) return null;
    return command in answers ? answers[command]?.(args as never) : [];
  });
  render(App);
  await click(section);
}
const click = async (name: string) => {
  await userEvent.click(await screen.findByRole("button", { name }));
};
const choose = async (label: string, option: string) => {
  await userEvent.selectOptions(screen.getByLabelText(label), option);
};
const changes = () => calls.filter(([command]) => command !== "alerts");
const checks = () =>
  calls.filter(([command]) => command === "alerts").map(([, args]) => args);

beforeEach(() => {
  calls = [];
  list = [];
  read = () => reading("110", false);
  failing = "";
  step = Promise.resolve([]);
  settings.language = "en";
  settings.automatic = "off";
  settings.currency = "EUR";
});

it("creates an alert of each kind and says first that it is already true", async () => {
  await open();
  expect(screen.getByText("No alert yet.")).toBeTruthy();
  read = ({ kind, threshold }) =>
    kind === "price"
      ? reading("110", Number(threshold) <= 110)
      : kind === "value"
        ? { unchecked: { reason: "no_price", asset: "s1", date: null } }
        : reading("-2.5", false);
  await click("New alert");
  await screen.findByText("Now: $110.00");
  await userEvent.type(screen.getByLabelText("Price (USD)"), "100.50");
  await screen.findByText(/^Now: \$110\.00\. The condition is already true/);
  await userEvent.type(screen.getByLabelText("Note (optional)"), "Sell");
  failing = "save_alert";
  await click("Save");
  await screen.findByRole("alert");
  failing = "";
  await click("Save");
  await create("day_change", "below", "Percentage (%)", "5", "Now: -2.50%");
  await create("gain", "above", "Percentage (%)", "10", "Now: -2.50%");
  await click("New alert");
  await choose("Type", "value");
  await userEvent.type(screen.getByLabelText("Value"), "5000");
  await choose("Currency: Value", "USD");
  await screen.findByText("Cannot be checked: World has no price");
  await click("Save");

  const id: unknown = expect.stringMatching(/^[0-9a-f-]{36}$/);
  const common = { id, asset: "s1", paused: false, note: "" };
  const day = { kind: "day_change", side: "below", threshold: "5" };
  const gain = { kind: "gain", side: "above", threshold: "10" };
  const value = { kind: "value", side: "above", threshold: "5000" };
  const price = { ...PRICE, id, threshold: "100.50" };
  expect(changes()).toEqual(
    [
      price,
      { ...common, ...day, currency: null },
      { ...common, ...gain, currency: null },
      { ...common, ...value, asset: null, currency: "USD" },
    ].map((alert) => ["save_alert", { alert, isNew: true }]),
  );
});

async function create(
  kind: string,
  side: string,
  field: string,
  text: string,
  now: string,
) {
  await click("New alert");
  await choose("Type", kind);
  await choose("Condition", side);
  await userEvent.type(screen.getByLabelText(field), text);
  await screen.findByText(now);
  await click("Save");
}

it("asks for the price again once the currency of the asset has changed", async () => {
  list = [status({ currency: "EUR", threshold: "100" })];
  await open();
  await click("Edit: World: price at or above €100.00");
  expect(screen.getByLabelText("Price (USD)")).toHaveProperty("value", "");
});

it("only offers the portfolio without an asset", async () => {
  await open("Alerts", []);
  await click("New alert");
  const kinds = within(screen.getByLabelText("Type")).getAllByRole("option");
  expect(kinds.map(({ textContent }) => textContent)).toEqual([
    "Value of the portfolio",
  ]);
  expect(screen.queryByLabelText("Asset")).toBeNull();
});

it("lists each alert with its value and its state", async () => {
  const unchecked = { reason: "old_price", asset: "s1", date: "2024-05-01" };
  list = [
    status(
      { id: "w2", kind: "value", asset: null, side: "below" },
      { now: reading("90.123", true), reachedOn: "2024-06-28" },
    ),
    status({}),
    status(
      { id: "w3", side: "below", threshold: "250", note: null },
      { adjusted: "83.3333", now: { unchecked } as AlertRead },
    ),
    status({ id: "w4", kind: "gain", threshold: "9.5", paused: true }),
    status({ id: "w5", kind: "day_change", side: "below", threshold: "5" }),
  ];
  await open();
  const [, ...rows] = screen.getAllByRole("row");
  const shown = rows.map((row) =>
    [...row.querySelectorAll("th, td[data-label]")].map((cell) =>
      cell.textContent.replaceAll(/\s+/g, " ").trim(),
    ),
  );
  expect(shown).toEqual([
    [
      "Portfolio worth $120.505 or less Sell",
      "$90.123",
      "Reached since Jun 28, 2024",
    ],
    [
      "World: down 5% or more in a day Sell",
      "+110.00%",
      "Not reached: you will be told",
    ],
    ["World: gain of 9.5% or more since purchase Sell", "+110.00%", "Paused"],
    [
      "World: price at or above $120.505 Sell",
      "$110.00",
      "Not reached: you will be told",
    ],
    [
      "World: price at or below $83.3333 Adjusted for splits, entered as $250.00",
      "–",
      "Cannot be checked: the latest price of World, of May 1, 2024, is more than a week old",
    ],
  ]);

  settings.language = "fr";
  await screen.findByText(/^World : baisse du jour de 5\s% ou plus$/);
});

it("never shows a value on the other side of the threshold", async () => {
  const value = { kind: "value", asset: null, threshold: "2500" } as const;
  const gain = { kind: "gain", currency: null, threshold: "10" } as const;
  list = [
    status({ id: "a", ...value }, { now: reading("2499.996", false) }),
    status(
      { id: "b", ...value, side: "below" },
      { now: reading("2500.004", false) },
    ),
    status({ id: "c", ...gain }, { now: reading("9.996", false) }),
    status(
      { id: "d", ...gain, side: "below" },
      { now: reading("-9.996", false) },
    ),
    status(
      { id: "e", ...gain, side: "below", threshold: "9.995" },
      { now: reading("-9.996", true), reachedOn: "2024-06-28" },
    ),
  ];
  await open();
  const cells = screen.getAllByRole("row").slice(1);
  const shown = cells.map((row) =>
    row.querySelector("td[data-label=Now]")?.textContent.trim(),
  );
  expect(shown.toSorted()).toEqual(
    ["$2,499.99", "$2,500.01", "+9.99%", "-9.99%", "-9.996%"].toSorted(),
  );
});

it("pauses, edits and deletes the alert it names", async () => {
  list = [status({}, { adjusted: "40.1667" })];
  const rule = "World: price at or above $40.1667";
  await open();
  await click(`Pause: ${rule}`);
  // The core knows the adjusted price again, and keeps the entered one.
  const alert = { ...PRICE, threshold: "40.1667" };
  expect(changes()).toEqual([
    ["save_alert", { alert: { ...alert, paused: true }, isNew: false }],
  ]);
  await click(`Edit: ${rule}`);
  expect(screen.getByLabelText("Price (USD)")).toHaveProperty(
    "value",
    "40.1667",
  );
  await choose("Condition", "below");
  await click("Save");
  expect(changes()[1]).toEqual([
    "save_alert",
    { alert: { ...alert, side: "below" }, isNew: false },
  ]);
  await click(`Delete: ${rule}`);
  const dialog = screen.getByRole("dialog");
  expect(within(dialog).getByText(rule)).toBeTruthy();
  list = [];
  await userEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
  expect(changes()[2]).toEqual(["delete_alert", { id: "w1" }]);
  await screen.findByText("No alert yet.");
});

it("shows at the top of the overview what fired until it is seen", async () => {
  const unseen = { on: "2024-06-28", value: "121.5" };
  list = Array.from({ length: 7 }, (_, index) =>
    status(
      { id: `w${String(index)}`, threshold: String(index + 1) },
      { unseen },
    ),
  );
  await open("Home");
  const box = screen.getByRole("region", { name: "Alerts reached" });
  const told = within(box).getAllByRole("alert");
  expect(told).toHaveLength(5);
  expect(told[0]?.textContent.replaceAll(/\s+/g, " ").trim()).toBe(
    "World: price at or above $1.00 Reached on Jun 28, 2024: $121.50. Sell",
  );
  expect(within(box).getByText("And 2 more.")).toBeTruthy();
  list = list.slice(6);
  await click("Seen: World: price at or above $1.00");
  expect(changes()).toEqual([
    ["dismiss_alert", { id: "w0", firedOn: "2024-06-28" }],
  ]);
  await waitFor(() => {
    expect(within(box).getAllByRole("alert")).toHaveLength(1);
  });
  expect(document.activeElement).toBe(box);
  list = [];
  await click("Seen: World: price at or above $7.00");
  await waitFor(() => {
    expect(screen.queryByRole("region", { name: "Alerts reached" })).toBeNull();
  });
});

it("creates an alert from the page of an asset", async () => {
  const other = { ...WORLD, id: "s2", name: "Other", currency: "EUR" as const };
  await open("Assets", [WORLD, other]);
  await openSettings("Prices and splits: Other");
  await click("Create an alert");
  expect(screen.getByLabelText("Asset")).toHaveProperty("value", "s2");
  await userEvent.type(screen.getByLabelText("Price (EUR)"), "5");
  await click("Save");
  expect(changes()).toEqual([
    [
      "save_alert",
      {
        alert: expect.objectContaining({
          asset: "s2",
          currency: "EUR",
        }) as unknown,
        isNew: true,
      },
    ],
  ]);
  await screen.findByText(/^The alert is added/);

  // A price entered here is checked at once.
  calls = [];
  await click("New price");
  await userEvent.type(screen.getByLabelText("Price (EUR)"), "6");
  await click("Save");
  await waitFor(() => {
    expect(checks()).toEqual([{ check: true }]);
  });
});

it("checks when the application opens and once an update is complete", async () => {
  await open();
  expect(checks()).toEqual([{ check: true }]);
  calls = [];
  let finish: (failures: unknown[]) => void = () => undefined;
  step = new Promise((resolve) => (finish = resolve));
  const updated = startUpdate();
  // Only some of the prices are new: what is saved meanwhile is shown, but nothing fires.
  await click("New alert");
  await userEvent.type(screen.getByLabelText("Price (USD)"), "5");
  await click("Save");
  expect(checks()).toEqual([{ check: false }]);
  finish([]);
  await updated;
  expect(checks()).toEqual([{ check: false }, { check: true }]);

  // Also if the update fails.
  calls = [];
  failing = "update_steps";
  await startUpdate();
  expect(checks()).toEqual([{ check: true }]);
});

it("shows why the alerts could not be checked", async () => {
  failing = "alerts";
  await open();
  expect(screen.getByRole("alert")).toBeTruthy();
  expect(screen.queryByText("No alert yet.")).toBeNull();
  failing = "";
  await click("Try again");
  await screen.findByText("No alert yet.");
});

it("tells what a merge changes in an alert", () => {
  const change = {
    kind: "alert" as const,
    effect: "replaced" as const,
    old: PRICE,
    new: { ...PRICE, threshold: "130", paused: true },
    names: ["World"],
    currency: null,
  };
  expect(changeTitle(change)).toBe("Alert: World, Price of an asset");
  expect(changeFields(change)).toEqual([
    {
      label: "Condition",
      old: "World: price at or above $120.505",
      new: "World: price at or above $130.00",
    },
    { label: "State", old: "Active", new: "Paused" },
  ]);
});
