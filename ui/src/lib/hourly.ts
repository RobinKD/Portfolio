/** Checks of the alerts by the core while the window is open, on Linux: `linux/open.rs`. */
import { isAndroid } from "./android";
import { api } from "./api";
import { settings } from "./settings.svelte";
import { reload } from "./state.svelte";
import { update } from "./update.svelte";

/** How long what is on screen can take to be computed again. */
const SETTLED_MS = 3000;

/** Tells the core what the user wants. To call again when it changes. */
export function followHourly(): void {
  if (!update.available || isAndroid()) return;
  // Without an answer, nothing is checked by itself: the page still checks after each change.
  const follow = (hasPrices: boolean) => void show(hasPrices);
  api.followChecks(settings.automatic === "on", follow).catch(() => undefined);
}

/** Shows what is new everywhere. Forms keep what is typed in them. */
async function show(hasPrices: boolean): Promise<void> {
  keepPlace();
  if (hasPrices) update.pricesChecked = new Date().toISOString();
  await reload().catch(() => undefined);
  update.checked += 1;
}

/**
 * What the user reads stays where it is when an alert appears above it. At the top of the page, the
 * alert is what there is to read.
 */
function keepPlace(): void {
  const main = document.querySelector("main");
  if (!main || scrollY === 0) return;
  const read = [...main.querySelectorAll("*")].find((element) => {
    const { top, height } = element.getBoundingClientRect();
    return top >= 0 && height > 0 && !element.closest("dialog");
  });
  if (!read) return;
  const placeOf = () => read.getBoundingClientRect().top + scrollY;
  let place = placeOf();
  const root = document.documentElement.style;
  // Web engines that do it by themselves would move it twice.
  root.setProperty("overflow-anchor", "none");
  const observer = new ResizeObserver(() => {
    if (!read.isConnected) return;
    const moved = placeOf() - place;
    place += moved;
    if (moved !== 0) scrollBy(0, moved);
  });
  observer.observe(main);
  setTimeout(() => {
    observer.disconnect();
    root.removeProperty("overflow-anchor");
  }, SETTLED_MS);
}
