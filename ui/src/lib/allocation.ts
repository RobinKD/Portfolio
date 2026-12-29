/** What the portfolio is made of: answers of the core, and how they are named and drawn. */
import type { OldRate, Overview } from "./api";
import type { AppError } from "./errors";
import { accountName, assetName, entities, t } from "./state.svelte";
import { tagName } from "./tags";

export const BASES = ["holdings", "net_worth"] as const;
export type Base = (typeof BASES)[number];

export const GROUPINGS = [
  "asset",
  "kind",
  "account",
  "currency",
  "tag",
] as const;
export type Grouping = (typeof GROUPINGS)[number];

export interface Group {
  kind: Grouping | "cash" | "item" | "items" | "untagged" | "others";
  id: string | null;
  value: string;
  /** In percent. `null` if nothing is worth anything. */
  share: string | null;
  /** Since the purchase. `null` if it is unknown, or with something else than units. */
  returnPercent: string | null;
  assets: string[];
  /** Those it is in. */
  accounts: string[];
}

export interface Groups {
  /** From the largest. */
  all: Group[];
  /** The smallest ones as one group, if there are many. */
  others: Group | null;
}

export interface Allocation extends Record<Exclude<Grouping, "tag">, Groups> {
  /** An asset counts whole in each of its tags, so nothing adds these up. */
  tag: Group[];
  day: string;
  /** What the shares are of. */
  total: string;
  /** With what is apart: the market value or the net worth of the overview. */
  overall: string;
  /** Units owed count for their gain. */
  shorts: {
    account: string;
    asset: string;
    gain: string;
    buyBackCost: string;
  }[];
  /** Zero or below, like the cash. */
  debts: string;
  negativeCash: string;
  shortExchange: string;
  /** A holding, the cash of an account without an asset, or a manual item. */
  leftOut: {
    account: string | null;
    asset: string | null;
    item: string | null;
    error: AppError;
  }[];
  old: { asset: string; date: string }[];
  oldRates: OldRate[];
  oldItems: Overview["oldItems"];
  estimated: boolean;
  uncertain: boolean;
}

/** Groups to show at first. The core puts the others together from there on. */
export const FIRST_GROUPS = 10;

export const groupsOf = (allocation: Allocation, by: Grouping): Groups =>
  by === "tag" ? { all: allocation.tag, others: null } : allocation[by];

export function shownGroups({ all, others }: Groups, whole: boolean): Group[] {
  return whole
    ? all
    : [...all.slice(0, FIRST_GROUPS), ...(others ? [others] : [])];
}

const itemName = (id: string) =>
  entities.items.find((item) => item.id === id)?.name ?? "?";

/** In the dictionary, by code. */
const lookUp = (names: Record<string, string>, code: string) =>
  names[code] ?? code;

/** `others` is how many groups are together in the last one. */
export function groupName({ kind, id }: Group, others: number): string {
  const { allocation, worth } = t();
  switch (kind) {
    case "asset":
      return assetName(id ?? "");
    case "kind":
      return lookUp(t().assets.kinds, id ?? "");
    case "account":
      return accountName(id ?? "");
    case "currency":
      return lookUp(allocation.currencies, id ?? "");
    case "tag":
      return tagName(id ?? "");
    case "untagged":
      return allocation.untagged;
    case "item":
      return itemName(id ?? "");
    case "cash":
      return worth.cash;
    case "items":
      return worth.property;
    case "others":
      return allocation.others(others);
  }
}

/** What has no known value, each name once. */
export const leftOutNames = ({ leftOut }: Allocation): string[] => [
  ...new Set(
    leftOut.map(({ account, asset, item }) =>
      asset !== null
        ? assetName(asset)
        : item !== null
          ? itemName(item)
          : t().withUnit(t().worth.cash, accountName(account ?? "")),
    ),
  ),
];

/** Steps of the colour of a return. Below half a hundredth, it is shown as zero. */
const FLAT = 0.005;
const STRONG = 10;
export type Step = "loss-2" | "loss-1" | "flat" | "gain-1" | "gain-2";

export function returnStep(percent: string | null): Step {
  const value = Number(percent ?? 0);
  if (!(Math.abs(value) >= FLAT)) return "flat";
  const size = Math.abs(value) >= STRONG ? "2" : "1";
  return `${value < 0 ? "loss" : "gain"}-${size}`;
}
