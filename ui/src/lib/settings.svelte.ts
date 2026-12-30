/** Preferences of this device, remembered by the web engine in the application's data folder. */
import { CURRENCIES, type Currency, type PeriodKind, PERIODS } from "./api";
import { type Language, today } from "./format";

export const LANGUAGE_CHOICES = ["system", "fr", "en"] as const;
export const AUTOMATIC_CHOICES = ["on", "off"] as const;
export const THEME_CHOICES = ["system", "light", "dark"] as const;
/** `accepted` when the user was asked: these checks then follow the automatic updates. */
export const BACKGROUND_CHOICES = ["unasked", "accepted", "on", "off"] as const;
/** How the rows of the holdings tell a gain. */
export const GAIN_CHOICES = ["percent", "money"] as const;
export const TRANSACTION_VIEWS = ["calendar", "list"] as const;

const KEY = "settings";

const DEFAULTS = {
  language: "system" as (typeof LANGUAGE_CHOICES)[number],
  theme: "system" as (typeof THEME_CHOICES)[number],
  currency: "EUR" as Currency,
  /** Whether prices are updated when the application opens. */
  automatic: "on" as (typeof AUTOMATIC_CHOICES)[number],
  /** Whether the analysis shows the mood of the market, which needs a request of its own. */
  mood: "off" as (typeof AUTOMATIC_CHOICES)[number],
  /** Whether alerts are checked while the application is closed. */
  background: "unasked" as (typeof BACKGROUND_CHOICES)[number],
  /** UTC time of the last update that reached the sources, or nothing. */
  updated: "",
  /** Whether that update could not get everything. */
  incomplete: false,
  /** Listings without history, from the last update of each asset, with the name of the source. */
  onlyCurrent: {} as Record<string, { symbol: string; name: string }>,
  /** Symbols of those the user chose to keep: the updates no longer tell them. */
  keptListings: [] as string[],
  /** The account the overview and the transactions show, or an empty text for all of them. */
  account: "",
  /** The asset the portfolio is compared with, or an empty text for none. */
  index: "",
  /** What to invest each month, as it was typed, or an empty text. One amount for each currency. */
  goals: { EUR: "", USD: "" } as Record<Currency, string>,
  period: "all" as PeriodKind,
  /** Custom period. */
  start: `${today().slice(0, 4)}-01-01`,
  end: today(),
  /** Empty until the user switched it once: a hint then tells how, and it is in percent. */
  gains: "" as (typeof GAIN_CHOICES)[number] | "",
  /** How the transactions are shown. */
  transactions: "calendar" as (typeof TRANSACTION_VIEWS)[number],
};

export const settings = $state(load());

export function saveSettings(): void {
  localStorage.setItem(KEY, JSON.stringify(settings));
}

/** How the gains are shown once one of them is touched. */
export const otherGains = () =>
  (settings.gains || "percent") === "percent" ? "money" : "percent";

export function switchGains(): void {
  settings.gains = otherGains();
  saveSettings();
}

export function language(): Language {
  if (settings.language !== "system") return settings.language;
  return navigator.language.toLowerCase().startsWith("fr") ? "fr" : "en";
}

/** Reads the stored values, with the default for any that is missing or unknown. */
function load(): typeof DEFAULTS {
  const stored = readStored(KEY);
  const pick = <T extends string>(choices: readonly T[], key: string, or: T) =>
    choices.find((choice) => choice === stored[key]) ?? or;
  const day = (key: string, or: string) => {
    const value = stored[key];
    return typeof value === "string" && /^\d{4}-\d\d-\d\d$/.test(value)
      ? value
      : or;
  };
  return {
    language: pick(LANGUAGE_CHOICES, "language", DEFAULTS.language),
    theme: pick(THEME_CHOICES, "theme", DEFAULTS.theme),
    currency: pick(CURRENCIES, "currency", DEFAULTS.currency),
    automatic: pick(AUTOMATIC_CHOICES, "automatic", DEFAULTS.automatic),
    mood: pick(AUTOMATIC_CHOICES, "mood", DEFAULTS.mood),
    background: pick(BACKGROUND_CHOICES, "background", DEFAULTS.background),
    updated: typeof stored["updated"] === "string" ? stored["updated"] : "",
    incomplete: stored["incomplete"] === true,
    onlyCurrent: listings(stored["onlyCurrent"]),
    keptListings: [stored["keptListings"]]
      .flat()
      .filter((symbol) => typeof symbol === "string"),
    account: typeof stored["account"] === "string" ? stored["account"] : "",
    index: typeof stored["index"] === "string" ? stored["index"] : "",
    goals: goals(stored["goals"]),
    period: pick(PERIODS, "period", DEFAULTS.period),
    start: day("start", DEFAULTS.start),
    end: day("end", DEFAULTS.end),
    gains: pick(["", ...GAIN_CHOICES], "gains", DEFAULTS.gains),
    transactions: pick(
      TRANSACTION_VIEWS,
      "transactions",
      DEFAULTS.transactions,
    ),
  };
}

function goals(stored: unknown): typeof DEFAULTS.goals {
  const { EUR, USD } = Object(stored) as Record<string, unknown>;
  const text = (value: unknown) => (typeof value === "string" ? value : "");
  return { EUR: text(EUR), USD: text(USD) };
}

function listings(stored: unknown): typeof DEFAULTS.onlyCurrent {
  const isListing = (
    value: unknown,
  ): value is { symbol: string; name: string } =>
    typeof value === "object" &&
    value !== null &&
    ["symbol", "name"].every(
      (key) => typeof (value as Record<string, unknown>)[key] === "string",
    );
  const found: typeof DEFAULTS.onlyCurrent = {};
  for (const [asset, value] of Object.entries({ ...(stored as object) }))
    if (isListing(value)) found[asset] = value;
  return found;
}

/** What is remembered under this key, or nothing if it cannot be read. */
export function readStored(key: string): Record<string, unknown> {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(key) ?? "{}");
    return { ...(value as object) };
  } catch {
    return {};
  }
}
