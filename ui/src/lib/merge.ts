/** Texts about what a merge changes. */
import type { MergeChange } from "./api";
import * as exact from "./exact";
import {
  formatMoney,
  formatNumber,
  formatPrice,
  formatQuantity,
  revealed,
} from "./format";
import { ruleText } from "./rules";
import { language } from "./settings.svelte";
import {
  accountName,
  assetName,
  dateText,
  listingText,
  momentText,
  originText,
  t,
} from "./state.svelte";

/** A field of an entry, with its value before and after. */
export interface Difference {
  label: string;
  old: string;
  new: string;
}

type Field = [label: string, text: string | null];

/** What tells an entry from the others: its type, what it belongs to, and its day. */
export function changeTitle(change: MergeChange): string {
  const entity = change.new ?? change.old;
  const names = [...change.names];
  if (change.kind === "alert" && entity && "side" in entity)
    names.push(t().alerts.kinds[entity.kind]);
  if (entity && "name" in entity) names.push(entity.name);
  if (entity && "date" in entity) names.push(dateText(entity.date));
  return t().actions.of(t().merge.kinds[change.kind], names.join(", "));
}

/**
 * The fields that a replacement changes, or all those of an entry that is deleted or comes back. Their
 * amounts can be hidden unless the user is asked to confirm them.
 */
export function changeFields(
  change: MergeChange,
  isConfirming = false,
): Difference[] {
  const { none } = t().merge;
  // Two amounts are the same once they are hidden: what changed is found without that.
  const exactRows = revealed(() => differences(change));
  const rows = isConfirming ? exactRows : differences(change);
  const isOld = fields(change, "old").length > 0;
  return rows.filter((_, index) => {
    const row = exactRows[index];
    return change.effect === "replaced"
      ? row?.old !== row?.new
      : (isOld ? row?.old : row?.new) !== none;
  });
}

function differences(change: MergeChange): Difference[] {
  const [before, after] = [fields(change, "old"), fields(change, "new")];
  const { none } = t().merge;
  return (after.length > 0 ? after : before).map(([label], index) => ({
    label,
    old: before[index]?.[1] ?? none,
    new: after[index]?.[1] ?? none,
  }));
}

/** The same fields in the same order for each kind. */
function fields(change: MergeChange, side: "old" | "new"): Field[] {
  const texts = t();
  const labels = texts.fields;
  // The entry can belong to something this device does not have yet.
  const owner = (
    id: string,
    kind: "account" | "asset",
    known: (id: string) => string,
  ) => {
    const latest: object = change.new ?? change.old ?? {};
    const isLatest = kind in latest && Reflect.get(latest, kind) === id;
    const name = change.names[kind === "account" ? 0 : change.names.length - 1];
    return isLatest && name !== undefined ? name : known(id);
  };
  switch (change.kind) {
    case "account": {
      const account = change[side];
      if (!account) return [];
      return [
        [labels.name, account.name],
        [labels.currency, account.currency],
      ];
    }
    case "asset": {
      const asset = change[side];
      if (!asset) return [];
      return [
        [labels.name, asset.name],
        [labels.symbol, asset.symbol],
        [labels.kind, texts.assets.kinds[asset.kind]],
        [labels.currency, asset.currency],
      ];
    }
    case "transaction": {
      const trade = change[side];
      if (!trade) return [];
      return [
        [labels.account, owner(trade.account, "account", accountName)],
        [labels.asset, owner(trade.asset, "asset", assetName)],
        [labels.kind, texts.transactions.kinds[trade.kind]],
        [labels.date, momentText(trade.date, trade.time)],
        [labels.quantity, formatQuantity(trade.quantity, language())],
        [
          labels.unit_price,
          formatPrice(trade.unitPrice, trade.priceCurrency, language()),
        ],
        [labels.fee, formatPrice(trade.fee, trade.feeCurrency, language())],
        [labels.note, trade.note],
      ];
    }
    case "income": {
      const income = change[side];
      if (!income) return [];
      const { asset, currency } = income;
      return [
        [labels.account, owner(income.account, "account", accountName)],
        [labels.asset, asset && owner(asset, "asset", assetName)],
        [labels.kind, texts.income.kinds[income.kind]],
        [labels.date, dateText(income.date)],
        [labels.gross, formatPrice(income.gross, currency, language())],
        [labels.tax, formatPrice(income.tax, currency, language())],
        [labels.note, income.note],
      ];
    }
    case "cash": {
      const entry = change[side];
      if (!entry) return [];
      return [
        [labels.account, owner(entry.account, "account", accountName)],
        [labels.kind, texts.cash.kinds[entry.kind]],
        [labels.date, dateText(entry.date)],
        [labels.amount, formatPrice(entry.amount, entry.currency, language())],
        [labels.note, entry.note],
      ];
    }
    case "item": {
      const item = change[side];
      if (!item) return [];
      return [
        [labels.name, item.name],
        [labels.kind, texts.property.kinds[item.kind]],
        [labels.currency, item.currency],
        [labels.note, item.note],
      ];
    }
    case "item_value": {
      const value = change[side];
      if (!value) return [];
      return [
        [labels.value, formatMoney(value.amount, change.currency, language())],
      ];
    }
    case "split": {
      const split = change[side];
      if (!split) return [];
      const { numerator, denominator } = split;
      return [[labels.quantity, texts.market.ratio(numerator, denominator)]];
    }
    case "price": {
      const price = change[side];
      if (!price) return [];
      const text = exact.formatPrice(price.price, change.currency, language());
      return [[labels.price, originText(text, price.fetched)]];
    }
    case "rate": {
      const rate = change[side];
      if (!rate) return [];
      const text = formatNumber(rate.usdPerEur, language());
      return [[labels.rate, originText(text, rate.fetched)]];
    }
    case "alert": {
      const alert = change[side];
      if (!alert) return [];
      const name = alert.asset && owner(alert.asset, "asset", assetName);
      return [
        [labels.condition, ruleText(alert, name ?? undefined)],
        [
          texts.alerts.state,
          alert.paused ? texts.alerts.paused : texts.alerts.active,
        ],
        [labels.note, alert.note],
      ];
    }
    case "tag": {
      const tag = change[side];
      return tag ? [[labels.name, tag.name]] : [];
    }
    case "note": {
      const note = change[side];
      return note ? [[labels.note, note.note]] : [];
    }
    case "link": {
      const listing = change[side];
      return listing ? [[texts.merge.source, listingText(listing)]] : [];
    }
  }
}
