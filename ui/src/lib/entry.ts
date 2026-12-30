import type { Income, Transaction } from "./api";

/** One of the operations, which come from two lists. */
export type Entry =
  | { date: string; transaction: Transaction; income?: never }
  | { date: string; income: Income; transaction?: never };
