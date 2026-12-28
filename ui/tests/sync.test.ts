import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import App from "../src/App.svelte";
import type { Merge, SyncState } from "../src/lib/api";
import { settings } from "../src/lib/settings.svelte";
import { sync } from "../src/lib/sync.svelte";

const PHONE = { id: "d1", name: "Phone", synchronised: null };
const IDLE: SyncState = {
  devices: [],
  unreachable: null,
  pairing: null,
  paired: null,
  activity: null,
  last: null,
};
const PAIRED: SyncState = { ...IDLE, devices: [PHONE] };
const CODES = [
  { address: "192.168.1.20", written: "AAAA-1111" },
  { address: "10.0.0.20", written: "BBBB-2222" },
];
const PAIRING = { codes: CODES, qr: null, error: null, isOtherVersion: false };
const MERGE: Merge = {
  counts: [
    { kind: "transaction", effect: "added", count: 2 },
    { kind: "account", effect: "replaced", count: 1 },
    { kind: "asset", effect: "added", count: 1 },
    { kind: "fetched", effect: "added", count: 900 },
  ],
  changes: 1,
  page: 50,
  problems: [
    { kind: "oversell", account: "a1", asset: "s1", date: "2024-01-02" },
  ],
  lookalikes: [{ kind: "account", name: "Broker" }],
  ahead: null,
};

/** Numbers of synchronisations, never used twice: the interface remembers them. */
let number = 0;
let calls: [string, unknown][];
let accounts: { id: string; name: string; currency: string }[];
/** What a command does instead of nothing. */
let answers: Record<string, (args: Record<string, unknown>) => unknown>;
let tell: (state: SyncState) => void;

const ended = (merge: number | null, isIncoming = false) => ({
  number: ++number,
  id: "d1",
  device: "Phone",
  isIncoming,
  merge,
  error: null,
});

async function open(state: SyncState, demo = false) {
  mockIPC((command, args) => {
    const given = args as Record<string, unknown>;
    if (/pair|sync$|device|received/.test(command)) calls.push([command, args]);
    if (command === "watch_sync") {
      const channel = given["interface"] as { onmessage: typeof tell };
      tell = (told) => {
        channel.onmessage(told);
      };
      tell(state);
      return null;
    }
    if (command in answers) return answers[command]?.(given);
    if (command === "app_info") return { name: "Test build", demo };
    if (command === "accounts") return accounts;
    if (command === "links") return {};
    if (command === "overview") throw new Error("not shown here");
    if (command === "other_installation") return null;
    return [];
  });
  render(App);
  await screen.findByRole("heading", { level: 1 });
}

const click = (name: string | RegExp, inside: HTMLElement = document.body) =>
  userEvent.click(within(inside).getByRole("button", { name }));
const names = () => calls.map(([command]) => command);

beforeEach(() => {
  calls = [];
  answers = {};
  accounts = [{ id: "a1", name: "Broker", currency: "EUR" }];
  localStorage.clear();
  Object.assign(settings, {
    language: "en",
    theme: "system",
    automatic: "off",
  });
  Object.assign(sync, { state: null, received: null, failure: null });
});

describe("pairing", () => {
  it("opens it only on request, and closes it with the dialog", async () => {
    await open(IDLE);
    await click("Settings");
    expect(names()).toEqual(["watch_sync"]);
    await click("Pair a device");
    expect(names()).toEqual(["watch_sync", "open_pairing"]);
    tell({ ...IDLE, pairing: PAIRING });
    const dialog = screen.getByRole("dialog");
    await within(dialog).findByText("AAAA-1111");
    await userEvent.selectOptions(
      screen.getByLabelText(/Address of this device/),
      "10.0.0.20",
    );
    expect(within(dialog).getByText("BBBB-2222")).toBeTruthy();
    // What is typed is lost without a question: it is only a code.
    await userEvent.type(screen.getByLabelText(/^Or the written code/), "CC");
    await click("Cancel", dialog);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(names().at(-1)).toBe("close_pairing");
  });

  it("explains a wrong code, then pairs and synchronises", async () => {
    let code = "";
    answers["enter_pairing_code"] = (args) => {
      if (code === "") {
        code = String(args["code"]);
        // As a command fails.
        // eslint-disable-next-line @typescript-eslint/only-throw-error
        throw { code: "code_mistyped" };
      }
      tell({ ...PAIRED, pairing: { ...PAIRING, codes: [] }, paired: "d1" });
      return null;
    };
    await open(IDLE);
    await click("Settings");
    await click("Pair a device");
    tell({ ...IDLE, pairing: PAIRING });
    await userEvent.type(
      screen.getByLabelText(/^Or the written code/),
      "cccc 3333",
    );
    await click("Pair");
    expect(code).toBe("cccc 3333");
    expect(screen.getByRole("alert").textContent).toContain("typing mistake");
    await click("Pair");
    const dialog = await screen.findByRole("dialog", {
      name: "Paired with Phone",
    });
    expect(dialog.textContent).toContain("If this device is not yours");
    await click("Synchronise now", dialog);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(calls).toContainEqual(["start_sync", { id: "d1" }]);
    expect(names()).toContain("close_pairing");
  });

  it("forgets a wrong code once the other device has paired", async () => {
    answers["enter_pairing_code"] = () => {
      // As a command fails.
      // eslint-disable-next-line @typescript-eslint/only-throw-error
      throw { code: "code_incomplete" };
    };
    await open(IDLE);
    await click("Settings");
    await click("Pair a device");
    tell({ ...IDLE, pairing: PAIRING });
    await click("Pair");
    expect(screen.getByRole("alert").textContent).toContain("not complete");
    tell({ ...PAIRED, pairing: { ...PAIRING, codes: [] }, paired: "d1" });
    await screen.findByRole("dialog", { name: "Paired with Phone" });
    expect(screen.queryByText(/not complete/)).toBeNull();
  });

  it("says why there is no code, and asks for a new one", async () => {
    await open(IDLE);
    await click("Settings");
    await click("Pair a device");
    const error = { code: "pairing_expired" as const };
    tell({ ...IDLE, pairing: { ...PAIRING, codes: [], error } });
    expect((await screen.findByRole("alert")).textContent).toContain("expired");
    await click("Show a new code");
    expect(names().filter((name) => name === "open_pairing")).toHaveLength(2);
  });

  it("is absent from the demo", async () => {
    await open(IDLE, true);
    await click("Settings");
    expect(screen.getByText("The demo is never synchronised.")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Pair a device" })).toBeNull();
    expect(calls).toEqual([]);
  });
});

describe("devices", () => {
  it("renames and forgets", async () => {
    await open(PAIRED);
    await click("Settings");
    await click("Edit: Phone");
    const field = screen.getByLabelText("Name");
    await userEvent.clear(field);
    await userEvent.type(field, "My phone");
    await click("Save");
    expect(calls.at(-1)).toEqual([
      "rename_device",
      { id: "d1", name: "My phone" },
    ]);
    await click("Forget: Phone");
    await click("Forget", screen.getByRole("dialog"));
    expect(calls.at(-1)).toEqual(["forget_device", { id: "d1" }]);
  });
});

describe("synchronisation", () => {
  it("shows the progress, then what changed", async () => {
    answers["received_merge"] = () => MERGE;
    await open(PAIRED);
    await click("Synchronise with Phone");
    expect(calls.at(-1)).toEqual(["start_sync", { id: "d1" }]);
    const activity = { device: "Phone", isIncoming: false };
    tell({
      ...PAIRED,
      activity: { ...activity, step: "exchanging", percent: 40 },
    });
    const bar = await screen.findByRole("progressbar");
    expect(bar.getAttribute("value")).toBe("40");
    const button = screen.getByRole("button", {
      name: "Synchronise with Phone",
    });
    expect(button).toHaveProperty("disabled", true);
    await click("Cancel");
    expect(calls.at(-1)).toEqual(["cancel_sync", {}]);
    tell({
      ...PAIRED,
      activity: { ...activity, step: "merging", percent: null },
    });
    await waitFor(() => {
      expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
    });

    tell({ ...PAIRED, last: ended(7) });
    const notice = screen.getByRole("complementary");
    await within(notice).findByText(/Received on this device/);
    expect(notice.textContent).toContain("3 added, 1 replaced");
    expect(notice.textContent).toContain("One point to correct");
    expect(calls.at(-1)).toEqual(["received_merge", { id: 7 }]);
    await click("Details");
    const dialog = screen.getByRole("dialog", {
      name: "Synchronised with Phone",
    });
    expect(dialog.textContent).toContain("would bring it back");
    expect(dialog.textContent).toContain("two separate entries");
    expect(within(dialog).queryByRole("button", { name: "Merge" })).toBeNull();
    await click("Close", dialog);
    await click("Close");
    expect(screen.queryByRole("complementary")).toBeNull();
  });

  it("refreshes the lists but not a form when the other device starts it", async () => {
    answers["received_merge"] = () => ({ ...MERGE, problems: [] });
    await open(PAIRED);
    await click("Accounts");
    await click("Edit: Broker");
    const field = screen.getByLabelText<HTMLInputElement>("Name");
    await userEvent.clear(field);
    await userEvent.type(field, "Half typ");
    accounts = [
      { id: "a1", name: "Renamed there", currency: "EUR" },
      { id: "a2", name: "Second", currency: "EUR" },
    ];
    tell({ ...PAIRED, last: ended(8, true) });
    await screen.findByText("Second");
    expect(screen.getByLabelText<HTMLInputElement>("Name").value).toBe(
      "Half typ",
    );
    expect(document.activeElement).toBe(field);
    expect(screen.getAllByRole("dialog")).toHaveLength(1);
    expect(await screen.findByText(/Received on this device/)).toBeTruthy();
  });

  it("explains a failure and tries again", async () => {
    await open(PAIRED);
    const error = { code: "clocks_differ" as const, minutes: -12 };
    tell({ ...PAIRED, last: { ...ended(null), error } });
    const notice = await screen.findByRole("complementary");
    const alert = within(notice).getByRole("alert");
    expect(alert.textContent).toContain("12 minutes behind");
    await click("Try again", notice);
    expect(calls.at(-1)).toEqual(["start_sync", { id: "d1" }]);
  });

  it("shows the result of the other device after a button came too late", async () => {
    answers["received_merge"] = () => MERGE;
    answers["start_sync"] = () => {
      // As a command fails.
      // eslint-disable-next-line @typescript-eslint/only-throw-error
      throw { code: "sync_busy" };
    };
    await open(PAIRED);
    await click("Synchronise with Phone");
    await screen.findByText(/already under way/);
    tell({ ...PAIRED, last: ended(11, true) });
    await screen.findByText(/Received on this device/);
    expect(screen.queryByText(/already under way/)).toBeNull();
  });

  it("adds its automatic backup to those on screen", async () => {
    let backups: unknown[] = [];
    answers["received_merge"] = () => MERGE;
    answers["automatic_backups"] = () => backups;
    await open(PAIRED);
    await click("Settings");
    const time = "2024-06-30T12:00:00Z";
    backups = [{ name: "automatic-1", time, reason: "before-merge" }];
    tell({ ...PAIRED, last: ended(12) });
    expect(await screen.findByText("Before a merge")).toBeTruthy();
  });

  it("does not claim a change without one", async () => {
    answers["received_merge"] = () => ({
      ...MERGE,
      counts: [],
      changes: 0,
      problems: [],
      lookalikes: [],
    });
    await open(PAIRED);
    tell({ ...PAIRED, last: ended(9) });
    await screen.findByText(/already had everything/);
    expect(screen.queryByRole("button", { name: "Details" })).toBeNull();
  });
});
