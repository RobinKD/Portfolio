import type {
  CashBalance,
  NetWorth,
  OldRate,
  Overview,
  Performance,
  Point,
  Series,
} from "./api";
import { formatMoney, isSome } from "./format";
import { language, settings } from "./settings.svelte";
import { assetName, dateText, entities, errorText, t } from "./state.svelte";

/** More names than this are only counted. */
const MAX_NAMES = 3;

/** The name of an amount that counts over the chosen period, which it tells. */
export const netGainName = () =>
  t().overview.netGain(t().overview.ofPeriod[settings.period]);
export const returnName = () =>
  t().overview.returnPercent(t().overview.ofPeriod[settings.period]);

/** The names of the unrealised gain and of its return, which count since a purchase, a short sale or both. */
export function sinceNames(results: Performance[]): {
  gain: string;
  percent: string;
} {
  const texts = t().overview;
  const isShort = results.some(({ short }) => isSome(short.sold));
  if (!isShort)
    return { gain: texts.unrealisedGain, percent: texts.unrealisedPercent };
  return results.every(
    ({ investedCapital, short }) =>
      isSome(short.sold) && !isSome(investedCapital),
  )
    ? { gain: texts.shortGain, percent: texts.shortPercent }
    : { gain: texts.mixedGain, percent: texts.mixedPercent };
}

/** Since what the unrealised gain of a result counts, in short. */
export function sinceText({ investedCapital, short }: Performance): string {
  const { held, short: sold, mixed } = t().overview.since;
  if (!isSome(short.sold)) return held;
  return isSome(investedCapital) ? mixed : sold;
}

/** What to know about the values of a chart. With several assets, those with an old price are named. */
export function seriesNotes(
  { step, points, uncertain, old, oldRates }: Series<unknown>,
  several: boolean,
): string[] {
  const { chart, overview } = t();
  const missing = points.filter(isMissing).length;
  const oldOnes = [...new Set(points.flatMap((point) => point.old ?? []))];
  return [
    uncertain && overview.uncertain,
    oldText(old, several),
    ...oldRateNotes(oldRates),
    oldOnes.length > 0 &&
      (several ? chart.dashes(firstOf(oldOnes.map(assetName))) : chart.oldGaps),
    missing > 0 && missing < points.length && chart.gaps,
    step > 1 && chart.step(step),
  ].filter((note) => typeof note === "string");
}

/** Nothing is known of this day: an old price is something else. */
const isMissing = ({ value, old }: Point<unknown>) => value === null && !old;

/** For each day of a chart, the assets without a recent price. */
export function dayRemarks(
  points: Point<unknown>[],
  several: boolean,
): string[] {
  const { chart, overview } = t();
  return points.map(({ old }) => {
    if (!old) return "";
    return several
      ? overview.oldPrice(firstOf(old.map(assetName)))
      : chart.noRecent;
  });
}

/** The old prices of what a total counts now. */
export const oldPriceNotes = (old: Series<unknown>["old"]) =>
  [oldText(old, true)].filter((note) => note !== false);

/** The old prices that the gains and returns of a period count from. */
export function openingNotes(
  old: Series<unknown>["oldOpening"],
  several: boolean,
): string[] {
  const { overview } = t();
  const [first] = old;
  if (!first) return [];
  const text = several
    ? namesOf(old.map(({ asset, date }) => ({ name: assetName(asset), date })))
    : dateText(first.date);
  return [overview.oldOpening(text)];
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

const lacksData = (worth: NetWorth) =>
  "error" in worth && worth.error.code === "missing_data";

/** The balances of an account, and what to know about them. */
export const cashNotes = (balances: CashBalance[]) =>
  balances.length === 0
    ? []
    : [
        t().cash.of(balances.map(shortText).join(", ")),
        ...negativeNotes(balances),
      ];

/** The cash and the net worth of an account, under its name. The total explains the estimates. */
export function worthNotes(
  balances: CashBalance[],
  worth: NetWorth | null,
): string[] {
  if (balances.length === 0) return [];
  const { cash, worth: texts } = t();
  const total =
    worth === null || lacksData(worth)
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

/** Old exchange rates a result uses, from the last day. */
export function oldRateNotes(old: OldRate[]): string[] {
  if (old.length === 0) return [];
  const { overview } = t();
  const texts = old
    .toReversed()
    .map(({ on, rate }) => overview.oldRate(dateText(rate), dateText(on)));
  return [overview.oldRates(firstOf(texts))];
}

/** The first names with their dates, and the number of the others. */
const namesOf = (values: { name: string; date: string }[]) =>
  firstOf(values.map(({ name, date }) => t().withUnit(name, dateText(date))));

export function firstOf(texts: string[]): string {
  const first = texts.slice(0, MAX_NAMES).join(", ");
  const others = texts.length - MAX_NAMES;
  return others > 0 ? t().overview.andOthers(first, others) : first;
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
