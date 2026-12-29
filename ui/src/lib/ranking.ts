/** The best and worst assets of a period: answers of the core. */
import type { OldRate, Series } from "./api";
import type { AppError } from "./errors";

export const RANKING_ORDERS = ["byGain", "byReturn"] as const;
export type RankingOrder = (typeof RANKING_ORDERS)[number];

export interface Ranked {
  asset: string;
  /** Units sold short were part of it. */
  short: boolean;
  netGain: string;
  returnPercent: string | null;
}

/** Amounts in the currency of the request, not rounded. */
export interface Ranking extends Record<
  RankingOrder,
  {
    /** From the best. */
    best: Ranked[];
    /** From the worst. */
    worst: Ranked[];
    /** Assets between both. */
    others: string[];
  }
> {
  start: string;
  end: string;
  /** With a net gain, but no capital to compare it with. */
  withoutReturn: Ranked[];
  /** Without an asset, the interest of the accounts. */
  leftOut: { asset: string | null; error: AppError }[];
  /** Number of assets with a net gain, and their sum. */
  count: number;
  assetsGain: string | null;
  interest: string | null;
  /** The one of the overview. `null` if something is left out. */
  netGain: string | null;
  uncertain: boolean;
  old: Series<unknown>["old"];
  oldOpening: Series<unknown>["oldOpening"];
  oldRates: OldRate[];
}
