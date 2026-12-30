import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import type { AlertStatus } from "../src/lib/api";
import { settings } from "../src/lib/settings.svelte";
import { startUpdate, update } from "../src/lib/update.svelte";

const FIRED: AlertStatus = {
  alert: {
    id: "w1",
    kind: "value",
    side: "above",
    asset: null,
    threshold: "5000",
    currency: "EUR",
    paused: false,
    note: null,
  },
  adjusted: null,
  now: { reading: { value: "5001", reached: true } },
  reachedOn: "2025-03-31",
  unseen: { on: "2025-03-31", value: "5001" },
};

let list: AlertStatus[];
let demo: boolean;
/** What was asked about the checks and the updates, in order. */
let calls: string[];
let overviews: number;
let steps: () => unknown;
/** What the core tells the page. */
let tell: (hasPrices: boolean) => void;

async function open() {
  mockIPC((command, args) => {
    const given = args as Record<string, unknown>;
    if (command === "follow_checks") {
      calls.push(`follow ${String(given["automatic"])}`);
      const channel = given["interface"] as { onmessage: typeof tell };
      tell = (hasPrices) => {
        channel.onmessage(hasPrices);
      };
    }
    if (command === "end_update") calls.push(`end ${String(given["whole"])}`);
    if (/^(begin_update|update_steps|run_update_step)$/.test(command))
      calls.push(command);
    if (command === "overview") {
      overviews += 1;
      return new Promise(() => undefined);
    }
    if (command === "app_info") return { name: "Test build", demo };
    if (command === "alerts") return list;
    if (command === "links") return {};
    if (command === "read_alert") return FIRED.now;
    if (command === "can_schedule_checks") return true;
    if (command === "update_steps") return steps();
    return [];
  });
  render(App);
  await screen.findByRole("heading", { name: "Home" });
}
const click = async (name: string) => {
  await userEvent.click(await screen.findByRole("button", { name }));
};
const settle = () => new Promise((resolve) => setTimeout(resolve, 20));

beforeEach(() => {
  list = [];
  demo = false;
  calls = [];
  overviews = 0;
  steps = () => [{ kind: "rates" }];
  Object.assign(update, { available: false, pricesChecked: "" });
  settings.language = "en";
  settings.automatic = "on";
  settings.background = "unasked";
  settings.updated = new Date(Date.now() - 1000).toISOString();
});

it("shows what a check found, with new figures and the time of the last update", async () => {
  await open();
  await settle();
  expect(calls).toEqual(["follow true"]);
  const { updated } = settings;
  const before = overviews;
  list = [FIRED];
  tell(true);
  await screen.findByRole("region", { name: "Alerts reached" });
  await waitFor(() => {
    expect(overviews).toBe(before + 1);
  });
  // Only the prices the alerts need are new.
  expect(settings.updated).toBe(updated);
  screen.getByText(/Last update: .*Prices for the alerts: /);
  // Nothing was asked by the page.
  expect(calls).toEqual(["follow true"]);
});

it("does not name prices that a check did not get", async () => {
  await open();
  await settle();
  list = [FIRED];
  tell(false);
  await screen.findByRole("region", { name: "Alerts reached" });
  expect(screen.queryByText(/Prices for the alerts/)).toBeNull();
});

it("leaves a form that is being filled in as it is", async () => {
  list = [FIRED];
  await open();
  await click("Alerts");
  await click("New alert");
  const field = screen.getByLabelText("Value");
  const before = update.checked;
  await userEvent.type(field, "12");
  tell(true);
  await settle();
  expect(update.checked).toBeGreaterThan(before);
  await userEvent.keyboard("34");
  expect(screen.getByLabelText("Value")).toBe(field);
  expect(field).toHaveProperty("value", "1234");
});

it("holds the checks of the core during an update, and says whether it was complete", async () => {
  await open();
  await settle();
  calls = [];
  await startUpdate();
  await startUpdate("s1");
  steps = () => {
    throw new Error("no answer");
  };
  await startUpdate();
  const asked = ["begin_update", "update_steps"];
  expect(calls).toEqual([
    ...[...asked, "run_update_step", "end true"],
    ...[...asked, "run_update_step", "end false"],
    ...[...asked, "end false"],
  ]);
});

it("follows the setting of the automatic updates, and explains it", async () => {
  await open();
  await click("Settings");
  await screen.findByText(/^While the window is open, even minimised/);
  const automatic = screen.getByLabelText(/^Update when the application opens/);
  await userEvent.selectOptions(automatic, "off");
  await settle();
  expect(calls).toEqual(["follow true", "follow false"]);
});

it("moves nothing at the top of the page while the user is about to press something", async () => {
  const reached = () =>
    screen.queryByRole("region", { name: "Alerts reached" });
  let time = 10_000;
  const clock = vi.spyOn(performance, "now").mockImplementation(() => time);
  await open();
  await settle();
  list = [FIRED];
  await userEvent.pointer({ target: document.body });
  time += 1960;
  tell(true);
  await settle();
  expect(reached()).toBeNull();
  time += 40;
  await waitFor(() => {
    expect(reached()).toBeTruthy();
  });
  clock.mockRestore();
});

it("keeps what is read in its place when an alert appears above it", async () => {
  let resized: () => void = () => undefined;
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(callback: () => void) {
        resized = callback;
      }
      observe = vi.fn();
      disconnect = vi.fn();
    },
  );
  const scrollBy = vi.fn();
  vi.stubGlobal("scrollBy", scrollBy);
  await open();
  await settle();
  let top = 10;
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
    () => ({ top, height: 20 }) as DOMRect,
  );
  tell(true);
  await settle();
  // At the top, the alert is shown.
  vi.stubGlobal("scrollY", 300);
  tell(true);
  await settle();
  top = 90;
  resized();
  expect(scrollBy.mock.calls).toEqual([[0, 80]]);
  vi.restoreAllMocks();
});

it("does nothing in the demo", async () => {
  demo = true;
  await open();
  await settle();
  expect(calls).toEqual([]);
});

it("asks nothing new of the core on Android", async () => {
  vi.stubGlobal("alertChecks", {
    allowed: () => false,
    allow: vi.fn(),
    start: vi.fn(),
    stop: vi.fn(),
    seen: vi.fn(),
  });
  await open();
  await startUpdate();
  expect(calls).toEqual(["update_steps", "run_update_step"]);
});
