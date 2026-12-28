/** Update of the prices and exchange rates from their sources, one step after the other. */
import { checkAlerts, holdAlerts } from "./alerts.svelte";
import { api, type UpdateFailure, type UpdateStep } from "./api";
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
  /** Whether the last update had nothing to ask for at all, even for other assets. */
  nothing: false,
  failures: [] as UpdateFailure[],
  /** Number of updates since the application opened. */
  revision: 0,
  /** Number of merges received from another device. */
  merged: 0,
});

/** Makes what calls it run again after each update, and after each merge from another device. */
export const afterUpdates = () => update.revision + update.merged;

const now = () => new Date(Date.now()).toISOString();

/**
 * Asked for during an update, which may be past it: some assets and the exchange rates, or `null`
 * for everything.
 */
const waiting: (string[] | null)[] = [];

/** Updates everything when the application opens, if the user wants it and it is time. */
export function updateOnOpening(): void {
  const elapsed = Date.now() - Date.parse(settings.updated);
  const recent = elapsed >= 0 && elapsed < PAUSE_MS;
  if (settings.automatic === "on" && !recent) void startUpdate();
}

/**
 * After a change of the portfolio, fetches what it needs, if the user wants automatic updates: an
 * earlier purchase leaves the charts empty until the older prices are there. Without an asset,
 * everything is updated.
 */
export function updateAfterChange(asset: string | null = null): void {
  if (settings.automatic === "on") void startUpdate(asset);
}

/** Fetches the exchange rates that another displayed currency needs, and no price. */
export function updateRates(): void {
  if (settings.automatic === "on") void ask([]);
}

/** Updates everything, or what this asset needs. A failure is shown, never thrown. */
export const startUpdate = (asset: string | null = null) =>
  ask(asset === null ? null : [asset]);

async function ask(assets: string[] | null): Promise<void> {
  if (!update.available) return;
  waiting.push(assets);
  if (update.running) return;
  while (waiting.length > 0) {
    const asked = waiting.splice(0);
    const isAll = asked.includes(null);
    await run(isAll ? null : asked.flatMap((assets) => assets ?? []));
  }
}

async function run(assets: string[] | null): Promise<void> {
  Object.assign(update, { running: true, done: 0, total: 0, failures: [] });
  const failures: UpdateFailure[] = [];
  let offline = 0;
  holdAlerts(true);
  try {
    const all = await api.updateSteps(settings.currency);
    const isAsked = (step: UpdateStep) =>
      step.kind === "prices" && assets?.includes(step.asset);
    // The coins share one step. An asset with a step of its own is not one of them.
    const mayBeCoins =
      !assets || all.filter(isAsked).length < new Set(assets).size;
    const steps = all.filter((step) => {
      if (step.kind === "coins") return mayBeCoins;
      return step.kind === "rates" || !assets || isAsked(step);
    });
    // Without any asset, only the rates were asked for.
    update.nothing = all.length === 0 && assets?.length !== 0;
    update.total = steps.length;
    for (const step of steps) {
      const failed = await api.runUpdateStep(step, settings.currency);
      failures.push(...failed);
      const isOffline = failed.some(({ error }) => error.code === "offline");
      offline = isOffline ? offline + 1 : 0;
      update.done += 1;
      if (offline === MAX_OFFLINE) break;
    }
    if (!assets && offline === 0 && steps.length > 0) {
      settings.updated = now();
      settings.incomplete = failures.length > 0;
      saveSettings();
    }
    holdAlerts(false);
    await reload();
  } catch (error) {
    holdAlerts(false);
    await checkAlerts();
    const known = isAppError(error) ? error : { code: "database" as const };
    failures.push({ asset: null, error: known });
  }
  Object.assign(update, { running: false, failures });
  update.revision += 1;
}
