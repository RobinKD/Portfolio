import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import { settings } from "../src/lib/settings.svelte";
import type { InvestedMonth, Streaks } from "../src/lib/streaks";

const month = (index: number): InvestedMonth => ({
  month: `2025-${String(index + 1).padStart(2, "0")}-01`,
  ...{ purchases: 0, amount: "0", counts: false },
});
let found: Streaks;
let asked: unknown[];
/** What the core waits for before it answers. */
let ready: Promise<unknown>;

async function open() {
  mockIPC((command, args) => {
    if (command === "app_info") return { name: "Test build", demo: false };
    if (command === "streaks") {
      asked.push(args);
      return ready.then(() => found);
    }
    // Shown elsewhere: they have tests of their own.
    return /^(overview|allocation|ranking|risks|fire_start)$/.test(command)
      ? new Promise(() => undefined)
      : [];
  });
  render(App);
  await userEvent.click(await screen.findByRole("button", { name: /^Analys/ }));
}
const names = () =>
  screen.getAllByRole("radio").map((radio) => radio.getAttribute("aria-label"));

beforeEach(() => {
  localStorage.clear();
  Object.assign(settings, {
    ...{ language: "en", currency: "EUR", automatic: "off", account: "" },
    ...{ index: "", period: "month", goals: { EUR: "", USD: "" } },
  });
  asked = [];
  ready = Promise.resolve();
  const lastMonths = Array.from({ length: 12 }, (_, index) => month(index));
  const bought = { purchases: 1, amount: "150", counts: true };
  Object.assign(lastMonths[9] ?? {}, { ...bought, purchases: 2 });
  Object.assign(lastMonths[10] ?? {}, { ...bought, amount: null });
  found = {
    current: { first: "2025-10-01", last: "2025-11-01", months: 2 },
    longest: { first: "2024-04-01", last: "2024-06-01", months: 3 },
    ...{ lastMonths, failure: null, oldRates: [] },
  };
});

it("shows both streaks, and each month by touch or keyboard", async () => {
  await open();
  await screen.findByText("2 months (Oct 2025 to Nov 2025)");
  screen.getByText("3 months (Apr 2024 to Jun 2024)");
  screen.getByText(/whatever the chosen period/);
  expect(names().slice(8)).toEqual([
    "Sep 2025: no purchase, does not count",
    "Oct 2025: 2 purchases, €150.00, counts",
    "Nov 2025: 1 purchase, amount not known, counts",
    "Dec 2025: no purchase, in progress, does not count yet",
  ]);
  const marks = [...document.querySelectorAll(".months strong")];
  expect(
    marks
      .slice(8)
      .map((mark) => mark.textContent)
      .join(""),
  ).toBe("–✓✓…");
  screen.getByText(/^Dec 2025: no purchase/);
  await userEvent.click(screen.getByRole("radio", { name: /^Oct/ }));
  screen.getByText("Oct 2025: 2 purchases, €150.00, counts");
  await userEvent.keyboard("{ArrowRight}");
  screen.getByText("Nov 2025: 1 purchase, amount not known, counts");
  expect(asked).toEqual([{ goal: null, currency: "EUR" }]);
});

it("remembers a goal for each currency, and names a wrong one", async () => {
  await open();
  await screen.findByRole("radiogroup");
  const section = screen.getByRole("region", { name: /^Months in a row/ });
  const goal = within(section).getByRole("textbox", { name: /EUR/ });
  await userEvent.type(goal, "200.5");
  await waitFor(() => {
    expect(asked.at(-1)).toEqual({ goal: "200.5", currency: "EUR" });
  });
  const stored = JSON.parse(localStorage.getItem("settings") ?? "") as object;
  expect(stored).toMatchObject({ goals: { EUR: "200.5", USD: "" } });
  await userEvent.type(goal, "x");
  expect((await screen.findByRole("alert")).textContent).toMatch(/Goal per/);
  expect(goal.getAttribute("aria-invalid")).toBe("true");
  settings.currency = "USD";
  await waitFor(() => {
    expect(asked.at(-1)).toEqual({ goal: null, currency: "USD" });
  });
});

it("does not say that nothing was bought while a removed goal is asked again", async () => {
  settings.goals.EUR = "200";
  Object.assign(found, { current: null, longest: null });
  await open();
  await screen.findByRole("radiogroup");
  ready = new Promise(() => undefined);
  const goal = screen.getByRole("textbox", { name: /^Goal per month/ });
  await userEvent.clear(goal);
  await waitFor(() => {
    expect(asked.at(-1)).toEqual({ goal: null, currency: "EUR" });
  });
  expect(screen.queryByText("No purchase yet.")).toBe(null);
});

it.each([null, 5, "200", [], { EUR: 200, USD: null }, { EUR: {} }])(
  "starts without a goal when the stored ones are %j",
  async (goals) => {
    localStorage.setItem("settings", JSON.stringify({ language: "fr", goals }));
    vi.resetModules();
    const fresh = await import("../src/lib/settings.svelte");
    expect(fresh.settings.goals).toEqual({ EUR: "", USD: "" });
    expect(fresh.settings.language).toBe("fr");
  },
);

it("keeps the stored goal of one currency when the other is damaged", async () => {
  const goals = { EUR: 5, USD: "200,50" };
  localStorage.setItem("settings", JSON.stringify({ goals }));
  vi.resetModules();
  const fresh = await import("../src/lib/settings.svelte");
  expect(fresh.settings.goals).toEqual({ EUR: "", USD: "200,50" });
});

it("says in French that nothing was bought yet", async () => {
  settings.language = "fr";
  Object.assign(found, { current: null, longest: null });
  await open();
  await screen.findByText("Aucun achat pour l’instant.");
  expect(screen.queryByRole("radio")).toBe(null);
});
