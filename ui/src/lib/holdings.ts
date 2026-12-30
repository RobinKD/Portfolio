/** The rows of the holdings: one for each asset, whatever the number of its accounts. */
import type {
  AssetTotal,
  Currency,
  Holding,
  Outcome,
  Overview,
  Performance,
} from "./api";
import {
  formatGain,
  formatHeld,
  formatMoney,
  formatPercent,
  isSome,
} from "./format";
import { oldRateNotes, sinceNames } from "./notes";
import { privacy } from "./privacy.svelte";
import { language, settings } from "./settings.svelte";
import { accountName, assetName, dateText, errorText, t } from "./state.svelte";

/** A result to open, with what the user reads first. */
export interface ResultRow {
  key: string;
  name: string;
  /** Next to the name. */
  badge?: string | undefined;
  detail: string;
  /** What to know about the result, such as an old price. */
  notes: string[];
  outcome: Outcome;
}

export interface AssetRow extends ResultRow {
  asset: string;
  holdings: Holding[];
}

/** More missing data than this is only counted: the page lists all of it above. */
const MAX_MISSING = 3;

const texts = () => t().overview;
const units = (quantity: string) => formatHeld(quantity, language());
const heldUnits = (quantity: string) => {
  // Hidden, the singular would tell that there is one.
  const count = privacy.hidden ? Infinity : Number(quantity);
  // French has no plural below two.
  const isOne = language() === "fr" ? count < 2 : count === 1;
  return texts().units(units(quantity), isOne);
};

/** Whether there is something to sell or to buy back. */
export const isHeld = (
  holding: Holding,
): holding is Holding & { quantity: string } =>
  holding.quantity !== null && isSome(holding.quantity);

export const ratesOf = (outcome: Outcome) =>
  "error" in outcome ? [] : oldRateNotes(outcome.performance.oldRates);

/** What was sold short is no invested capital: it is told under the name. */
export function shortNotes(outcome: Outcome): string[] {
  if ("error" in outcome) return [];
  const { sold, buyBackCost } = outcome.performance.short;
  const money = (value: string) =>
    formatMoney(value, settings.currency, language());
  return isSome(sold)
    ? [texts().shortNote(money(sold), money(buyBackCost))]
    : [];
}

/** The notes of a total: it is as uncertain as what it adds up. */
export function totalNotes(
  { splits }: Overview,
  holdings: Holding[],
): string[] {
  const assets = new Set(splits.map((split) => split.asset));
  return holdings.some(({ asset }) => assets.has(asset))
    ? [texts().uncertain]
    : [];
}

/** What makes the result of a holding less certain, but its rates, which its details list. */
function warnings({ price, oldOpening }: Holding): string[] {
  return [
    price?.old && texts().oldPrice(dateText(price.date)),
    oldOpening && texts().oldOpening(dateText(oldOpening)),
  ].filter((note) => typeof note === "string");
}

/** For the details of a holding, with the day of its price. */
export function detailNotes(holding: Holding, overview: Overview): string[] {
  const { price } = holding;
  return [
    ...(price && !price.old ? [texts().priceOf(dateText(price.date))] : []),
    ...warnings(holding),
    ...totalNotes(overview, [holding]),
  ];
}

/** Why there is no result: the data that is missing, by name. */
export function whyNot(outcome: Outcome): string {
  if (!("error" in outcome)) return "";
  const { error } = outcome;
  if (error.code !== "missing_data") return errorText(error);
  const names = error.missing.map((item) =>
    item.kind === "price"
      ? texts().missingPrice(assetName(item.asset), dateText(item.date))
      : texts().missingRate(dateText(item.date)),
  );
  // Without any rate, each day with a purchase misses one.
  const first = names.slice(0, MAX_MISSING).join(" ; ");
  const others = names.length - MAX_MISSING;
  return others > 0 ? texts().andOthers(first, others) : first;
}

/** The accounts that lack something, with what. */
function gaps(holdings: Holding[]): string[] {
  const accounts = new Map<string, string[]>();
  for (const { account, outcome } of holdings) {
    const why = whyNot(outcome);
    if (why)
      accounts.set(why, [...(accounts.get(why) ?? []), accountName(account)]);
  }
  return [...accounts].map(([why, names]) =>
    t().actions.of(names.join(", "), why),
  );
}

/** The row of one holding, under the name of its asset or of its account. */
export function holdingRow(
  holding: Holding,
  overview: Overview,
  byAccount = false,
): ResultRow {
  const { account, asset, quantity, short, outcome } = holding;
  const held =
    quantity === null
      ? ""
      : short
        ? texts().owedUnits(units(quantity))
        : heldUnits(quantity);
  const place = byAccount ? "" : accountName(account);
  return {
    key: `${account} ${asset}`,
    name: byAccount ? accountName(account) : assetName(asset),
    badge: short ? texts().short : undefined,
    detail: [place, held].filter(Boolean).join(", "),
    notes: [
      ...shortNotes(outcome),
      ...warnings(holding),
      ...ratesOf(outcome),
      ...totalNotes(overview, [holding]),
    ],
    outcome,
  };
}

/** Only for the order: what the user reads is never rounded. Without a result, it comes last. */
const valueOf = ({ outcome }: ResultRow) =>
  "error" in outcome ? -Infinity : Number(outcome.performance.marketValue);

export function sorted<Row extends ResultRow>(rows: Row[]): Row[] {
  return rows.toSorted((a, b) => {
    const [first, second] = [valueOf(a), valueOf(b)];
    return first === second ? 0 : second - first;
  });
}

/** Units held and units owed do not add up: both are then only under the name. */
export function unitsOf({ held, owed }: AssetTotal) {
  if (held === null || owed === null) return {};
  if (!isSome(owed)) return { quantity: held };
  return isSome(held) ? {} : { quantity: owed, short: true };
}

function sharedRow(holdings: Holding[], overview: Overview): ResultRow | null {
  const [first] = holdings;
  const total = overview.assets.find(({ asset }) => asset === first?.asset);
  if (!total) return null;
  const { asset, outcome, held, owed } = total;
  const parts = [
    held !== null && isSome(held) && heldUnits(held),
    owed !== null && isSome(owed) && texts().owedUnits(units(owed)),
  ].filter((part) => typeof part === "string");
  const notes = [
    ...shortNotes(outcome),
    ...gaps(holdings),
    ...holdings.flatMap(warnings),
    ...ratesOf(outcome),
    ...totalNotes(overview, holdings),
  ];
  // One that closed it during the period is only in the details.
  const open = holdings.filter(
    ({ quantity }) => quantity === null || isSome(quantity),
  );
  const [only] = open;
  const place =
    open.length === 1 && only
      ? accountName(only.account)
      : open.length > 1 && texts().accounts(open.length);
  return {
    key: asset,
    name: assetName(asset),
    badge: holdings.some(({ short }) => short) ? texts().short : undefined,
    detail: [place, ...parts].filter(Boolean).join(", "),
    notes: [...new Set(notes)],
    outcome,
  };
}

/** From the largest value. The core gives the totals: nothing is added up here. */
export function assetRows(overview: Overview): AssetRow[] {
  const byAsset = new Map<string, Holding[]>();
  for (const holding of overview.holdings) {
    const { asset } = holding;
    byAsset.set(asset, [...(byAsset.get(asset) ?? []), holding]);
  }
  const rows = [...byAsset].flatMap(([asset, holdings]): AssetRow[] => {
    const shared = holdings.length > 1 && sharedRow(holdings, overview);
    if (shared) return [{ ...shared, asset, holdings }];
    return holdings.map((holding) => ({
      ...holdingRow(holding, overview),
      asset,
      holdings: [holding],
    }));
  });
  return sorted(rows);
}

/** The name of the gain of a row, whose amounts are touched to switch it. */
export const gainName = (performance: Performance, as: "percent" | "money") =>
  sinceNames([performance])[as === "percent" ? "percent" : "gain"];

export function gainText(
  { unrealisedPercent, unrealisedGain }: Performance,
  as: "percent" | "money",
  currency: Currency,
): string {
  if (as === "money") return formatGain(unrealisedGain, currency, language());
  return unrealisedPercent === null
    ? "–"
    : formatPercent(unrealisedPercent, language());
}
