/**
 * The formats of the forms, of the dialogs that confirm a change, and of prices of the market: they
 * show amounts even if those of the application are hidden.
 */
import * as format from "./format";

const exact =
  <Values extends unknown[]>(write: (...values: Values) => string) =>
  (...values: Values) =>
    format.revealed(() => write(...values));

export const formatGain = exact(format.formatGain);
export const formatHeld = exact(format.formatHeld);
export const formatMoney = exact(format.formatMoney);
export const formatPrice = exact(format.formatPrice);
export const formatQuantity = exact(format.formatQuantity);
export const formatTick = exact(format.formatTick);
