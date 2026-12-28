/** Checks of the alerts by the core while the window is open, on Linux: `linux/open.rs`. */
import { isAndroid } from "./android";
import { api } from "./api";
import { settings } from "./settings.svelte";
import { reload } from "./state.svelte";
import { update } from "./update.svelte";

/** How long what is on screen can take to be computed again. */
const SETTLED_MS = 3000;
/** How long after a movement of the pointer or a key the user may still be about to press something. */
const STILL_MS = 2000;

/** Time of the last one. */
let touched = -Infinity;
const touch = () => (touched = performance.now());

/** Tells the core what the user wants. To call again when it changes. */
export function followHourly(): (() => void) | undefined {
  if (!update.available || isAndroid()) return;
  // Without an answer, nothing is checked by itself: the page still checks after each change.
  const follow = (hasPrices: boolean) => void show(hasPrices);
  api.followChecks(settings.automatic === "on", follow).catch(() => undefined);
  const events = ["pointermove", "pointerdown", "keydown"];
  touched = -Infinity;
  for (const event of events) addEventListener(event, touch);
  return () => {
    for (const event of events) removeEventListener(event, touch);
  };
}

/** At the top of the page, an alert pushes down what the user may be about to press. */
async function waitForUser(): Promise<void> {
  while (scrollY === 0 && !document.querySelector("dialog[open]")) {
    const wait = touched + STILL_MS - performance.now();
    if (wait <= 0) return;
    await new Promise((resolve) => setTimeout(resolve, wait));
  }
}

/** Shows what is new everywhere. Forms keep what is typed in them. */
async function show(hasPrices: boolean): Promise<void> {
  const time = new Date().toISOString();
  await waitForUser();
  keepPlace();
  if (hasPrices) update.pricesChecked = time;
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
