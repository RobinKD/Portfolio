import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import { settings } from "../src/lib/settings.svelte";
import { update } from "../src/lib/update.svelte";

const MOOD = {
  ...{ date: "2026-12-28", close: "15.43" },
  ...{ others: 253, higherThan: "42" },
};

const COINS = {
  mood: {
    ...{ time: "2026-12-29T07:04:59Z", value: 18 },
    sentiment: "extreme_fear" as string | null,
  },
  failure: null as object | null,
};

let answer: unknown;
let coins: typeof COINS;
/** What each request for the VIX allowed, and for the other index. */
let asked: unknown[];
let askedCoins: unknown[];
let opened: number;
let refusal: Error | null;

beforeEach(() => {
  localStorage.clear();
  Object.assign(settings, { language: "en", automatic: "on", mood: "on" });
  settings.updated = new Date().toISOString();
  answer = { mood: MOOD, failure: null };
  coins = COINS;
  asked = [];
  askedCoins = [];
  opened = 0;
  refusal = null;
  mockIPC((command, args) => {
    if (command === "app_info") return { name: "Test build", demo: false };
    if (command === "stock_mood") {
      asked.push((args as { ask: unknown }).ask);
      if (answer instanceof Error) throw answer;
      return answer;
    }
    if (command === "coin_mood") {
      askedCoins.push((args as { ask: unknown }).ask);
      return coins;
    }
    if (command === "open_fear_and_greed") {
      opened += 1;
      if (refusal) throw refusal;
    }
    const sections = [
      "overview",
      "allocation",
      "ranking",
      "streaks",
      "risks",
      "fire_start",
    ];
    return sections.includes(command) ? new Promise(() => undefined) : [];
  });
});

const go = async (name: string) => {
  await userEvent.click(await screen.findByRole("button", { name }));
};
const section = () => screen.findByRole("region", { name: "Market mood" });
const ask = { name: "Ask for the latest values" };

it("tells the last close and its place in the past year", async () => {
  render(App);
  await go("Analysis");
  const shown = within(await section());
  await shown.findByText("15.43 at the close of Dec 28, 2026.");
  shown.getByText(/Higher than 42% of the 253 other trading days/);
  shown.getByText(/High means nervous, not “sell”/);
  expect(shown.queryByRole("button", ask)).toBe(null);
  expect(asked).toEqual(["when_due"]);
});

it("is off until it is chosen in the settings, which remember it", async () => {
  settings.mood = "off";
  render(App);
  await go("Analysis");
  expect(screen.queryByText("Market mood")).toBe(null);
  expect(asked).toEqual([]);

  await go("Settings");
  const choice = screen.getByLabelText(/^Show the mood of the market/);
  expect((choice as HTMLSelectElement).value).toBe("off");
  await userEvent.selectOptions(choice, "Yes");
  expect(localStorage.getItem("settings")).toContain('"mood":"on"');
  await go("Analysis");
  await section();
  expect(asked).toEqual(["when_due"]);
});

it("only asks on request without automatic updates", async () => {
  settings.automatic = "off";
  answer = { mood: null, failure: null };
  render(App);
  await go("Analysis");
  const shown = within(await section());
  expect(shown.queryByText(/^15.43/)).toBe(null);
  expect(asked).toEqual(["never"]);
  answer = { mood: { ...MOOD, others: 0, higherThan: null }, failure: null };
  await userEvent.click(await shown.findByRole("button", ask));
  await shown.findByText(/^15.43/);
  expect(shown.queryByText(/Higher than/)).toBe(null);
  expect(asked).toEqual(["never", "now"]);
  expect(askedCoins).toEqual(["never", "now"]);
});

it("keeps the last value after a failure, and offers to try again", async () => {
  answer = { mood: MOOD, failure: { code: "offline" } };
  render(App);
  await go("Analysis");
  const shown = within(await section());
  await shown.findByText(/could not be fetched.*can’t be reached/);
  shown.getByText(/^15.43/);
  answer = Object.assign(new Error(), { code: "database" });
  await userEvent.click(shown.getByRole("button", ask));
  await shown.findByText(/could not be fetched/);
  shown.getByText(/^15.43/);
  answer = { mood: MOOD, failure: null };
  await userEvent.click(shown.getByRole("button", ask));
  await expect.poll(() => shown.queryByRole("button", ask)).toBe(null);
  expect(asked).toEqual(["when_due", "now", "now"]);
  // The one that did not fail is not asked again.
  expect(askedCoins).toEqual(["when_due"]);
});

it("tells the index of cryptocurrencies in the words of its source", async () => {
  settings.language = "fr";
  render(App);
  await go("Analyse");
  const name = "Humeur du marché";
  const shown = within(await screen.findByRole("region", { name }));
  await shown.findByText("18 sur 100 : peur extrême.");
  shown.getByText(/^Valeur du 29 déc. 2026/);
  shown.getByText(/Indice de CoinGecko.*sont les mots de la source/);
});

it("lets an update of the prices go first, and asks once after it", async () => {
  render(App);
  await screen.findByRole("button", { name: "Analysis" });
  update.running = true;
  try {
    await go("Analysis");
    await section();
    await expect.poll(() => asked).toEqual(["never"]);
  } finally {
    update.running = false;
  }
  await expect.poll(() => asked).toEqual(["never", "when_due"]);
  expect(askedCoins).toEqual(asked);
  update.running = true;
  await Promise.resolve();
  update.running = false;
  await new Promise((resolve) => setTimeout(resolve));
  expect(asked).toEqual(["never", "when_due"]);
});

it("shows the number alone for an unknown class", async () => {
  coins = { ...COINS, mood: { ...COINS.mood, sentiment: null } };
  answer = { mood: null, failure: { code: "offline" } };
  render(App);
  await go("Analysis");
  const shown = within(await section());
  await shown.findByText("18 out of 100.");
  shown.getByText(/could not be fetched/);
});

it("opens the page of CNN outside the application", async () => {
  render(App);
  await go("Analysis");
  const shown = within(await section());
  const name = "Open CNN’s Fear & Greed";
  const link = shown.getByRole("button", { name });
  shown.getByText(/Opens in your browser, outside the application/);
  await userEvent.click(link);
  expect(opened).toBe(1);
  expect(shown.queryByRole("alert")).toBe(null);
  refusal = Object.assign(new Error(), { code: "no_browser" });
  await userEvent.click(link);
  await shown.findByText("No browser could be opened.");

  // On Android, the activity opens it.
  const open = vi.fn(() => true);
  vi.stubGlobal("moodPage", { open });
  await userEvent.click(link);
  expect(shown.queryByRole("alert")).toBe(null);
  open.mockReturnValue(false);
  await userEvent.click(link);
  await shown.findByText("No browser could be opened.");
  expect(open).toHaveBeenCalledTimes(2);
  expect(opened).toBe(2);
  vi.unstubAllGlobals();
});
