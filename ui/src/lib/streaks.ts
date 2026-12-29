/** Months in a row with a purchase: answers of the core. */
import type { OldRate } from "./api";
import type { AppError } from "./errors";

export interface Streak {
  /** First day of its first month, and of its last one. */
  first: string;
  last: string;
  months: number;
}

export interface InvestedMonth {
  /** Its first day. */
  month: string;
  purchases: number;
  /** In the currency of the request. `null` if it is not known. */
  amount: string | null;
  counts: boolean;
}

export interface Streaks {
  /** Still going on: the current month never ends it before it is over. */
  current: Streak | null;
  longest: Streak | null;
  /** Twelve, from the oldest to the current one. */
  lastMonths: InvestedMonth[];
  /** What the amounts, or what counts, still need. */
  failure: AppError | null;
  oldRates: OldRate[];
}
