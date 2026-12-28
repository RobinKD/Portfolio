/** Changes that later sales block, or later buy backs of units sold short. */
import {
  api,
  type Blockers,
  type Change,
  type Holding,
  type TransactionKind,
} from "./api";
import { type AppError, ExcessError, isAppError } from "./errors";
import { t } from "./state.svelte";

/** The texts about transactions of this kind that block a change. */
export const blockedTexts = (kind: TransactionKind) =>
  kind === "buy_back" ? t().blockedBuyBacks : t().blocked;

export function excessOf(transaction: {
  kind: TransactionKind;
  account: string;
  asset: string;
  date: string;
}): ExcessError {
  const { kind, account, asset, date } = transaction;
  const code = kind === "buy_back" ? "over_buy_back" : "oversell";
  return new ExcessError(code, account, asset, date);
}

const isExcess = (error: unknown) =>
  isAppError(error) &&
  (error.code === "oversell" || error.code === "over_buy_back");

/** A merge can leave both in one account. No quantity corrects it: the user has to choose. */
export const isHeldAndShort = ({ code }: AppError) =>
  code === "buy_while_short" || code === "short_while_held";

/** The texts to correct a holding whose sales or buy backs exceed what it has, if they do. */
export function correctionOf({ outcome }: Holding) {
  if (!("error" in outcome) || !isExcess(outcome.error)) return null;
  const kind = outcome.error.code === "oversell" ? "sell" : "buy_back";
  return blockedTexts(kind);
}

/** What blocks a refused change, or `null` if there is nothing to propose. */
export async function blockersOf(
  change: Change,
  refusal: unknown,
): Promise<Blockers | null> {
  if (!isExcess(refusal)) return null;
  const blockers = await api.blockers(change, []);
  return blockers.own === null && blockers.sales.length === 0 ? null : blockers;
}
