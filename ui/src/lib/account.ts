import type { Overview } from "./api";

/**
 * What an overview says of one account, or everything without one. The figures are those the core
 * gave for this account. `null` if it is not in this answer.
 */
export function ofAccount(all: Overview, account: string): Overview | null {
  if (account === "") return all;
  const own = all.accounts.find((result) => result.account === account);
  if (!own) return null;
  const holdings = all.holdings.filter((held) => held.account === account);
  const assets = new Set(holdings.map(({ asset }) => asset));
  return {
    ...all,
    portfolio: own.outcome,
    netWorth: own.netWorth,
    accounts: [own],
    holdings,
    assets: [],
    // Property and debts belong to no account.
    oldItems: [],
    splits: all.splits.filter(({ asset }) => assets.has(asset)),
    dividends: all.dividends.filter((found) => found.account === account),
  };
}
