/** What the user entered in the FIRE simulator, remembered on this device as it was typed. */
import { CURRENCIES, type Currency } from "./api";
import { readStored } from "./settings.svelte";

const KEY = "fire";

/** Empty until the user enters them: nothing is guessed. */
const NO_AMOUNTS = { start: "", saving: "", expenses: "" };
const DEFAULTS = {
  withdrawalRate: "4",
  annualReturn: "5",
  inflation: "2",
};
/** For the demo: round figures, easy to follow. */
const EXAMPLE = { start: "50000", saving: "1000", expenses: "24000" };

type Amounts = typeof NO_AMOUNTS;

export const fire = $state(readFire());

export function saveFire(): void {
  localStorage.setItem(KEY, JSON.stringify(fire));
}

/** Fills in the amounts, unless the user already entered something in this demo. */
export function showExample(): void {
  if (localStorage.getItem(KEY) !== null) return;
  for (const currency of CURRENCIES) fire.amounts[currency] = { ...EXAMPLE };
}

/** Reads the stored entries, with the default for any that is missing or malformed. */
export function readFire() {
  const stored = readStored(KEY);
  const amounts = Object(stored["amounts"]) as Record<string, unknown>;
  // An amount is not converted when another currency is displayed: each one has its own.
  const amountsIn = (currency: Currency): Amounts =>
    texts(Object(amounts[currency]) as object, NO_AMOUNTS);
  return {
    amounts: { EUR: amountsIn("EUR"), USD: amountsIn("USD") },
    rates: texts(Object(stored["rates"]) as object, DEFAULTS),
    /** Whether goods such as a home count in the starting wealth. */
    goods: stored["goods"] !== false,
  };
}

/** The stored texts, with the default of any that is missing. */
function texts<T extends Record<string, string>>(stored: object, or: T): T {
  const known = Object.entries(stored).filter(
    ([key, value]) => key in or && typeof value === "string",
  );
  return { ...or, ...Object.fromEntries(known) };
}
