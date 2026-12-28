/**
 * Checks of the alerts while the application is closed, which only Android has: `MainActivity` adds
 * `alertChecks` to the page. The checks themselves are in `crates/app/src/background.rs`.
 */
import { alerts, leaveHiddenAlerts } from "./alerts.svelte";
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
  allowed: boolean;
  /** Whether the user is asked if they want these checks. */
  asking: boolean;
  /** Why the wish of the user could not be saved. */
  failure: unknown;
  /** Number of times the user came back: Android may have ended the checks meanwhile. */
  returns: number;
}

export const background: Background = $state({
  allowed: false,
  asking: false,
  failure: null,
  returns: 0,
});

/** Not in the demo, which contacts nobody. */
export const hasBackground = () =>
  window.alertChecks !== undefined && update.available;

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
  background.allowed = window.alertChecks?.allowed() ?? false;
  background.returns += 1;
}

/** After the first alert, once: later, the user finds it with the alerts and in the settings. */
export function offerBackground(): void {
  if (!hasBackground() || settings.background !== "unasked") return;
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

/** Tells Android what is wanted now. To call again when anything it reads has changed. */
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
    leaveHiddenAlerts(on);
    background.failure = null;
  } catch (error) {
    background.failure = error;
  }
}
