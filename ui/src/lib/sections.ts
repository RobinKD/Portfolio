/** The sections a phone always shows. Its bar has room for them and for "more". */
export const MAIN_SECTIONS = [
  "overview",
  "transactions",
  "assets",
  "accounts",
] as const;
/** Those a phone shows one step further. */
export const OTHER_SECTIONS = [
  "analysis",
  "alerts",
  "property",
  "rates",
  "settings",
] as const;
export const SECTIONS = [...MAIN_SECTIONS, ...OTHER_SECTIONS];
export type Section = (typeof SECTIONS)[number];
