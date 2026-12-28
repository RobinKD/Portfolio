/**
 * Checks of the alerts while the application is closed. On Android, `MainActivity` adds `alertChecks`
 * to the page, which starts them; on Linux, the core does. The checks themselves are in
 * `crates/app/src/background.rs`.
 */
import { alerts, leaveHiddenAlerts } from "./alerts.svelte";
import { isAndroid } from "./android";
import { api } from "./api";
import { type Language } from "./format";
import { language, saveSettings, settings } from "./settings.svelte";
import { t } from "./state.svelte";
import { update } from "./update.svelte";

export interface AlertChecks {
  /** Whether Android shows the notifications of the application. */
  allowed: () => boolean;
  /** Lets Android ask the user, or opens its settings if it no longer asks. */
  allow: () => void;
  /** With the name of the notifications in the settings of Android. */
  start: (name: string) => void;
  stop: () => void;
  /** Removes the notification of this alert. */
  seen: (alert: string) => void;
}

declare global {
  interface Window {
    alertChecks?: AlertChecks;
  }
}

interface Background {
  /** Whether Android shows the notifications. Linux asks nobody. */
  allowed: boolean;
  /** Whether Linux can start the checks, once it is known. Always `null` on Android. */
  schedulable: boolean | null;
  /** Whether the user is asked if they want these checks. */
  asking: boolean;
  /** Why the wish of the user could not be saved. */
  failure: unknown;
  /** Number of times the user came back: Android may have ended the checks meanwhile. */
  returns: number;
}

export const background: Background = $state({
  allowed: false,
  schedulable: null,
  asking: false,
  failure: null,
  returns: 0,
});

/** Not in the demo, which contacts nobody. */
export const hasBackground = () =>
  update.available && (isAndroid() || background.schedulable === true);

/** Whether this computer cannot start the checks. */
export const lacksBackground = () =>
  update.available && background.schedulable === false;

/** Whether the user wants these checks. */
export function isWanted(): boolean {
  const { background: choice, automatic } = settings;
  return choice === "on" || (choice === "accepted" && automatic === "on");
}

/** What is true now: `on` only if Android checks. */
export function backgroundState(): "off" | "forbidden" | "idle" | "on" {
  if (!isWanted()) return "off";
  if (!background.allowed) return "forbidden";
  return alerts.list.some(({ alert }) => !alert.paused) ? "on" : "idle";
}

/** When the application opens, and after anything that can change what Android allows. */
export function readAllowed(): void {
  background.allowed = window.alertChecks?.allowed() ?? true;
  background.returns += 1;
}

/** Once the application is open: nothing waits for the answer. */
export async function readSchedulable(): Promise<void> {
  if (!update.available || isAndroid()) return;
  try {
    background.schedulable = await api.canScheduleChecks();
  } catch {
    background.schedulable = false;
  }
}

/**
 * After the first alert on Android, once: later, the user finds it with the alerts and in the
 * settings. On Linux, it is always there only.
 */
export function offerBackground(): void {
  if (!isAndroid() || !hasBackground() || settings.background !== "unasked")
    return;
  if (settings.automatic === "on") background.asking = true;
}

/** The answer to the question, or a choice in the settings. */
export function chooseBackground(choice: "accepted" | "on" | "off"): void {
  settings.background = choice;
  saveSettings();
  if (choice !== "off" && !background.allowed) window.alertChecks?.allow();
}

/** One after the other, so that the last wish wins. */
let applied: Promise<void> = Promise.resolve();
let last = "";

/** Tells Android or the core what is wanted now. To call again when anything it reads has changed. */
export function applyBackground(): void {
  // As long as the alerts are not known, nothing says that none is left.
  if (!hasBackground() || !alerts.loaded) return;
  const on = backgroundState() === "on";
  const spoken = language();
  const name = t().nav.alerts;
  const wish = [on, spoken, background.returns].join();
  if (wish === last) return;
  last = wish;
  applied = applied.then(() => apply(on, spoken, name));
}

async function apply(on: boolean, spoken: Language, name: string) {
  leaveHiddenAlerts(false);
  if (!on) window.alertChecks?.stop();
  try {
    await api.setBackgroundChecks(on, spoken);
    if (on) window.alertChecks?.start(name);
    // On Linux, the core only notifies of what it finds itself: the rest stays in the overview.
    leaveHiddenAlerts(on && isAndroid());
    background.failure = null;
  } catch (error) {
    background.failure = error;
  }
}
