/** What was just added from anywhere, and whether the chosen account hides it. */
import { chosenAccount } from "./state.svelte";

export interface Saved {
  /** An empty text for what no account holds: it only counts in all of them. */
  account: string;
  date: string;
  /** That of a changed operation, `null` for a new one. */
  id: string | null;
}

/** With the account shown at that moment, until another one is chosen. */
let hidden = $state.raw<(Saved & { shown: string }) | null>(null);

export const elsewhere = () => hidden;

/** Returns whether the chosen account hides it. */
export function rememberSaved(saved: Saved): boolean {
  const shown = chosenAccount();
  const isHidden = shown !== "" && saved.account !== shown;
  hidden = isHidden ? { ...saved, shown } : null;
  return isHidden;
}

export function forgetSaved(): void {
  hidden = null;
}

let follow: ((saved: Saved) => void) | null = null;

/** The section of the operations tells what to do with a new one. Returns what to call when it is left. */
export function followOperations(how: (saved: Saved) => void): () => void {
  follow = how;
  return () => (follow = null);
}

export function tellOperation(saved: Saved): void {
  follow?.(saved);
}

/** For the keyboard, when the button it was on is gone. */
export function focusAdd(): void {
  const add = document.querySelector<HTMLElement>("button.add");
  add?.focus({ preventScroll: true });
  if (add && document.activeElement === add) return;
  // On a phone, the page of an asset hides that button.
  document
    .querySelector<HTMLElement>(".asset-page h1")
    ?.focus({ preventScroll: true });
}
