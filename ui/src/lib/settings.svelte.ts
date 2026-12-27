/** Preferences of this device, remembered by the web engine in the application's data folder. */
import type { Language } from "./format";

export const LANGUAGE_CHOICES = ["system", "fr", "en"] as const;
export const THEME_CHOICES = ["system", "light", "dark"] as const;

const KEY = "settings";

const DEFAULTS = {
  language: "system" as (typeof LANGUAGE_CHOICES)[number],
  theme: "system" as (typeof THEME_CHOICES)[number],
};

export const settings = $state(load());

export function saveSettings(): void {
  localStorage.setItem(KEY, JSON.stringify(settings));
}

export function language(): Language {
  if (settings.language !== "system") return settings.language;
  return navigator.language.toLowerCase().startsWith("fr") ? "fr" : "en";
}

/** Reads the stored values, with the default for any that is missing or unknown. */
function load(): typeof DEFAULTS {
  const stored = readStored();
  const pick = <T extends string>(choices: readonly T[], key: string, or: T) =>
    choices.find((choice) => choice === stored[key]) ?? or;
  return {
    language: pick(LANGUAGE_CHOICES, "language", DEFAULTS.language),
    theme: pick(THEME_CHOICES, "theme", DEFAULTS.theme),
  };
}

function readStored(): Record<string, unknown> {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return { ...(value as object) };
  } catch {
    return {};
  }
}
