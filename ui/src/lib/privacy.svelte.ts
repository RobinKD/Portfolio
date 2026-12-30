/** Whether amounts are hidden on this device, so that the screen can be shown to others. */
const KEY = "hideAmounts";

export const privacy = $state({ hidden: localStorage.getItem(KEY) === "yes" });

export function hideAmounts(hidden: boolean): void {
  privacy.hidden = hidden;
  localStorage.setItem(KEY, hidden ? "yes" : "no");
}
