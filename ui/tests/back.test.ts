import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { tick } from "svelte";
import { expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import { onBack } from "../src/lib/back";
import { settings } from "../src/lib/settings.svelte";

/** Waits for a change of the history and its effect on the page. */
async function moved() {
  await new Promise((resolve) => {
    window.addEventListener("popstate", resolve, { once: true });
  });
  await tick();
}

/** Goes back as Android's button does. */
async function back() {
  await tick();
  history.back();
  await moved();
}

it("closes the layers from the last one opened", async () => {
  const [first, second] = [vi.fn(), vi.fn()];
  onBack(first);
  onBack(second);
  await back();
  expect(second).toHaveBeenCalledOnce();
  expect(first).not.toHaveBeenCalled();
  await back();
  expect(first).toHaveBeenCalledOnce();
  expect(history.state).toBeNull();
});

it("removes the entry of a layer closed in another way", async () => {
  const close = vi.fn();
  const closed = onBack(close);
  await tick();
  expect(history.state).toBe(1);
  closed();
  await moved();
  expect(history.state).toBeNull();
  expect(close).not.toHaveBeenCalled();
});

it("keeps a layer that opens while another one closes", async () => {
  const [now, later] = [vi.fn(), vi.fn()];
  const closed = onBack(vi.fn());
  await tick();
  closed();
  const nowClosed = onBack(now);
  await tick();
  expect(history.state).toBe(1);

  // The entry is already being removed when the last layer opens.
  nowClosed();
  await tick();
  onBack(later);
  await moved();
  expect(history.state).toBe(1);
  expect(later).not.toHaveBeenCalled();
  await back();
  expect(later).toHaveBeenCalledOnce();
  expect(now).not.toHaveBeenCalled();
});

it("closes a dialog, then returns to the overview", async () => {
  settings.language = "en";
  mockIPC((command) => {
    if (command === "app_info") return { name: "Test build", demo: false };
    return command === "overview" ? new Promise(() => undefined) : [];
  });
  render(App);
  const click = async (name: string) => {
    await userEvent.click(await screen.findByRole("button", { name }));
  };
  const title = () =>
    screen.getByRole("heading", { level: 1 }).textContent.trim();

  await click("Accounts");
  await click("New account");
  expect(screen.getByRole("dialog")).toBeTruthy();
  await back();
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(title()).toBe("Accounts");
  await back();
  expect(title()).toBe("Home");
});
