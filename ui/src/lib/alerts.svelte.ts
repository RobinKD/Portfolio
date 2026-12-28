/** The alerts of the user. The core decides which fire, when this asks it to check them. */
import { isAndroid } from "./android";
import { type AlertStatus, api } from "./api";

interface Alerts {
  list: AlertStatus[];
  /** Whether the list was read at least once. */
  loaded: boolean;
  /** Why the last check failed. */
  failure: unknown;
}

export const alerts: Alerts = $state({
  list: [],
  loaded: false,
  failure: null,
});

let isHeld = false;
let isLeft = false;
let last = 0;

/**
 * During an update, only some of the prices are new: an alert could fire for a value that never was.
 * On Linux, this also holds the checks of the core. `whole` says that everything was updated.
 */
export async function holdAlerts(held: boolean, whole = false): Promise<void> {
  isHeld = held;
  if (isAndroid()) return;
  try {
    await (held ? api.beginUpdate() : api.endUpdate(whole));
  } catch {
    // The update goes on without.
  }
}

/**
 * Behind another application on Android, the page would tell an alert that nobody sees. If the checks
 * in the background are on, they tell it with a notification instead. Otherwise the page goes on, so
 * that the user finds it when they come back.
 */
export function leaveHiddenAlerts(left: boolean): void {
  isLeft = left;
}

/** After any change of the data. A failure is shown with the alerts: the change itself succeeded. */
export async function checkAlerts(): Promise<void> {
  const current = (last += 1);
  let failure: unknown = null;
  let list = alerts.list;
  try {
    list = await api.alerts(!isHeld && !(isLeft && document.hidden));
  } catch (error) {
    failure = error;
  }
  if (current !== last) return;
  Object.assign(alerts, { list, failure });
  if (failure === null) alerts.loaded = true;
}
