/** Update of the prices and exchange rates from their sources, one step after the other. */
import { api, type UpdateFailure } from "./api";
import { isAppError } from "./errors";
import { saveSettings, settings } from "./settings.svelte";
import { reload } from "./state.svelte";

/** Opening the application again within this time does not ask the sources again. */
const PAUSE_MS = 15 * 60 * 1000;
/** After this many steps in a row without a network, the others would only take time. */
const MAX_OFFLINE = 2;

export const update = $state({
  /** Not in the demo. */
  available: false,
  running: false,
  done: 0,
  total: 0,
  failures: [] as UpdateFailure[],
  /** Number of updates since the application opened. */
  revision: 0,
});

/** Makes what calls it run again after each update. */
export const afterUpdates = () => update.revision;

const now = () => new Date(Date.now()).toISOString();

/** Asset linked during an update, which may be past it. */
let next: string | null = null;

/** Updates everything when the application opens, if the user wants it and it is time. */
export function updateOnOpening(): void {
  const elapsed = Date.now() - Date.parse(settings.updated);
  const recent = elapsed >= 0 && elapsed < PAUSE_MS;
  if (settings.automatic === "on" && !recent) void startUpdate();
}

/** Updates everything, or what this asset needs. A failure is shown, never thrown. */
export async function startUpdate(asset: string | null = null): Promise<void> {
  if (!update.available) return;
  if (update.running) {
    next = asset ?? next;
    return;
  }
  Object.assign(update, { running: true, done: 0, total: 0, failures: [] });
  const failures: UpdateFailure[] = [];
  let offline = 0;
  try {
    const all = await api.updateSteps(settings.currency);
    const steps = all.filter(
      (step) => step.kind !== "prices" || !asset || step.asset === asset,
    );
    update.total = steps.length;
    for (const step of steps) {
      const failed = await api.runUpdateStep(step, settings.currency);
      failures.push(...failed);
      const isOffline = failed.some(({ error }) => error.code === "offline");
      offline = isOffline ? offline + 1 : 0;
      update.done += 1;
      if (offline === MAX_OFFLINE) break;
    }
    if (!asset && offline === 0) {
      settings.updated = now();
      saveSettings();
    }
    await reload();
  } catch (error) {
    const known = isAppError(error) ? error : { code: "database" as const };
    failures.push({ asset: null, error: known });
  }
  Object.assign(update, { running: false, failures });
  update.revision += 1;
  const waiting = next;
  next = null;
  if (waiting) await startUpdate(waiting);
}
