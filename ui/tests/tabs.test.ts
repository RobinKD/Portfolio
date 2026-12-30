import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import configuration from "../../crates/app/tauri.conf.json?raw";
import watchList from "../src/components/WatchList.svelte?raw";
import App from "../src/App.svelte";
import home from "../src/views/Overview.svelte?raw";
import { settings } from "../src/lib/settings.svelte";

beforeEach(() => {
  settings.language = "en";
  mockIPC((command) => {
    if (command === "app_info") return { name: "Test build", demo: true };
    return command === "overview" ? new Promise(() => undefined) : [];
  });
});

/** Opens the application on a screen of this kind. */
async function open(isPhone: boolean) {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: isPhone && query.includes("width"),
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  }));
  render(App);
  return screen.findByRole("navigation");
}
const names = (inside: HTMLElement) =>
  within(inside)
    .getAllByRole("button")
    .map((button) => button.textContent.trim());
const current = () =>
  screen
    .getAllByRole("button")
    .filter((button) => button.getAttribute("aria-current") === "page")
    .map((button) => button.textContent.trim());

it("shows every section on a wide screen", async () => {
  expect(names(await open(false))).toEqual([
    "Home",
    "Operations",
    "Analysis",
    "Assets",
    "Accounts",
    "Property and debts",
    "Alerts",
    "Settings",
  ]);
  expect(current()).toEqual(["Home"]);
  // Beside the menu, not in it.
  expect(screen.getByRole("button", { name: "Add" })).toBeTruthy();
});

it("shows four sections on a phone around the button that adds, and the others one step further", async () => {
  const bar = await open(true);
  expect(names(bar)).toEqual(["Home", "Operations", "", "Analysis", "More"]);
  const add = within(bar).getByRole("button", { name: "Add" });
  expect(within(bar).getAllByRole("button").indexOf(add)).toBe(2);
  expect(screen.getAllByRole("button", { name: "Add" })).toEqual([add]);
  expect(current()).toEqual(["Home"]);

  const more = within(bar).getByRole("button", { name: "More" });
  await userEvent.click(more);
  const dialog = screen.getByRole("dialog");
  expect(names(dialog)).toEqual([
    "Assets",
    "Accounts",
    "Property and debts",
    "Alerts",
    "Settings",
    "Close",
  ]);
  await userEvent.click(
    within(dialog).getByRole("button", { name: "Settings" }),
  );

  expect(screen.queryByRole("dialog")).toBeNull();
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(
    "Settings",
  );
  expect(current()).toEqual(["More"]);
  expect(document.activeElement).toBe(more);
});

it("closes the other sections with the back button, then goes to the overview", async () => {
  const back = () =>
    new Promise((resolve) => {
      window.addEventListener("popstate", resolve, { once: true });
      history.back();
    });
  const bar = await open(true);
  const title = () => screen.getByRole("heading", { level: 1 }).textContent;

  await userEvent.click(
    within(bar).getByRole("button", { name: "Operations" }),
  );
  await userEvent.click(within(bar).getByRole("button", { name: "More" }));
  await back();
  await waitFor(() => {
    expect(screen.queryByRole("dialog")).toBeNull();
  });
  expect(title()).toBe("Operations");
  await back();
  await waitFor(() => {
    expect(title()).toBe("Home");
  });
  expect(history.state).toBeNull();
});

it("opens the exchange rates from the settings, and leads back to them", async () => {
  await open(false);
  const click = (name: string) =>
    userEvent.click(screen.getByRole("button", { name }));
  const titles = () =>
    screen.getAllByRole("heading").map(({ textContent }) => textContent);
  await click("Settings");
  await click("Exchange rates");
  expect(titles()[0]).toBe("Exchange rates");
  expect(document.activeElement?.textContent.trim()).toBe("Back");
  expect(current()).toEqual(["Settings"]);
  await click("Back");
  expect(titles()[0]).toBe("Settings");
  expect(document.activeElement?.textContent).toBe("Exchange rates");

  await click("Exchange rates");
  await waitFor(() => {
    expect(history.state).toBe(2);
  });
  history.back();
  await waitFor(() => {
    expect(titles()[0]).toBe("Settings");
  });
});

it("shows each section from its top", async () => {
  const bar = await open(true);
  vi.mocked(scrollTo).mockClear();
  await userEvent.click(
    within(bar).getByRole("button", { name: "Operations" }),
  );
  expect(scrollTo).toHaveBeenCalledExactlyOnceWith(0, 0);
});

it("gives its theme to the bars of Android", async () => {
  const show = vi.fn();
  vi.stubGlobal("systemBars", { show });
  settings.theme = "dark";
  await open(true);
  expect(show).toHaveBeenLastCalledWith(true);
  settings.theme = "light";
  await waitFor(() => {
    expect(show).toHaveBeenLastCalledWith(false);
  });
});

it("opens a window that is wide enough for the tables next to the menu", () => {
  const width = Number(/"width": (\d+)/.exec(configuration)?.[1]);
  // The same limit as in the style sheet.
  const limits = [watchList, home].map((source) =>
    Number(/"\(width < (\d+)rem\)/.exec(source)?.[1]),
  );
  const [cards = NaN] = limits;
  expect(limits).toEqual([cards, cards]);
  expect(width).toBeGreaterThanOrEqual(cards * 16);
});
