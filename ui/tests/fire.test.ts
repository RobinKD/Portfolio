import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";

import App from "../src/App.svelte";
import type { FireEntries } from "../src/lib/api";
import { fire, readFire } from "../src/lib/fire.svelte";
import { settings } from "../src/lib/settings.svelte";
import { update } from "../src/lib/update.svelte";

const START = {
  withoutGoods: "49999.6",
  withGoods: "249999.6",
  goods: "200000",
  debts: "-300",
  estimated: false,
  uncertain: false,
  old: [],
  oldRates: [],
  oldItems: [],
};
const point = (date: string, amounts: (string | null)[]) => {
  const [lower = null, entered = null, higher = null] = amounts;
  return { date, lower, entered, higher };
};
const RESULT = {
  monthly: "166.6666",
  target: "600000",
  outlook: {
    lower: { annualReturn: "3", months: 440, date: "2061-11-30" },
    entered: { annualReturn: "5", months: 324, date: "2052-03-31" },
    higher: { annualReturn: "7", months: 262, date: "2047-01-31" },
    points: [
      point("2025-03-31", ["50000", "50000", "50000"]),
      point("2047-01-31", ["330000", "430000", "600900"]),
      point("2052-03-31", ["410000", "600100", null]),
      point("2061-11-30", ["600500", null, null]),
    ],
  },
};

/** The entries of each simulation asked for. */
let asked: FireEntries[];
let answers: Record<string, unknown>;
/** The errors of commands that fail. */
let failures: Record<string, object>;

beforeEach(() => {
  asked = [];
  failures = {};
  localStorage.clear();
  settings.language = "en";
  settings.currency = "EUR";
  settings.account = "";
  const some = { start: "", saving: "1000", expenses: "24000" };
  fire.amounts = { EUR: { ...some }, USD: { ...some } };
  fire.rates = { withdrawalRate: "4", annualReturn: "5", inflation: "2" };
  fire.goods = true;
  answers = {
    app_info: { name: "Test build", demo: false },
    fire_start: START,
  };
});

const command = (name: string, args: unknown): unknown => {
  const failure = failures[name];
  if (failure) throw Object.assign(new Error(), failure);
  if (name === "simulate_fire") {
    const { entries } = args as { entries: FireEntries };
    asked.push(entries);
    const { start, saving, expenses } = entries;
    return (
      answers["simulate_fire"] ?? {
        monthly: start && RESULT.monthly,
        target: expenses && RESULT.target,
        outlook: start && saving && expenses ? RESULT.outlook : null,
      }
    );
  }
  // Shown elsewhere: they have tests of their own.
  if (name === "overview" || name === "allocation" || name === "ranking")
    return new Promise(() => undefined);
  return answers[name] ?? [];
};

async function open() {
  mockIPC(command);
  render(App);
  await userEvent.click(
    await screen.findByRole("button", { name: "Analysis" }),
  );
  await screen.findByText("Estimate");
}
const field = (name: RegExp) => screen.getByRole("textbox", { name });
async function type(name: RegExp, text: string) {
  await userEvent.clear(field(name));
  await userEvent.type(field(name), text);
}
const figure = (name: string) =>
  screen.getByText(name, { selector: "dt" }).nextElementSibling?.textContent;

it("shows an example in the demo, with what the results do not say", async () => {
  answers["app_info"] = { name: "Test build", demo: true };
  const none = { start: "", saving: "", expenses: "" };
  fire.amounts = { EUR: { ...none }, USD: { ...none } };
  await open();
  await waitFor(() => {
    expect(figure("Target")).toBe("€600,000");
  });
  expect(asked.at(-1)).toEqual({
    start: "50000",
    saving: "1000",
    expenses: "24000",
    withdrawalRate: "4",
    annualReturn: "5",
    inflation: "2",
  });
  expect(figure("Time left, about")).toBe("27 years");
  expect(figure("Around")).toBe("Mar 2052");
  expect(figure("Possible withdrawal per month today")).toBe("€167");
  screen.getByText("With a return of 3%: 36 years and 8 months.");
  screen.getByText("With a return of 7%: 21 years and 10 months.");
  for (const text of [
    /constant return does not exist/,
    /Taxes and social contributions are not counted/,
    /past data of the United States/,
    /not advice/,
    /starting wealth is the one you entered/,
  ])
    screen.getByText(text);

  // The chart starts on the day of the target.
  expect(document.querySelector(".readout")?.textContent).toMatch(
    /^Mar 2052.*€600,100/s,
  );

  // Three curves, told apart by more than their colours, and the same as a table.
  const chart = screen.getByRole("slider", { name: "Evolution of the wealth" });
  expect(chart.querySelectorAll("path.line")).toHaveLength(3);
  expect(chart.querySelectorAll(".series-1 .dashed")).toHaveLength(0);
  expect(chart.querySelectorAll(".series-2 .dashed")).toHaveLength(1);
  expect(document.querySelectorAll(".key .dashed")).toHaveLength(2);
  await userEvent.click(screen.getByRole("button", { name: "Show as table" }));
  const table = screen.getByRole("table", { name: "Evolution of the wealth" });
  const rows = within(table).getAllByRole("row");
  expect(
    rows.map((row) =>
      [...row.children].map((cell) => cell.textContent.trim()).join(" "),
    ),
  ).toEqual([
    "Date Return of 5% Return of 3% Return of 7%",
    "Nov 2061 – €600,500 –",
    "Mar 2052 €600,100 €410,000 –",
    "Jan 2047 €430,000 €330,000 €600,900",
    "Mar 2025 €50,000 €50,000 €50,000",
  ]);
});

it("guesses nothing outside the demo", async () => {
  fire.amounts.EUR = { start: "", saving: "", expenses: "" };
  await open();
  screen.getByText(/Starting wealth: €250,000/);
  screen.getByText("Your debts are taken into account, -€300.");
  screen.getByText(/Enter the expenses you would have/);
  screen.getByText(/Enter what you save per month/);
  expect(asked.at(-1)).toMatchObject({ saving: null, expenses: null });
  expect(screen.queryByText("Target", { selector: "dt" })).toBeNull();
  expect(figure("Possible withdrawal per month today")).toBe("€167");
});

it("updates at once, keeps the focus and remembers the entries", async () => {
  await open();
  await type(/^Saving per month \(EUR\)/, "-1 250,5");
  expect(document.activeElement).toBe(field(/^Saving/));
  await waitFor(() => {
    expect(asked.at(-1)?.saving).toBe("-1250.5");
  });
  await type(/^Starting wealth/, "1000");
  await waitFor(() => {
    expect(asked.at(-1)?.start).toBe("1000");
  });
  screen.getByText(/the one you entered/);
  const stored = JSON.parse(localStorage.getItem("fire") ?? "") as typeof fire;
  expect(stored.amounts.EUR).toEqual({
    start: "1000",
    saving: "-1 250,5",
    expenses: "24000",
  });
  // The amounts of the other currency are its own.
  settings.currency = "USD";
  await waitFor(() => {
    expect(asked.at(-1)).toMatchObject({ start: "249999.6", saving: "1000" });
  });
});

it("starts with the whole net worth, or without the goods when asked", async () => {
  await open();
  expect(asked.at(-1)?.start).toBe("249999.6");
  screen.getByText(/can be too optimistic/);
  await userEvent.click(
    screen.getByRole("checkbox", { name: "Count property, €200,000" }),
  );
  await waitFor(() => {
    expect(asked.at(-1)?.start).toBe("49999.6");
  });
  expect(screen.queryByText(/can be too optimistic/)).toBeNull();
  screen.getByText(/those for a property that does not count/);
});

it.each([
  [null, true],
  ["{}", true],
  ['{"goods":"?"}', true],
  ['{"goods":false}', false],
])(
  "counts the goods unless the device remembers otherwise: %s",
  (stored, is) => {
    if (stored !== null) localStorage.setItem("fire", stored);
    expect(readFire().goods).toBe(is);
  },
);

it("says which entry is wrong", async () => {
  await open();
  await type(/^Return per year/, "1.234,5");
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toMatch(/^Return per year, before inflation/);
  expect(field(/^Return per year/).getAttribute("aria-invalid")).toBe("true");
  expect(screen.queryByText("Estimate")).toBeNull();

  failures["simulate_fire"] = { code: "invalid", field: "annual_return" };
  await type(/^Return per year/, "102");
  await screen.findByText(/from −50% to 100%/);
});

it.each([
  [null, "Never under these conditions"],
  [0, "Reached already"],
  [13, "1 year and 1 month"],
])("tells a target after %s months", async (months, text) => {
  const { outlook } = RESULT;
  const entered = { ...outlook.entered, months, date: null };
  const points = months === 0 ? [] : outlook.points;
  answers["simulate_fire"] = {
    ...RESULT,
    outlook: { ...outlook, entered, points },
  };
  await open();
  expect(figure("Time left, about")).toBe(text);
  expect(screen.queryAllByRole("slider")).toHaveLength(months === 0 ? 0 : 1);
});

it("says that the net worth is incomplete and names what is missing", async () => {
  answers["assets"] = [
    { id: "a1", name: "World", symbol: null, kind: "etf", currency: "EUR" },
  ];
  const missing = [{ kind: "price", asset: "a1", date: "2025-03-31" }];
  failures["fire_start"] = { code: "missing_data", missing };
  await open();
  await screen.findByText(/The net worth is incomplete/);
  screen.getByText(/World.*Mar 31, 2025/);
  expect(asked.at(-1)?.start).toBeNull();
  // One can be typed instead.
  await type(/^Starting wealth/, "1000");
  await waitFor(() => {
    expect(figure("Target")).toBe("€600,000");
  });
  expect(screen.queryByText(/World.*Mar 31, 2025/)).toBeNull();
});

it("says what makes the starting wealth uncertain", async () => {
  const item = { kind: "real_estate", currency: "EUR", note: null };
  answers["manual_items"] = [
    { ...item, id: "h1", name: "Home", debt: false },
    { ...item, id: "l1", name: "Loan", kind: "loan", debt: true },
  ];
  answers["fire_start"] = {
    ...START,
    uncertain: true,
    estimated: true,
    oldItems: ["h1", "l1"].map((item) => ({ item, date: "2020-01-02" })),
  };
  await open();
  screen.getByText(/more than a year ago: Home .*, Loan/);
  // Once the home does not count, its old value does not matter.
  await userEvent.click(screen.getByRole("checkbox"));
  await screen.findByText(/more than a year ago: Loan \(Jan 2, 2020\)/);
});

it("reads the wealth again after an update", async () => {
  await open();
  answers["fire_start"] = { ...START, withGoods: "7" };
  update.revision += 1;
  await waitFor(() => {
    expect(asked.at(-1)?.start).toBe("7");
  });
});

it("says in French that it does not follow the chosen account", async () => {
  const account = (id: string) => ({
    id,
    name: `Compte ${id}`,
    currency: "EUR",
  });
  answers["accounts"] = [account("1"), account("2")];
  settings.account = "2";
  mockIPC(command);
  settings.language = "fr";
  render(App);
  await userEvent.click(await screen.findByRole("button", { name: "Analyse" }));
  await screen.findByText(/pas seulement sur « Compte 2 »/);
  await waitFor(() => {
    expect(figure("Temps restant, environ")).toBe("27 ans");
  });
  expect(figure("Vers")).toBe("mars 2052");
  screen.getByText(/36 ans et 8 mois/);
});
