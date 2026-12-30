/** The sections a phone always shows, on both sides of the button that adds. */
export const MAIN_SECTIONS = ["overview", "transactions", "analysis"] as const;
/** Those a phone shows one step further. */
export const OTHER_SECTIONS = [
  "assets",
  "accounts",
  "property",
  "alerts",
  "settings",
] as const;
export const SECTIONS = [...MAIN_SECTIONS, ...OTHER_SECTIONS];
export type Section = (typeof SECTIONS)[number];
