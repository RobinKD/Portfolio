import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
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
    "Overview",
    "Transactions",
    "Assets",
    "Accounts",
    "Analysis",
    "Alerts",
    "Property and debts",
    "Exchange rates",
    "Settings",
  ]);
});

it("shows at most five entries on a phone, and the others one step further", async () => {
  const bar = await open(true);
  expect(names(bar)).toEqual([
    "Overview",
    "Transactions",
    "Assets",
    "Accounts",
    "More",
  ]);
  expect(current()).toEqual(["Overview"]);

  const more = within(bar).getByRole("button", { name: "More" });
  await userEvent.click(more);
  const dialog = screen.getByRole("dialog");
  expect(names(dialog)).toEqual([
    "Analysis",
    "Alerts",
    "Property and debts",
    "Exchange rates",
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

  await userEvent.click(within(bar).getByRole("button", { name: "Accounts" }));
  await userEvent.click(within(bar).getByRole("button", { name: "More" }));
  await back();
  await waitFor(() => {
    expect(screen.queryByRole("dialog")).toBeNull();
  });
  expect(title()).toBe("Accounts");
  await back();
  await waitFor(() => {
    expect(title()).toBe("Overview");
  });
  expect(history.state).toBeNull();
});

it("shows each section from its top", async () => {
  const bar = await open(true);
  vi.mocked(scrollTo).mockClear();
  await userEvent.click(within(bar).getByRole("button", { name: "Assets" }));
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
