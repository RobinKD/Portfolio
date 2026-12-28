/** The alerts of the user. The core decides which fire, when this asks it to check them. */
import { type AlertStatus, api } from "./api";

interface Alerts {
  list: AlertStatus[];
  /** Why the last check failed. */
  failure: unknown;
}

export const alerts: Alerts = $state({ list: [], failure: null });

let isHeld = false;
let last = 0;

/** During an update, only some of the prices are new: an alert could fire for a value that never was. */
export function holdAlerts(held: boolean): void {
  isHeld = held;
}

/** After any change of the data. A failure is shown with the alerts: the change itself succeeded. */
export async function checkAlerts(): Promise<void> {
  const current = (last += 1);
  let failure: unknown = null;
  let list = alerts.list;
  try {
    list = await api.alerts(!isHeld);
  } catch (error) {
    failure = error;
  }
  if (current === last) Object.assign(alerts, { list, failure });
}
