import type { Income, Transaction } from "./api";
import { formatQuantity } from "./format";
import { language } from "./settings.svelte";
import { accountName, assetName, dateText, t } from "./state.svelte";

/** One of the operations, which come from two lists. */
export type Entry =
  | { date: string; transaction: Transaction; income?: never }
  | { date: string; income: Income; transaction?: never };

/** One operation in a few words, to tell which one a button or a question is about. */
export function describe({ transaction, income }: Entry): string {
  if (income) {
    const { kind, asset, account, date } = income;
    return t().income.deleteText(
      t().income.kinds[kind],
      asset === null ? accountName(account) : assetName(asset),
      dateText(date),
    );
  }
  return t().transactions.deleteText(
    t().transactions.kinds[transaction.kind],
    formatQuantity(transaction.quantity, language()),
    assetName(transaction.asset),
    dateText(transaction.date),
  );
}

/** Both lists are sorted by date already, and those of one day keep their order. */
export function newestFirst(
  transactions: Transaction[],
  incomes: Income[] = [],
): Entry[] {
  return [
    ...transactions.map((transaction): Entry => {
      return { date: transaction.date, transaction };
    }),
    ...incomes.map((income): Entry => ({ date: income.date, income })),
  ]
    .sort((a, b) => (a.date < b.date ? -1 : a.date > b.date ? 1 : 0))
    .reverse();
}
