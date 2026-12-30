/** Update of the prices and exchange rates from their sources, one step after the other. */
import { checkAlerts, holdAlerts } from "./alerts.svelte";
import { api, type UpdateFailure, type UpdateStep } from "./api";
import { isAppError } from "./errors";
import { saveSettings, settings } from "./settings.svelte";
import { chosenIndex, entities, reload } from "./state.svelte";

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
  /** Assets whose listing has no history, among those of the last update. */
  onlyCurrent: [] as string[],
  /** Number of updates since the application opened. */
  revision: 0,
  /** Number of merges received from another device. */
  merged: 0,
  /** Number of checks of the core that had something new while the window was open. */
  checked: 0,
  /** Number of changes entered in one of the sections that share a page. */
  entered: 0,
  /** UTC time of the last one that fetched the prices the alerts need, or nothing. */
  pricesChecked: "",
});

/**
 * Makes what calls it run again after each update, each merge from another device, each check of the
 * core and each change entered in another section of the page.
 */
export const afterUpdates = () =>
  update.revision + update.merged + update.checked + update.entered;

/** After something was entered in one section of a page: the others need it too. */
export function refreshSections(): void {
  update.entered += 1;
  void checkAlerts();
}

const now = () => new Date(Date.now()).toISOString();

/**
 * Asked for during an update, which may be past it: some assets and the exchange rates, or `null`
 * for everything.
 */
const waiting: (string[] | null)[] = [];

/** The name of the listing of this asset at its source, if it was found to have no history. */
export function withoutHistory(asset: string): string | null {
  const known = settings.onlyCurrent[asset];
  const isSame = known && entities.links[asset]?.symbol === known.symbol;
  return isSame ? known.name : null;
}

/** The updates no longer tell that this listing has no history. The page of its asset still does. */
export function keepListing(symbol: string): void {
  if (settings.keptListings.includes(symbol)) return;
  settings.keptListings.push(symbol);
  saveSettings();
}

/** Remembers whether the listing of this asset has a history, and returns the other failures. */
function sortOut(step: UpdateStep, failed: UpdateFailure[]): UpdateFailure[] {
  if (step.kind !== "prices") return failed;
  const { asset } = step;
  const symbol = entities.links[asset]?.symbol;
  const [error] = failed.map((failure) => failure.error);
  if (error?.code === "only_current_price" && symbol) {
    settings.onlyCurrent[asset] = { symbol, name: error.name };
    update.onlyCurrent.push(asset);
    return [];
  }
  // A failure says nothing about it.
  // eslint-disable-next-line @typescript-eslint/no-dynamic-delete -- the key is an identifier
  if (!error) delete settings.onlyCurrent[asset];
  return failed;
}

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

/** Shows every amount in the other currency, once an amount is touched. */
export function switchCurrency(): void {
  settings.currency = otherCurrency();
  saveSettings();
  updateRates();
}

export const otherCurrency = () =>
  settings.currency === "EUR" ? "USD" : "EUR";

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
  // The rates alone say nothing new about the prices.
  const onlyRates = assets?.length === 0;
  const failures = onlyRates
    ? update.failures.filter(({ asset }) => asset !== null)
    : [];
  Object.assign(update, {
    running: true,
    done: 0,
    total: 0,
    failures: [...failures],
  });
  if (!onlyRates) update.onlyCurrent = [];
  let offline = 0;
  await holdAlerts(true);
  try {
    // It needs prices since the first transaction.
    const index = chosenIndex()?.id;
    const all = await api.updateSteps(settings.currency, index);
    const isAsked = (step: UpdateStep) =>
      step.kind === "prices" && assets?.includes(step.asset);
    // The coins share one step. An asset with a step of its own is not one of them.
    const mayBeCoins =
      !assets || all.filter(isAsked).length < new Set(assets).size;
    const steps = all.filter((step) => {
      if (step.kind === "coins") return mayBeCoins;
      return step.kind === "rates" || !assets || isAsked(step);
    });
    update.nothing = all.length === 0 && !onlyRates;
    update.total = steps.length;
    for (const step of steps) {
      const answer = await api.runUpdateStep(step, settings.currency, index);
      const failed = sortOut(step, answer);
      failures.push(...failed);
      const isOffline = failed.some(({ error }) => error.code === "offline");
      offline = isOffline ? offline + 1 : 0;
      update.done += 1;
      if (offline === MAX_OFFLINE) break;
    }
    const isWhole = !assets && offline === 0 && steps.length > 0;
    if (isWhole) {
      settings.updated = now();
      settings.incomplete = failures.length > 0;
    }
    saveSettings();
    await holdAlerts(false, isWhole);
    await reload();
  } catch (error) {
    await holdAlerts(false);
    await checkAlerts();
    const known = isAppError(error) ? error : { code: "database" as const };
    failures.push({ asset: null, error: known });
  }
  Object.assign(update, { running: false, failures });
  update.revision += 1;
}
