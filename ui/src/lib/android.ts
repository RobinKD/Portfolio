import { api } from "./api";

/** What only the Android application has: `MainActivity` adds it to the page. */
declare global {
  interface Window {
    systemBars?: { show: (isDark: boolean) => void };
    /** Opens the page of CNN in the browser, and tells whether there is one. */
    moodPage?: { open: () => boolean };
  }
}

/** `alertChecks` is described with the checks in the background. */
export const isAndroid = () => window.alertChecks !== undefined;

/** Opens the page of CNN about the mood of the market in the browser of the user. */
export async function openMoodPage(): Promise<void> {
  if (!window.moodPage) await api.openFearAndGreed();
  else if (!window.moodPage.open())
    throw Object.assign(new Error(), { code: "no_browser" });
}

/** Gives the bars of Android the theme of the page, which can differ from the system's. */
export function showSystemBars(isDark: boolean): void {
  window.systemBars?.show(isDark);
}
