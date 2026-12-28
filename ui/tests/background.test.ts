import { mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import App from "../src/App.svelte";
import { alerts, checkAlerts } from "../src/lib/alerts.svelte";
import type { AlertRule, AlertStatus } from "../src/lib/api";
import { background } from "../src/lib/background.svelte";
import type { Language } from "../src/lib/format";
import { ruleText, valueText } from "../src/lib/rules";
import { settings } from "../src/lib/settings.svelte";
import examples from "../../crates/app/tests/app/notices.json";

const ALERT: AlertStatus = {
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
  now: { reading: { value: "4000", reached: false } },
  reachedOn: null,
  unseen: null,
};

let list: AlertStatus[];
let demo: boolean;
let allowed: boolean;
let hidden: boolean;
let failing: string;
/** What the page asked of Android and of the core, in order. */
let asked: string[];

async function open(section?: string) {
  mockIPC((command, args) => {
    if (command === failing) throw new Error("no answer");
    if (command === "alerts") {
      const { check } = args as { check: boolean };
      if (!check) asked.push("only read");
      return list;
    }
    if (command === "set_background_checks") {
      const { on, language } = args as { on: boolean; language: string };
      asked.push(`${on ? "on" : "off"} ${language}`);
    }
    if (command === "save_alert") list = [ALERT];
    if (command === "app_info") return { name: "Test build", demo };
    if (command === "overview") return new Promise(() => undefined);
    if (command === "links") return {};
    if (command === "read_alert") return ALERT.now;
    return /^(set|save|dismiss)_/.test(command) ? null : [];
  });
  render(App);
  await screen.findByRole("heading", { name: "Overview" });
  if (section) await click(section);
}

const click = async (name: string) => {
  await userEvent.click(await screen.findByRole("button", { name }));
};
const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
const tell = async (event: string) => {
  await fireEvent(window, new Event(event));
  await settle();
};
const comeBack = async () => {
  await fireEvent(document, new Event("visibilitychange"));
  await settle();
};
const addAlert = async () => {
  await click("Add");
  await userEvent.type(screen.getByLabelText("Value"), "5000");
  await click("Save");
  await settle();
};

beforeEach(() => {
  list = [];
  demo = false;
  allowed = false;
  hidden = false;
  failing = "";
  asked = [];
  background.asking = false;
  Object.assign(alerts, { list: [], loaded: false });
  settings.language = "en";
  settings.automatic = "on";
  // Nothing to update: only the alerts are asked for.
  settings.updated = new Date().toISOString();
  settings.background = "unasked";
  vi.spyOn(document, "hidden", "get").mockImplementation(() => hidden);
  vi.stubGlobal("alertChecks", {
    allowed: () => allowed,
    allow: () => asked.push("allow"),
    start: (name: string) => asked.push(`start ${name}`),
    stop: () => asked.push("stop"),
    seen: (alert: string) => asked.push(`seen ${alert}`),
  });
});

it("asks with the first alert, and says what is contacted before Android asks", async () => {
  await open("Alerts");
  await settle();
  expect(asked).toEqual(["stop", "off en"]);
  asked = [];
  await addAlert();
  const dialog = screen.getByRole("dialog");
  expect(dialog.textContent).toContain("Yahoo Finance and CoinGecko");
  expect(dialog.textContent).toContain("in Android");
  expect(asked).toEqual([]);
  await click("Check in the background");
  expect(asked).toEqual(["allow"]);
  await screen.findByText(/^Android does not allow the notifications/);
  asked = [];
  allowed = true;
  await tell("alertpermission");
  expect(asked).toEqual(["on en", "start Alerts"]);
  await screen.findByText(/^Alerts are also checked about every hour/);

  // The next alert asks nothing.
  await addAlert();
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("keeps the alerts in the application after a refusal", async () => {
  allowed = true;
  await open("Alerts");
  await addAlert();
  expect(screen.getByRole("dialog").textContent).not.toContain("in Android");
  await click("Not now");
  await settle();
  expect(settings.background).toBe("off");
  expect(asked.filter((call) => /^(on|start|allow)/.test(call))).toEqual([]);
  expect(screen.queryByRole("dialog")).toBeNull();
  // It is still proposed there.
  await click("Also check in the background…");
  await click("Check in the background");
  await waitFor(() => {
    expect(asked.slice(-2)).toEqual(["on en", "start Alerts"]);
  });
});

it("never starts for alerts whose owner was not asked", async () => {
  allowed = true;
  list = [ALERT];
  await open();
  await settle();
  expect(asked).toEqual(["stop", "off en"]);
});

it("follows the automatic updates unless the user chose", async () => {
  allowed = true;
  list = [ALERT];
  settings.background = "accepted";
  await open("Settings");
  await settle();
  expect(asked).toEqual(["on en", "start Alerts"]);
  asked = [];
  const choice = screen.getByLabelText("Check the alerts in the background");
  expect(choice).toHaveProperty("value", "on");
  const automatic = screen.getByLabelText(/^Update when the application opens/);
  await userEvent.selectOptions(automatic, "off");
  await settle();
  expect(choice).toHaveProperty("value", "off");
  expect(asked).toEqual(["stop", "off en"]);
  asked = [];
  await userEvent.selectOptions(choice, "on");
  await settle();
  expect(settings.background).toBe("on");
  expect(asked).toEqual(["on en", "start Alerts"]);
  asked = [];
  await userEvent.selectOptions(screen.getByLabelText("Language"), "fr");
  await settle();
  expect(asked).toEqual(["on fr", "start Alertes"]);
});

it("stops without an active alert, and starts again when the user is back", async () => {
  allowed = true;
  list = [ALERT];
  settings.background = "on";
  await open("Alerts");
  await settle();
  asked = [];
  list = [{ ...ALERT, alert: { ...ALERT.alert, paused: true } }];
  await comeBack();
  expect(asked.slice(-2)).toEqual(["stop", "off en"]);
  await screen.findByText(/^Without an active alert/);
  list = [ALERT];
  await comeBack();
  expect(asked.slice(-2)).toEqual(["on en", "start Alerts"]);
  // Android ended the checks when the user refused the notifications, then allowed them again.
  asked = [];
  await comeBack();
  expect(asked).toEqual(["on en", "start Alerts"]);
});

it("does not stop because the alerts could not be read", async () => {
  allowed = true;
  settings.background = "on";
  failing = "alerts";
  await open();
  await settle();
  expect(asked).toEqual([]);
});

it("does not start if the choice cannot be saved", async () => {
  allowed = true;
  list = [ALERT];
  settings.background = "on";
  failing = "set_background_checks";
  await open("Alerts");
  await screen.findByRole("alert");
  expect(asked).toEqual([]);
});

it("leaves an alert to the notification while the page is hidden", async () => {
  allowed = true;
  list = [ALERT];
  settings.background = "on";
  await open();
  await settle();
  asked = [];
  hidden = true;
  await checkAlerts();
  expect(asked).toEqual(["only read"]);
  hidden = false;
  asked = [];
  await comeBack();
  expect(asked).not.toContain("only read");
});

it("records what fires while the page is hidden if no notification can tell it", async () => {
  list = [ALERT];
  settings.background = "on";
  await open();
  await settle();
  hidden = true;
  // Android forbids the notifications.
  asked = [];
  await checkAlerts();
  expect(asked).toEqual([]);
  // Then the user turns the checks off, after they were on.
  hidden = false;
  allowed = true;
  await comeBack();
  settings.background = "off";
  await settle();
  hidden = true;
  asked = [];
  await checkAlerts();
  expect(asked).toEqual([]);
});

it("shows what fired after a tap on a notification, unless a form is open", async () => {
  await open("Alerts");
  await tell("alertopened");
  await screen.findByRole("heading", { name: "Overview" });
  await click("Alerts");
  await click("Add");
  await tell("alertopened");
  expect(screen.getByRole("dialog")).toBeTruthy();
});

it("removes the notification of an alert that was seen", async () => {
  list = [{ ...ALERT, unseen: { on: "2024-06-28", value: "5001" } }];
  await open();
  list = [ALERT];
  await click("Seen: Portfolio worth €5,000.00 or more");
  expect(asked).toContain("seen w1");
});

it("does nothing in the demo or outside Android", async () => {
  list = [ALERT];
  allowed = true;
  settings.background = "on";
  demo = true;
  await open("Alerts");
  await screen.findByText(/^Alerts are only checked while/);
  demo = false;
  document.body.innerHTML = "";
  vi.stubGlobal("alertChecks", undefined);
  await open("Settings");
  await settle();
  expect(asked).toEqual([]);
  expect(
    screen.queryByLabelText("Check the alerts in the background"),
  ).toBeNull();
});

it("writes rules and values like the notifications", () => {
  expect(examples).toHaveLength(16);
  for (const { language, rule, adjusted, value, title, shown } of examples) {
    settings.language = language as Language;
    const threshold = adjusted ?? rule.threshold;
    const asset = rule.kind === "value" ? null : "s1";
    const current = { ...rule, threshold, asset } as AlertRule;
    expect(ruleText(current, "World")).toBe(title);
    expect(valueText(current, value)).toBe(shown);
  }
});
