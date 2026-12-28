/** Texts about alerts. */
import type { AlertRead, AlertRule, AlertStatus } from "./api";
import { formatMoney, formatPercent, formatPrice, formatShare } from "./format";
import { language, settings } from "./settings.svelte";
import { assetName, dateText, t } from "./state.svelte";

/** What an alert asks for, with a name if this device does not have its asset. */
export function ruleText(rule: AlertRule, name?: string): string {
  const { kind, side, asset, threshold, currency } = rule;
  const shown =
    kind === "price" || kind === "value"
      ? formatPrice(threshold, currency ?? settings.currency, language())
      : formatShare(threshold, language());
  const text = t().alerts.rules[kind][side](shown);
  return asset === null ? text : t().actions.of(name ?? assetName(asset), text);
}

/** The rule in units of today. */
export function currentRule({ alert, adjusted }: AlertStatus): AlertRule {
  return { ...alert, threshold: adjusted ?? alert.threshold };
}

export function valueText(
  { kind, currency }: Pick<AlertRule, "kind" | "currency">,
  value: string,
): string {
  if (kind === "price")
    return formatPrice(value, currency ?? settings.currency, language());
  if (kind === "value")
    return formatMoney(value, currency ?? settings.currency, language());
  return formatPercent(value, language());
}

export function uncheckedText({
  reason,
  asset,
  date,
}: Extract<AlertRead, { unchecked: unknown }>["unchecked"]): string {
  const name = asset === null ? "" : assetName(asset);
  const day = date === null ? "" : dateText(date);
  return t().alerts.unchecked[reason](name, day);
}

/** Paused, not checked and why, reached since a day, or armed. */
export function stateText({ alert, now, reachedOn }: AlertStatus): string {
  const texts = t().alerts;
  if (alert.paused) return texts.paused;
  if ("unchecked" in now) return texts.notChecked(uncheckedText(now.unchecked));
  if (!now.reading.reached) return texts.armed;
  return reachedOn ? texts.reached(dateText(reachedOn)) : texts.reachedNow;
}
