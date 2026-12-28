import type { CashBalance, NetWorth, Overview, Series } from "./api";
import { formatMoney } from "./format";
import { language, settings } from "./settings.svelte";
import { assetName, dateText, entities, errorText, t } from "./state.svelte";

/** More names than this are only counted. */
const MAX_NAMES = 3;

/** What to know about the values of a chart. With several assets, those with an old price are named. */
export function seriesNotes(
  { step, points, uncertain, old }: Series<unknown>,
  several: boolean,
): string[] {
  const { chart, overview } = t();
  const missing = points.filter((point) => point.value === null).length;
  return [
    uncertain && overview.uncertain,
    oldText(old, several),
    missing > 0 && missing < points.length && chart.gaps,
    step > 1 && chart.step(step),
  ].filter((note) => typeof note === "string");
}

export function balanceText(balance: CashBalance): string {
  const { amount, currency, tooLarge, disputed } = balance;
  if (disputed !== null) return t().cash.disputed(currency, dateText(disputed));
  if (tooLarge) return t().cash.tooLarge(currency);
  return amount === null
    ? t().cash.missingRate(currency)
    : formatMoney(amount, currency, language());
}

const negativeNotes = (balances: CashBalance[]) =>
  balances.some(({ negative }) => negative) ? [t().cash.negative] : [];

/** What to know about the computed balances of an account. */
export function balanceNotes(balances: CashBalance[]): string[] {
  const { cash } = t();
  return [
    ...negativeNotes(balances),
    balances.some(({ estimated }) => estimated) && cash.estimated,
  ].filter((note) => typeof note === "string");
}

const shortText = (balance: CashBalance) =>
  balance.estimated && balance.amount !== null
    ? t().cash.estimate(balanceText(balance))
    : balanceText(balance);

const isMissing = (worth: NetWorth) =>
  "error" in worth && worth.error.code === "missing_data";

/** The cash and the net worth of an account, under its name. The total explains the estimates. */
export function worthNotes(
  balances: CashBalance[],
  worth: NetWorth | null,
): string[] {
  if (balances.length === 0) return [];
  const { cash, worth: texts } = t();
  const total =
    worth === null || isMissing(worth)
      ? t().overview.incomplete
      : "worth" in worth
        ? formatMoney(worth.worth.total, settings.currency, language())
        : errorText(worth.error);
  return [
    cash.of(balances.map(shortText).join(", ")),
    texts.of(total),
    ...negativeNotes(balances),
  ];
}

/** The manual items a net worth counts with an old value. */
export function oldItemNotes(old: Overview["oldItems"]): string[] {
  if (old.length === 0) return [];
  const itemName = (id: string) =>
    entities.items.find((item) => item.id === id)?.name ?? "?";
  const values = old.map(({ item, date }) => ({ name: itemName(item), date }));
  return [t().property.oldValues(namesOf(values))];
}

/** The first names with their dates, and the number of the others. */
function namesOf(values: { name: string; date: string }[]): string {
  const names = values
    .slice(0, MAX_NAMES)
    .map(({ name, date }) => t().withUnit(name, dateText(date)))
    .join(", ");
  const others = values.length - MAX_NAMES;
  return others > 0 ? t().overview.andOthers(names, others) : names;
}

function oldText(
  old: Series<unknown>["old"],
  several: boolean,
): string | false {
  const { overview } = t();
  const [first] = old;
  if (!first) return false;
  if (!several) return overview.oldPrice(dateText(first.date));
  const prices = old.map(({ asset, date }) => ({
    name: assetName(asset),
    date,
  }));
  return overview.oldPrices(namesOf(prices));
}
