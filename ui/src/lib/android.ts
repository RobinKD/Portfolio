/** What only the Android application has: `MainActivity` adds it to the page. */
declare global {
  interface Window {
    systemBars?: { show: (isDark: boolean) => void };
  }
}

/** `alertChecks` is described with the checks in the background. */
export const isAndroid = () => window.alertChecks !== undefined;

/** Gives the bars of Android the theme of the page, which can differ from the system's. */
export function showSystemBars(isDark: boolean): void {
  window.systemBars?.show(isDark);
}
