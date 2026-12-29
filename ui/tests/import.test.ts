import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import type { ImportChoices, ImportPlan, ImportRow } from "../src/lib/api";
import { settings } from "../src/lib/settings.svelte";

const SUGGESTED: ImportChoices = {
  columns: { date: 0, type: 1, asset: 2, quantity: 3 },
  dates: null,
  numbers: null,
  kinds: {},
  defaultKind: null,
  account: null,
  accountName: null,
  currency: null,
  totalWithFee: false,
  accounts: {},
  assets: {},
  assetKinds: {},
  defaultAssetKind: null,
  doubtful: false,
  rows: {},
};
const column = (name: string, ...examples: string[]) => ({ name, examples });
const TABLE = {
  separator: ";",
  hasHeader: true,
  encoding: "utf-8",
  rows: 120,
  columns: [
    column("Date", "03/04/2024"),
    column("Sens", "Achat", "Prime"),
    column("Titre", "Fund"),
    column("Nombre", "1,5"),
    column("Total", "10"),
  ],
};
const ROW: ImportRow = {
  number: 2,
  status: "add",
  refusal: null,
  isRead: true,
  isOptional: true,
  texts: {
    date: "2024-04-03",
    type: "buy",
    account: "Broker",
    asset: "Fund",
    quantity: "1.5",
    price: "6.25",
    currency: "EUR",
  },
};

/** What the application answers with these choices, for a table of 120 rows. */
function planned(id: number, choices: ImportChoices): ImportPlan {
  const isReady =
    choices.dates !== null &&
    choices.accountName !== "" &&
    (choices.account ?? choices.accountName) !== null;
  const without = Object.values(choices.rows).filter((add) => !add).length;
  return {
    id,
    counts: isReady
      ? { add: 119 - without, refused: 1, left_out: without }
      : { refused: 120 },
    dates: "ambiguous",
    numbers: "sure",
    untold: ["account"],
    kinds: [
      { key: "achat", text: "Achat", rows: 119, meaning: "buy" },
      {
        key: "prime",
        text: "Prime",
        rows: 1,
        meaning: choices.kinds["prime"] ?? null,
      },
    ],
    accounts: [],
    assets: [
      {
        key: "asset:fund",
        name: "Fund",
        symbol: null,
        isin: "FR0000000000",
        rows: 119,
        target: choices.assets["asset:fund"] ?? "new",
        created: "s2",
        kind: "etf",
      },
    ],
    newAccounts: isReady ? 1 : 0,
    newAssets: isReady ? 1 : 0,
  };
}

interface Arguments {
  choices: ImportChoices;
  status: string | null;
  start: number;
}

let calls: [string, unknown][];
let plans: ImportChoices[];
let answers: Record<string, (args: Arguments) => unknown>;

beforeEach(() => {
  calls = [];
  plans = [];
  localStorage.clear();
  Object.assign(settings, { language: "en", updated: "", automatic: "off" });
  answers = {
    app_info: () => ({ name: "Test build", demo: false }),
    accounts: () => [{ id: "a1", name: "Broker", currency: "EUR" }],
    assets: () => [
      { id: "s1", name: "World", symbol: null, kind: "etf", currency: "EUR" },
    ],
    overview: () => {
      throw { code: "database" } as unknown as Error;
    },
    open_import: () => ({ table: TABLE, choices: SUGGESTED }),
    plan_import: ({ choices }) => planned(plans.push(choices), choices),
    import_rows: ({ status, start }) => {
      if (start > 0) return [{ ...ROW, number: 2 + start }];
      const refused = {
        ...ROW,
        number: 121,
        status: "refused",
        refusal: { cause: "invalid", field: "type" },
        isRead: false,
        isOptional: false,
        texts: { type: "Prime", asset: "x".repeat(300) },
      };
      return status === "refused" ? [refused] : [ROW, refused];
    },
  };
});

/** Shows the settings, where the import starts. */
async function open() {
  mockIPC((command, args) => {
    if (/^(run|forget|read)_/.test(command)) calls.push([command, args]);
    const answer = answers[command]?.(args as unknown as Arguments);
    const lists =
      /^(alerts|transactions|incomes|cash|manual|automatic|update|tags)/;
    return answer ?? (lists.test(command) ? [] : null);
  });
  render(App);
  await screen.findByRole("heading", { level: 1 });
  await click("Settings");
}

const click = async (name: string | RegExp) =>
  userEvent.click(screen.getByRole("button", { name }));
const choose = async (label: string | RegExp, option: string) =>
  userEvent.selectOptions(screen.getByLabelText(label), option);
const last = () => plans.at(-1);

it("asks what the file does not tell, then adds exactly what it showed", async () => {
  await open();
  await click("Import data");
  expect(screen.getByText("The table has 120 rows.")).toBeTruthy();
  // The names and the first texts of the columns help to choose.
  await choose("Price of one unit", "Total (10)");
  await click("Continue");
  expect(last()?.columns).toEqual({ ...SUGGESTED.columns, price: 4 });

  expect(await screen.findByText("There is nothing to add.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^Add/ })).toBeNull();
  await choose(/^Dates such as/, "Day first (3 April)");
  await choose("Account of the rows without one", "New account");
  const name = await screen.findByLabelText("Name of the new account");
  await userEvent.type(name, "Bank{Tab}");
  await choose("Prime (1 row)", "Leave out");
  await choose("Fund, FR0000000000 (119 rows)", "World");
  await waitFor(() => {
    expect(last()).toMatchObject({
      dates: "day_first",
      account: null,
      accountName: "Bank",
      kinds: { prime: "leave_out" },
      assets: { "asset:fund": "s1" },
    });
  });

  await userEvent.click(await screen.findByLabelText("Add row 2"));
  await waitFor(() => {
    expect(last()?.rows).toEqual({ 2: false });
  });
  const steps = vi.fn(() => []);
  answers["update_steps"] = steps;
  settings.automatic = "on";
  await click("Add 118 rows");
  expect(await screen.findByText("118 rows were added.")).toBeTruthy();
  // Older transactions need older prices.
  await waitFor(() => {
    expect(steps).toHaveBeenCalledTimes(1);
  });
  expect(screen.queryByRole("dialog")).toBeNull();
  // The plan with the last choices.
  expect(calls).toEqual([["run_import", { id: plans.length }]]);
});

it("offers a column for the tags of an operation and of its asset", async () => {
  await open();
  await click("Import data");
  await choose("Tags of the operation", "Total (10)");
  await choose("Tags of the asset", "Total (10)");
  await click("Continue");
  await waitFor(() => {
    expect(last()?.columns).toMatchObject({ tags: 4, asset_tags: 4 });
  });
});

it("shows the rows by page and by status, with the reason of a refusal", async () => {
  await open();
  await click("Import data");
  await click("Continue");
  await choose(/^Dates such as/, "Day first (3 April)");
  await choose("Account of the rows without one", "Broker");
  const table = await screen.findByRole("table", { name: "Rows" });
  const text = await within(table).findByText(/Purchase · .*1\.5 × Fund/);
  expect(text.textContent).toContain("€6.25");
  expect(within(table).getByText("Type: this cannot be used.")).toBeTruthy();
  expect(table.textContent.length).toBeLessThan(500);
  await click("Next");
  expect(await screen.findByLabelText("Add row 52")).toBeTruthy();
  expect(screen.getByText("51–100 of 120")).toBeTruthy();
  await choose("Show", "Refused (1)");
  await waitFor(() => {
    expect(screen.queryByText(/× Fund/)).toBeNull();
  });
});

it("leaves out the doubtful rows until the user accepts them", async () => {
  answers["plan_import"] = ({ choices }) => ({
    ...planned(plans.push(choices), { ...choices, dates: "day_first" }),
    counts: choices.doubtful ? { add: 3 } : { add: 1, doubtful: 2 },
  });
  answers["import_rows"] = () => [
    {
      ...ROW,
      status: "doubtful",
      refusal: { cause: "similar", field: "date" },
      texts: { ...ROW.texts, fee: "1.99", fee_currency: "USD", tax: "0.00" },
    },
  ];
  await open();
  await click("Import data");
  await click("Continue");
  expect(await screen.findByText("To add (1) · To check (2)")).toBeTruthy();
  expect(await screen.findByText(/a very similar entry/)).toBeTruthy();
  expect(screen.getByText(/€6\.25 · Fee \$1\.99 · Broker$/)).toBeTruthy();
  await userEvent.click(screen.getByLabelText("Also add the rows to check"));
  await click("Add 3 rows");
  await screen.findByText("3 rows were added.");
  await click("Import data");
  await click("Continue");
  // It was a decision about that file.
  await screen.findByRole("button", { name: "Add 1 row" });
});

it("remembers the choices for the next file with the same columns", async () => {
  await open();
  await click("Import data");
  await click("Continue");
  await choose(/^Dates such as/, "Month first (4 March)");
  await choose("Account of the rows without one", "Broker");
  await choose("Fund, FR0000000000 (119 rows)", "Leave out");
  await choose("Fund, FR0000000000 (119 rows)", "Create");
  await userEvent.click(await screen.findByLabelText("Add row 2"));
  await click("Add 118 rows");
  await screen.findByText("118 rows were added.");
  await click("Import data");
  await click("Continue");
  await screen.findByRole("button", { name: "Add 119 rows" });
  expect(last()).toMatchObject({ dates: "month_first", account: "a1" });
  // Creating it again would add its rows twice.
  expect(last()?.assets).toEqual({ "asset:fund": "s2" });
  // Rows are those of one file.
  expect(last()?.rows).toEqual({});
});

it("goes back to the columns, and forgets the file once closed", async () => {
  answers["read_import"] = () => ({
    table: { ...TABLE, separator: ",", rows: 1 },
    choices: { ...SUGGESTED, columns: {} },
  });
  await open();
  await click("Import data");
  await click("Continue");
  await choose(/^Dates such as/, "Day first (3 April)");
  await click("Back");
  await choose("Separator", "Comma");
  expect(await screen.findByText("The table has 1 row.")).toBeTruthy();
  await click("Continue");
  expect(screen.getByRole("alert").textContent).toContain("column of the date");
  await click("Cancel");
  await click("Discard");
  await waitFor(() => {
    expect(screen.queryByRole("dialog")).toBeNull();
  });
  expect(calls).toEqual([
    ["read_import", { separator: ",", hasHeader: true }],
    ["forget_import", {}],
  ]);
});

it("plans again when the portfolio changed meanwhile", async () => {
  // An export in JSON has no columns to choose.
  answers["open_import"] = () => ({
    table: null,
    choices: { ...SUGGESTED, dates: "day_first", account: "a1" },
  });
  answers["run_import"] = () => {
    if (calls.length === 1) throw { code: "outdated" } as unknown as Error;
    return null;
  };
  await open();
  await click("Import data");
  await userEvent.click(
    await screen.findByRole("button", { name: "Add 119 rows" }),
  );
  expect(screen.getByText(/deleted since the export comes back/)).toBeTruthy();
  expect((await screen.findByRole("alert")).textContent).toContain("Check");
  await waitFor(() => {
    expect(plans.length).toBe(2);
  });
  await click("Add 119 rows");
  await screen.findByText("119 rows were added.");
  expect(calls).toEqual([
    ["run_import", { id: 1 }],
    ["run_import", { id: 2 }],
  ]);
});

it("explains a file it cannot read, and a chooser that was closed", async () => {
  answers["open_import"] = () => {
    throw { code: "malformed_table", line: 12 } as unknown as Error;
  };
  await open();
  await click("Import data");
  expect(screen.getByRole("alert").textContent).toContain("from line 12");
  answers["open_import"] = () => null;
  await click("Import data");
  expect(screen.queryByRole("alert")).toBeNull();
  expect(screen.getByText(/No file was chosen/)).toBeTruthy();
});

// The checks of the alerts wait as long as the core keeps one.
it("does not keep a file chosen after the settings were left", async () => {
  let choose: (file: unknown) => void = () => undefined;
  answers["open_import"] = () => new Promise((resolve) => (choose = resolve));
  await open();
  await click("Import data");
  await click("Overview");
  choose({ table: TABLE, choices: SUGGESTED });
  await waitFor(() => {
    expect(calls).toEqual([["forget_import", {}]]);
  });
});

it("shows what the plan holds when it does not follow a choice", async () => {
  answers["import_rows"] = () => [{ ...ROW, status: "duplicate" }];
  await open();
  await click("Import data");
  await click("Continue");
  await choose(/^Dates such as/, "Day first (3 April)");
  // The word is known: choosing nothing gives its own meaning again.
  await choose("Achat (119 rows)", "To choose");
  // Adding it as well would sell too many units.
  await userEvent.click(await screen.findByLabelText("Add row 2"));
  await waitFor(() => {
    expect(last()?.rows).toEqual({ 2: true });
  });
  const isChecked = () =>
    screen.getByLabelText<HTMLInputElement>("Add row 2").checked;
  await waitFor(() => {
    expect(isChecked()).toBe(false);
  });
  const kind = screen.getByLabelText<HTMLSelectElement>("Achat (119 rows)");
  expect(kind.value).toBe("buy");
});

it("does not import twice when only the refresh failed", async () => {
  await open();
  await click("Import data");
  await click("Continue");
  await choose(/^Dates such as/, "Day first (3 April)");
  await choose("Account of the rows without one", "Broker");
  await screen.findByRole("button", { name: "Add 119 rows" });
  answers["accounts"] = () => {
    throw { code: "database" } as unknown as Error;
  };
  await click("Add 119 rows");
  expect(await screen.findByText("119 rows were added.")).toBeTruthy();
  expect(await screen.findByRole("alert")).toBeTruthy();
  expect(screen.queryByRole("dialog")).toBeNull();
});
